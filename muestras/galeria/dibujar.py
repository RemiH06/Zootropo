"""Galería de la v2: dibujos originales hechos por código, uno por tipo de motivo.

Cada función dibuja un motivo por capas (de abajo a arriba, color plano, sin línea en el
borde) y dice cómo se infla cada pieza y qué se anima. Sale `<nombre>.ora`, como de
Krita, y `ejemplos/galeria/<nombre>.zoo.json`, armado con `zootropo importar`.

    python muestras/galeria/dibujar.py [nombre ...]
"""
import io
import json
import math
import random
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path

from PIL import Image, ImageDraw

AQUI = Path(__file__).resolve().parent
RAIZ = AQUI.parent.parent
SALIDA = RAIZ / "ejemplos" / "galeria"
ZOOTROPO = RAIZ / "target" / "release" / "zootropo.exe"
SS = 2  # supermuestreo


def suave(puntos, pasos=10, cerrada=True):
    """Catmull-Rom por los puntos: con unos cuantos sale una forma orgánica."""
    n = len(puntos)
    salida = []
    for i in range(n if cerrada else n - 1):
        if cerrada:
            a, b, c, d = (puntos[(i + k) % n] for k in (-1, 0, 1, 2))
        else:
            a, b, c, d = (puntos[min(max(i + k, 0), n - 1)] for k in (-1, 0, 1, 2))
        for s in range(pasos):
            t = s / pasos
            salida.append(tuple(
                0.5 * (2 * b[k] + (c[k] - a[k]) * t + (2 * a[k] - 5 * b[k] + 4 * c[k] - d[k]) * t * t
                       + (3 * b[k] - a[k] - 3 * c[k] + d[k]) * t ** 3)
                for k in (0, 1)))
    return salida if cerrada else salida + [puntos[-1]]


def girar(puntos, centro, grados):
    s, c = math.sin(math.radians(grados)), math.cos(math.radians(grados))
    return [(centro[0] + (x - centro[0]) * c - (y - centro[1]) * s,
             centro[1] + (x - centro[0]) * s + (y - centro[1]) * c) for x, y in puntos]


def elipse(cx, cy, rx, ry, n=48):
    return [(cx + rx * math.cos(2 * math.pi * i / n), cy + ry * math.sin(2 * math.pi * i / n)) for i in range(n)]


def bloque(x0, y0, x1, y1, r, n=8):
    """Rectángulo de esquinas redondas."""
    esquinas = [(x1 - r, y0 + r, -90), (x1 - r, y1 - r, 0), (x0 + r, y1 - r, 90), (x0 + r, y0 + r, 180)]
    return [(cx + r * math.cos(math.radians(a + 90 * k / n)), cy + r * math.sin(math.radians(a + 90 * k / n)))
            for cx, cy, a in esquinas for k in range(n + 1)]


def espejo(puntos, eje):
    return [(2 * eje - x, y) for x, y in reversed(puntos)]


class Capa:
    def __init__(self, ancho, alto, dx=0):
        self.dx = dx
        self.im = Image.new("RGBA", (ancho * SS, alto * SS), (0, 0, 0, 0))
        self.d = ImageDraw.Draw(self.im)

    def forma(self, puntos, color):
        self.d.polygon([((x + self.dx) * SS, y * SS) for x, y in puntos], fill=color)
        return self

    def linea(self, puntos, grueso, color, afinar=False):
        """Trazo redondo; con `afinar`, termina en punta."""
        n = len(puntos)
        puntos = [(x + self.dx, y) for x, y in puntos]
        for i in range(n - 1):
            (x0, y0), (x1, y1) = puntos[i], puntos[i + 1]
            m = max(2, int(math.hypot(x1 - x0, y1 - y0)))
            for k in range(m + 1):
                t = k / m
                r = grueso / 2 * (max(0.12, 1 - (i + t) / (n - 1)) if afinar else 1)
                x, y = x0 + (x1 - x0) * t, y0 + (y1 - y0) * t
                self.d.ellipse([(x - r) * SS, (y - r) * SS, (x + r) * SS, (y + r) * SS], fill=color)
        return self

    def degradado(self, caja, arriba, abajo):
        x0, y0, x1, y1 = (v * SS for v in caja)
        for y in range(int(y0), int(y1)):
            t = (y - y0) / (y1 - y0)
            self.d.line([(x0, y), (x1, y)], fill=tuple(round(a + (b - a) * t) for a, b in zip(arriba, abajo)) + (255,))
        return self


