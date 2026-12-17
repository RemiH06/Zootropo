"""Escena original hecha por código: una azotea al atardecer, con personaje, ciudad
pintada, humo de una panadería y vapor de un jarrito.

Cuatro tipos de capa, de atrás a adelante: el fondo (planos a distinta profundidad, así
que unos grados de `giro` dan el paralaje), el humo de la ciudad, el personaje (el de
`galeria/retrato.py`, con párpados) y el primer plano con su vapor.

    python muestras/escena/azotea.py
"""
import hashlib
import json
import math
import os
import random
import sys
from pathlib import Path

from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "galeria"))
from dibujar import RAIZ, SS, Motivo, bloque, elipse, escribir_ora, recortar, suave  # noqa: E402
from actuar import habla, mirada, parpadeo, pista, sustituir, valor  # noqa: E402
from manos import manos_con_jarrito  # noqa: E402
from retrato import mezcla, retrato, trazo, veladura  # noqa: E402

DURACION = 12.0
# Lo que dice, cuándo empieza y cuánto dura.
FRASES = [("Ya casi es de noche.", 7.25, 1.45), ("Quédate tantito.", 9.0, 1.2)]
Z_JARRITO = 330
SORBO = (2, -262)  # cuánto se mueve el jarrito para llegar a la boca
Y_FRENTE = 0.31
X_PERSONAJE = 0.16
AQUI = Path(__file__).resolve().parent
SALIDA = RAIZ / "ejemplos" / "escena"
ANCHO, ALTO = 2400, 1350
SOL = (560, 572)
TINTA = "#20121c"


def hexa(c):
    return c if isinstance(c, str) else "#%02x%02x%02x" % tuple(c)


def tono(a, b, t):
    return hexa(mezcla(a, b, t))


# --- Fondo ---------------------------------------------------------------------------

def cielo(m):
    c = m.pieza("cielo", profundidad=-900, perfil="lamina", radio=4, completa=True)
    paradas = [(0, "#25264f"), (0.2, "#4a3a70"), (0.36, "#95507c"), (0.46, "#d97868"), (0.54, "#f6b06a"), (0.62, "#ffdc97"), (1, "#ffe3ab")]
    d = c.d
    for y in range(ALTO * SS):
        t = y / (ALTO * SS)
        i = next(k for k in range(len(paradas) - 1) if t <= paradas[k + 1][0])
        (t0, a), (t1, b) = paradas[i], paradas[i + 1]
        d.line([(0, y), (ANCHO * SS, y)], fill=mezcla(a, b, (t - t0) / (t1 - t0)) + (255,))
    # Resplandor alrededor del sol, en tres anillos difusos.
    for r, color, f in ((620, "#e8607c", 0.42), (330, "#ffc470", 0.65), (150, "#ffe9b0", 0.8)):
        veladura(c, elipse(*SOL, r, r * 0.8), color, f, r * 0.32)
    azar = random.Random(21)
    # Nubes: montones de bolas con la panza encendida hacia el sol.
    for x, y, largo, alto in [(300, 350, 620, 60), (900, 250, 760, 85), (1500, 400, 700, 60), (2050, 270, 640, 95),
                              (1180, 520, 520, 30), (250, 545, 430, 26), (1950, 560, 620, 36), (620, 130, 700, 55), (1700, 110, 560, 50)]:
        bolas = []
        for k in range(46):
            u = 2 * k / 45 - 1 + azar.uniform(-0.03, 0.03)
            r = alto * azar.uniform(0.35, 0.75) * (1 - 0.75 * abs(u))
            bolas.append((x + u * largo / 2, y - azar.uniform(0, 1) * alto * (1 - u * u) * 0.8, r * azar.uniform(1.5, 2.6), r))
        lejos = min(1, math.hypot(x - SOL[0], y - SOL[1]) / 1300)
        sombra, medio, luz = tono("#a0506f", "#57447a", lejos), tono("#d9735f", "#8a5486", lejos), tono("#ffcf88", "#d98386", lejos)
        dx, dy = SOL[0] - x, SOL[1] - y
        n = math.hypot(dx, dy)
        for color, corre, encoge in ((luz, 0, 1.0), (medio, 0.1, 0.97), (sombra, 0.42, 0.86)):
            for bx, by, rx, ry in bolas:
                c.forma(elipse(bx - dx / n * rx * corre * 0.5, by - dy / n * ry * corre, rx * encoge, ry * encoge, 28), color)
        for _ in range(12):  # jirones
            u = azar.uniform(-1.15, 1.15)
            yy = y + azar.uniform(-0.1, 0.45) * alto
            trazo(c, [(x + u * largo / 2 - 90, yy), (x + u * largo / 2, yy - 6), (x + u * largo / 2 + 110, yy + 3)], azar.uniform(4, 12), azar.choice([medio, luz]), pasos=8)
    c.forma(elipse(*SOL, 64, 64), "#fff6d6")


