"""La bestia (Amadeus): dibujo de perfil para aprobar la silueta antes de su esqueleto.

    python -m taller.personajes.bestia

Deja en `salidas/proceso/bestia/` la hoja a color y la de siluetas: a cuatro patas y erguida,
con Kushim (1.70 m) para la escala. Todo va en centímetros, con el suelo en y = 0 y la
altura hacia arriba. Las dos posturas usan los mismos huesos (`HUESOS`): uno puede verse más
corto que su largo (apunta hacia afuera, como los codos al correr), nunca más largo.
"""
import math
import random
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

from taller.figura import miembro
from taller.lienzo import Capa, elipse, suave
from taller.paleta import mezcla
from taller.pincel import perfil_mechon, trazo

SALIDA = Path("salidas/proceso/bestia")
KUSHIM = Path("salidas/proceso/kushim/cuerpo-hoja-2.png")
K = 2.6  # pixeles por centímetro
ANCHO, ALTO, SUELO = 3100, 1900, 1810
HUESOS = dict(humero=135, antebrazo=170, palma=46, muslo=105, cana=112, metatarso=62, torso=167, craneo=78)

TINTA, FONDO = "#120c0f", "#b4bac2"
LOMO = ("#5c1f0e", "#c4561b", "#f0913f")
FLANCO = ("#34100d", "#8a2d1b", "#bd4c27")
PATA = ("#0e090b", "#23161a", "#54291f")
HUESO, HUESO_SOMBRA, HUESO_LUZ = "#d8cbb0", "#8d7c68", "#f3ead6"
AMBAR = "#ffb52e"

# --- Posturas: articulaciones (x, y). Lo `_lejos` se dibuja detrás. --------------------
CARRERA = dict(
    cadera=(-165, 165), hombro=(0, 184), joroba=0, nuca=(106, 198), craneo=-7, quijada=-12,
    brazo=[(6, 172), (72, 236), (138, 80), (166, 44)], brazo_lejos=[(-4, 178), (-92, 238), (-64, 72), (-40, 34)],
    pierna=[(-165, 160), (-146, 74), (-246, 56), (-290, 14)], pierna_lejos=[(-160, 164), (-84, 168), (-146, 76), (-122, 20)],
)
ERGUIDA = dict(
    cadera=(0, 236), hombro=(24, 400), joroba=14, nuca=(86, 466), craneo=-26, quijada=-7,
    brazo=[(20, 386), (-24, 260), (70, 126), (90, 86)], brazo_lejos=[(34, 386), (92, 268), (226, 170), (252, 134)],
    pierna=[(-2, 230), (40, 138), (-44, 64), (-26, 12)], pierna_lejos=[(8, 230), (66, 146), (-6, 62), (16, 12)],
)


def largos(p):
    """(miembro, hueso, cuánto se ve en la postura, cuánto mide)."""
    for lado in ("", "_lejos"):
        for nombre, tramos in (("brazo", ("humero", "antebrazo", "palma")), ("pierna", ("muslo", "cana", "metatarso"))):
            q = p[nombre + lado]
            yield from ((nombre + lado, t, math.dist(a, b), HUESOS[t]) for t, a, b in zip(tramos, q, q[1:]))
    yield "tronco", "torso", math.dist(p["cadera"], p["hombro"]), HUESOS["torso"]


class Vista:
    """Una capa en centímetros, con el origen de la bestia en `ox` y el suelo abajo."""

    def __init__(self, c, ox):
        self.c, self.ox = c, ox

    def p(self, q):
        return [(self.ox + x * K, SUELO - y * K) for x, y in q]

    def forma(self, q, color):
        self.c.forma(self.p(q), color)

    def trazo(self, q, grueso, color, **mas):
        trazo(self.c, self.p(q), grueso * K, color, **mas)

    def velo(self, q, color, fuerza, radio):
        self.c.velo(self.p(q), color, fuerza, radio * K)

    def miembro(self, nudos, color):
        miembro(self.c, [(self.ox + n[0] * K, SUELO - n[1] * K, *(r * K for r in n[2:])) for n in nudos], color)

    def mechon(self, q, ancho, tonos, azar):
        oscuro, medio, claro = tonos
        self.trazo(q, ancho + 1.6, oscuro, perfil=perfil_mechon, pasos=8)
        self.trazo(q, ancho, mezcla(medio, oscuro, azar.uniform(0, 0.35)), perfil=perfil_mechon, pasos=8)
        d = azar.uniform(-0.22, 0.22) * ancho
        self.trazo([(x + d, y + d) for x, y in q], ancho * 0.2, mezcla(medio, claro, azar.uniform(0.3, 1)), pasos=8)


