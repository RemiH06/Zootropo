"""Retrato original hecho por código, con el detalle que la galería no tiene: mechones
uno por uno, párpados, planos de la cara pintados y bordado. Prueba del acabado pintado.

    python muestras/galeria/retrato.py
"""
import math
import random

from PIL import Image, ImageChops, ImageDraw, ImageFilter

from dibujar import SS, Motivo, elipse, escribir, espejo, suave

EJE = 700


def rgb(c):
    return tuple(int(c[i:i + 2], 16) for i in (1, 3, 5))


def mezcla(a, b, t):
    a, b = (rgb(c) if isinstance(c, str) else c for c in (a, b))
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


def veladura(capa, puntos, color, fuerza, radio):
    """Mancha difusa que no se sale de lo ya pintado en la capa."""
    m = Image.new("L", capa.im.size, 0)
    ImageDraw.Draw(m).polygon([(x * SS, y * SS) for x, y in puntos], fill=round(255 * fuerza))
    m = m.filter(ImageFilter.GaussianBlur(radio * SS))
    alfa = capa.im.getchannel("A")
    tinta = Image.new("RGBA", capa.im.size, rgb(color) + (255,))
    capa.im.paste(tinta, (0, 0), ImageChops.multiply(m, alfa))
    capa.im.putalpha(alfa)


def parche(capa, piel, mascara):
    """La piel limpia con la orilla difusa. Se copia entera y la máscara va en el alfa:
    mezclada con una capa vacía, la orilla saldría gris."""
    capa.im.paste(piel, (0, 0))
    capa.im.putalpha(ImageChops.multiply(mascara, piel.getchannel("A")))


def sin_salirse(capa, dibujar):
    """Lo que pinte `dibujar` solo se queda donde la capa ya tenía pintura."""
    alfa = capa.im.getchannel("A")
    dibujar()
    capa.im.putalpha(alfa)


def trazo(capa, puntos, grueso, color, perfil=lambda t: math.sin(math.pi * t) ** 0.6, pasos=14):
    """Línea con cuerpo: el ancho sigue `perfil` (por omisión, fina en las dos puntas)."""
    p = suave(puntos, pasos, cerrada=False)
    izq, der = [], []
    for i, (x, y) in enumerate(p):
        a, b = p[max(i - 1, 0)], p[min(i + 1, len(p) - 1)]
        dx, dy = b[0] - a[0], b[1] - a[1]
        l = math.hypot(dx, dy) or 1
        r = grueso / 2 * max(perfil(i / (len(p) - 1)), 0.02)
        izq.append((x - dy / l * r, y + dx / l * r))
        der.append((x + dy / l * r, y - dx / l * r))
    capa.forma(izq + der[::-1], color)


def mechon(capa, puntos, ancho, tonos, azar, hebras=9):
    """Un mechón con cuerpo que acaba en punta, y sus hebras encima."""
    oscuro, medio, claro = tonos
    def cuerpo(t):
        return min(1, 0.45 + 2.2 * t) * (1 - t ** 2.6)
    trazo(capa, puntos, ancho + 5, oscuro, cuerpo)
    trazo(capa, puntos, ancho, mezcla(medio, oscuro, azar.uniform(0, 0.45)), cuerpo)
    p = suave(puntos, 12, cerrada=False)
    for _ in range(hebras):
        lado = azar.uniform(-0.42, 0.42)
        a, b = sorted((azar.uniform(0, 0.55), azar.uniform(0.45, 0.97)))
        q = []
        for i in range(int(a * (len(p) - 1)), int(b * (len(p) - 1)) + 1, 6):
            x0, y0 = p[max(i - 1, 0)]
            x1, y1 = p[min(i + 1, len(p) - 1)]
            l = math.hypot(x1 - x0, y1 - y0) or 1
            r = lado * ancho * cuerpo(i / (len(p) - 1))
            q.append((p[i][0] - (y1 - y0) / l * r, p[i][1] + (x1 - x0) / l * r))
        if len(q) > 2:
            tono = mezcla(medio, claro, azar.uniform(0.25, 1)) if azar.random() < 0.55 else mezcla(medio, oscuro, azar.uniform(0.4, 1))
            trazo(capa, q, azar.uniform(1.6, 4.5), tono, pasos=6)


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