def sierra(m, nombre, z, base, alto, paso, semilla, color, orilla):
    r = random.Random(semilla)
    cima = suave([(x, base - alto * (0.3 + 0.7 * r.random())) for x in range(-200, 2640, paso)], cerrada=False)
    cima = [(min(max(x, 4), ANCHO - 4), y) for x, y in cima]
    c = m.pieza(nombre, profundidad=z, perfil="lamina", radio=4)
    c.forma([(4, ALTO - 4)] + cima + [(ANCHO - 4, ALTO - 4)], color)
    # Laderas: donde la cresta baja hacia el sol, la luz resbala; del otro lado, sombra.
    for (x0, y0), (x1, y1) in list(zip(cima, cima[2:]))[::2]:
        al_sol = (y0 - y1) * (SOL[0] - x0) < 0
        l = r.uniform(50, 150)
        corre = (1 if y1 > y0 else -1) * l * 0.5
        trazo(c, [(x0, y0 + 10), (x0 + corre * 0.4, y0 + l * 0.5), (x0 + corre, y0 + l)], r.uniform(22, 46), tono(color, orilla if al_sol else "#5c3c6c", r.uniform(0.1, 0.32)), pasos=6)
    veladura(c, [(4, base - 40), (ANCHO - 4, base - 40), (ANCHO - 4, base + 160), (4, base + 160)], orilla, 0.4, 45)
    for a, b in zip(cima, cima[1:]):
        if abs(b[0] - a[0]) > 0:
            c.linea([(a[0], a[1] + 4), (b[0], b[1] + 4)], 5, tono(orilla, color, min(1, abs(a[0] - SOL[0]) / 1500)))


def casa(c, x, arriba, ancho, abajo, tonos, azar, ventanas=0.5, costado=0.22):
    """Un bloque visto casi de frente: la cara en sombra, el costado del sol encendido."""
    frente, luz, hueco, foco = tonos
    s = ancho * costado * (1 if x + ancho / 2 > SOL[0] else -1)
    if s > 0:
        c.forma([(x - s, arriba + s * 0.22), (x, arriba), (x, abajo), (x - s, abajo)], luz)
    else:
        c.forma([(x + ancho, arriba), (x + ancho - s, arriba - s * 0.22), (x + ancho - s, abajo), (x + ancho, abajo)], luz)
    c.forma([(x, arriba), (x + ancho, arriba), (x + ancho, abajo), (x, abajo)], frente)
    # Manchas de humedad y reflejo del cielo arriba.
    for _ in range(5):
        a = x + azar.uniform(0.05, 0.8) * ancho
        c.forma([(a, arriba), (a + ancho * 0.12, arriba), (a + ancho * 0.09, arriba + azar.uniform(0.1, 0.5) * min(160, abajo - arriba))], tono(frente, hueco, 0.35))
    g = max(3, ancho * 0.03)
    c.forma([(x - 3, arriba - g), (x + ancho + 3, arriba - g), (x + ancho + 3, arriba + g), (x - 3, arriba + g)], tono(luz, frente, 0.35))
    lado = max(13, ancho * 0.13)
    y = arriba + lado * 1.1
    while y + lado * 1.4 < min(abajo, arriba + 330):
        a = x + lado * 0.6
        while a + lado < x + ancho - lado * 0.4:
            if azar.random() < ventanas:
                prendida = azar.random() < 0.38
                c.forma([(a, y), (a + lado, y), (a + lado, y + lado * 1.35), (a, y + lado * 1.35)], foco if prendida else hueco)
                if lado > 18:
                    c.linea([(a + lado / 2, y), (a + lado / 2, y + lado * 1.35)], 2.5, tono(foco, hueco, 0.6) if prendida else frente)
                    c.forma([(a - 3, y + lado * 1.35), (a + lado + 3, y + lado * 1.35), (a + lado + 3, y + lado * 1.5), (a - 3, y + lado * 1.5)], tono(frente, luz, 0.4))
            a += lado * 1.75
        y += lado * 2.5


def torre(c, x, base, ancho, alto, tonos):
    """Torre de iglesia: cuerpo, campanario con arcos y aguja."""
    frente, luz, hueco, _ = tonos
    a = ancho / 2
    for y0, y1, r in ((0, 0.5, 1.0), (0.5, 0.72, 0.82)):
        c.forma([(x - a * r, base - alto * y1), (x + a * r, base - alto * y1), (x + a * r, base - alto * y0), (x - a * r, base - alto * y0)], frente)
        c.forma([(x - a * r, base - alto * y1), (x - a * r * 0.45, base - alto * y1), (x - a * r * 0.45, base - alto * y0), (x - a * r, base - alto * y0)], luz)
        c.forma([(x - a * r * 1.15, base - alto * y1 - 4), (x + a * r * 1.15, base - alto * y1 - 4), (x + a * r * 1.15, base - alto * y1 + 5), (x - a * r * 1.15, base - alto * y1 + 5)], tono(luz, frente, 0.25))
    for k in (-0.3, 0.34):
        y = base - alto * 0.54
        c.forma([(x + a * k - a * 0.17, y)] + [(x + a * k + a * 0.17 * math.cos(q), y - alto * 0.1 - a * 0.17 * math.sin(q)) for q in (math.pi, 2.4, 1.57, 0.8, 0)] + [(x + a * k + a * 0.17, y)], hueco)
    c.forma([(x - a * 0.8, base - alto * 0.72), (x, base - alto), (x + a * 0.8, base - alto * 0.72)], tono(frente, "#b0703c", 0.45))
    c.forma([(x - a * 0.8, base - alto * 0.72), (x, base - alto), (x - a * 0.2, base - alto * 0.72)], tono(luz, "#ffb35a", 0.4))
    c.linea([(x, base - alto - 20), (x, base - alto + 4)], 3, hueco).linea([(x - 6, base - alto - 13), (x + 6, base - alto - 13)], 3, hueco)