class Motivo:
    def __init__(self, ancho, alto, duracion=5.0, escala=0.85, fondo="#16141c", dx=0):
        # `dx`: corre todo el dibujo a la derecha dentro del lienzo.
        self.ancho, self.alto, self.dx = ancho, alto, dx
        self.duracion, self.escala, self.fondo = duracion, escala, fondo
        self.capas, self.piezas, self.volumen, self.pistas = [], {}, {}, []

    def pieza(self, nombre, **ajustes):
        c = Capa(self.ancho, self.alto, self.dx)
        if "pivote" in ajustes:
            ajustes["pivote"] = [ajustes["pivote"][0] + self.dx, ajustes["pivote"][1]]
        self.capas.append((nombre, c))
        self.piezas[nombre.replace(" ", "-")] = ajustes
        return c

    def detalle(self, nombre):
        """Se pega a la pieza que se dibujó justo antes."""
        c = Capa(self.ancho, self.alto, self.dx)
        self.capas.append((f"detalle {nombre}", c))
        return c

    def anima(self, parametro, *claves, pieza=None, curva="ease-in-out"):
        ks = [{"t": t * self.duracion, "valor": v, "curva": curva} for t, v in claves]
        self.pistas.append({"parametro": parametro, **({"pieza": pieza} if pieza else {}), "keyframes": ks})


PIEL, TINTA = "#f6cfae", "#2b2233"


def anime():
    m = Motivo(1200, 1600)
    pelo, pelo_claro, abrigo = "#2f7f86", "#5fb0ad", "#f2b632"
    eje = 600
    m.pieza("cabello atras", padre="cabeza", grosor=0.75).forma(suave([
        (600, 150), (800, 190), (915, 350), (925, 540), (900, 700), (935, 800), (840, 775), (780, 815), (690, 780),
        (600, 800), (510, 780), (420, 815), (360, 775), (265, 800), (300, 700), (275, 540), (285, 350), (400, 190)]), pelo)
    for lado, x in (("izquierda", 515), ("derecha", 685)):
        m.pieza(f"pierna {lado}", padre="abrigo", grosor=0.7).linea([(x, 1180), (x, 1400)], 78, PIEL)
        s = -1 if x < eje else 1
        m.pieza(f"bota {lado}", padre=f"pierna-{lado}", grosor=0.9).forma(suave([
            (x - 52, 1320), (x + 52, 1320), (x + 56, 1420), (x + 60 + 18 * s, 1490), (x + 30 + 20 * s, 1515),
            (x - 30 + 20 * s, 1515), (x - 60 + 18 * s, 1490), (x - 56, 1420)]), "#c2453d")
    m.pieza("abrigo", grosor=0.8).forma(suave([
        (600, 735), (690, 750), (745, 830), (775, 960), (815, 1120), (830, 1230), (720, 1262), (600, 1270),
        (480, 1262), (370, 1230), (385, 1120), (425, 960), (455, 830), (510, 750)]), abrigo)
    d = m.detalle("abrigo")
    d.linea([(600, 780), (600, 1266)], 7, "#b97c12")
    for y in (860, 980, 1100):
        d.forma(elipse(628, y, 15, 15), "#7d4a1e")
    for x in (475, 725):
        d.linea([(x - 48, 1080), (x + 48, 1080)], 9, "#b97c12")
    for lado, f in (("izquierda", lambda p: p), ("derecha", lambda p: espejo(p, eje))):
        m.pieza(f"mano {lado}", padre=f"manga-{lado}").forma(f(elipse(318, 1085, 42, 44)), PIEL)
        m.pieza(f"manga {lado}", padre="abrigo", grosor=0.75, pivote=[470 if lado == "izquierda" else 730, 820]).forma(f(suave([
            (500, 772), (530, 850), (470, 940), (400, 1060), (345, 1090), (272, 1050), (318, 950), (390, 830), (440, 775)])), abrigo)
    m.pieza("cabeza", padre="abrigo", grosor=0.62, pivote=[600, 735]).forma(suave([
        (600, 215), (745, 250), (828, 370), (832, 510), (790, 625), (700, 715), (600, 762), (500, 715), (410, 625),
        (368, 510), (372, 370), (455, 250)]), PIEL)
    d = m.detalle("rubor")
    for x in (462, 738):
        d.forma(elipse(x, 612, 44, 20), "#f2a795")
    d = m.detalle("ojos")
    for x, s in ((487, -1), (713, 1)):
        d.forma(elipse(x, 525, 60, 74), "#ffffff")
        d.forma(elipse(x - 4 * s, 532, 44, 64), "#7a3b8f")
        d.forma(elipse(x - 4 * s, 545, 40, 48), "#b565b9")
        d.forma(elipse(x - 4 * s, 530, 22, 34), TINTA)
        d.forma(elipse(x - 18, 500, 15, 18), "#ffffff")
        d.forma(elipse(x + 14, 566, 8, 9), "#ffffff")
        d.linea(suave([(x - 62 * s, 500), (x - 30 * s, 455), (x + 25 * s, 450), (x + 74 * s, 492)], cerrada=False), 17, TINTA)
        d.linea([(x + 70 * s, 490), (x + 92 * s, 474)], 10, TINTA)
        d.linea(suave([(x - 48 * s, 405), (x, 388), (x + 52 * s, 402)], cerrada=False), 9, "#245f66")
    m.detalle("nariz").linea([(603, 596), (594, 612)], 7, "#c98a72")
    m.detalle("boca").forma(suave([(566, 655), (600, 662), (634, 655), (618, 690), (600, 697), (582, 690)]), "#a8323e")
    for lado, f in (("izquierdo", lambda p: p), ("derecho", lambda p: espejo(p, eje))):
        m.pieza(f"mechon {lado}", padre="cabeza", perfil="bisel", radio=26).forma(f(suave([
            (390, 330), (425, 430), (408, 560), (388, 690), (352, 790), (330, 690), (318, 560), (322, 420)])), pelo)
    m.pieza("fleco", padre="cabeza", perfil="bisel", radio=46).forma(
        suave([(330, 500), (312, 370), (385, 225), (510, 150), (600, 138), (690, 150), (815, 225), (888, 370), (870, 500)], cerrada=False)
        + [(835, 400), (800, 455), (760, 375), (700, 462), (655, 372), (590, 470), (545, 372), (480, 462), (440, 378), (398, 455), (368, 400)], pelo)
    m.detalle("brillo del pelo").linea(suave([(420, 300), (510, 258), (600, 246), (690, 258), (780, 300)], cerrada=False), 22, pelo_claro)
    m.volumen = dict(luz_azimut=-24, luz_altura=32, bandas=2, sombra="#a78fbe")
    m.anima("giro", (0, -30), (0.5, 30), (1, -30))
    m.anima("rotacion", (0, -5), (0.5, 5), (1, -5), pieza="cabeza")
    m.anima("rotacion", (0, 0), (0.25, 28), (0.5, 0), (0.75, 28), (1, 0), pieza="manga-izquierda")
    return m


