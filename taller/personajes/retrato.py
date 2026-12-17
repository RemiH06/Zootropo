"""Retrato original hecho por código, con mechones pintados
uno por uno, párpados, planos de la cara pintados y bordado. Prueba del acabado pintado.

    python -m taller.personajes.retrato
"""
import math
import random

from taller.cara import Cara, boca, ojos, parpado
from taller.lienzo import Motivo, elipse, espejo, suave
from taller.paleta import mezcla
from taller.pincel import mechon, trazo
from taller.proyecto import escribir

EJE = 700
PIEL, SOMBRA_PIEL, TINTA = "#e9b894", "#a8624f", "#2a1520"
ABRIGO = ("#26444c", "#3f6a6c", "#152a33", "#d9a95a")  # base, claro, oscuro, oro
CARA = Cara(eje=EJE, ojos=692, boca=901, tinta=TINTA, sombra=SOMBRA_PIEL,
            iris=("#1d2f2c", "#2c6a5c", "#9fc878", "#1f4f46", "#d9d98a"), ceja=("#3b1a20", "#7a3b38"))


def helecho(capa, x, y, largo, angulo, curva, color, nivel=0):
    """Fronda: un tallo que se enrosca con hojitas a los lados, cada vez más chicas."""
    n = 26
    tallo = []
    a = angulo
    for i in range(n):
        tallo.append((x, y))
        x += math.cos(a) * largo / n
        y += math.sin(a) * largo / n
        a += curva * (0.3 + 2.4 * (i / n) ** 3)
        if nivel == 0 and 2 < i < n - 3:
            for lado in (-1, 1):
                l = largo * 0.21 * (1 - i / n) ** 0.8
                fin = a + lado * 1.05
                punta = (x + math.cos(fin) * l, y + math.sin(fin) * l)
                medio = (x + math.cos(fin + lado * 0.25) * l * 0.5, y + math.sin(fin + lado * 0.25) * l * 0.5)
                trazo(capa, [(x, y), medio, punta], l * 0.2 + 1.5, color, pasos=5)
    trazo(capa, tallo, 5, color, lambda t: 1 - 0.75 * t, pasos=3)