def parpado(m, nombre, piel, linea, pestanas, tinta):
    """Detalle que tapa los dos ojos con la piel de antes de dibujarlos (`piel`) hasta la
    `linea` del párpado. Se prende y apaga con una pista `visible`."""
    c = m.detalle(nombre)

    def p(l, dx, dy):
        return (EJE + l * dx, 692 + dy)
    mascara = Image.new("L", c.im.size, 0)
    tapa = [(38, 12), (62, -26), (96, -40), (130, -42), (176, -30), (212, -34), (206, 2), (184, 8)] + linea[::-1]
    for l in (-1, 1):
        ImageDraw.Draw(mascara).polygon([(x * SS, y * SS) for x, y in (p(l, *q) for q in tapa)], fill=255)
    parche(c, piel, mascara.filter(ImageFilter.GaussianBlur(2.5 * SS)))
    for l in (-1, 1):
        def p(dx, dy, l=l):
            return (EJE + l * dx, 692 + dy)
        # Luz sobre el globo del ojo, pliegue, orilla y pestañas.
        veladura(c, elipse(*p(106, linea[2][1] - 18), 34, 9), "#f3c8a4", 0.45, 6)
        trazo(c, [p(62, -14), p(92, -27), p(126, -30), p(160, -20), p(184, -6)], 4, "#8d4a40")
        trazo(c, [p(*q) for q in linea], 11, tinta, lambda t: 0.3 + 0.85 * t * (1.15 - t) * 2)
        for k in range(8):
            t = k / 7
            x, y = linea[2][0] + (linea[-1][0] - linea[2][0]) * t, linea[2][1] + (linea[-1][1] - linea[2][1]) * t ** 1.6
            trazo(c, [p(x, y), p(x + 8, y + pestanas * 0.6), p(x + 17 + 5 * t, y + pestanas)], 4, tinta, lambda t: 1 - t, pasos=5)


def recortado(capa, color, puntos, mascara):
    """Pinta la forma solo donde `mascara` (imagen L) lo deja."""
    m = Image.new("L", capa.im.size, 0)
    ImageDraw.Draw(m).polygon([(x * SS, y * SS) for x, y in puntos], fill=255)
    capa.im.paste(Image.new("RGBA", capa.im.size, rgb(color) + (255,)), (0, 0), ImageChops.multiply(m, mascara))