def tinaco(c, x, y, r, tonos):
    """Tanque de agua con costillas, en sombra y con la orilla del sol."""
    frente, luz, hueco, _ = tonos
    oscuro = tono(hueco, "#1c1626", 0.5)
    h = r * 2.1
    # Base maciza: un hueco cerrado saldría negro, sin el fondo de atrás.
    c.forma([(x - r * 0.75, y - 2), (x + r * 0.75, y - 2), (x + r * 0.75, y + r * 0.6), (x - r * 0.75, y + r * 0.6)], frente)
    c.forma([(x - r, y), (x - r, y - h * 0.72)] + [(x + r * math.cos(q), y - h * 0.72 - r * 0.5 * math.sin(q)) for q in [math.pi * (1 - k / 10) for k in range(11)]] + [(x + r, y)], oscuro)
    c.forma([(x - r, y), (x - r, y - h * 0.72), (x - r * 0.7, y - h * 0.86), (x - r * 0.72, y)], luz)
    for k in range(4):
        c.linea([(x - r, y - h * (0.12 + 0.18 * k)), (x + r, y - h * (0.12 + 0.18 * k))], max(2, r * 0.07), tono(oscuro, frente, 0.6))
    c.forma([(x - r * 0.3, y - h * 0.94), (x + r * 0.3, y - h * 0.94), (x + r * 0.3, y - h * 1.03), (x - r * 0.3, y - h * 1.03)], oscuro)


def antena(c, x, y, alto, color):
    c.linea([(x, y), (x, y - alto)], 4, color)
    for k in range(4):
        l = 30 - 5 * k
        c.linea([(x - l, y - alto * (0.6 + 0.12 * k)), (x + l, y - alto * (0.6 + 0.12 * k) - 5)], 3, color)