def retrato(parpadea=False, actua=False, alto=1500):
    """`actua`: ojos, cejas y bocas en detalles sueltos, para la mirada y el habla."""
    m = Motivo(1400, alto, duracion=6.0, escala=1.02, fondo="#1b1a26")
    azar = random.Random(7)
    piel, rubor, sombra_piel = PIEL, "#cf6f5e", SOMBRA_PIEL
    tonos = ("#2a1420", "#6d2f35", "#c9744f")
    atras = ("#1c0f1a", "#40202c", "#74393b")
    tinta = TINTA

    # --- Cabello de atrás ---
    c = m.pieza("cabello atras", grosor=0.35)
    c.forma(suave([(700, 330), (880, 370), (985, 520), (990, 760), (1010, 1010), (930, 1190), (700, 1210), (470, 1190),
                   (390, 1010), (410, 760), (415, 520), (520, 370)]), atras[1])
    for i in range(30):
        t = i / 29
        x = 400 + 600 * t
        mechon(c, [(700 + (x - 700) * 0.6, 520), (x, 760), (x + azar.uniform(-34, 34), 980),
                   (x + azar.uniform(-30, 30), 1130), (x + azar.uniform(-70, 70), azar.uniform(1210, 1300))],
               azar.uniform(48, 78), atras, azar, 7)

    # --- Cuello y abrigo ---
    c = m.pieza("cuello", grosor=0.75, padre="torso")
    c.forma(suave([(598, 880), (802, 880), (806, 1060), (850, 1180), (700, 1290), (550, 1180), (594, 1060)]), piel)
    c.velo([(580, 880), (820, 880), (815, 1010), (700, 1070), (585, 1010)], sombra_piel, 0.8, 16)
    c.velo([(700, 1120), (640, 1200), (760, 1200)], sombra_piel, 0.55, 10)
    for l in (-1, 1):
        trazo(c, [(700 + l * 88, 960), (700 + l * 60, 1080), (700 + l * 16, 1178)], 9, mezcla(piel, sombra_piel, 0.6))
        trazo(c, [(700 + l * 20, 1186), (700 + l * 80, 1176), (700 + l * 140, 1190)], 8, mezcla(piel, sombra_piel, 0.7))

    abrigo, abrigo_claro, abrigo_osc, oro = ABRIGO
    c = m.pieza("torso", grosor=0.5)
    hombro = suave([(700, 1250), (600, 1150), (540, 1126), (440, 1172), (290, 1222), (180, 1300), (128, 1400), (104, 1500)], 12, cerrada=False)
    c.forma(hombro + espejo(hombro, EJE), abrigo)
    # La prenda de abajo, en el escote
    c.forma(suave([(590, 1190), (700, 1262), (810, 1190), (800, 1380), (700, 1495), (600, 1380)]), "#5b2f3c")
    for k in range(5):
        trazo(c, [(612 + 8 * k, 1252 + 30 * k), (700, 1300 + 34 * k), (788 - 8 * k, 1252 + 30 * k)], 5, "#7d4550")
    for l in (-1, 1):  # pliegues
        for k in range(8):
            x = 190 + 40 * k
            trazo(c, [(700 + l * (x + 10), 1262 + 5 * abs(k - 2)), (700 + l * (x + azar.uniform(-18, 18)), 1350), (700 + l * (x - 34), 1495)],
                  azar.uniform(5, 16), abrigo_osc if k % 2 else abrigo_claro)
    for x, y, g, a, k in [(330, 1480, 250, -1.9, 0.05), (210, 1495, 190, -1.3, -0.06), (455, 1495, 190, -1.75, -0.06),
                          (1070, 1480, 250, -1.24, -0.05), (1190, 1495, 190, -1.84, 0.06), (945, 1495, 190, -1.39, 0.06)]:
        helecho(c, x, y, g, a, k, oro)

    # Cuello alto del abrigo, abierto
    for lado, nombre in ((1, "solapa izquierda"), (-1, "solapa derecha")):
        def e(p):
            return p if lado == 1 else espejo(p, EJE)
        c = m.pieza(nombre, perfil="bisel", radio=22, padre="torso")
        c.forma(e(suave([(585, 1040), (545, 1075), (505, 1150), (470, 1250), (520, 1370), (640, 1495), (700, 1495), (690, 1400),
                         (640, 1290), (604, 1170)])), mezcla(abrigo, abrigo_claro, 0.35))
        trazo(c, e([(580, 1062), (535, 1140), (498, 1252), (545, 1362), (655, 1485)]), 7, oro, lambda t: 1)
        trazo(c, e([(588, 1080), (562, 1140), (530, 1250), (568, 1345), (664, 1462)]), 3, oro, lambda t: 1)
        for k in range(7):
            t = k / 6
            x, y = 552 + 70 * t * t + 8 * t, 1180 + 210 * t
            q = elipse(x + 14, y, 7, 7, 16)
            c.forma(e(q), oro)

    # --- Cabeza ---
    relieve = [dict(x=700, y=800, altura=30, radio=70), dict(x=700, y=735, altura=14, radio=50),
               dict(x=595, y=690, altura=-9, radio=62), dict(x=805, y=690, altura=-9, radio=62),
               dict(x=700, y=893, altura=10, radio=60)]
    c = m.pieza("cabeza", grosor=0.8, padre="cuello", pivote=[700, 960], relieve=relieve)
    medio = [(700, 380), (815, 405), (890, 500), (908, 620), (902, 735), (880, 830), (832, 915), (765, 985), (722, 1006), (700, 1008)]
    c.forma(suave(medio + espejo(medio, EJE)[1:-1], 12), piel)
    # Planos pintados: cuencas, pómulos, costado de la nariz, bajo el labio, frente.
    for l in (-1, 1):
        c.velo(suave([(700 + l * 40, 655), (700 + l * 120, 632), (700 + l * 185, 665), (700 + l * 150, 715), (700 + l * 60, 712)]), sombra_piel, 0.5, 16)
        c.velo(suave([(700 + l * 205, 760), (700 + l * 120, 800), (700 + l * 95, 840), (700 + l * 160, 880), (700 + l * 215, 820)]), rubor, 0.42, 26)
        c.velo(suave([(700 + l * 215, 780), (700 + l * 130, 900), (700 + l * 80, 990), (700 + l * 230, 960)]), sombra_piel, 0.42, 26)
    c.velo(suave([(716, 660), (742, 760), (752, 812), (722, 826), (712, 760)]), sombra_piel, 0.62, 7)
    c.velo(suave([(664, 822), (700, 832), (740, 820), (726, 850), (700, 856), (674, 850)]), sombra_piel, 0.75, 6)
    c.velo(elipse(700, 950, 44, 13), sombra_piel, 0.6, 8)
    c.velo(suave([(690, 650), (704, 650), (706, 790), (690, 794)]), "#ffe2c4", 0.75, 6)
    c.velo(elipse(698, 803, 13, 10), "#fff0dc", 0.8, 5)
    for l in (-1, 1):
        c.velo(suave([(700 + l * 105, 752), (700 + l * 170, 742), (700 + l * 185, 766), (700 + l * 125, 780)]), "#ffdcbc", 0.6, 11)
    c.velo(suave([(560, 380), (840, 380), (880, 470), (790, 440), (700, 432), (610, 440), (520, 470)]), '#7a3a30', 0.75, 16)
    # Pecas
    for _ in range(46):
        l = azar.choice((-1, 1))
        x, y = 700 + l * azar.gauss(98, 42), azar.gauss(785, 20)
        c.forma(elipse(x, y, *(2 * [azar.uniform(1.4, 3.1)]), 10), mezcla(piel, sombra_piel, azar.uniform(0.35, 0.75)))
    # Nariz
    trazo(c, [(668, 812), (661, 829), (675, 838)], 5, mezcla(sombra_piel, tinta, 0.35))
    trazo(c, [(732, 810), (741, 828), (726, 838)], 6, mezcla(sombra_piel, tinta, 0.45))
    trazo(c, [(682, 838), (700, 845), (719, 838)], 5, mezcla(sombra_piel, tinta, 0.5))
    sin_boca = c.im.copy()
    # Boca
    c.forma(suave([(640, 898), (672, 887), (690, 881), (700, 885), (711, 881), (729, 887), (762, 896), (730, 903), (700, 905), (670, 904)]), "#a3433f")
    c.forma(suave([(646, 900), (672, 904), (700, 906), (730, 903), (756, 899), (735, 922), (702, 931), (668, 923)]), "#c96557")
    c.velo(elipse(696, 915, 24, 5), "#f5b09a", 0.75, 4)
    trazo(c, [(636, 896), (668, 903), (700, 901), (730, 902), (768, 893)], 6, tinta)

    sin_ojos = c.im.copy()
    ojos(m, c, CARA, actua, azar)

    if parpadea:
        parpado(m, CARA, "parpado medio", sin_ojos, [(46, 11), (78, 1), (112, -3), (148, 0), (184, 3)], -6)
        parpado(m, CARA, "parpado cerrado", sin_ojos, [(46, 11), (78, 21), (112, 26), (148, 20), (184, 5)], 9)

    if actua:
        boca(m, CARA, "boca sonrisa", sin_boca, 72, sonrie=12)
        boca(m, CARA, "boca n", sin_boca, 60, 9, dientes=True)
        boca(m, CARA, "boca a", sin_boca, 58, 38, 1, dientes=True, lengua=True)
        boca(m, CARA, "boca e", sin_boca, 68, 20, 5, dientes=True, lengua=True)
        boca(m, CARA, "boca o", sin_boca, 43, 33, lengua=True)
        boca(m, CARA, "boca u", sin_boca, 34, 10)

    # --- Aretes: luna y gota ---
    for lado, nombre in ((-1, "arete izquierdo"), (1, "arete derecho")):
        c = m.pieza(nombre, perfil="bisel", radio=5, padre="cabeza")
        x = 700 + lado * 196
        c.forma(elipse(x, 905, 26, 26), oro)
        c.linea([(x, 925), (x, 962)], 5, oro)
        c.forma(suave([(x, 950), (x + 12, 985), (x, 1002), (x - 12, 985)]), "#4f9a8d")

    # --- Cabello de los lados y de enfrente, desde la raya ---
    raya = (750, 308)
    for lado, nombre, n in ((-1, "cabello izquierdo", 13), (1, "cabello derecho", 10)):
        c = m.pieza(nombre, grosor=0.5, padre="cabeza")
        for i in range(n):
            t = i / (n - 1)  # 0: atrás y afuera; 1: junto a la cara
            ancho_craneo = 292 - 62 * t
            x = 700 + lado * ancho_craneo
            onda = azar.uniform(14, 34)
            fin = azar.uniform(1120, 1290) - 190 * t * (lado == 1) - 60 * t
            mechon(c, [(raya[0] - lado * 12 * t, raya[1] + 10 * (1 - t) + 14 * t),
                       (700 + lado * (ancho_craneo * 0.62), 344 + 62 * t),
                       (x, 500 + 60 * t),
                       (x + lado * onda * 0.6, 700),
                       (x - lado * onda, 880 + 20 * t),
                       (x + lado * onda * 0.9, 1040 - 50 * t),
                       (x - lado * azar.uniform(10, 60), fin)],
                   azar.uniform(62, 92) - 20 * t, tonos, azar, 12)
    c = m.pieza("flequillo", grosor=0.4, padre="cabeza")
    # La raíz, bajo la raya: sin ella asoma un triángulo oscuro sobre la frente.
    c.forma(suave([(750, 316), (650, 356), (628, 392), (690, 368), (752, 358), (806, 370), (858, 394), (842, 356)]), mezcla(tonos[0], tonos[1], 0.35))
    for i in range(9):
        t = i / 8
        mechon(c, [(raya[0] + 6 - 16 * t, raya[1] - 4 + 8 * t), (640 - 60 * (1 - t), 340 + 42 * t), (535 - 18 * (1 - t) + 30 * t, 450 + 40 * t),
                   (476 + 34 * t, 600 + 12 * t), (455 + 20 * t + azar.uniform(-12, 12), 760 - 60 * t)],
               azar.uniform(50, 68) - 14 * t, tonos, azar, 12)
    for i in range(5):
        t = i / 4
        mechon(c, [(raya[0] - 4 + 8 * t, raya[1] + 2), (826 + 14 * (1 - t), 352 + 36 * t), (876 - 12 * t, 480 + 20 * t),
                   (908 - 18 * t, 610), (930 - 14 * t + azar.uniform(-8, 8), 730 - 40 * t)],
               azar.uniform(44, 60) - 12 * t, tonos, azar, 12)

    m.volumen = dict(luz_azimut=-30, luz_altura=26, bandas=3, sombra="#7a6a9c", tinta="#20121c", contorno=2.2, acabado="pintado")
    m.anima("giro", (0, -26), (0.5, 26), (1, -26))
    m.anima("rotacion", (0, 3), (0.5, -4), (1, 3), pieza="cabeza")
    return m


