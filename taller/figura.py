"""Figuras de pie, de perfil: sus medidas, sus miembros y qué va cosido a qué.

El cuerpo está dibujado en las medidas de `DIBUJO` y `Figura` lo lleva a otras: cada tramo
de la pierna se estira entre sus articulaciones y lo de la cadera para arriba se mueve con
ella. Con `DIBUJO`, las cuentas son `0.0 + y * 1.0`, exactas: el dibujo sale igual.
"""
import math
from dataclasses import dataclass

from taller.lienzo import Pluma, elipse, suave


@dataclass(frozen=True)
class Medidas:
    """Una figura de pie, en pixeles de su dibujo. `talon` y `bola`, respecto al tobillo."""
    metro: float
    suelo: float
    cadera: tuple
    rodilla: tuple
    tobillo: tuple
    talon: tuple
    bola: tuple


# Las del dibujo (María Constantina): 600 px son un metro, suelo en y = 1550.
DIBUJO = Medidas(metro=600, suelo=1550, cadera=(1000, 1022), rodilla=(1000, 1274), tobillo=(1000, 1502), talon=(-28, 50), bola=(74, 44))
CINTURA, CUELLO = (995, 905), (1003, 700)
# El hombro es la cabeza del húmero: a media hondura del pecho y unos 5 cm bajo lo alto
# del hombro. La clavícula gira en el esternón, adelante de la base del cuello.
HOMBRO, ESTERNON = (990, 770), (1034, 742)

# La carne, en fracciones del largo de cada tramo: (s del hueso, adelante, atrás).
# Pierna: medida en la lámina 13 de Muybridge (`salidas/proceso/carne/`), mediana de 6 a
# 12 lecturas por punto, desde la línea de la rodilla al tobillo centrados en la silueta.
# El muslo va con 9 px más por lado: es el pantalón holgado, no la pierna.
PANTORRILLA = [(0.0, 0.12, 0.13), (0.1, 0.10, 0.155), (0.3, 0.075, 0.20), (0.45, 0.075, 0.19), (0.6, 0.08, 0.175), (0.75, 0.085, 0.145), (0.9, 0.088, 0.11), (1.0, 0.088, 0.10)]
MUSLO = [(-0.05, 0.21, 0.24), (0.25, 0.21, 0.22), (0.5, 0.19, 0.20), (0.7, 0.16, 0.20), (0.85, 0.15, 0.17), (1.0, 0.13, 0.14)]
HOLGURA = 9
# Brazo: la foto no alcanza (va sobre el torso, sin contraste). Masas de Bridgman,
# *Constructive Anatomy* (1920), pp. 68-98: el deltoides cubre el hombro; bíceps adelante,
# tríceps atrás más alto y más grueso, que acaba plano en el tendón sobre el olécranon; en
# el antebrazo, el supinador largo se abulta adelante justo bajo el codo y la masa de los
# flexores atrás, más baja y blanda, los dos afinándose a la muñeca.
BRAZO = [(0.0, 0.22, 0.22), (0.2, 0.20, 0.20), (0.45, 0.16, 0.20), (0.7, 0.15, 0.15), (0.9, 0.135, 0.11), (1.0, 0.13, 0.12)]
ANTEBRAZO = [(0.0, 0.145, 0.13), (0.2, 0.185, 0.145), (0.4, 0.16, 0.14), (0.65, 0.13, 0.115), (0.85, 0.115, 0.10), (1.0, 0.115, 0.10)]


def carne(a, b, perfil, extra=0.0, largo=None):
    """Nudos de `miembro` de `a` a `b` con un perfil de los de arriba. `largo` es el del
    hueso: si apunta a la cámara se ve más corto, pero no adelgaza."""
    l = largo or math.dist(a, b)
    return [(a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s, f * l + extra, t * l + extra) for s, f, t in perfil]