def entre(a, b, s):
    return a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s


def en_hueso(a, b, perfil):
    """Nudos de `miembro` a lo largo de un hueso: (fracción, adelante, atrás) en cm."""
    return [(*entre(a, b, s), f, t) for s, f, t in perfil]


def garra(v, a, b, grueso, curva, color):
    """Uña de `a` a `b`, arqueada."""
    q = [a, ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2 + curva), b]
    for g, c in ((grueso + 1.4, TINTA), (grueso, color)):
        v.trazo(q, g, c, perfil=lambda t: 1 - t ** 1.6, pasos=8)


def dedo(v, q, grueso, tonos, afina):
    for g, c in ((grueso + 2, tonos[0]), (grueso, tonos[1])):
        v.trazo(q, g, c, perfil=lambda t: 1 - afina * t, pasos=8)


def mano(v, muneca, palma, apoyada, tonos, hueso):
    """Palma larga y cuatro dedos con garra: apoyada camina en las yemas; suelta, cuelga."""
    v.miembro([(*muneca, 7.5, 7), (*entre(muneca, palma, 0.5), 9, 8), (*palma, 9, 9)], tonos[1])
    for k in range(4):
        if apoyada:
            x = palma[0] - 10 + 7 * k
            nudillo, yema, punta = (x + 12 + 5 * k, palma[1] + 10 - 3 * k), (x + 22 + 8 * k, 13), (x + 36 + 10 * k, 0.5)
        else:
            x = palma[0] - 9 + 6 * k
            nudillo, yema, punta = (x + 2 + 3 * k, palma[1] - 22), (x - 1 + 2 * k, palma[1] - 40 - 2 * k), (x - 12 + 1.5 * k, palma[1] - 68 - 2 * k)
        dedo(v, [(x, palma[1] + 2), nudillo, yema], 6.4, tonos, 0.3)
        garra(v, yema, punta, 5.2, 3 if apoyada else 0, hueso)


def mata(v, centro, radio, largo, azar):
    """Pelo que cae de una articulación grande y funde el miembro con el tronco: naranja
    arriba, rojizo abajo. De abajo a arriba, para que cada mechón tape la raíz del otro."""
    raices = []
    while len(raices) < 34:
        dx, dy = azar.uniform(-1, 1), azar.uniform(-0.7, 1)
        if dx * dx + dy * dy < 1:
            raices.append((dy, dx))
    for dy, dx in sorted(raices):
        x, y, l = centro[0] + dx * radio, centro[1] + dy * radio, largo * azar.uniform(0.6, 1.1)
        v.mechon([(x, y), (x - 3 + 3 * dx, y - l * 0.5), (x - 10 + 4 * dx, y - l)], 5.5, LOMO if dy > 0.15 + azar.uniform(-0.3, 0.3) else FLANCO, azar)


def brazo(v, q, apoyada, tonos, hueso, azar):
    hombro, codo, muneca, palma = q
    v.miembro(en_hueso(hombro, codo, [(0, 19, 20), (0.3, 16, 17), (0.7, 10, 11), (1, 8, 8)]), tonos[1])
    v.miembro(en_hueso(codo, muneca, [(0, 8, 9), (0.12, 11, 12), (0.35, 11, 9), (0.7, 7, 6.5), (1, 7, 6.5)]), tonos[1])
    mano(v, muneca, palma, apoyada, tonos, hueso)
    v.trazo([entre(codo, muneca, s) for s in (0.1, 0.5, 0.95)], 2.2, tonos[2])  # tendón
    punta = entre(muneca, codo, 1.13)
    v.trazo([entre(muneca, codo, 0.94), entre(muneca, codo, 1.04), punta], 17, tonos[1], perfil=lambda t: 1 - t ** 1.5)
    v.trazo([entre(hombro, codo, s) for s in (0.3, 0.6, 0.95)], 2.6, tonos[2])
    # Pelo ralo que cuelga del antebrazo, más largo junto al codo.
    l = math.dist(codo, muneca)
    ux, uy = (muneca[0] - codo[0]) / l, (muneca[1] - codo[1]) / l
    ax, ay = (uy, -ux) if uy < 0 else (-uy, ux)  # hacia atrás del antebrazo
    for i in range(8):
        x, y = entre(codo, muneca, 0.07 * i)
        largo = (44 - 4 * i) * azar.uniform(0.75, 1.2)
        v.mechon([(x + ax * 4, y + ay * 4), (x + ax * 13 + ux * largo * 0.3, y + ay * 13 + uy * largo * 0.3 - 3), (x + ax * 15 + ux * largo * 0.8, y + ay * 14 + uy * largo * 0.8 - 8)], 4.6, tonos, azar)