def paisaje():
    m = Motivo(2400, 1350, escala=2.15)
    al = random.Random(7)
    lejos = dict(perfil="lamina", radio=4)
    m.pieza("cielo", profundidad=-700, **lejos).degradado((0, 0, 2400, 1350), (74, 92, 158), (250, 190, 150))
    m.pieza("sol", profundidad=-660, perfil="bisel", radio=20).forma(elipse(1560, 520, 120, 120), "#fff1c4")

    def sierra(base, alto, paso, semilla):
        r = random.Random(semilla)
        cima = [(x, base - alto * (0.35 + 0.65 * r.random())) for x in range(-60, 2520, paso)]
        return [(2, 1348)] + [(min(max(x, 2), 2398), y) for x, y in suave(cima, cerrada=False)] + [(2398, 1348)]

    m.pieza("sierra lejana", profundidad=-560, perfil="bisel", radio=60).forma(sierra(860, 330, 260, 3), "#8c7fb0")
    for i, (x, y, e) in enumerate([(520, 290, 1.0), (1850, 230, 0.8), (1130, 170, 0.6)]):
        bolas = suave([(x - 170 * e, y + 30 * e), (x - 150 * e, y - 25 * e), (x - 75 * e, y - 45 * e), (x - 20 * e, y - 95 * e),
                       (x + 70 * e, y - 70 * e), (x + 130 * e, y - 30 * e), (x + 185 * e, y + 5 * e), (x + 170 * e, y + 40 * e), (x, y + 48 * e)])
        m.pieza(f"nube {i + 1}", profundidad=-470 + 40 * i, grosor=0.7).forma(bolas, "#fdeee6")
    m.pieza("sierra cercana", profundidad=-400, perfil="bisel", radio=80).forma(sierra(980, 300, 330, 11), "#5f6f9c")
    m.pieza("bosque", profundidad=-260, perfil="bisel", radio=24).forma(
        [(2, 1348)] + [(min(max(x, 2), 2398), y) for x0 in range(0, 2400, 60)
                       for x, y in [(x0, 985), (x0 + 30, 985 - 70 - 60 * al.random())]] + [(2398, 985), (2398, 1348)], "#3f6b63")
    m.pieza("colina", profundidad=-120, perfil="bisel", radio=110).forma(
        [(2, 1348)] + [(min(max(x, 2), 2398), y) for x, y in suave([(-40, 1080), (400, 985), (900, 1000), (1450, 1075), (1950, 1000), (2440, 1040)], cerrada=False)]
        + [(2398, 1348)], "#7fae5b")
    # Casa
    m.pieza("chimenea", profundidad=-40, perfil="bisel", radio=14).forma([(1010, 690), (1060, 690), (1060, 830), (1010, 830)], "#a5594a")
    m.pieza("muros", profundidad=-40, perfil="bisel", radio=22).forma([(790, 840), (1110, 840), (1110, 1060), (790, 1060)], "#f3e3c3")
    d = m.detalle("puerta y ventanas")
    d.forma([(905, 920), (985, 920), (985, 1060), (905, 1060)], "#8a4f3a")
    d.forma(elipse(970, 995, 6, 6), "#f2c14e")
    for x in (815, 1015):
        d.forma([(x, 915), (x + 66, 915), (x + 66, 985), (x, 985)], "#ffd98a")
        d.linea([(x + 33, 915), (x + 33, 985)], 6, "#8a4f3a").linea([(x, 950), (x + 66, 950)], 6, "#8a4f3a")
    m.pieza("techo", profundidad=-5, perfil="bisel", radio=24).forma([(750, 860), (860, 715), (1040, 715), (1150, 860)], "#c65b4b")
    # Árboles
    for i, (x, y, e, z) in enumerate([(1500, 1110, 1.0, 40), (1790, 1070, 0.75, -20), (430, 1120, 1.15, 90)]):
        m.pieza(f"tronco {i + 1}", profundidad=z, grosor=0.7).linea([(x, y - 190 * e), (x + 4, y)], 42 * e, "#7a5238")
        copa = m.pieza(f"copa {i + 1}", padre=f"tronco-{i + 1}", grosor=0.8, pivote=[x, y - 150 * e])
        for bx, by, r in [(0, -400, 120), (-105, -330, 105), (110, -325, 110), (-55, -245, 95), (65, -240, 95), (0, -320, 130)]:
            copa.forma(elipse(x + bx * e, y + by * e, r * e, r * 0.92 * e), ["#4f8f4a", "#5f9a52", "#437f4b"][i])
        m.anima("rotacion", (0, -2), (0.5, 2), (1, -2), pieza=f"copa-{i + 1}")
    pasto = [(2, 1348)]
    x = 2
    while x < 2390:
        pasto += [(x, 1215 + 12 * al.random()), (x + 14, 1130 + 50 * al.random())]
        x += 28
    m.pieza("pasto", profundidad=200, perfil="bisel", radio=14).forma(pasto + [(2398, 1215), (2398, 1348)], "#39683e")
    m.volumen = dict(luz_azimut=-18, luz_altura=28, contorno=2, bandas=3, brillo=False)
    m.anima("giro", (0, -9), (0.5, 9), (1, -9))
    m.anima("inclinacion", (0, 0), (0.25, 3), (0.75, -3), (1, 0))
    return m


