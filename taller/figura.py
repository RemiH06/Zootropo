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
CINTURA, HOMBRO, CUELLO = (995, 905), (985, 740), (1003, 700)


def miembro(c, nudos, color, pasos=14):
    """Cuerpo de grueso variable por nudos (x, y, radio)."""
    eje = suave([(x, y) for x, y, _ in nudos], pasos, cerrada=False)
    r = [p[0] for p in suave([(q[2], 0) for q in nudos], pasos, cerrada=False)]
    izq, der = [], []
    for i, (x, y) in enumerate(eje):
        a, b = eje[max(i - 1, 0)], eje[min(i + 1, len(eje) - 1)]
        l = math.hypot(b[0] - a[0], b[1] - a[1]) or 1
        nx, ny = -(b[1] - a[1]) / l, (b[0] - a[0]) / l
        izq.append((x + nx * r[i], y + ny * r[i]))
        der.append((x - nx * r[i], y - ny * r[i]))
    c.forma(izq + der[::-1], color)
    for p, q in ((eje[0], r[0]), (eje[-1], r[-1])):
        c.forma(elipse(*p, q, q, 40), color)
    return eje


class Figura:
    """Un cuerpo cosido por articulaciones: cadera → muslo → pantorrilla → pie, y cadera →
    torso → cuello y brazos. Cada parte crea su pieza (con su padre y su pivote), pinta el
    cuerpo y devuelve la capa para vestirla; todo se da en coordenadas del dibujo."""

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

    def pie(self, lado, color):
        c = self.tramo(f"pie {lado}", "tobillo", padre=f"pantorrilla-{lado}", grosor=0.8)
        c.forma(suave([(976, 1480), (1022, 1478), (1040, 1506), (1084, 1520), (1112, 1538), (1108, 1552), (1040, 1556), (980, 1556), (962, 1536), (966, 1506)]), color)
        return c

    def pantorrilla(self, lado, color):
        c = self.tramo(f"pantorrilla {lado}", "rodilla", "tobillo", padre=f"muslo-{lado}", grosor=0.7)
        miembro(c, [(1000, 1270, 40), (994, 1350, 41), (999, 1440, 27), (1000, 1506, 25)], color)
        return c

    def muslo(self, lado, color):
        c = self.tramo(f"muslo {lado}", "cadera", "rodilla", padre="cadera", grosor=0.72)
        miembro(c, [(1000, 1010, 70), (1002, 1120, 66), (1000, 1274, 54)], color)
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
        c = self.pieza("cuello", padre="torso", grosor=0.75, pivote=(998, 730))
        miembro(c, [(1004, 640, 25), (1003, 690, 26), (996, 752, 34)], piel)
        c.velo([(990, 630), (1040, 640), (1034, 676), (1000, 690)], sombra, 0.85, 8)
        return c

    def antebrazo(self, lado, codo, mano, piel):
        """Del `codo` a la muñeca (`mano`). Devuelve la capa y `en(s)`, el punto a `s` del
        antebrazo, para vestirlo y ponerle la mano."""
        c = self.pieza(f"antebrazo {lado}", padre=f"brazo-{lado}", grosor=0.75, pivote=codo)
        dx, dy = mano[0] - codo[0], mano[1] - codo[1]
        en = lambda s: (codo[0] + dx * s, codo[1] + dy * s)
        miembro(c, [(*codo, 25), (*en(0.3), 27), (*en(0.85), 17), (*en(1.0), 16)], piel)
        return c, en

    def brazo(self, lado, codo, piel, sombra, padre="torso"):
        c = self.pieza(f"brazo {lado}", padre=padre, grosor=0.75, pivote=HOMBRO)
        h = HOMBRO
        miembro(c, [(h[0], h[1] + 4, 33), ((h[0] * 0.5 + codo[0] * 0.5), (h[1] + codo[1]) / 2, 28), (*codo, 25)], piel)
        c.velo([(h[0] - 40, h[1]), (h[0] - 12, h[1]), (codo[0] - 8, codo[1] + 20), (codo[0] - 40, codo[1] + 10)], sombra, 0.7, 10)
        return c
