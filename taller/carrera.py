"""Carrera: correr de perfil como una persona real, marcada a mano sobre una lámina.

De la lámina salen, como series de Fourier, el muslo, la rodilla, el pie y el brazo por
fase de la pierna, más el largo de la zancada y cuánto barre el pie en el suelo. Se fija la
curva de la rodilla y el talón de apoyo se resuelve hacia ella, no al revés (V2-37).

Al correr hay un tramo sin pies en el suelo. Ahí la cadera es un tiro parabólico con la
gravedad real, y en el apoyo la empuja una fuerza de media onda, que es la que la devuelve
con la misma velocidad: el sube y baja sale del ciclo y del apoyo, sin medirse.
"""
import math

import numpy as np

from taller.calco import Referencia
from taller.esqueleto import LIMITES
from taller.movimiento import Caminata, mezcla_suave, rotar

G = 9.81


def _angulo(a, b):
    """Grados de `a` hacia `b` desde la vertical hacia abajo, positivos hacia adelante."""
    return math.degrees(math.atan2(b[0] - a[0], b[1] - a[1]))


class Zancada:
    """`cuadros`: de perfil, corriendo hacia la derecha, en pixeles: `cadera` a ojo, `cuello`
    (su base), `oreja`, y por pierna (`C`ercana, `L`ejana) rodilla, tobillo, talón y punta;
    del brazo cercano `hombro`, `codo` y `puno`, y el `puno_lejano` donde hace falta. No
    tienen que cubrir el ciclo: basta que lo cubran entre las dos piernas. `ciclo`: cuadros
    de una vuelta; `contacto`: cuadro (con decimales) en que toca cada pie; `apoyo`: parte
    del ciclo con él en el suelo; `avance`: pixeles que avanza el cuerpo por cuadro."""

    def __init__(self, cuadros, ciclo, contacto, apoyo, avance, armonicos=3):
        self.apoyo = apoyo
        # El tronco es rígido: la altura de la cadera sale de la oreja, y su x, a medias
        # entre el ojo y el cuello. El muslo ajusta mejor así (residuo de 4.4° a 3.8°).
        alto = np.mean([c["cadera"][1] - c["oreja"][1] for c in cuadros])
        dx = np.mean([c["cuello"][0] - c["cadera"][0] for c in cuadros])
        caderas = [((c["cadera"][0] + c["cuello"][0] - dx) / 2, c["oreja"][1] + alto) for c in cuadros]
        self.tronco = float(np.mean([180 - abs(_angulo(h, c["cuello"])) for h, c in zip(caderas, cuadros)]))
        marcas = [(((i - c0) / ciclo) % 1, h, *c[lado]) for lado, c0 in contacto.items() for i, (h, c) in enumerate(zip(caderas, cuadros))]
        l1, l2 = (float(np.median(v)) for v in zip(*((math.dist(h, r), math.dist(r, t)) for _, h, r, t, _, _ in marcas)))
        self.pierna = l1 + l2
        us, muslo, rodilla, pie = [], [], [], []
        for u, h, r, t, talon, punta in marcas:
            # Dos medidas de lo mismo, promediadas: los ángulos de las marcas y la pierna de
            # huesos rígidos de la cadera al tobillo. La rodilla de apoyo la tapa la otra
            # pierna y por ángulos sale 10° menos doblada.
            d = min(math.dist(h, t), l1 + l2 - 0.01)
            dobla = 180 - math.degrees(math.acos((l1 * l1 + l2 * l2 - d * d) / (2 * l1 * l2)))
            recta = _angulo(h, t) + math.degrees(math.acos((l1 * l1 + d * d - l2 * l2) / (2 * l1 * d)))
            us.append(u)
            muslo.append((_angulo(h, r) + recta) / 2)
            rodilla.append((_angulo(h, r) - _angulo(r, t) + dobla) / 2)
            pie.append(math.degrees(math.atan2(punta[1] - talon[1], punta[0] - talon[0])))
        self.zancada = avance * ciclo / self.pierna
        # El pie plano es el cero: al entrar, lo que mide es la suela y el sesgo de las marcas.
        cero = np.median([g for u, g in zip(us, pie) if min(u, 1 - u) < 0.1])
        # El pie da casi media vuelta en el aire: que la serie no vea el salto de 180° a −180°.
        pie = [(g - cero + 90) % 360 - 90 for g in pie]
        self.muslo, self.rodilla, self.pie = (Referencia._minimos(us, ys, armonicos) for ys in (muslo, rodilla, pie))
        # Dónde cae la bola del pie al entrar, adelante de la cadera.
        entra = []
        for lado, c0 in contacto.items():
            i = round(c0)
            _, _, talon, punta = cuadros[i][lado]
            bola = talon[0] + 0.72 * (punta[0] - talon[0])
            entra.append((bola - caderas[i][0] + (i - c0) * avance) / self.pierna)
        self.entra = float(np.mean(entra))
        self._brazo(cuadros, ciclo, contacto)

    def _brazo(self, cuadros, ciclo, contacto):
        us, humero, antebrazo = [], [], []
        l1, l2 = (float(np.median([math.dist(c[a], c[b]) for c in cuadros])) for a, b in (("hombro", "codo"), ("codo", "puno")))
        for i, c in enumerate(cuadros):
            us.append(((i - contacto["C"]) / ciclo) % 1)
            humero.append(_angulo(c["hombro"], c["codo"]))
            antebrazo.append(_angulo(c["codo"], c["puno"]))
            if "puno_lejano" in c:
                # Su hombro no se ve: va donde el cercano en promedio. El codo, atrás.
                s = (c["cuello"][0] - 25, c["cuello"][1] + 48)
                d = min(math.dist(s, c["puno_lejano"]), l1 + l2 - 1)
                recto = _angulo(s, c["puno_lejano"])
                us.append(((i - contacto["L"]) / ciclo) % 1)
                humero.append(recto - math.degrees(math.acos((l1 * l1 + d * d - l2 * l2) / (2 * l1 * d))))
                antebrazo.append(recto + math.degrees(math.acos((l2 * l2 + d * d - l1 * l1) / (2 * l2 * d))))
        self.humero, self.antebrazo = (Referencia._minimos(us, ys, 2) for ys in (humero, antebrazo))