def manga(m, nombre, e, padre):
    """Manga del abrigo con puño doblado y ribete, para `manos.sostener`."""
    abrigo, claro, oscuro, oro = ABRIGO
    c = m.pieza(f"manga {nombre}", grosor=0.6, padre=padre, pivote=e([(510, 1480)])[0])
    c.forma(e(suave([(424, 1462), (510, 1448), (598, 1476), (600, 1600), (570, 1790), (400, 1796), (330, 1780), (372, 1620)])), abrigo)
    for k in range(6):
        x = 420 + 30 * k
        trazo(c, e([(x, 1520), (x - 14, 1620), (x - 40, 1780)]), 6 + 3 * (k % 3), oscuro if k % 2 else claro)
    c = m.pieza(f"puno {nombre}", perfil="bisel", radio=14, padre=f"manga-{nombre}")
    c.forma(e(suave([(420, 1438), (512, 1420), (604, 1450), (610, 1520), (512, 1500), (412, 1512)], 12)), mezcla(abrigo, claro, 0.4))

    def ribetes():
        trazo(c, e([(390, 1462), (512, 1434), (640, 1474)]), 7, oro, lambda t: 1)
        trazo(c, e([(380, 1510), (512, 1488), (640, 1514)]), 4, oro, lambda t: 1)
    c.dentro(ribetes)


if __name__ == "__main__":
    escribir("retrato", retrato())