def hongos():
    m = Motivo(1300, 1300)

    def hongo(i, cx, pie_y, e, sombrero, z):
        p = lambda x, y: (cx + x * e, pie_y + y * e)
        pieza = lambda n: f"{n} {i}"
        m.pieza(pieza("pie"), grosor=0.72, profundidad=z).forma(suave([p(-38, -430), p(38, -430), p(44, -250), p(58, -90), p(85, -20), p(60, 25),
                                                                   p(0, 38), p(-60, 25), p(-85, -20), p(-58, -90), p(-44, -250)]), "#f4ead6")
        m.pieza(pieza("laminillas"), padre=f"pie-{i}", perfil="bisel", radio=30 * e).forma([p(x, y) for x, y in elipse(0, -425, 205, 48)], "#e6d3b1")
        d = m.detalle(f"laminillas {i}")
        for k in range(-9, 10):
            d.linea([p(k * 4, -440), p(k * 21, -388)], 3.5 * e, "#b99d73")
        m.pieza(pieza("anillo"), padre=f"pie-{i}", grosor=0.8).forma(suave([p(-44, -318), p(0, -330), p(44, -318), p(84, -262), p(50, -272), p(20, -250),
                                                                      p(0, -268), p(-22, -250), p(-50, -272), p(-84, -262)]), "#fff8e8")
        m.pieza(pieza("sombrero"), padre=f"pie-{i}", pivote=list(p(0, -430))).forma(suave([
            p(-265, -425), p(-235, -560), p(-130, -670), p(0, -705), p(130, -670), p(235, -560), p(265, -425), p(160, -398), p(0, -388), p(-160, -398)]), sombrero)
        d = m.detalle(f"motas {i}")
        r = random.Random(i)
        for x, y, t in [(-150, -520, 34), (-60, -620, 40), (50, -540, 44), (140, -590, 30), (190, -480, 30), (-40, -450, 26), (-215, -450, 20), (95, -445, 22), (20, -672, 18)]:
            d.forma([p(x + a * (1 + 0.25 * r.random()), y + b * (1 + 0.2 * r.random())) for a, b in elipse(0, 0, t, t * 0.8, 12)], "#fff6e4")

    m.pieza("tierra", grosor=0.6, profundidad=0).forma(suave([(130, 1180), (300, 1090), (650, 1060), (1000, 1090), (1170, 1180), (1050, 1245), (650, 1262), (250, 1245)]), "#6d5140")
    hongo(1, 300, 1130, 0.62, "#d98b2b", -70)
    hongo(2, 980, 1140, 0.78, "#b8322f", -30)
    hongo(3, 620, 1170, 1.28, "#cf3a34", 60)
    r = random.Random(5)
    for k, x in enumerate([190, 420, 790, 880, 1110]):
        c = m.pieza(f"pasto {k + 1}", grosor=0.7, profundidad=130 - 25 * (k % 3), pivote=[x, 1190])
        for j in range(5):
            c.linea(suave([(x + 2 * (j - 2), 1200), (x + 14 * (j - 2), 1110), (x + 46 * (j - 2) + 10 * r.random(), 1010 + 34 * abs(j - 2))], cerrada=False), 19, "#5d9148", afinar=True)
        m.anima("rotacion", (0, -4), (0.5, 4), (1, -4), pieza=f"pasto-{k + 1}")
    m.anima("giro", (0, -30), (0.5, 30), (1, -30))
    m.anima("rotacion", (0, -3), (0.5, 3), (1, -3), pieza="sombrero-3")
    m.anima("inclinacion", (0, 0), (0.5, 16), (1, 0))
    return m