def boca(m, nombre, piel, tinta, ancho, abre=0, sonrie=0, dientes=False, lengua=False):
    """Una boca dibujada sobre la piel limpia, para cambiarla por la del rostro con una
    pista `visible`. `ancho`: del centro a la comisura; `abre`: hueco entre los labios."""
    c = m.detalle(nombre)
    mascara = Image.new("L", c.im.size, 0)
    ImageDraw.Draw(mascara).polygon([(x * SS, y * SS) for x, y in elipse(EJE, 903, 92, 36)], fill=255)
    mascara = mascara.filter(ImageFilter.GaussianBlur(5 * SS))
    parche(c, piel, mascara)
    y, a = 901, ancho
    izq, der = (EJE - a, y - 3 - sonrie), (EJE + a, y - 4 - sonrie)
    def curva(hondo, s):  # de comisura a comisura, bajando `hondo` al centro
        return [izq] + [(EJE + a * u, y + 1 + hondo * (1 - abs(u) ** 2.6) - (3 + s) * abs(u) ** 1.7) for u in (-0.85, -0.6, -0.3, 0, 0.3, 0.6, 0.85)] + [der]
    arriba, abajo = curva(-0.34 * abre, sonrie), curva(0.78 * abre, sonrie)
    arriba, abajo = (suave(q, 12, cerrada=False) for q in (arriba, abajo))
    sube = 0.36 * abre
    arco = suave([izq, (EJE - a * 0.46, y - 13 - sube - sonrie * 0.2), (EJE - 11, y - 20 - sube), (EJE, y - 16 - sube), (EJE + 11, y - 20 - sube),
                  (EJE + a * 0.48, y - 13 - sube - sonrie * 0.2), der], 12, cerrada=False)
    grueso = 29 - 0.08 * abre - 0.3 * sonrie
    base = suave(curva(0.78 * abre + grueso, sonrie), 12, cerrada=False)
    c.forma(arco + arriba[::-1], "#a3433f").forma(abajo + base[::-1], "#c96557")
    veladura(c, elipse(EJE - 4, y + 0.78 * abre + grueso * 0.5, a * 0.36, 4.5), "#f5b09a", 0.75, 4)
    if abre:
        hueco = arriba + abajo[::-1]
        dentro = Image.new("L", c.im.size, 0)
        ImageDraw.Draw(dentro).polygon([(x * SS, y * SS) for x, y in hueco], fill=255)
        c.forma(hueco, "#3a141c")
        if lengua:
            recortado(c, "#b1525a", elipse(EJE, y + abre * 0.86, a * 0.6, abre * 0.42), dentro)
        if dientes:
            alto = y - 0.34 * abre + min(11, abre * 0.55)
            recortado(c, "#f3e9de", [(EJE - a * 0.82, y - 60), (EJE + a * 0.82, y - 60), (EJE + a * 0.7, alto - 2), (EJE, alto + 2), (EJE - a * 0.7, alto - 2)], dentro)
        trazo(c, arriba[::6] + [der], 5, tinta)
        trazo(c, abajo[::6] + [der], 3, mezcla("#7c2f30", tinta, 0.4))
    else:
        trazo(c, [(izq[0] - 5, izq[1] - 2)] + arriba[8:-8:8] + [(der[0] + 5, der[1] - 2)], 6, tinta)
    if sonrie:  # el hoyuelo en cada comisura
        for (x, yy), l in ((izq, -1), (der, 1)):
            trazo(c, [(x + l * 5, yy - 9), (x + l * 11, yy - 1), (x + l * 7, yy + 8)], 4, mezcla(rgb("#a8624f"), tinta, 0.3))