def miembro(c, nudos, color, pasos=14):
    """Cuerpo de grueso variable por nudos `(x, y, radio)` o `(x, y, adelante, atrás)`:
    la carne no es un tubo alrededor del hueso (la pantorrilla se abulta atrás, la
    espinilla casi no tiene). Adelante es la derecha de quien va de un nudo al siguiente:
    con el hueso hacia abajo y la figura viendo a la derecha, +x."""
    nudos = [q if len(q) == 4 else (*q, q[2]) for q in nudos]
    eje = suave([(x, y) for x, y, _, _ in nudos], pasos, cerrada=False)
    ra, rb = ([p[0] for p in suave([(q[k], 0) for q in nudos], pasos, cerrada=False)] for k in (2, 3))
    izq, der, normal = [], [], []
    for i, (x, y) in enumerate(eje):
        a, b = eje[max(i - 1, 0)], eje[min(i + 1, len(eje) - 1)]
        l = math.hypot(b[0] - a[0], b[1] - a[1]) or 1
        nx, ny = -(b[1] - a[1]) / l, (b[0] - a[0]) / l
        normal.append((nx, ny))
        izq.append((x + nx * rb[i], y + ny * rb[i]))
        der.append((x - nx * ra[i], y - ny * ra[i]))
    c.forma(izq + der[::-1], color)
    for i in (0, -1):  # las puntas, redondas sobre el centro de la carne
        (x, y), (nx, ny), r = eje[i], normal[i], (ra[i] + rb[i]) / 2
        d = (rb[i] - ra[i]) / 2
        c.forma(elipse(x + nx * d, y + ny * d, r, r, 40), color)
    return eje