def fondo():
    m = Motivo(ANCHO, ALTO, DURACION, escala=1.95)
    cielo(m)
    sierra(m, "sierra lejana", -760, 735, 170, 230, 5, "#b06a86", "#ffb37c")
    sierra(m, "sierra cercana", -640, 800, 130, 300, 9, "#80527f", "#e88a6c")

    azar = random.Random(4)
    # Ciudad lejana, comida por la bruma
    t = ("#7a4d7c", "#f0a070", "#5c3c6c", "#ffe19a")
    c = m.pieza("ciudad lejana", profundidad=-500, perfil="lamina", radio=4)
    c.forma([(4, 835), (ANCHO - 4, 835), (ANCHO - 4, ALTO - 4), (4, ALTO - 4)], t[0])
    x = 30
    while x < ANCHO - 150:
        w = azar.uniform(46, 120)
        casa(c, x, azar.uniform(745, 835), w, 960, t, azar, 0.4)
        x += w * azar.uniform(0.8, 1.25)

    # Templo: cúpula y dos torres
    t = ("#6b406c", "#ffb070", "#3d2850", "#ffe19a")
    c = m.pieza("templo", profundidad=-400, perfil="lamina", radio=4)
    c.forma([(690, 800), (1060, 800), (1060, 1120), (690, 1120)], t[0])
    c.forma([(690, 800), (735, 800), (735, 1120), (690, 1120)], t[1])
    cupula = [(962 + 92 * math.cos(q), 790 - 100 * math.sin(q)) for q in [math.pi * (1 - k / 24) for k in range(25)]] + [(1054, 806), (870, 806)]
    c.forma(cupula, "#8c4a58")
    c.forma([p for p in cupula if p[0] < 925] + [(925, 806), (870, 806)], "#ffb468")
    for k in (-0.5, 0, 0.5):
        trazo(c, [(962 + 92 * k, 788), (962 + 80 * k, 735), (962, 692)], 5, "#5d3350")
    c.forma([(944, 700), (980, 700), (980, 662), (962, 640), (944, 662)], t[0]).forma([(944, 700), (955, 700), (955, 648), (944, 662)], t[1])
    c.linea([(962, 618), (962, 642)], 4, t[2])
    for tx in (725, 832):
        torre(c, tx, 830, 72, 290, t)

    # Ciudad media: azoteas con tinacos, antenas y ropa tendida
    t = ("#523560", "#f29a62", "#33234a", "#ffd987")
    c = m.pieza("ciudad media", profundidad=-250, perfil="lamina", radio=4)
    c.forma([(4, 985), (ANCHO - 4, 985), (ANCHO - 4, ALTO - 4), (4, ALTO - 4)], t[0])
    for x, y, w in [(30, 905, 190), (250, 950, 150), (420, 915, 210), (640, 965, 180), (1120, 900, 230), (1370, 940, 180),
                    (1560, 890, 220), (1800, 930, 170), (1985, 880, 230), (2230, 925, 150)]:
        casa(c, x, y, w, 1200, t, azar, 0.6)
    for x, y, r in [(90, 895, 27), (505, 905, 30), (1195, 890, 30), (1262, 890, 26), (1640, 880, 29), (2070, 870, 32), (2290, 915, 24)]:
        tinaco(c, x, y - r * 0.5, r, t)
    for x, y, a in [(180, 900, 110), (590, 912, 90), (1330, 896, 120), (1880, 925, 100), (2190, 876, 120)]:
        antena(c, x, y, a, t[2])

    # Panadería: la chimenea de ladrillo
    c = m.pieza("panaderia", profundidad=-120, perfil="lamina", radio=5)
    t = ("#473055", "#f7a45f", "#2a1c3d", "#ffd27a")
    casa(c, 850, 985, 330, 1345, t, azar, 0.0, 0.2)
    for k in range(3):
        x = 885 + 98 * k
        c.forma(bloque(x, 1050, x + 66, 1165, 14), "#ffc766").linea([(x + 33, 1050), (x + 33, 1165)], 4, "#7d4436").linea([(x, 1105), (x + 66, 1105)], 4, "#7d4436")
        c.forma([(x - 12, 1032), (x + 78, 1032), (x + 88, 1060), (x - 22, 1060)], "#a5484c" if k % 2 == 0 else "#c9694f")
    c.forma([(1030, 985), (1106, 985), (1096, 760), (1040, 760)], "#6d3c4e")
    c.forma([(1030, 985), (1052, 985), (1057, 760), (1040, 760)], "#ff9f5c")
    for k in range(17):
        y = 775 + 12.5 * k
        c.linea([(1036, y), (1101, y)], 2, "#4b2a42")
        for j in range(4):
            a = 1044 + 15 * j + (7 if k % 2 else 0)
            c.linea([(a, y), (a, y + 12)], 2, "#4b2a42")
    c.forma([(1030, 762), (1106, 762), (1110, 742), (1026, 742)], "#83495a").forma([(1030, 762), (1052, 762), (1050, 742), (1026, 742)], "#ffbe78")

    # Azotea vecina, ya cerca: ropa tendida y tinaco grande
    t = ("#3a2848", "#e98b58", "#241831", "#ffd27a")
    c = m.pieza("azotea vecina", profundidad=60, perfil="lamina", radio=6)
    casa(c, 30, 1120, 560, ALTO - 4, t, azar, 0.5, 0.0)
    casa(c, 1290, 1100, 1060, ALTO - 4, t, azar, 0.4, 0.04)
    tinaco(c, 150, 1092, 52, t)
    for x in (265, 560):
        c.linea([(x, 1120), (x, 955)], 8, t[2])
    cuerda = [(265 + 295 * k / 20, 965 + 70 * (k / 20) * (1 - k / 20)) for k in range(21)]
    c.linea(cuerda, 4, t[2])
    for k, (u, w, h, color) in enumerate([(0.08, 52, 95, "#d8c3c4"), (0.3, 64, 80, "#a5484c"), (0.55, 46, 100, "#e9b36a"), (0.75, 58, 84, "#5a7c8c")]):
        x, y = 265 + 295 * u, 965 + 70 * u * (1 - u)
        tela = [(x, y), (x + w, y + 3), (x + w + 5, y + h), (x + w * 0.5, y + h - 7), (x - 4, y + h + 4)]
        c.forma(tela, tono(color, t[0], 0.35))
        c.forma([tela[0], (x + w * 0.3, y), (x + w * 0.22, y + h - 3), tela[-1]], tono(color, "#ffc07a", 0.45))
        trazo(c, [(x + w * 0.6, y + 6), (x + w * 0.66, y + h * 0.5), (x + w * 0.6, y + h - 8)], 6, tono(color, t[0], 0.7))
    tinaco(c, 2140, 1072, 60, t)

    m.volumen = dict(luz_azimut=-50, luz_altura=20, bandas=0, brillo=False, borde=False, contorno=0, sombra="#7a6a9c", tinta=TINTA,
                     acabado="pintado", pinceladas=0.8)
    m.anima("giro", (0, 2.2), (1, -2.2))
    m.anima("escala", (0, 1.95), (1, 2.02))
    return m


# --- Primer plano --------------------------------------------------------------------

def hoja(c, base, angulo, largo, ancho, tonos):
    """Penca de maguey: gruesa abajo, en punta, con el filo claro."""
    oscuro, medio, claro = tonos
    a = math.radians(angulo)
    caida = 0.25 * math.copysign(1, math.cos(a)) * abs(math.cos(a))
    pts = [(base[0] + math.cos(a + caida * u) * largo * u, base[1] - math.sin(a + caida * u * -1.2) * largo * u) for u in (0, 0.3, 0.65, 1)]
    perfil = lambda t: min(1, 0.62 + 1.6 * t) * (1 - t ** 2.2)
    trazo(c, pts, ancho + 5, oscuro, perfil)
    trazo(c, pts, ancho, medio, perfil)
    trazo(c, [(x - ancho * 0.2, y - 3) for x, y in pts], ancho * 0.35, claro, perfil)