def retrato(parpadea=False, actua=False, alto=1500):
    """`actua`: ojos, cejas y bocas en detalles sueltos, para la mirada y el habla."""
    m = Motivo(1400, alto, duracion=6.0, escala=1.02, fondo="#1b1a26")
    azar = random.Random(7)
    piel, rubor, sombra_piel = "#e9b894", "#cf6f5e", "#a8624f"
    tonos = ("#2a1420", "#6d2f35", "#c9744f")
    atras = ("#1c0f1a", "#40202c", "#74393b")
    tinta = "#2a1520"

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
    veladura(c, [(580, 880), (820, 880), (815, 1010), (700, 1070), (585, 1010)], sombra_piel, 0.8, 16)
    veladura(c, [(700, 1120), (640, 1200), (760, 1200)], sombra_piel, 0.55, 10)
    for l in (-1, 1):
        trazo(c, [(700 + l * 88, 960), (700 + l * 60, 1080), (700 + l * 16, 1178)], 9, mezcla(piel, sombra_piel, 0.6))
        trazo(c, [(700 + l * 20, 1186), (700 + l * 80, 1176), (700 + l * 140, 1190)], 8, mezcla(piel, sombra_piel, 0.7))

    abrigo, abrigo_claro, abrigo_osc, oro = "#26444c", "#3f6a6c", "#152a33", "#d9a95a"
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
        veladura(c, suave([(700 + l * 40, 655), (700 + l * 120, 632), (700 + l * 185, 665), (700 + l * 150, 715), (700 + l * 60, 712)]), sombra_piel, 0.5, 16)
        veladura(c, suave([(700 + l * 205, 760), (700 + l * 120, 800), (700 + l * 95, 840), (700 + l * 160, 880), (700 + l * 215, 820)]), rubor, 0.42, 26)
        veladura(c, suave([(700 + l * 215, 780), (700 + l * 130, 900), (700 + l * 80, 990), (700 + l * 230, 960)]), sombra_piel, 0.42, 26)
    veladura(c, suave([(716, 660), (742, 760), (752, 812), (722, 826), (712, 760)]), sombra_piel, 0.62, 7)
    veladura(c, suave([(664, 822), (700, 832), (740, 820), (726, 850), (700, 856), (674, 850)]), sombra_piel, 0.75, 6)
    veladura(c, elipse(700, 950, 44, 13), sombra_piel, 0.6, 8)
    veladura(c, suave([(690, 650), (704, 650), (706, 790), (690, 794)]), "#ffe2c4", 0.75, 6)
    veladura(c, elipse(698, 803, 13, 10), "#fff0dc", 0.8, 5)
    for l in (-1, 1):
        veladura(c, suave([(700 + l * 105, 752), (700 + l * 170, 742), (700 + l * 185, 766), (700 + l * 125, 780)]), "#ffdcbc", 0.6, 11)
    veladura(c, suave([(560, 380), (840, 380), (880, 470), (790, 440), (700, 432), (610, 440), (520, 470)]), '#7a3a30', 0.75, 16)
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
    veladura(c, elipse(696, 915, 24, 5), "#f5b09a", 0.75, 4)
    trazo(c, [(636, 896), (668, 903), (700, 901), (730, 902), (768, 893)], 6, tinta)

    sin_ojos = c.im.copy()
    # Ojos. Con `actua`, cada parte en su detalle: el iris entero, para que se corra
    # dentro del blanco, y encima los párpados.
    blanco, iris, linea, ceja = (m.detalle(n) if actua else c for n in ("ojos", "iris", "parpados", "cejas"))
    for l, nombre in ((-1, "izq"), (1, "der")):
        def p(dx, dy):
            return (700 + l * dx, 692 + dy)
        blanco.forma(suave([p(52, 8), p(78, -15), p(112, -24), p(146, -14), p(168, -2), p(146, 15), p(110, 22), p(74, 17)]), "#f1e6dd")
        cx, cy = p(109, -2)
        recorte = Image.new("L", c.im.size, 0)
        ImageDraw.Draw(recorte).polygon([(x * SS, y * SS) for x, y in suave([p(52, 8), p(78, -15), p(112, -24), p(146, -14), p(168, -2), p(146, 15), p(110, 22), p(74, 17)])], fill=255)
        ojo = Image.new("RGBA", c.im.size, (0, 0, 0, 0))
        d = ImageDraw.Draw(ojo)
        def circulo(x, y, r, color):
            d.ellipse([(x - r) * SS, (y - r) * SS, (x + r) * SS, (y + r) * SS], fill=color)
        circulo(cx, cy, 27, rgb("#1d2f2c") + (255,))
        for k in range(24):
            circulo(cx, cy + k * 0.22, 25 - k * 0.55, mezcla("#2c6a5c", "#9fc878", k / 23) + (255,))
        for k in range(40):  # fibras
            a = 2 * math.pi * k / 40 + azar.uniform(-0.05, 0.05)
            r0, r1 = 11, azar.uniform(17, 24)
            d.line([((cx + math.cos(a) * r0) * SS, (cy + math.sin(a) * r0) * SS), ((cx + math.cos(a) * r1) * SS, (cy + math.sin(a) * r1) * SS)],
                   fill=mezcla("#1f4f46", "#d9d98a", azar.random()) + (255,), width=SS)
        circulo(cx, cy, 11.5, rgb("#120d16") + (255,))
        # Sombra del párpado sobre el ojo, y luego los reflejos
        sombra = Image.new("L", c.im.size, 0)
        ImageDraw.Draw(sombra).polygon([(x * SS, y * SS) for x, y in (p(40, -40), p(180, -40), p(176, -8), p(140, -12), p(110, -15), p(76, -8), p(46, 6))], fill=150)
        sombra = sombra.filter(ImageFilter.GaussianBlur(4 * SS))
        iris.im.paste(ojo, (0, 0), ojo.getchannel("A") if actua else ImageChops.multiply(ojo.getchannel("A"), recorte))
        sombra = ImageChops.multiply(sombra, recorte)
        if actua:  # sobre una capa vacía, la fuerza va en el alfa
            linea.im.paste(rgb("#3a2035") + (255,), (0, 0) + c.im.size, recorte)
            linea.im.putalpha(ImageChops.lighter(sombra, ImageChops.subtract(linea.im.getchannel("A"), recorte)))
        else:
            c.im.paste(Image.new("RGBA", c.im.size, rgb("#3a2035") + (255,)), (0, 0), sombra)
        iris.forma(elipse(cx - 9, cy - 9, 6.5, 6), "#ffffff").forma(elipse(cx + 9, cy + 11, 3, 3), "#e7f3d8")
        linea.forma(suave([p(50, 8), p(58, 2), p(66, 8), p(58, 14)]), "#d98d7f")
        # Párpados, pliegue y pestañas
        trazo(linea, [p(46, 11), p(76, -15), p(112, -26), p(148, -16), p(182, 0)], 13, tinta, lambda t: 0.25 + 0.9 * t * (1.15 - t) * 2)
        trazo(linea, [p(72, 18), p(110, 24), p(148, 16), p(170, 1)], 4.5, mezcla(sombra_piel, tinta, 0.55))
        trazo(linea, [p(62, -18), p(90, -35), p(124, -40), p(160, -27), p(184, -10)], 5, mezcla(sombra_piel, tinta, 0.4))
        for k in range(8):
            x0 = 128 + 7.4 * k
            y0 = -22 + 0.0095 * (x0 - 118) ** 2 * 0.62
            trazo(linea, [p(x0, y0), p(x0 + 8 + k * 0.7, y0 - 8), p(x0 + 15 + 1.6 * k, y0 - 17 + 0.6 * k)], 4, tinta, lambda t: 1 - t, pasos=5)
        # Ceja, pelo por pelo
        for k in range(64):
            t = k / 63
            x, y = 44 + 152 * t, -66 - 26 * math.sin(math.pi * min(1, t * 0.95) ** 1.1 * 0.72) + 12 * t ** 3
            y += azar.uniform(-7, 7) * (1 - t * 0.75)
            trazo(ceja, [p(x, y + 6), p(x + 11, y - 1), p(x + 25, y - 4 + 5 * t)], azar.uniform(2.6, 4.6), mezcla("#3b1a20", "#7a3b38", azar.random() * 0.6), pasos=4)

    if parpadea:
        parpado(m, "parpado medio", sin_ojos, [(46, 11), (78, 1), (112, -3), (148, 0), (184, 3)], -6, tinta)
        parpado(m, "parpado cerrado", sin_ojos, [(46, 11), (78, 21), (112, 26), (148, 20), (184, 5)], 9, tinta)

    if actua:
        boca(m, "boca sonrisa", sin_boca, tinta, 72, sonrie=12)
        boca(m, "boca n", sin_boca, tinta, 60, 9, dientes=True)
        boca(m, "boca a", sin_boca, tinta, 58, 38, 1, dientes=True, lengua=True)
        boca(m, "boca e", sin_boca, tinta, 68, 20, 5, dientes=True, lengua=True)
        boca(m, "boca o", sin_boca, tinta, 43, 33, lengua=True)
        boca(m, "boca u", sin_boca, tinta, 34, 10)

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


if __name__ == "__main__":
    escribir("retrato", retrato())