def maceta():
    m = Motivo(1560, 1500, dx=180)
    hojas = [(-62, 560, 0.95), (62, 560, 0.95), (-95, 430, 0.8), (95, 430, 0.8), (-30, 700, 1.05), (30, 690, 1.0), (0, 600, 1.1)]
    for i, (ang, largo, e) in enumerate(hojas):
        base = (600, 1010)
        punta = girar([(600, 1010 - largo)], base, ang)[0]
        codo = girar([(600, 1010 - largo * 0.55)], base, ang * 0.55)[0]
        verde = ["#2f7d4f", "#2f7d4f", "#3c9160", "#3c9160", "#256b45", "#256b45", "#45a06b"][i]
        z = [-90, -60, 40, 70, -30, 10, 110][i]
        m.pieza(f"tallo {i + 1}", grosor=0.7, profundidad=z, pivote=[600, 1010]).linea(suave([base, codo, punta], cerrada=False), 22, "#4d8a4a")
        hoja = [(0, 70), (-75, 95), (-165, 30), (-190, -90), (-135, -210), (-60, -290), (0, -345), (60, -290), (135, -210), (190, -90), (165, 30), (75, 95)]
        a = lambda pts: girar([(punta[0] + x * 0.78 * e, punta[1] + (y + 60) * 0.78 * e) for x, y in pts], punta, ang * 0.9)
        c = m.pieza(f"hoja {i + 1}", padre=f"tallo-{i + 1}", perfil="bisel", radio=34, pivote=[round(v) for v in punta])
        c.forma(a(suave(hoja)), verde)
        d = m.detalle(f"nervios {i + 1}")
        claro = "#9ccf93"
        d.linea(a([(0, 62), (0, -320)]), 8 * e, claro)
        for k in range(4):
            y = 10 - 75 * k
            for s in (-1, 1):
                d.linea(a(suave([(0, y), (s * 70, y - 45), (s * (150 - 20 * k), y - 70)], cerrada=False)), 5 * e, claro)
        m.anima("rotacion", (0, -2.5 * (-1) ** i), (0.5, 2.5 * (-1) ** i), (1, -2.5 * (-1) ** i), pieza=f"tallo-{i + 1}")
    m.pieza("maceta", grosor=0.95, profundidad=60).forma(suave([(405, 1045), (600, 1060), (795, 1045), (770, 1200), (735, 1370), (690, 1430), (600, 1440), (510, 1430), (465, 1370), (430, 1200)]), "#c8683f")
    d = m.detalle("franja")
    for k in range(13):
        x = 420 + 30 * k
        d.forma([(x, 1235), (x + 15, 1195), (x + 30, 1235), (x + 15, 1275)], "#f0d9a8")
    m.pieza("borde", padre="maceta", perfil="bisel", radio=44).forma(suave([(375, 985), (600, 972), (825, 985), (838, 1030), (820, 1075), (600, 1090), (380, 1075), (362, 1030)]), "#d97a4d")
    m.anima("giro", (0, -30), (0.5, 30), (1, -30))
    return m