def primer_plano():
    m = Motivo(ANCHO, 900, DURACION, escala=1.98)
    azar = random.Random(12)
    muro, claro, oscuro = "#b96d55", "#eaa478", "#6b3a45"

    # Maguey a la izquierda
    c = m.pieza("maguey atras", profundidad=-30, perfil="lamina", radio=7)
    tonos = ("#1f3d42", "#3f7067", "#86b394")
    for ang in (168, 146, 122, 100, 76, 52, 30, 12):
        hoja(c, (330, 560), ang, azar.uniform(270, 330), 58, tonos)
    c = m.pieza("maguey", profundidad=20, perfil="lamina", radio=9)
    for ang in (156, 133, 108, 84, 62, 40, 22):
        hoja(c, (330, 590), ang, azar.uniform(215, 265), 66, ("#24474a", "#4f8578", "#a3c9a0"))

    # Pretil: aplanado viejo con remate de barro
    c = m.pieza("pretil", profundidad=0, perfil="bisel", radio=16)
    c.forma([(4, 690), (ANCHO - 4, 690), (ANCHO - 4, 896), (4, 896)], muro)
    for _ in range(70):
        x, y = azar.uniform(30, 2370), azar.uniform(735, 880)
        r = azar.uniform(14, 60)
        c.forma([(x + r * 1.6 * math.cos(q) * azar.uniform(0.7, 1.1), min(892, y + r * 0.5 * math.sin(q))) for q in [k * 0.63 for k in range(10)]], tono(muro, azar.choice([claro, oscuro]), azar.uniform(0.08, 0.3)))
    for x in (700, 1180, 1890):  # grietas
        p = [(x, 728)]
        while p[-1][1] < 880:
            p.append((p[-1][0] + azar.uniform(-22, 26), p[-1][1] + azar.uniform(14, 30)))
        c.linea(p, 4, oscuro, afinar=True)
    c = m.pieza("remate", profundidad=34, perfil="bisel", radio=18)
    c.forma([(4, 660), (ANCHO - 4, 660), (ANCHO - 4, 725), (4, 725)], "#c9744f")
    x = 4
    while x < ANCHO - 10:
        w = azar.uniform(128, 150)
        c.forma([(x + 3, 664), (min(x + w, ANCHO - 6), 664), (min(x + w, ANCHO - 6), 722), (x + 3, 722)], tono("#c9744f", azar.choice(["#e39a6a", "#9c4f40"]), azar.uniform(0, 0.45)))
        c.linea([(min(x + w, ANCHO - 6), 662), (min(x + w, ANCHO - 6), 723)], 5, "#7a3d3a")
        x += w

    def maceta(nombre, x, y, r, h, color, z):
        c = m.pieza(nombre, profundidad=z, grosor=0.8)
        c.forma(suave([(x - r, y - h), (x + r, y - h), (x + r * 0.93, y - h * 0.5), (x + r * 0.7, y), (x - r * 0.7, y), (x - r * 0.93, y - h * 0.5)], 8), color)
        c.forma(bloque(x - r * 1.14, y - h * 1.1, x + r * 1.14, y - h * 0.82, 12), tono(color, "#ffffff", 0.12))
        for k in range(9):
            a = x - r * 0.8 + r * 1.6 * k / 8
            c.forma([(a - 9, y - h * 0.45), (a, y - h * 0.6), (a + 9, y - h * 0.45), (a, y - h * 0.3)], "#f1d9b0")
        c.linea([(x - r * 0.9, y - h * 0.68), (x + r * 0.9, y - h * 0.68)], 5, "#f1d9b0")
        return c

    maceta("maceta", 330, 694, 112, 150, "#8e3f3d", 70)

    # Jarrito de barro
    x, y = 790, 694
    c = m.pieza("asa", profundidad=70, grosor=0.8)
    c.linea(suave([(x + 70, y - 128), (x + 122, y - 120), (x + 126, y - 72), (x + 66, y - 42)], cerrada=False), 22, "#a14e36")
    c = m.pieza("jarrito", profundidad=84, grosor=0.9)
    c.forma(suave([(x - 70, y - 168), (x + 70, y - 168), (x + 66, y - 140), (x + 88, y - 82), (x + 66, y - 12), (x, y), (x - 66, y - 12), (x - 88, y - 82), (x - 66, y - 140)], 10), "#b9583a")
    c.forma(elipse(x, y - 164, 68, 17), "#e08a5c").forma(elipse(x, y - 162, 57, 12), "#4a2119").forma(elipse(x, y - 159, 50, 8), "#6e3420")
    for k in range(9):
        a = math.pi * k / 8
        px = x - 78 * math.cos(a)
        c.forma(elipse(px, y - 82, 3 + 7 * math.sin(a), 11), "#f3dcae")
        c.forma(elipse(px, y - 82, 1 + 3 * math.sin(a), 5), "#34606a")
    for dy in (-106, -58):
        c.linea(suave([(x - 80, y + dy - 4), (x, y + dy + 6), (x + 80, y + dy - 4)], cerrada=False), 5, "#f3dcae")
    c.linea(suave([(x - 62, y - 138), (x, y - 128), (x + 62, y - 138)], cerrada=False), 4, "#34606a")

    # Del tamaño del que ella tiene en las manos.
    for nombre, c in m.capas:
        if nombre in ("asa", "jarrito"):
            k, (ox, oy) = 1 / 1.28, (790 * SS, 694 * SS)
            c.im = c.im.transform(c.im.size, Image.AFFINE, (k, 0, ox * (1 - k), 0, k, oy * (1 - k)), Image.BICUBIC)

    # Helecho que cuelga a la derecha
    maceta("maceta azul", 2120, 694, 128, 165, "#2f5f72", 70)
    c = m.pieza("helecho", profundidad=120, perfil="lamina", radio=5)
    for k in range(11):
        a = math.radians(184 - 188 * k / 10)
        l = azar.uniform(230, 320)
        verde = tono("#2f6a4f", "#8fb35c", azar.uniform(0, 0.8))
        p = [(2120 + math.cos(a) * l * u, 536 - math.sin(a) * l * u * 0.95 + 190 * u * u) for u in (0, 0.25, 0.5, 0.75, 1)]
        p = suave(p, 5, cerrada=False)
        trazo(c, p[::5], 8, "#2b4a35", lambda t: 1 - 0.6 * t, pasos=8)
        for i in range(2, len(p) - 1):
            (x0, y0), (x1, y1) = p[i - 1], p[i + 1]
            d = math.atan2(y1 - y0, x1 - x0)
            h = 34 * math.sin(math.pi * min(1, (i / len(p)) * 0.8 + 0.2)) ** 0.7
            for lado in (-1, 1):
                fin = d + lado * 1.15
                trazo(c, [p[i], (p[i][0] + math.cos(fin) * h * 0.5, p[i][1] + math.sin(fin) * h * 0.5), (p[i][0] + math.cos(fin) * h, p[i][1] + math.sin(fin) * h + 4)], 9, verde, pasos=4)

    m.volumen = dict(luz_azimut=-48, luz_altura=24, bandas=3, sombra="#6a5490", tinta=TINTA, contorno=2.0, acabado="pintado", pinceladas=0.6,
                     color_luz="#ffd9a6")
    m.anima("giro", (0, 3.0), (1, -3.0))
    m.anima("escala", (0, 1.98), (1, 2.12))
    return m