def pierna(v, q, tonos, hueso, azar):
    cadera, rodilla, corva, planta = q
    v.miembro(en_hueso(cadera, rodilla, [(0, 24, 25), (0.3, 21, 23), (0.7, 13, 15), (1, 11, 10)]), tonos[1])
    v.miembro(en_hueso(rodilla, corva, [(0, 10, 10), (0.2, 10, 14), (0.45, 7.5, 11), (0.8, 5.5, 6), (1, 7, 7)]), tonos[1])
    v.miembro(en_hueso(corva, planta, [(0, 7, 7.5), (0.4, 5.5, 5.5), (1, 7.5, 7)]), tonos[1])
    for k in range(3):
        x = planta[0] - 3 + 5 * k
        yema = (x + 14 + 6 * k, 7)
        dedo(v, [(x, planta[1]), (x + 9 + 3 * k, 13), yema], 7, tonos, 0.25)
        garra(v, yema, (yema[0] + 18, 0.5), 5, 3, hueso)
    v.trazo([entre(rodilla, corva, s) for s in (0.1, 0.5, 0.95)], 2, tonos[2])
    for i in range(5):  # pelo en la corva
        x, y = entre(rodilla, corva, 0.6 + 0.09 * i)
        v.mechon([(x - 3, y), (x - 10, y - 8), (x - 12 - 2 * i, y - 26)], 4.2, tonos, azar)


def craneo(v, nuca, angulo, quijada):
    """Cráneo de ciervo: caja redonda, cuenca grande, nariz larga y hueca, muelas solo atrás,
    un colmillo (de más) y la quijada abierta. Va en centésimas de su largo, con la nuca en el origen y la nariz hacia +x.
    Regresa (ojo, raíz del asta)."""
    e, a = HUESOS["craneo"] / 100, math.radians(angulo)

    def lugar(puntos, giro=0.0):
        g, s = math.radians(giro), []
        for x, y in puntos:
            x, y = 18 + (x - 18) * math.cos(g) - (y + 10) * math.sin(g), -10 + (x - 18) * math.sin(g) + (y + 10) * math.cos(g)
            s.append((nuca[0] + e * (x * math.cos(a) - y * math.sin(a)), nuca[1] + e * (x * math.sin(a) + y * math.cos(a))))
        return s
    mandibula = [(10, -4), (17, -3), (21, -13), (36, -18), (60, -17), (84, -14), (100, -9), (106, -9), (102, -14), (86, -19), (62, -23), (40, -28), (22, -32), (11, -25)]
    v.forma(lugar(suave(mandibula), quijada), HUESO_SOMBRA)
    for i in range(6):
        x = 38 + 5.4 * i
        v.forma(lugar([(x - 2.9, -18.5), (x - 1.6, -13.5 - i % 2), (x + 1.8, -13 - i % 2), (x + 2.9, -18)], quijada), HUESO)
    for x, y in ((97, -5), (101, -3.5), (105, -3.5)):  # incisivos de abajo
        v.forma(lugar([(x - 2.4, -11), (x + 0.5, y), (x + 2.4, -10)], quijada), HUESO)
    arriba = [(-3, -1), (0, 11), (9, 20), (22, 24), (35, 22), (47, 17), (62, 12.5), (80, 8.5), (95, 4), (106, -4), (105, -8), (96, -6.5), (84, -8), (74, -11), (60, -14), (44, -15), (34, -11), (26, -15), (14, -14), (3, -10)]
    v.forma(lugar(suave(arriba)), HUESO)
    v.velo(lugar([(-2, -2), (24, -4), (50, -8), (100, -6), (100, -14), (40, -18), (0, -14)]), HUESO_SOMBRA, 0.9, 3)
    v.velo(lugar([(8, 14), (24, 21), (46, 14), (90, 3), (88, 0), (44, 9), (20, 14)]), HUESO_LUZ, 0.9, 2)
    v.forma(lugar(suave([(70, 5), (82, 3), (99, -2.5), (101, -5), (90, -4.5), (76, -1)])), TINTA)  # nariz
    v.forma(lugar(suave([(56, 6), (63, 4), (64, 1), (57, 1.5)])), mezcla(TINTA, HUESO_SOMBRA, 0.25))  # lagrimal
    v.trazo(lugar([(46, -2), (34, -5), (22, -4), (14, -2)]), 3.0, HUESO_LUZ)  # pómulo
    v.trazo(lugar([(46, -5), (34, -8.5), (22, -7.5), (14, -5)]), 1.6, TINTA)
    for i in range(6):
        x = 43 + 5.4 * i
        v.forma(lugar([(x - 2.9, -13), (x - 2, -18.5 + i % 2), (x + 1.6, -19 + i % 2), (x + 2.9, -12.5)]), HUESO_LUZ)
        v.trazo(lugar([(x + 2.9, -12.5), (x + 2.6, -15), (x + 2.2, -18)]), 0.7, TINTA)
    garra(v, *lugar([(82, -8), (78, -21)]), 3.6, 0, HUESO_LUZ)  # el ciervo sí tiene colmillo arriba
    for q in ([(30, 21), (34, 15), (32, 11)], [(8, 16), (13, 9), (11, 3), (16, -2)], [(66, 10), (70, 8.5), (74, 7)]):  # suturas
        v.trazo(lugar(q), 0.8, HUESO_SOMBRA)
    v.forma(lugar(elipse(40, 5, 10.4, 9.4)), HUESO_LUZ)
    v.forma(lugar(elipse(40.4, 4.6, 8.6, 7.8)), TINTA)
    return lugar([(41, 4.4)])[0], lugar([(22, 21)])[0]