class Carrera(Caminata):
    """Correr como en una `Zancada`, con las `medidas` de una figura, a `velocidad` (m/s) y
    con un `ciclo` en segundos. El pie barre en el suelo lo mismo que en la referencia, en
    largos de pierna: más lento o con menos zancada, pisa más tiempo y vuela menos. `echa`:
    grados que la pelvis va echada adelante; sin eso, el muslo de atrás pide más extensión de
    la que da la cadera (33°, con el límite en 30). El torso la hereda: quien lo anima la
    descuenta."""

    TALON_MAX = 65.0  # como en `Calco`: los dedos doblan en la bola hasta 70 (AAOS)
    TALON_ENTRA = 15.0  # y lo que trae levantado al entrar: el corredor de la lámina cae en la bola
    TOBILLO = 28.0  # lo que la espinilla se echa sobre el pie antes de levantar el talón (el límite es 30)
    DOBLA = 120.0  # desde dónde la rodilla empieza a frenar
    PLANO = 1 / 3  # momento del apoyo en que el talón baja al suelo

    def __init__(self, medidas, referencia, velocidad, ciclo, pelvis=(0.0, 0.0), dedos=False, echa=0.0):
        escala = medidas.tobillo[1] - medidas.cadera[1]
        apoyo = referencia.apoyo * referencia.zancada * escala / (velocidad * ciclo * medidas.metro)
        if apoyo >= 0.5:
            raise ValueError(f"a {velocidad} m/s con ciclo de {ciclo} s el pie pisa {apoyo:.2f} del ciclo: eso ya es caminar")
        super().__init__(medidas, ciclo, velocidad, apoyo, peso=(0, 0), balanceo=echa, pelvis=pelvis, dedos=dedos)
        self.referencia = referencia
        self._entra = referencia.entra * escala - medidas.bola[0]
        # La cadera, a la altura en que el pie plano da la rodilla de la lámina, o más abajo si
        # con el talón en lo alto la pierna no alcanza el despegue.
        self._baja, bajas = 0.0, []
        for u, g in ((apoyo * self.PLANO, 0.0), (apoyo, self.TALON_MAX)):
            x, y = self._desde_cadera(u, *self._apoyado(u, g))
            bajas.append(y - math.sqrt(self._distancia(referencia.rodilla(self._fase(u))) ** 2 - x * x))
        self._baja = max(bajas)
        self._talon = self._resuelve_talon(120)
        # Lo que cada curva se aparta de la lámina al despegar y al entrar.
        self._corre = [[a - b for a, b in zip(self._pose(v), self._lamina(v))] for v in (apoyo - 1e-9, 0.0)]

    def _distancia(self, rodilla):
        """De la cadera al tobillo con la rodilla doblada `rodilla` grados."""
        l1, l2 = self.muslo, self.tibia
        return min(self.alcance, math.sqrt(l1 * l1 + l2 * l2 + 2 * l1 * l2 * math.cos(math.radians(rodilla))))

    def _fase(self, u):
        """La fase de la referencia que toca en `u`: apoyo con apoyo y vuelo con vuelo."""
        a, r = self.apoyo, self.referencia.apoyo
        return u / a * r if u < a else r + (u - a) / (1 - a) * (1 - r)

    def _lamina(self, u):
        v = self._fase(u)
        k, (_, tope, _) = self.referencia.rodilla(v), LIMITES["rodilla", "flexion"]
        # El corredor dobla en el aire hasta el límite del esqueleto: se acerca sin llegar.
        k = k if k < self.DOBLA else self.DOBLA + (tope - self.DOBLA) * math.tanh((k - self.DOBLA) / (tope - self.DOBLA))
        return self.referencia.muslo(v), k, self.referencia.pie(v)

    def plano(self, u):
        return self._entra - self.zancada * u

    def cadera(self, fase, pies=None):
        """Cuánto baja la cadera. En el apoyo, la fuerza de media onda menos el peso; en el
        aire, solo el peso."""
        paso, apoya = self.ciclo / 2, self.apoyo * self.ciclo
        t, v = (fase % 0.5) * self.ciclo, G * (paso - apoya) / 2
        if t < apoya:
            sube = -v * t + G * paso / 2 * (t - apoya / math.pi * math.sin(math.pi * t / apoya)) - G * t * t / 2
        else:
            t -= apoya
            sube = v * t - G * t * t / 2
        return self._baja - sube * self.medidas.metro

    def giro(self, fase):
        return self.balanceo

    def _apoyado(self, u, g):
        """El tobillo con el pie en el suelo, girado `g` en la bola."""
        r = rotar(self.medidas.bola, g)
        return self.plano(u) + self.medidas.bola[0] - r[0], self.medidas.tobillo[1] + self.medidas.bola[1] - r[1]

    def _desde_cadera(self, u, x, y):
        hx, hy = self.articulacion("cercana", u)
        return x - hx, y - self.medidas.cadera[1] - self.cadera(u) - hy

    def _resuelve_talon(self, n):
        """Grados del talón en el apoyo: lo que pida la rodilla de la lámina, o el tobillo si
        ya no da. Baja de la entrada a `PLANO` y de ahí solo sube."""
        tabla, plano = [0.0] * (n + 1), round(n * self.PLANO)
        for orden, tope in ((range(plano - 1, -1, -1), self.TALON_ENTRA), (range(plano + 1, n + 1), self.TALON_MAX)):
            g = 0.0
            for j in orden:
                u = self.apoyo * j / n
                d = self._distancia(self.referencia.rodilla(self._fase(u)))

                def lejos(v):
                    x, y = self._desde_cadera(u, *self._apoyado(u, v))
                    muslo, rodilla = self._angulos(x, y)
                    return math.hypot(x, y) > d or rodilla - muslo - v > self.TOBILLO
                lo, hi = g, tope
                if lejos(hi):
                    lo = hi
                for _ in range(40):
                    mid = (lo + hi) / 2
                    lo, hi = (mid, hi) if lejos(mid) else (lo, mid)
                tabla[j] = g = lo
        return tabla

    def _pose(self, u):
        """(muslo, rodilla, pie) en `u`, de donde quedó el tobillo."""
        x, y, g = self.pie(u)
        return *self._angulos(*self._desde_cadera(u, x, y)), g

    def _angulos(self, x, y):
        """(muslo, rodilla) con el tobillo en (x, y) desde la cadera."""
        l1, l2, d = self.muslo, self.tibia, min(math.hypot(x, y), self.alcance)
        return (math.degrees(math.atan2(x, y) + math.acos((l1 * l1 + d * d - l2 * l2) / (2 * l1 * d))),
                180 - math.degrees(math.acos((l1 * l1 + l2 * l2 - d * d) / (2 * l1 * l2))))

    def pie(self, u):
        if u < self.apoyo:
            n = len(self._talon) - 1
            j, f = divmod(u / self.apoyo * n, 1)
            j = int(j)
            g = self._talon[j] + (self._talon[min(j + 1, n)] - self._talon[j]) * f
            return *self._apoyado(u, g), g
        # En el aire, los ángulos de la lámina, corridos para empezar donde despegó y acabar
        # donde vuelve a entrar.
        t = (u - self.apoyo) / (1 - self.apoyo)
        w0, w1 = 1 - mezcla_suave(0, 1, 2 * t), mezcla_suave(0, 1, 2 * t - 1)
        muslo, rodilla, g = (v + w0 * a + w1 * b for v, a, b in zip(self._lamina(u), *self._corre))
        a, b = math.radians(muslo), math.radians(muslo - max(0.0, rodilla))
        hx, hy = self.articulacion("cercana", u)
        return (hx + self.muslo * math.sin(a) + self.tibia * math.sin(b),
                self.medidas.cadera[1] + self.cadera(u) + hy + self.muslo * math.cos(a) + self.tibia * math.cos(b), g)

    def brazo(self, fase, lado="cercano"):
        """(hombro a codo, codo a puño) en el mundo, positivos hacia adelante; `fase`, la de la
        pierna cercana."""
        v = self._fase((fase + (0.5 if lado == "lejano" else 0.0)) % 1)
        return self.referencia.humero(v), self.referencia.antebrazo(v)