# --- Armado --------------------------------------------------------------------------

def capa_volumen(m, ident, ora, assets, **parametros):
    """Guarda el dibujo de un motivo en `ora` y devuelve su capa `volumen`. Si otra toma ya
    lo guardó, usa sus assets: tiene que ser el mismo dibujo."""
    piezas, solida = [], None
    m.caja = caja_de(m)
    ruta = Path(os.path.relpath(ora, SALIDA)).as_posix()
    ya = {a["capa"]: a for a in assets if a["ruta"] == ruta}
    capas = recortar(m)
    if not ya:
        escribir_ora(ora, m, capas)
    for nombre, origen, png in capas:
        detalle = nombre.startswith("detalle ")
        en_ora = nombre.replace(" ", "-")  # el id que le da `ora::ids`
        corto = en_ora.removeprefix("detalle-") if detalle else en_ora
        suma = "sha256:" + hashlib.sha256(png).hexdigest()
        if ya:
            asset = ya[en_ora]
            assert asset["hash"] == suma, f"{ident}: «{nombre}» no es el dibujo que ya está en {ruta}"
        else:
            asset = dict(id=f"{ident}-{corto}", ruta=ruta, capa=en_ora, hash=suma)
            assets.append(asset)
        q = dict(id=corto, fuente=asset["id"], origen=origen, **m.piezas.get(corto, {}))
        if detalle:
            q.update(detalle=True, padre=solida)
        else:
            solida = corto
        piezas.append(q)
    return capa(ident, "volumen", m.pistas, {"escala": m.escala, "colores_originales": True, **parametros}, volumen={**dict(grosor=1.0, brillo=True, borde=True), **m.volumen, "piezas": piezas})


def capa(ident, tipo, pistas, parametros, **bloque_):
    base = dict(muestras=1024, terminos=1024, avance=1.0, grosor=4.0, color="#f2ead8", epiciclos=False, color_epiciclos="#8f88b880")
    return dict(id=ident, tipo=tipo, parametros={**base, **parametros}, **bloque_, pistas=pistas)


def caja_de(m, y_tope=None):
    """Caja de las piezas de un motivo en su lienzo."""
    cajas = [c.im.getbbox() for n, c in m.capas if not n.startswith("detalle ")]
    x0, y0, x1, y1 = (f(q[k] for q in cajas) / SS for k, f in enumerate((min, min, max, max)))
    return x0, y0, x1, min(y1, y_tope or y1)


def seguir(m, punto, z, centro_z, x=0.0, y=None, grupo=None, cada=0.5):
    """Pistas x, y de algo pegado al `punto` de un motivo que gira y crece (la misma
    cuenta que la cámara del núcleo). `grupo`: la pieza que lo lleva, si se mueve."""
    x0, y0, x1, y1 = m.caja
    lado = max(x1 - x0, y1 - y0)
    xs, ys = [], []
    for k in range(round(DURACION / cada) + 1):
        t = k * cada
        v = lambda p, pieza=None: valor(m.pistas, p, t, pieza)
        px, py, pz = punto[0], punto[1], z
        if grupo:
            cx, cy = m.piezas[grupo]["pivote"]
            i = math.radians(v("inclinacion", grupo))
            py, pz = cy + (py - cy) * math.cos(i), z + (py - cy) * math.sin(i)
            px, py = px + v("mueve_x", grupo), py + v("mueve_y", grupo)
        g, e = math.radians(v("giro")), v("escala") * 1080 / lado
        sx = ((px - (x0 + x1) / 2) * math.cos(g) + (pz - centro_z) * math.sin(g)) * e
        xs.append((t, round(x + sx / 1920, 5)))
        ys.append((t, round((v("y") if y is None else y) + (py - (y0 + y1) / 2) * e / 1080, 5)))
    return [pista("x", *xs, curva="lineal"), pista("y", *ys, curva="lineal")]