# El asta en cm desde su raíz, fija al cráneo: la viga y sus puntas (dónde nace, hacia dónde
# y cuánto llega, y su grueso).
VIGA = ((0, -4), (-16, 24), (-40, 56), (-48, 92), (-28, 122), (6, 138), (36, 142))
PUNTAS = ((0.05, 44, 14, 6), (0.18, 40, 32, 5.5), (0.42, 38, 38, 6), (0.58, -30, 26, 5), (0.72, -12, 46, 5.5), (0.86, 10, 40, 4.5))
GRUESO_VIGA = 9.5


def asta(v, raiz, angulo, color, luz, corre=0.0):
    """Asta grande, fija al cráneo: la viga sube hacia atrás y vuelve al frente, con seis
    puntas."""
    a = math.radians(angulo + 27)

    def gira(q):
        return [(raiz[0] + x * math.cos(a) - y * math.sin(a), raiz[1] + x * math.sin(a) + y * math.cos(a)) for x, y in q]
    mueve = (0, 0, -corre, -corre, 0, corre, corre)
    viga = suave([(x + m, y) for (x, y), m in zip(VIGA, mueve)], 12, cerrada=False)

    def pinta(q, grueso):
        q = gira(q)
        for g, c in ((grueso + 1.8, TINTA), (grueso, color)):
            v.trazo(q, g, c, perfil=lambda t: (1 - t) ** 0.7, pasos=6)
        v.trazo([(x - grueso * 0.12, y + grueso * 0.12) for x, y in q[:-1]], grueso * 0.25, luz, pasos=6)
    n = len(viga) - 1
    for s, dx, dy, g in PUNTAS:
        x, y = viga[round(s * n)]
        pinta([(x, y), (x + dx * 0.55, y + dy * 0.3), (x + dx * 0.95, y + dy * 0.7), (x + dx, y + dy)], g)
    pinta(viga[::6], GRUESO_VIGA)