def escarabajo():
    m = Motivo(1300, 1400)
    eje, negro, verde = 650, "#2d2b3d", "#2f8f6b"
    patas = [([(560, 560), (400, 470), (300, 330), (262, 250)], 34), ([(520, 760), (330, 760), (190, 860), (130, 960)], 34),
             ([(540, 960), (390, 1060), (320, 1210), (250, 1310)], 36)]
    for i, (p, g) in enumerate(patas):
        for lado, f in (("i", lambda q: q), ("d", lambda q: espejo(q, eje))):
            q = f(p)
            c = m.pieza(f"pata {i + 1}{lado}", padre="abdomen", grosor=0.75, pivote=list(f([p[0]])[0]))
            c.linea(q if lado == "i" else list(reversed(q)), g, negro)
            dedo = p[-1]
            for s in (-1, 1):
                c.linea(f([dedo, (dedo[0] - 22 + 18 * s, dedo[1] + (-34 if i == 0 else 30))]), 13, negro)
            m.anima("rotacion", *[(k / 8, (6 if (k + i + (lado == "d")) % 2 else -6)) for k in range(9)], pieza=f"pata-{i + 1}{lado}")
    m.pieza("abdomen", grosor=0.5).forma(suave([(650, 560), (800, 600), (885, 760), (880, 960), (800, 1130), (650, 1210), (500, 1130), (420, 960), (415, 760), (500, 600)]), negro)
    for lado, f in (("izquierda", lambda p: p), ("derecha", lambda p: espejo(p, eje))):
        ala = suave([(640, 620), (560, 640), (470, 800), (430, 1000), (500, 1170), (590, 1200), (640, 1080)])
        m.pieza(f"ala {lado}", padre="abdomen", perfil="lamina", radio=4, pivote=[640 if lado == "izquierda" else 660, 620]).forma(f(ala), "#e8d7a0")
        d = m.detalle(f"venas {lado}")
        for x in (480, 540, 600):
            d.linea(f([(630, 640), (x, 1140)]), 5, "#a98d4e")
    for lado, f in (("izquierdo", lambda p: p), ("derecho", lambda p: espejo(p, eje))):
        m.pieza(f"elitro {lado}", padre="abdomen", grosor=0.85, pivote=[640 if lado == "izquierdo" else 660, 600]).forma(
            f(suave([(652, 585), (530, 588), (425, 680), (388, 860), (410, 1030), (500, 1175), (630, 1240), (652, 1235), (652, 900)])), verde)
        d = m.detalle(f"estrias {lado}")
        for k in range(4):
            d.linea(f(suave([(605 - 46 * k, 640 + 18 * k), (590 - 52 * k, 880), (615 - 38 * k, 1170 - 34 * k)], cerrada=False)), 7, "#1f6b50")
    m.pieza("torax", padre="abdomen", grosor=0.8, pivote=[650, 590]).forma(suave([(650, 400), (770, 415), (860, 500), (880, 590), (790, 618), (650, 626), (510, 618), (420, 590), (440, 500), (530, 415)]), "#277a5c")
    m.pieza("cuerno", padre="cabeza", grosor=0.9).linea(suave([(650, 350), (655, 250), (650, 170), (628, 95)], cerrada=False), 92, "#22664d", afinar=True)
    m.pieza("cabeza", padre="torax", pivote=[650, 420]).forma(suave([(650, 270), (735, 300), (765, 380), (720, 435), (650, 448), (580, 435), (535, 380), (565, 300)]), "#22664d")
    d = m.detalle("ojos")
    for x in (560, 740):
        d.forma(elipse(x, 368, 22, 28), "#f2c14e").forma(elipse(x, 368, 10, 16), TINTA)
    m.volumen = dict(luz_azimut=-35, luz_altura=45, bandas=4)
    m.anima("inclinacion", (0, -28), (1, -28))
    m.anima("giro", (0, -25), (0.5, 25), (1, -25))
    for s, lado, ala in ((1, "izquierdo", "izquierda"), (-1, "derecho", "derecha")):
        m.anima("rotacion", (0, 0), (0.3, 0), (0.5, 42 * s), (0.75, 42 * s), (0.95, 0), pieza=f"elitro-{lado}")
        m.anima("rotacion", (0, 0), (0.35, 0), (0.55, 26 * s), (0.7, 26 * s), (0.9, 0), pieza=f"ala-{ala}")
    return m