def humo(ident, pistas, escala, color, sombra, **h):
    base = dict(ritmo=7.0, vida=6.0, radio=0.04, crecimiento=4.0, ancho=0.02, viento=0.2, turbulencia=0.12, suavidad=0.35, opacidad=0.9, cadencia=12,
                luz_azimut=-60, luz_altura=-10, sombra=sombra, semilla=0)
    return capa(ident, "humo", pistas, dict(escala=escala, color=color), humo={**base, **h})


def personaje():
    """Mira la ciudad, baja la vista al jarrito, da un sorbo, voltea a ver a quien mira y
    le habla. Cada cosa empieza por los ojos; la cabeza los sigue y el cuerpo, después."""
    m = retrato(parpadea=True, actua=True, alto=1800)
    manos_con_jarrito(m, Z_JARRITO)
    m.piezas["cabello-atras"]["padre"] = "cabeza"
    m.volumen.update(luz_azimut=-36, luz_altura=20, sombra="#65528f", color_luz="#ffd3a0", pinceladas=0.9)
    # Del tamaño y en el lugar de siempre, aunque ahora los brazos alarguen la caja.
    m.caja = caja_de(m)
    antes = caja_de(m, 1500)
    crece = (m.caja[3] - m.caja[1]) / (antes[3] - antes[1])
    baja = (m.caja[3] - antes[3]) / 2 / (antes[3] - antes[1])
    m.pistas = [
        pista("giro", (0, -13), (2.8, -12), (4.6, -6), (7.4, -2), (DURACION, -1)),
        pista("escala", (0, 0.93 * crece), (DURACION, 0.99 * crece)),
        pista("y", (0, 0.07 + 0.93 * baja), (DURACION, 0.07 + 0.99 * baja)),
        pista("giro", (0, -15), (2.4, -14), (3.4, -4), (6.1, -3), (7.1, 5), (9.5, 4), (10.0, 0), (10.8, 4), (DURACION, 3), pieza="cabeza"),
        pista("rotacion", (0, -2.5), (2.4, -2), (3.4, 0.5), (6.1, 0.5), (7.1, 3), (8.6, 1), (9.4, -2), (10.8, 3.5), (DURACION, 3), pieza="cabeza"),
        pista("inclinacion", (0, 3), (2.4, 3), (3.5, -7), (4.5, -3), (5.1, -3), (6.1, -6), (7.1, 1), (9.5, 0), (10.0, -3), (10.8, 1), (DURACION, 1), pieza="cabeza"),
        # El jarrito sube hasta la boca, se empina y baja a medio camino.
        pista("mueve_y", (0, -52), (1.3, -56), (2.7, -50), (4.25, SORBO[1]), (5.15, SORBO[1]), (6.4, -72), (9.0, -66), (DURACION, -70), pieza="jarrito"),
        pista("mueve_x", (0, 0), (2.7, 0), (4.25, SORBO[0]), (5.15, SORBO[0]), (6.4, 0), pieza="jarrito"),
        pista("inclinacion", (0, 0), (3.9, 0), (4.6, 20), (5.0, 20), (5.6, 0), pieza="jarrito"),
        pista("mueve_y", (0, 0), (3.9, 0), (4.4, -6), (5.2, -5), (5.8, 0), (7.2, 0), (7.5, -9), (8.4, -3), (9.0, -3), (9.3, -8), (10.4, -2), pieza="cejas"),
    ]
    m.piezas["iris"] = dict(recorte="ojos")
    m.pistas += mirada((0, -20, -2), (0.8, -15, 0), (1.7, -21, -2), (2.45, -3, 10), (6.2, 12, -4), (6.45, -2, 0, 0.6),
                       (9.5, -22, 8), (10.15, 2, 1), (10.4, -2, 0, 0.4))
    # Un brazo no se estira: la manga gira sobre la muñeca para que el codo se quede.
    for lado, s in (("izquierda", 1), ("derecha", -1)):
        claves = []
        for k in range(int(DURACION * 4) + 1):
            sube = -valor(m.pistas, "mueve_y", k / 4, "jarrito")
            claves.append((k / 4, round(s * math.degrees(math.atan2(90, 320 + sube) - math.atan2(90, 320)), 3)))
        m.pistas.append(pista("rotacion", *claves, pieza=f"manga-{lado}", curva="lineal"))
    # Los dedos se acomodan un poco al levantar el jarrito y tamborilean al hablar.
    for k, dedo in enumerate(("indice", "medio", "anular", "menique")):
        for lado, s in (("izquierda", 1), ("derecha", -1)):
            claves = [(0, 0), (2.5 + 0.08 * k, 0), (2.8 + 0.08 * k, -4 * s), (3.2 + 0.08 * k, 0)]
            if lado == "derecha":
                claves += [(8.7 + 0.1 * (3 - k), 0), (8.82 + 0.1 * (3 - k), -9 * s), (8.95 + 0.1 * (3 - k), 0)]
            m.pistas.append(pista("rotacion", *claves, pieza=f"{dedo}-{lado}"))
    # El aire mueve el cabello, cada lado a su paso.
    for pieza, fase, amplitud in (("cabello-izquierdo", 0.0, 1.5), ("cabello-derecho", 0.7, 1.8), ("flequillo", 0.3, 0.9), ("cabello-atras", 1.1, 1.2)):
        claves = [(k, round(amplitud * math.sin(1.9 * k + fase) + 0.4 * amplitud * math.sin(3.7 * k + 2 * fase), 3)) for k in range(int(DURACION) + 1)]
        m.piezas[pieza]["pivote"] = [745, 350]
        m.pistas.append(pista("rotacion", *claves, pieza=pieza))
    m.pistas += sustituir(("parpado-medio", "parpado-cerrado"),
                          parpadeo((1.25, 2.4, 6.15, 8.1, 9.45, 11.0), bajos=((2.6, 4.3), (5.15, 5.9)), cerrados=((4.3, 5.15),)), DURACION)
    frases = [habla(*f) for f in FRASES]

    def boca(t):
        for (_, inicio, dura), frase in zip(FRASES, frases):
            if inicio <= t < inicio + dura:
                return frase(t)
        return "boca-u" if 3.7 <= t < 4.4 else "boca-sonrisa" if 6.5 <= t < 7.2 or t >= 10.4 else None
    m.pistas += sustituir([f"boca-{b}" for b in ("sonrisa", "n", "a", "e", "o", "u")], boca, DURACION)
    return m