class Figura:
    """Un cuerpo cosido por articulaciones: cadera → muslo → pantorrilla → pie, y cadera →
    torso → cuello y brazos. Cada parte crea su pieza (con su padre y su pivote), pinta el
    cuerpo y devuelve la capa para vestirla; todo se da en coordenadas del dibujo. Las
    articulaciones (hombro, codo, rodilla, tobillo, dedos y cuello) van con `piel`: la
    hija no le gana encima al padre, se unen sin costura."""

    def __init__(self, m, medidas=DIBUJO):
        self.m, self.medidas = m, medidas
        self.dx, self.dy = (medidas.cadera[k] - DIBUJO.cadera[k] for k in (0, 1))

    def punto(self, p):
        """Dónde queda un punto del dibujo de la cadera para arriba."""
        return [p[0] + self.dx, p[1] + self.dy]

    def pieza(self, nombre, **ajustes):
        """Una pieza de la cadera para arriba: se mueve con ella."""
        if "pivote" in ajustes:
            ajustes["pivote"] = self.punto(ajustes["pivote"])
        return Pluma(self.m.pieza(nombre, **ajustes), 1.0, 0.0 + self.dx, 0.0 + self.dy)

    def tramo(self, nombre, desde, hasta=None, **ajustes):
        """Una pieza de la pierna que gira en la articulación `desde` y se estira hasta
        `hasta` (nombres de `Medidas`)."""
        a0, a = getattr(DIBUJO, desde), getattr(self.medidas, desde)
        ky = 1.0 if hasta is None else (getattr(self.medidas, hasta)[1] - a[1]) / (getattr(DIBUJO, hasta)[1] - a0[1])
        return Pluma(self.m.pieza(nombre, **ajustes, pivote=list(a)), 1.0, 0.0 + (a[0] - a0[0]), a[1] - a0[1] * ky, ky=ky)

    # --- Pierna, de abajo hacia arriba -------------------------------------------------

    def pie(self, lado, color, dedos=False):
        """El pie, que gira en el tobillo. Con `dedos`, acaba en la bola y los dedos van
        en su propia pieza (`dedos`), que se dibuja antes para que el pie tape la unión."""
        c = self.tramo(f"pie {lado}", "tobillo", padre=f"pantorrilla-{lado}", grosor=0.8, piel=True)
        if dedos:
            c.forma(suave([(976, 1480), (1022, 1478), (1040, 1506), (1078, 1518), (1092, 1536), (1082, 1556), (1040, 1556), (980, 1556), (962, 1536), (966, 1506)]), color)
        else:
            c.forma(suave([(976, 1480), (1022, 1478), (1040, 1506), (1084, 1520), (1112, 1538), (1108, 1552), (1040, 1556), (980, 1556), (962, 1536), (966, 1506)]), color)
        return c

    def dedos(self, lado, color):
        """Los dedos del pie: giran en la bola, así se quedan planos en el piso cuando el
        talón sube."""
        a0, a = DIBUJO.tobillo, self.medidas.tobillo
        b = self.medidas.bola
        c = Pluma(self.m.pieza(f"dedos pie {lado}", padre=f"pie-{lado}", grosor=0.8, piel=True, pivote=[a[0] + b[0], a[1] + b[1]]), 1.0, 0.0 + (a[0] - a0[0]), 0.0 + (a[1] - a0[1]))
        c.forma(suave([(1066, 1520), (1086, 1521), (1112, 1538), (1108, 1552), (1068, 1556)]), color)
        return c

    def pantorrilla(self, lado, color):
        c = self.tramo(f"pantorrilla {lado}", "rodilla", "tobillo", padre=f"muslo-{lado}", grosor=0.7, piel=True)
        miembro(c, carne((1000, 1274), (1000, 1502), PANTORRILLA), color)
        return c

    def muslo(self, lado, color):
        c = self.tramo(f"muslo {lado}", "cadera", "rodilla", padre="cadera", grosor=0.72)
        miembro(c, carne((1000, 1022), (1000, 1274), MUSLO, HOLGURA), color)
        return c

    # --- De la cadera para arriba ------------------------------------------------------

    def cadera(self, color):
        c = self.pieza("cadera", grosor=0.75, pivote=DIBUJO.cadera)
        c.forma(suave([(944, 902), (1050, 900), (1066, 960), (1072, 1030), (1050, 1080), (1000, 1094), (946, 1080), (926, 1030), (930, 950)]), color)
        return c

    def torso(self, color):
        c = self.pieza("torso", padre="cadera", grosor=0.75, pivote=CINTURA)
        c.forma(suave([(975, 706), (1022, 722), (1052, 770), (1054, 820), (1040, 872), (1046, 930), (1000, 946), (950, 930), (944, 880), (930, 810), (934, 745)]), color)
        return c

    def cuello(self, piel, sombra):
        c = self.pieza("cuello", padre="torso", grosor=0.75, piel=True, pivote=(998, 730))
        miembro(c, [(1004, 640, 25), (1003, 690, 26), (996, 752, 34)], piel)
        c.velo([(990, 630), (1040, 640), (1034, 676), (1000, 690)], sombra, 0.85, 8)
        return c

    def antebrazo(self, lado, codo, mano, piel, largo=None):
        """Del `codo` a la muñeca (`mano`). Devuelve la capa y `en(s)`, el punto a `s` del
        antebrazo, para vestirlo y ponerle la mano."""
        c = self.pieza(f"antebrazo {lado}", padre=f"brazo-{lado}", grosor=0.75, piel=True, pivote=codo)
        dx, dy = mano[0] - codo[0], mano[1] - codo[1]
        en = lambda s: (codo[0] + dx * s, codo[1] + dy * s)
        miembro(c, carne(codo, mano, ANTEBRAZO, largo=largo), piel)
        return c, en

    def clavicula(self, lado, piel):
        """La cintura del hombro: gira en el esternón y lleva al brazo. Se pinta el
        hombro de arriba, del cuello a la cabeza del húmero."""
        c = self.pieza(f"clavicula {lado}", padre="torso", grosor=0.75, pivote=ESTERNON)
        c.forma(suave([(1040, 734), (1010, 724), (976, 730), (954, 752), (962, 784), (1000, 790), (1036, 760)]), piel)
        return c

    def brazo(self, lado, codo, piel, sombra, largo=None):
        c = self.pieza(f"brazo {lado}", padre=f"clavicula-{lado}", grosor=0.75, piel=True, pivote=HOMBRO)
        h = HOMBRO
        miembro(c, carne(h, codo, BRAZO, largo=largo), piel)
        c.velo([(h[0] - 40, h[1]), (h[0] - 12, h[1]), (codo[0] - 8, codo[1] + 20), (codo[0] - 40, codo[1] + 10)], sombra, 0.7, 10)
        return c