# Eadweard Muybridge, «Animal Locomotion», lámina 60 (1887), «Running at a half-mile gait
# (shoes)». Dominio público (Wellcome Collection, https://wellcomecollection.org/works/sx3enhgm).
# Los 10 cuadros de perfil, a resolución nativa, cada uno desde la esquina de su foto. Cada
# foto a 42 ms de la anterior, del catálogo de 1887 («Prospectus and Catalogue of Plates»,
# p. iv). El catálogo dice 5/8 de ciclo; el que empalma las dos piernas es de 12.05 cuadros
# (residuos de 3.8° en el muslo y 3.2° en la rodilla, contra 11.8° y 20.3° con 16). La lámina
# 62, del mismo corredor, marcada aparte, cae sobre estas curvas con un sesgo de 1.2° y 3.6°.
# `contacto`: la altura del pie sobre su sombra. `avance`: el pie de apoyo, quieto. `apoyo`: el
# corredor sigue en la punta de los dedos hasta 0.245, pero la bola, en la que gira el muñeco,
# deja el suelo antes, entre 0.20 y 0.23. Con 0.21 la rodilla de Kushim no pasa de 61° a
# media pisada; con 0.22, de 67° (en la lámina, 54°).
MUYBRIDGE_60 = Zancada(
    cuadros=[
        dict(cadera=(355, 420), cuello=(412, 150), oreja=(421, 95), C=((232, 562), (55, 625), (25, 615), (38, 690)), L=((540, 480), (520, 675), (503, 688), (610, 700)), hombro=(398, 193), codo=(420, 315), puno=(565, 370)),
        dict(cadera=(360, 415), cuello=(435, 150), oreja=(446, 98), C=((269, 575), (99, 530), (80, 512), (30, 570)), L=((534, 520), (562, 705), (552, 728), (662, 722)), hombro=(400, 197), codo=(430, 312), puno=(552, 405)),
        dict(cadera=(365, 425), cuello=(435, 155), oreja=(452, 107), C=((352, 595), (185, 490), (180, 465), (115, 500)), L=((500, 570), (488, 755), (465, 785), (580, 795)), hombro=(398, 203), codo=(398, 322), puno=(485, 447)),
        dict(cadera=(384, 440), cuello=(445, 165), oreja=(461, 120), C=((469, 585), (289, 505), (270, 482), (212, 545)), L=((439, 610), (369, 768), (334, 785), (452, 805)), hombro=(396, 215), codo=(364, 322), puno=(424, 475), puno_lejano=(466, 440)),
        dict(cadera=(370, 435), cuello=(455, 165), oreja=(467, 126), C=((540, 540), (340, 550), (318, 548), (318, 618)), L=((365, 630), (255, 760), (215, 775), (290, 800)), hombro=(410, 222), codo=(342, 308), puno=(380, 468), puno_lejano=(515, 430)),
        dict(cadera=(379, 435), cuello=(440, 175), oreja=(452, 130), C=((574, 500), (439, 655), (409, 665), (489, 725)), L=((294, 620), (139, 745), (114, 750), (160, 822)), hombro=(412, 217), codo=(312, 300), puno=(343, 455), puno_lejano=(534, 403)),
        dict(cadera=(400, 435), cuello=(470, 170), oreja=(480, 132), C=((605, 510), (605, 705), (580, 730), (690, 735)), L=((310, 600), (100, 675), (88, 660), (80, 745)), hombro=(430, 215), codo=(325, 293), puno=(382, 445)),
        dict(cadera=(394, 435), cuello=(455, 170), oreja=(477, 133), C=((579, 550), (634, 735), (624, 758), (714, 755)), L=((329, 605), (124, 570), (114, 552), (64, 625)), hombro=(424, 215), codo=(330, 303), puno=(394, 452)),
        dict(cadera=(395, 445), cuello=(465, 175), oreja=(476, 141), C=((540, 590), (548, 780), (520, 815), (630, 830)), L=((388, 635), (235, 530), (220, 500), (150, 565)), hombro=(410, 222), codo=(364, 335), puno=(445, 475)),
        dict(cadera=(399, 450), cuello=(465, 180), oreja=(477, 147), C=((504, 625), (419, 805), (394, 830), (494, 835)), L=((449, 635), (319, 535), (304, 512), (244, 590)), hombro=(412, 230), codo=(402, 352), puno=(527, 470)),
    ],
    ciclo=12.05,
    contacto={"L": 2.1, "C": 8.1},
    apoyo=0.21,
    avance=144,
)