def main():
    assets = []
    f, p, g = fondo(), personaje(), primer_plano()
    # El plano medio de la caja de cada motivo, de la pieza más honda a la más cercana.
    cf, cg, cp = -420, 55, 120
    capa_fondo = capa_volumen(f, "fondo", AQUI / "azotea-fondo.ora", assets)
    capa_frente = capa_volumen(g, "primer-plano", AQUI / "azotea-primer-plano.ora", assets, y=Y_FRENTE)
    capas = [
        capa_fondo,
        humo("humo-lejano-1", seguir(f, (1290, 800), -500, cf), 0.22, "#ffbe8cd0", "#8a5a86", vida=9.0, ritmo=4.0, viento=-0.5, radio=0.05, semilla=5),
        humo("humo-lejano-2", seguir(f, (330, 790), -500, cf), 0.2, "#ffd09ad0", "#9a6080", vida=9.0, ritmo=4.0, viento=-0.45, radio=0.05, semilla=9),
        humo("humo-panaderia", seguir(f, (1068, 752), -120, cf), 0.62, "#ffc893", "#6d4a7c", vida=8.0, ritmo=3.2, viento=-0.5, radio=0.05,
             crecimiento=3.8, turbulencia=0.2, ancho=0.05, luz_altura=12, luz_azimut=-50, suavidad=0.22, semilla=2),
        capa_volumen(p, "personaje", AQUI / "azotea-personaje.ora", assets, x=X_PERSONAJE),
        capa_frente,
    ]
    for k, (dx, semilla) in enumerate(((-22, 3), (20, 8))):
        capas.append(humo(f"vapor-{k + 1}", seguir(g, (790 + dx * 1.28, 694 - 158 * 1.28), 84, cg, y=Y_FRENTE), 0.42, "#fff0dca0", "#b79bbd", vida=4.0, ritmo=60.0, viento=-0.08,
                          radio=0.014, crecimiento=3.2, ancho=0.0, turbulencia=0.17, suavidad=0.8, opacidad=0.7, semilla=semilla))
    for k, (dx, semilla) in enumerate(((-30, 4), (34, 11))):
        pistas = seguir(p, (700 + dx, 1138), Z_JARRITO, cp, x=X_PERSONAJE, grupo="jarrito", cada=0.25)
        # Corto, para que muera bajo la barbilla; al beber, apagado. Delante de la cara estorba.
        pistas.append(pista("color", *[(t, f"#fff0dc{a}") for t, a in ((0, "90"), (3.2, "90"), (4.2, "14"), (5.6, "14"), (7.0, "78"))]))
        capas.append(humo(f"vapor-manos-{k + 1}", pistas, 0.17, "#fff0dc90", "#b79bbd",
                          vida=2.0, ritmo=90.0, viento=-0.3, radio=0.034, crecimiento=2.6, ancho=0.0, turbulencia=0.2, suavidad=0.8, opacidad=0.5, semilla=semilla))
    proyecto = dict(version=9, fps=24, resolucion=[1920, 1080], semilla=7, fondo="#25264f", assets=assets,
                    escenas=[dict(id="azotea", nombre="Azotea al atardecer", tomas=[dict(id="azotea-1", duracion=DURACION, capas=capas)])])
    (SALIDA / "azotea.zoo.json").write_text(json.dumps(proyecto, indent=2, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(assets)} piezas")


if __name__ == "__main__":
    main()