def bestia(c, ox, p, semilla=5):
    """Dibuja la postura `p` y regresa dónde quedó el ojo."""
    azar = random.Random(semilla)
    v = Vista(c, ox)
    apoyada = p is CARRERA
    (cx, cy), hombros = p["cadera"], p["hombro"]
    l = math.dist(p["cadera"], hombros)
    ux, uy = (hombros[0] - cx) / l, (hombros[1] - cy) / l

    def tronco(puntos):
        """De (a lo largo desde la cadera, hacia el lomo) al dibujo, con la espalda curva."""
        s = []
        for a, b in puntos:
            b += p["joroba"] * math.sin(math.pi * min(max(a / l, 0), 1))
            s.append((cx + ux * a - uy * b, cy + uy * a + ux * b))
        return s
    lejos, hueso_lejos = tuple(mezcla(q, FONDO, 0.16) for q in PATA), mezcla(HUESO_SOMBRA, FONDO, 0.1)
    brazo(v, p["brazo_lejos"], apoyada, lejos, hueso_lejos, azar)
    pierna(v, p["pierna_lejos"], lejos, hueso_lejos, azar)

    # Cuello y tronco: pecho hondo, cintura chupada.
    nx, ny = p["nuca"]
    base = tronco([(152, 6)])[0]
    medio = ((base[0] + nx) / 2 + 2, (base[1] + ny) / 2 - 3)
    v.miembro([(*base, 34, 30), (*medio, 21, 20), (nx + 2, ny - 2, 13, 13)], FLANCO[1])
    espalda = [(-30, -4), (-16, 20), (18, 28), (60, 25), (108, 30), (146, 38), (176, 30)]
    vientre = [(182, -8), (170, -36), (134, -56), (92, -52), (52, -21), (18, -20), (-14, -30)]
    v.forma(suave(tronco(espalda + vientre)), FLANCO[1])
    v.velo(tronco([(-20, -30), (50, -24), (90, -56), (170, -46), (176, -20), (100, -28), (50, -8), (-10, -10)]), PATA[1], 0.95, 9)
    v.velo(tronco([(-20, 24), (60, 30), (150, 48), (150, 18), (60, 12), (-10, 8)]), LOMO[1], 0.9, 8)
    for i in range(8):  # costillas: la piel hundida entre cada una
        u = 74 + 11.5 * i
        q = tronco([(u + 4, 14), (u - 5, -8), (u - 4, -28), (u + 7, -46 + 0.9 * abs(i - 4.5) ** 1.6)])
        v.trazo(q, 5.2, PATA[0])
        v.trazo([(x + ux * 4.4, y + uy * 4.4) for x, y in q], 2.6, FLANCO[2])
    pierna(v, p["pierna"], PATA, HUESO, azar)
    x, y = p["pierna"][0]
    v.velo([(x - 24, y + 24), (x + 22, y + 24), (x + 20, y - 26), (x - 22, y - 26)], FLANCO[1], 0.9, 10)
    mata(v, (x - 2, y), 25, 30, azar)

    raiz = craneo(v, p["nuca"], p["craneo"], p["quijada"])[1]
    asta(v, (raiz[0] + 9, raiz[1] - 1), p["craneo"] - 5, mezcla(HUESO_SOMBRA, FONDO, 0.12), mezcla(HUESO, FONDO, 0.2), corre=-10)
    ojo, _ = craneo(v, p["nuca"], p["craneo"], p["quijada"])  # otra vez, encima del asta de atrás
    asta(v, raiz, p["craneo"], HUESO, HUESO_LUZ)

    # Pelaje erizado en hombros y lomo: de la cadera a la nuca y de abajo a arriba, para que
    # cada fila tape la raíz de la de abajo. No baja a las costillas.
    lomo = suave(tronco(espalda[1:-1]) + [(medio[0] - 6, medio[1] + 15), (nx + 3, ny + 11)], 12, cerrada=False)
    n, cuantos = len(lomo) - 1, 74

    for fila in (2, 1, 0):
        for i in range(cuantos):
            s = (i + 0.5 * (fila % 2)) / cuantos
            crin = math.exp(-((s - 0.72) / 0.2) ** 2)  # más largo sobre los hombros
            if fila == 2 and crin < 0.3:
                continue
            j = min(int(s * n), n - 1)
            (x, y), (x1, y1) = lomo[j], lomo[j + 1]
            d = math.hypot(x1 - x, y1 - y) or 1
            tx, ty = (x1 - x) / d, (y1 - y) / d
            baja = fila * (7 + 5 * crin) + 3
            x, y = x + ty * baja, y - tx * baja
            largo = (18 + 24 * crin) * azar.uniform(0.7, 1.25)
            alza = largo * (0.5 - 0.42 * fila) * azar.uniform(0.6, 1.2)
            q = [(x, y)] + [(x - tx * largo * a - ty * alza * b, y - ty * largo * a + tx * alza * b - largo * g) for a, b, g in ((0.5, 0.35, 0.0), (1.0, 1.0, 0.06 + 0.1 * fila))]
            v.mechon(q, 5.5 + 3 * crin, LOMO if fila < 2 or azar.random() < 0.3 else FLANCO, azar)
    a, b = (nx - 2, ny - 9), tronco([(168, -34)])[0]
    for i in range(18):  # el pelo de la garganta y del pecho, que se va oscureciendo
        s = i / 17
        x, y = entre(a, b, s)
        y += 9 * math.sin(math.pi * s)
        largo = (18 + 16 * s) * azar.uniform(0.7, 1.25)
        v.mechon([(x, y + 5), (x - 4, y - largo * 0.5), (x - 11, y - largo)], 5.5, tuple(mezcla(f, q, 0.7 * s) for f, q in zip(FLANCO, PATA)), azar)
    brazo(v, p["brazo"], apoyada, PATA, HUESO, azar)
    x, y = p["brazo"][0]
    v.velo([(x - 24, y + 22), (x + 20, y + 26), (x + 20, y - 20), (x - 20, y - 30)], FLANCO[1], 0.95, 8)
    mata(v, (x - 4, y + 4), 24, 34, azar)
    return ojo


