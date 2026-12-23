"""Calco: una caminata que sigue a una persona real, marcada a mano sobre una referencia.

La referencia son cuadros de perfil de un ciclo, con la cadera, la rodilla, el tobillo, el
talón y la punta de cada pie marcados. De ahí salen, como series de Fourier de 3 armónicos,
el ángulo del pie y la trayectoria del tobillo en el aire, más el largo del paso y la parte
del ciclo con el pie en el suelo. El apoyo se sigue resolviendo como en `Caminata`, así que
los pies no patinan.

La cadera no se ve; el tronco es rígido, así que sube y baja con la cabeza: se mide la
altura de la oreja sobre la planta del pie de apoyo, en la misma foto. Cada cuadro trae el
espaciado de la retícula del fondo, que en el mundo es fijo, porque las fotos pueden estar
impresas a escalas distintas: todas las distancias se pasan a la escala de la mediana.

Del brazo se marca el hombro y el centro del puño en los cuadros donde se ve: el ángulo
del hombro al puño y su distancia, ajustados por mínimos cuadrados (faltan cuadros: el
brazo de atrás se esconde tras la nalga), dan el mecido y lo que se dobla el codo.
"""
import cmath
import math
import statistics

import numpy as np

from taller.movimiento import Caminata, rotar


class Referencia:
    """`cuadros`: un ciclo de perfil, caminando hacia la derecha, con la cadera y, por pierna
    (`L1`, `L2`), rodilla, tobillo, talón y punta en pixeles. `contacto`: cuadro en que entra
    el talón de cada pierna; `apoyo`: parte del ciclo con el pie en el suelo; `pista`:
    pixeles que avanza el piso de cada cuadro respecto al primero; `zancada`: (pierna,
    cuadro, cuadro) con el mismo pie plano en dos apoyos seguidos. Los cuadros con `hombro`
    y `mano` dan el brazo; `brazo`, el cuadro en que entra el talón de la pierna contraria
    a ese brazo (la que va adelante cuando él va adelante). Cada cuadro trae `reticula`
    (pixeles entre renglones del fondo) y `oreja` (altura de la oreja sobre la planta del
    pie de apoyo, en pixeles de su foto)."""

    def __init__(self, cuadros, contacto, apoyo, pista, zancada, brazo=None, armonicos=3):
        n = len(cuadros)
        self.apoyo = apoyo
        base = statistics.median(c["reticula"] for c in cuadros)
        self._k = k = [base / c["reticula"] for c in cuadros]
        self.pierna = statistics.median(math.dist(c["cadera"], c[l][0]) * k[i] for i, c in enumerate(cuadros) for l in ("L1", "L2")) + \
            statistics.median(math.dist(c[l][0], c[l][1]) * k[i] for i, c in enumerate(cuadros) for l in ("L1", "L2"))
        lado, a, b = zancada
        self.zancada = (cuadros[b][lado][1][0] + pista[b] - cuadros[a][lado][1][0] - pista[a]) / self.pierna
        muestras = {}
        for lado, c0 in contacto.items():
            for i, c in enumerate(cuadros):
                rodilla, tobillo, talon, punta = c[lado]
                u = ((i - c0) / n) % 1
                pie = math.degrees(math.atan2(punta[1] - talon[1], punta[0] - talon[0]))
                muestras.setdefault(round(u, 6), []).append(((tobillo[0] - c["cadera"][0]) * k[i], (tobillo[1] - c["cadera"][1]) * k[i], pie))
        us = sorted(muestras)
        # Las dos piernas dan la misma fase: el promedio de las dos, por canal.
        canales = [[statistics.fmean(m[j] for m in muestras[u]) for u in us] for j in range(3)]
        # El pie plano es el cero: lo que mide a media pisada es sesgo de las marcas.
        cero = statistics.median(g for u, g in zip(us, canales[2]) if 0.15 <= u <= 0.45)
        canales[2] = [g - cero for g in canales[2]]
        self._tx, self._ty, self._pie = (self._fourier(us, ys, armonicos) for ys in canales)
        # El pie de apoyo va plano entre que baja el talón y que empieza a subir: lo que
        # la serie ondula ahí es ruido de las marcas.
        g = [(j / 1000 * apoyo, self._pie(j / 1000 * apoyo)) for j in range(1001)]
        self._baja = next((u for u, v in g if v >= 0), 0.0)
        self._sube = next((u for u, v in reversed(g) if v <= 0), self._baja)
        # La altura, con las dos piernas: un paso de cada una es el mismo movimiento.
        us, alturas = zip(*[(((i - c0) / n) % 1, c["oreja"] * k[i]) for c0 in contacto.values() for i, c in enumerate(cuadros)])
        self._altura = self._minimos(us, alturas, 2)
        self._cumbre = max(self._altura(j / 400) for j in range(400))
        if brazo is not None:
            self._brazo(cuadros, brazo)

    def _brazo(self, cuadros, contacto):
        n, us, angulos, largos = len(cuadros), [], [], []
        for i, c in enumerate(cuadros):
            if "mano" in c:
                dx, dy = (c["mano"][0] - c["hombro"][0]) * self._k[i], (c["mano"][1] - c["hombro"][1]) * self._k[i]
                us.append(((i - contacto) / n) % 1)
                angulos.append(math.degrees(math.atan2(dx, dy)))
                largos.append(math.hypot(dx, dy))
        self._mecido = self._minimos(us, angulos, 2)
        self._alcance = self._minimos(us, largos, 1)
        # El brazo nunca se estira del todo: en el punto más estirado, el codo dobla 20°.
        self._largo_brazo = max(largos) / math.cos(math.radians(10))
        tabla = [self._mecido(j / 200) for j in range(200)]
        self._mecido_medio, self._mecido_amplio = (max(tabla) + min(tabla)) / 2, (max(tabla) - min(tabla)) / 2

    @staticmethod
    def _minimos(us, ys, armonicos):
        """Serie de Fourier por mínimos cuadrados, para muestras que no cubren todo el ciclo."""
        filas = [[1.0] + [f(2 * math.pi * k * u) for k in range(1, armonicos + 1) for f in (math.cos, math.sin)] for u in us]
        c = np.linalg.lstsq(np.array(filas), np.array(ys), rcond=None)[0].tolist()
        return lambda u: c[0] + sum(c[2 * k - 1] * math.cos(2 * math.pi * k * u) + c[2 * k] * math.sin(2 * math.pi * k * u) for k in range(1, armonicos + 1))

    @staticmethod
    def _fourier(us, ys, armonicos):
        """DFT directa de muestras parejas en el ciclo, recortada a `armonicos`."""
        n = len(us)
        c = [sum(y * cmath.exp(-2j * math.pi * k * u) for u, y in zip(us, ys)) / n for k in range(armonicos + 1)]
        return lambda u: c[0].real + 2 * sum((c[k] * cmath.exp(2j * math.pi * k * u)).real for k in range(1, armonicos + 1))

    def tobillo(self, u):
        """Tobillo respecto a la cadera, en largos de pierna."""
        return self._tx(u) / self.pierna, self._ty(u) / self.pierna

    def cadera(self, u):
        """Cuánto baja la cadera desde lo más alto del ciclo, en largos de pierna."""
        return (self._cumbre - self._altura(u)) / self.pierna

    def brazo(self, u):
        """Grados desde la vertical, positivos hacia adelante, del hombro al codo y del codo
        a la mano; `u` cuenta desde que entra el talón de la pierna contraria. Hombro y
        antebrazo miden lo mismo hasta el centro del puño, así que el codo dobla
        2·acos(distancia / largo) y reparte el ángulo del hombro al puño a partes iguales."""
        codo = 2 * math.degrees(math.acos(min(1.0, self._alcance(u) / self._largo_brazo)))
        a = self._mecido(u)
        return a - codo / 2, a + codo / 2

    def vaiven(self, u):
        """De −1 (el brazo lo más adelante) a 1 (lo más atrás)."""
        return (self._mecido_medio - self._mecido(u)) / self._mecido_amplio

    def pie(self, u):
        """Grados del pie: negativo con la punta arriba (entra el talón), positivo con el talón arriba."""
        if u < self.apoyo and self._baja <= u <= self._sube:
            return 0.0
        return self._pie(u)