def mariposa():
    m = Motivo(1500, 1200)
    eje, naranja, borde = 750, "#e8792b", "#33233f"
    bisagra = {"izquierda": [738, 560], "derecha": [762, 560]}
    for lado, f in (("izquierda", lambda p: p), ("derecha", lambda p: espejo(p, eje))):
        trasera = suave([(742, 600), (640, 590), (470, 640), (350, 760), (345, 900), (430, 1010), (560, 1030), (650, 930), (715, 790)])
        delantera = suave([(742, 600), (700, 480), (590, 300), (400, 165), (200, 135), (120, 215), (165, 390), (290, 540), (470, 630), (640, 640)])
        for nombre, ala in (("trasera", trasera), ("delantera", delantera)):
            cx, cy = sum(x for x, _ in ala) / len(ala), sum(y for _, y in ala) / len(ala)
            m.pieza(f"ala {nombre} {lado}", padre="cuerpo", perfil="lamina", radio=6, pivote=bisagra[lado]).forma(f(ala), borde)
            d = m.detalle(f"dibujo {nombre} {lado}")
            dentro = [(cx + (x - cx) * 0.86 + 12, cy + (y - cy) * 0.83) for x, y in ala]
            d.forma(f(dentro), naranja if nombre == "delantera" else "#f0a63c")
            metas = [(170, 260), (230, 420), (380, 520), (330, 180), (520, 300)] if nombre == "delantera" else [(400, 780), (410, 900), (500, 985), (600, 930)]
            for x, y in metas:
                d.linea(f([(735, 602), (x, y)]), 9, borde)
            for x, y, r in ([(175, 205, 17), (162, 290, 13), (205, 400, 13), (290, 165, 13)] if nombre == "delantera" else [(362, 860, 13), (400, 950, 15), (480, 1008, 13)]):
                d.forma(f(elipse(x, y, r, r)), "#fff3dc")
            if nombre == "trasera":
                d.forma(f(elipse(520, 830, 52, 46)), "#4a8fc0").forma(f(elipse(520, 830, 24, 22)), borde)
            s = 1 if lado == "izquierda" else -1
            k = 1.0 if nombre == "delantera" else 0.85
            m.anima("giro", *[(i / 8, (48 if i % 2 else -8) * s * k) for i in range(9)], pieza=f"ala-{nombre}-{lado}")
    for lado, f in (("izquierda", lambda p: p), ("derecha", lambda p: espejo(p, eje))):
        c = m.pieza(f"antena {lado}", padre="cabeza", grosor=0.8)
        c.linea(f(suave([(738, 430), (705, 330), (640, 240)], cerrada=False)), 13, borde).forma(f(elipse(636, 234, 19, 19)), borde)
    m.pieza("cuerpo", grosor=0.9).forma(suave([(750, 460), (792, 520), (790, 620), (776, 760), (764, 880), (750, 930), (736, 880), (724, 760), (710, 620), (708, 520)]), "#4b3559")
    d = m.detalle("anillos")
    for y in range(650, 900, 42):
        d.linea([(690, y), (810, y)], 10, "#2f2140")
    m.pieza("cabeza", padre="cuerpo", pivote=[750, 470]).forma(elipse(750, 440, 44, 42), "#4b3559")
    d = m.detalle("ojos")
    for x in (724, 776):
        d.forma(elipse(x, 436, 15, 19), "#f2c14e")
    m.volumen = dict(luz_azimut=-20, luz_altura=30)
    m.anima("giro", (0, -20), (0.5, 20), (1, -20))
    m.anima("inclinacion", (0, 14), (1, 14))
    return m


def ventilador():
    m = Motivo(1200, 1500)
    menta, crema, oscuro = "#8fc9b5", "#f3ead7", "#2f4a4a"
    centro = (600, 520)
    m.pieza("poste", grosor=0.72, profundidad=-30).linea([(600, 700), (600, 1240)], 66, crema)
    m.pieza("base", padre="poste", grosor=0.7).forma(suave([(600, 1205), (790, 1230), (880, 1310), (860, 1380), (600, 1402), (340, 1380), (320, 1310), (410, 1230)]), menta)
    d = m.detalle("botones")
    for k, c in enumerate(["#d9574a", "#f3ead7", "#f3ead7", "#f3ead7"]):
        d.forma(elipse(480 + 80 * k, 1325, 25, 17), c)
    m.pieza("motor", padre="poste", grosor=0.9, profundidad=-60).forma(elipse(*centro, 175, 175), menta)
    m.pieza("rejilla", padre="motor", perfil="bisel", radio=30, profundidad=60).forma(elipse(*centro, 405, 405, 96), oscuro)
    d = m.detalle("alambres")
    for k in range(36):
        a = 2 * math.pi * k / 36
        d.linea([(centro[0] + 120 * math.cos(a), centro[1] + 120 * math.sin(a)), (centro[0] + 385 * math.cos(a), centro[1] + 385 * math.sin(a))], 5, "#7fa8a0")
    for r, g in ((390, 22), (270, 6), (180, 6)):
        aro = elipse(*centro, r, r, 120)
        d.linea(aro + aro[:1], g, "#a9d8c8" if g > 10 else "#7fa8a0")
    aspas = m.pieza("aspas", padre="rejilla", perfil="bisel", radio=16, profundidad=125, pivote=list(centro))
    for k in range(4):
        aspa = suave([(585, 500), (560, 380), (505, 270), (560, 195), (680, 190), (735, 270), (700, 400), (640, 500)])
        aspas.forma(girar(aspa, centro, 90 * k), crema)
    aspas.forma(elipse(*centro, 80, 80), crema)
    m.pieza("tapa", padre="rejilla", profundidad=150, grosor=0.8).forma(elipse(*centro, 66, 66), "#d9574a")
    m.anima("rotacion", (0, 0), (1, 900), pieza="aspas", curva="lineal")
    m.anima("giro", (0, -35), (0.5, 35), (1, -35))
    return m