def kushim():
    """El perfil de Kushim de su hoja, a 1.70 m."""
    im = Image.open(KUSHIM).convert("RGB")
    im = im.crop((0, 0, 540, im.height))
    fuera = ImageChops.difference(im, Image.new("RGB", im.size, im.getpixel((2, 2)))).convert("L").point(lambda q: 255 if q > 14 else 0)
    ImageDraw.floodfill(fuera, (0, 0), 128)
    fuera = fuera.point(lambda q: 0 if q == 128 else 255)
    im.putalpha(fuera)
    im = im.crop(fuera.getbbox())
    alto = round(170 * K)
    return im.resize((round(im.width * alto / im.height), alto), Image.LANCZOS)


def main():
    for nombre, p in (("carrera", CARRERA), ("erguida", ERGUIDA)):
        for parte, hueso, ve, largo in largos(p):
            assert ve <= largo + 1.5, f"{nombre}: {parte}, {hueso}: se ve de {ve:.0f} cm y mide {largo}"
    c = Capa(ANCHO, ALTO)
    ojos = [(ox, bestia(c, ox, p)) for ox, p in ((880, CARRERA), (2290, ERGUIDA))]
    linea = Image.new("RGBA", c.im.size, TINTA)
    linea.putalpha(c.im.getchannel("A").filter(ImageFilter.MaxFilter(7)))
    figura = Image.alpha_composite(linea, c.im).resize((ANCHO, ALTO), Image.LANCZOS)
    luz = Image.new("RGBA", figura.size, (0, 0, 0, 0))
    for radio, tam, color in ((16, 26, AMBAR), (4, 7, AMBAR), (0.6, 4.2, "#fff1c4")):
        halo, capa = Image.new("RGBA", luz.size, color), Image.new("L", luz.size, 0)
        for ox, (x, y) in ojos:
            x, y = ox + x * K, SUELO - y * K
            ImageDraw.Draw(capa).ellipse([x - tam, y - tam, x + tam, y + tam], fill=255)
        halo.putalpha(capa.filter(ImageFilter.GaussianBlur(radio)).point(lambda q: round(q * 0.8)))
        luz = Image.alpha_composite(luz, halo)
    yo = kushim()
    donde = (1600, SUELO - yo.height)
    letra = ImageFont.truetype("arial.ttf", 26)
    SALIDA.mkdir(parents=True, exist_ok=True)
    for nombre, plana in (("perfil", False), ("silueta", True)):
        papel = "#eef0f2" if plana else FONDO
        hoja = Image.new("RGBA", figura.size, papel)
        d = ImageDraw.Draw(hoja)
        for m in range(7):
            y = SUELO - 100 * m * K
            d.line([(70, y), (ANCHO - 30, y)], fill=mezcla(papel, TINTA, 0.55 if m == 0 else 0.1), width=3 if m == 0 else 2)
            d.text((14, y - 15), f"{m} m", fill=TINTA, font=letra)
        if plana:
            for im, lugar in ((figura, (0, 0)), (yo, donde)):
                hoja.paste(Image.new("RGBA", im.size, TINTA), lugar, im.getchannel("A"))
        else:
            for im, lugar in ((figura, (0, 0)), (luz, (0, 0)), (yo, donde)):
                hoja.alpha_composite(im, lugar)
        hoja.convert("RGB").save(SALIDA / f"{nombre}.png")
        print(SALIDA / f"{nombre}.png")


if __name__ == "__main__":
    main()