PENDIENTE = 0.45  # lo más rápido que baja la cadera, en largos de pierna por ciclo


class Calco(Caminata):
    """`Caminata` que sigue a una `Referencia`: el paso, el apoyo, el pie y el tobillo en el
    aire son los de la referencia, en el largo de pierna de `medidas`, y la cadera sube y baja
    como en ella. `velocidad` en metros por segundo fija el ciclo; `rodilla`, grados que se
    dobla la rodilla de apoyo donde la pierna va más justa; `despega`, la de atrás al despegar
    (en la lámina, de 21° a 28°; con más, el talón pasa de `TALON_MAX`). `balanceo` como en `Caminata`. El brazo, si la referencia lo
    trae, es el lejano, el que va adelante con la pierna cercana: `brazo(fase)` da sus
    ángulos en el mundo y `vaiven`, como en `Caminata`, cuándo va adelante."""

    TALON_MAX = 65.0  # grados que sube el talón al despegar: los dedos doblan en la bola hasta 70 (AAOS)

    def __init__(self, medidas, referencia, velocidad, rodilla=8.0, balanceo=0.0, pelvis=(0.0, 0.0), dedos=False, despega=24.0):
        pierna = (medidas.tobillo[1] - medidas.cadera[1])
        ciclo = referencia.zancada * pierna / (velocidad * medidas.metro)
        super().__init__(medidas, ciclo, velocidad, referencia.apoyo, peso=(0, 0), balanceo=balanceo, pelvis=pelvis, dedos=dedos)
        self.referencia, self.rodilla = referencia, rodilla
        self.escala = pierna
        # El talón entra donde en la referencia: el tobillo, a su distancia de la cadera.
        g = referencia.pie(0)
        eje = medidas.talon if g < 0 else medidas.bola
        self._entra = referencia.tobillo(0)[0] * pierna - eje[0] + rotar(eje, g)[0]
        self._talon = None  # mientras se mide la cadera, el talón es el de la lámina
        self._cadera = self._medida(600)
        self._talon = self._despegue(despega, 200)

    def _despegue(self, despega, n):
        """Grados del pie de apoyo desde que sube el talón hasta que despega, para que la
        rodilla doble de corrido hasta `despega` grados: con el talón de la lámina, la
        cadera que baja al entrar el otro talón doblaba la rodilla de atrás a 39° y luego,
        al subir la cadera, la volvía a estirar a 19° antes de despegar. El talón no baja
        una vez que sube, ni pasa de `TALON_MAX`; donde ni con el pie plano alcanza, la
        rodilla dobla lo que haga falta y de ahí no vuelve a estirarse."""
        med, l1, l2 = self.medidas, self.muslo, self.tibia
        u0, u1 = self.referencia._sube, self.apoyo
        rodilla = lambda d: 180 - math.degrees(math.acos(max(-1.0, min(1.0, (l1 * l1 + l2 * l2 - min(d, self.alcance) ** 2) / (2 * l1 * l2)))))
        estira = lambda k: math.sqrt(l1 * l1 + l2 * l2 + 2 * l1 * l2 * math.cos(math.radians(k)))

        def distancia(u, g):
            r = rotar(med.bola, g)
            hx, hy = self.articulacion("cercana", u)
            return math.hypot(self.plano(u) + med.bola[0] - r[0] - hx, med.tobillo[1] + med.bola[1] - r[1] - med.cadera[1] - self.cadera(u, None) - hy)
        k0, g, k, tabla = rodilla(distancia(u0, 0.0)), 0.0, 0.0, []
        for j in range(n + 1):
            u, t = u0 + (u1 - u0) * j / n, j / n
            k = max(k, k0 + (despega - k0) * t * t, rodilla(distancia(u, 0.0)))
            lo, hi, d = g, self.TALON_MAX, estira(k)
            if distancia(u, hi) > d:
                lo = hi
            for _ in range(40):  # el talón más bajo que dobla la rodilla `k`
                mid = (lo + hi) / 2
                lo, hi = (mid, hi) if distancia(u, mid) > d else (lo, mid)
            g = lo
            tabla.append(g)
        return u0, u1, tabla

    def plano(self, u):
        return self._entra - self.zancada * u

    def _medida(self, n, pendiente=PENDIENTE, ventana=0.02):
        """La cadera de todo el ciclo: la forma de la referencia, con lo más alto donde la
        pierna de apoyo queda con la rodilla doblada `rodilla` grados. Donde esa forma deja
        corta una pierna (al entrar el talón), baja lo que falte, y empieza a bajar antes
        para llegar a tiempo: lo más alto que se puede sin bajar más rápido que `pendiente`
        (largos de pierna por ciclo), y en `ventana` el máximo promediado para que no quede
        quiebre. Antes era el máximo en ±0.06 del ciclo: el hundimiento del talón se comía
        media pisada y la rodilla de apoyo iba doblada 17° (en la lámina, 0 a 14°)."""
        d = math.sqrt(self.muslo ** 2 + self.tibia ** 2 + 2 * self.muslo * self.tibia * math.cos(math.radians(self.rodilla)))
        pide, baja = [], []
        for j in range(n):
            fase, alturas = j / n, []
            for lado, desfase, sube in (("cercana", 0.0, 0), ("lejana", 0.5, self.LEJOS)):
                u = (fase + desfase) % 1
                if u < self.apoyo:
                    x, y, _ = self.pie(u)
                    hx, hy = self.articulacion(lado, fase)
                    alturas.append(y - sube - hy - math.sqrt(max(0.0, d * d - (x - hx) ** 2)))
            pide.append(max(alturas) - self.medidas.cadera[1])
            baja.append(self.referencia.cadera(fase) * self.escala)
        cumbre = min(range(n), key=baja.__getitem__)
        forma = [max(pide[j], pide[cumbre] + baja[j]) for j in range(n)]
        p = pendiente * self.escala / n  # por muestra
        cono = [max(forma[(j + i) % n] - p * abs(i) for i in range(-n // 2, n // 2)) for j in range(n)]
        w = round(ventana * n)  # máximo y promedio en la misma ventana: nunca más alta que la forma
        alto = [max(cono[(j + i) % n] for i in range(-w, w + 1)) for j in range(n)]
        return [sum(alto[(j + i) % n] for i in range(-w, w + 1)) / (2 * w + 1) for j in range(n)]

    def brazo(self, fase):
        """(hombro a codo, codo a mano) del brazo lejano: grados desde la vertical en el
        mundo, positivos hacia adelante."""
        return self.referencia.brazo(fase % 1)

    def vaiven(self, fase, retraso=0.0):
        return self.referencia.vaiven((fase - retraso) % 1)

    def _cadera_media(self, u):
        """La cadera que ve cada pierna en su fase `u`: la de las dos pasadas del ciclo."""
        return (self.cadera(u, None) + self.cadera(u - 0.5, None)) / 2

    def pie(self, u):
        ref, apoyo, med = self.referencia, self.apoyo, self.medidas
        if u < apoyo:
            x, y = self.plano(u), med.tobillo[1]
            g = ref.pie(u)
            if self._talon and self._talon[0] <= u:
                u0, u1, tabla = self._talon
                j, f = divmod((u - u0) / (u1 - u0) * (len(tabla) - 1), 1)
                j = min(int(j), len(tabla) - 2)
                g = tabla[j] + (tabla[j + 1] - tabla[j]) * f
            eje = med.talon if g < 0 else med.bola  # gira en el talón al entrar y en la bola al despegar
            r = rotar(eje, g)
            return x + eje[0] - r[0], y + eje[1] - r[1], g
        # En el aire, la trayectoria de la referencia, corregida en línea recta para que
        # empiece donde despega el pie y acabe donde vuelve a entrar el talón.
        t = (u - apoyo) / (1 - apoyo)
        (x0, y0, _), (x1, y1, _) = self.pie(apoyo - 1e-9), self.pie(0)
        r0, r1, r = (ref.tobillo(v) for v in (apoyo, 1.0, u))
        e, g = self.escala, ref.pie(u)
        if self._talon:
            # El tobillo sigue a la cadera como en la lámina (antes, a la cadera quieta: en
            # el aire la cadera sube y la rodilla doblaba 45° en vez de 54°), y el pie
            # sale con el talón con que despegó.
            c0, c1 = self._cadera_media(apoyo), self._cadera_media(1.0)
            y0, y1 = y0 - c0, y1 - c1
            y_c = self._cadera_media(u)
            g += (1 - t) ** 2 * (self._talon[2][-1] - ref.pie(apoyo))
        else:
            y_c = 0.0
        return (r[0] * e + (1 - t) * (x0 - r0[0] * e) + t * (x1 - r1[0] * e),
                y_c + r[1] * e + (1 - t) * (y0 - r0[1] * e) + t * (y1 - r1[1] * e), g)

    def cadera(self, fase, pies):
        """Como en la referencia, sin que ninguna pierna de apoyo quede corta."""
        n = len(self._cadera)
        j, t = divmod(fase % 1 * n, 1)
        j = int(j) % n
        return self._cadera[j] + (self._cadera[(j + 1) % n] - self._cadera[j]) * t


# Eadweard Muybridge, «Animal Locomotion», lámina 13 (1887): una mujer camina. Dominio
# público (Wellcome Collection, https://wellcomecollection.org/works/k5t2kxcy, imagen
# https://iiif.wellcomecollection.org/image/B19801555.JP2). La fila de perfil, 12 cuadros
# de 380 x 705 px recortados de la imagen completa, marcados a mano. `pista`: el piso de
# cada cuadro, leído de los números de la pista (60 px por número). El brazo es el
# cercano, el único que se ve entero: `hombro` es la articulación (unos 30 px bajo lo alto
# del hombro) y `mano`, el centro del puño; en los cuadros 5 y 6 va atrás, tapado. Las fotos
# 3 a 6 están impresas 4 % más grandes (`reticula`); las marcas de las piernas van en
# pixeles de la celda (recortada desde y = 20 de la imagen) y las del brazo, de la imagen.
# `oreja`: de lo alto de la oreja a la planta del pie de apoyo, leído a mano.
# La cadera no se ve: va a 0.564 de la altura de lo alto de la oreja sobre la planta
# (Drillis y Contini: trocánter a 0.53 de la estatura, lo alto de la oreja a 0.94), y = 348.
# Antes iba a ojo en y = 370: el muslo salía tan largo como la espinilla (en una persona,
# 10 a 20 % más), la pierna corta y la zancada 6 % larga.
MUYBRIDGE = Referencia(
    cuadros=[
        dict(cadera=(170, 348), L1=((225, 505), (205, 652), (195, 675), (285, 682)), L2=((108, 495), (45, 612), (32, 605), (75, 680)), hombro=(170, 198), mano=(232, 436), reticula=19.258, oreja=604.7),
        dict(cadera=(180, 348), L1=((255, 500), (198, 645), (180, 672), (265, 684)), L2=((200, 510), (112, 620), (100, 615), (168, 682)), hombro=(165, 198), mano=(220, 445), reticula=19.316, oreja=609.7),
        dict(cadera=(170, 348), L1=((150, 505), (125, 655), (108, 680), (165, 688)), L2=((255, 505), (200, 645), (175, 675), (270, 688)), hombro=(160, 198), mano=(185, 450), reticula=20.0, oreja=626.7),
        dict(cadera=(155, 348), L1=((145, 515), (75, 650), (62, 660), (122, 690)), L2=((255, 510), (295, 650), (290, 682), (345, 670)), hombro=(150, 198), mano=(165, 460), reticula=20.084, oreja=624.3),
        dict(cadera=(160, 348), L1=((108, 508), (55, 640), (25, 668), (70, 690)), L2=((252, 510), (260, 650), (255, 690), (345, 680)), hombro=(160, 198), mano=(165, 470), reticula=19.979, oreja=619.3),
        dict(cadera=(180, 348), L1=((160, 520), (48, 628), (28, 630), (70, 690)), L2=((262, 505), (255, 648), (250, 680), (320, 690)), hombro=(165, 198), reticula=19.958, oreja=620.3),
        dict(cadera=(195, 348), L1=((205, 520), (95, 620), (85, 615), (135, 680)), L2=((255, 505), (222, 648), (210, 680), (295, 690)), hombro=(175, 198), reticula=19.238, oreja=605.7),
        dict(cadera=(170, 348), L1=((245, 515), (150, 635), (130, 648), (180, 690)), L2=((190, 520), (175, 668), (160, 690), (245, 690)), hombro=(165, 198), mano=(232, 452), reticula=19.181, oreja=606.3),
        dict(cadera=(165, 348), L1=((255, 505), (240, 650), (230, 680), (300, 665)), L2=((160, 520), (120, 660), (95, 680), (175, 690)), hombro=(160, 198), mano=(245, 437), reticula=19.124, oreja=603.7),
        dict(cadera=(155, 348), L1=((250, 510), (282, 650), (270, 688), (350, 670)), L2=((130, 520), (80, 650), (68, 668), (125, 690)), hombro=(150, 198), mano=(250, 440), reticula=19.2, oreja=598.3),
        dict(cadera=(175, 348), L1=((265, 510), (268, 652), (260, 685), (340, 690)), L2=((112, 505), (50, 640), (30, 650), (80, 690)), hombro=(160, 198), mano=(270, 440), reticula=19.181, oreja=597.7),
        dict(cadera=(190, 348), L1=((265, 510), (242, 652), (225, 685), (310, 690)), L2=((118, 500), (52, 628), (35, 625), (85, 690)), hombro=(175, 198), mano=(267, 445), reticula=19.124, oreja=603),
    ],
    contacto={"L1": 9, "L2": 3},
    apoyo=0.70,
    pista=[60 * p for p in (20.5, 20.8, 21.72, 22.58, 23.33, 23.5, 24.0, 24.97, 25.92, 26.75, 27.12, 27.45)],
    zancada=("L1", 0, 10),
    brazo=9,
)