def tostadora():
    m = Motivo(1400, 1200)
    rojo, cromo = "#c94a43", "#d8d6dd"
    for i, (x, z) in enumerate([(470, -45), (740, 45)]):
        pan = suave([(x, 250), (x + 60, 200), (x + 150, 188), (x + 240, 200), (x + 300, 250), (x + 305, 340), (x + 285, 400), (x + 285, 620), (x + 15, 620), (x + 15, 400), (x - 5, 340)])
        cx = x + 150
        m.pieza(f"pan {i + 1}", perfil="bisel", radio=26, profundidad=z).forma(pan, "#b9752f")
        m.detalle(f"miga {i + 1}").forma([(cx + (a - cx) * 0.82, 400 + (b - 400) * 0.84) for a, b in pan], "#f1cf8d")
    for x in (395, 1005):
        m.pieza(f"pata {x}", padre="cuerpo").forma(elipse(x, 1000, 62, 34), "#33303c")
    m.pieza("cuerpo", perfil="bisel", radio=125, profundidad=0).forma(suave([(300, 520), (400, 425), (700, 410), (1000, 425), (1100, 520), (1130, 760), (1110, 950), (1000, 990), (700, 998), (400, 990), (290, 950), (270, 760)]), rojo)
    d = m.detalle("placa")
    d.forma(bloque(380, 605, 1020, 905, 60), cromo)
    for k in range(6):
        d.linea([(430, 660 + 38 * k), (760, 658 + 38 * k)], 9, "#a9a6b5")
    m.pieza("perilla", padre="cuerpo", perfil="bisel", radio=20, profundidad=150, pivote=[900, 750]).forma(elipse(900, 750, 78, 78), "#33303c")
    d = m.detalle("marca")
    d.linea([(900, 700), (900, 745)], 13, "#f2c14e")
    m.pieza("palanca", padre="cuerpo", perfil="bisel", radio=16, profundidad=30).forma(suave([(1090, 600), (1190, 600), (1205, 630), (1190, 662), (1090, 662)]), "#33303c")
    m.volumen = dict(luz_azimut=-30, luz_altura=40, bandas=4)
    m.anima("giro", (0, -35), (0.5, 35), (1, -35))
    m.anima("inclinacion", (0, -14), (1, -14))
    m.anima("rotacion", (0, -60), (0.5, 120), (1, -60), pieza="perilla")
    return m


MOTIVOS = dict(anime=anime, paisaje=paisaje, hongos=hongos, maceta=maceta, escarabajo=escarabajo, mariposa=mariposa,
               ventilador=ventilador, tostadora=tostadora)


def escribir(nombre, m):
    ora = AQUI / f"{nombre}.ora"
    xml = [f'<?xml version="1.0" encoding="UTF-8"?>\n<image version="0.0.3" w="{m.ancho}" h="{m.alto}">\n <stack>']
    archivos = []
    for i, (capa, c) in enumerate(reversed(m.capas)):
        im = c.im.resize((m.ancho, m.alto), Image.LANCZOS)
        caja = im.getbbox()
        buf = io.BytesIO()
        im.crop(caja).save(buf, "PNG", optimize=True)
        archivos.append((f"data/{i:02}.png", buf.getvalue()))
        xml.append(f'  <layer name="{capa}" src="data/{i:02}.png" x="{caja[0]}" y="{caja[1]}" visibility="visible"/>')
    fecha = (2026, 12, 15, 0, 0, 0)  # fija: el mismo dibujo da el mismo archivo
    with zipfile.ZipFile(ora, "w") as z:
        z.writestr(zipfile.ZipInfo("mimetype", fecha), "image/openraster")
        for n, datos in [("stack.xml", "\n".join(xml + [" </stack>\n</image>\n"]).encode())] + archivos:
            z.writestr(zipfile.ZipInfo(n, fecha), datos, zipfile.ZIP_DEFLATED)

    ruta = SALIDA / f"{nombre}.zoo.json"
    SALIDA.mkdir(parents=True, exist_ok=True)
    ruta.unlink(missing_ok=True)
    shutil.rmtree(SALIDA / f"{nombre}.piezas", ignore_errors=True)
    subprocess.run([str(ZOOTROPO), "importar", str(ora), "-o", str(ruta), "--duracion", str(m.duracion)], check=True, stdout=subprocess.DEVNULL)
    p = json.loads(ruta.read_text(encoding="utf-8"))
    p["fondo"] = m.fondo
    capa = p["escenas"][0]["tomas"][0]["capas"][0]
    capa["parametros"]["escala"] = m.escala
    capa["volumen"].update(m.volumen)
    if m.pistas:
        capa["pistas"] = m.pistas
    usadas = set()
    for q in capa["volumen"]["piezas"]:
        if not q.get("detalle"):
            ajustes = m.piezas[q["id"]]
            usadas.add(q["id"])
            # El padre es el que se dijo, o ninguno: la profundidad a mano manda.
            q.pop("padre", None)
            q.update(ajustes)
    assert usadas == set(m.piezas), set(m.piezas) - usadas
    ruta.write_text(json.dumps(p, indent=2, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")
    print(f"{nombre}: {len(m.capas)} capas")


if __name__ == "__main__":
    for nombre in sys.argv[1:] or MOTIVOS:
        escribir(nombre, MOTIVOS[nombre]())
