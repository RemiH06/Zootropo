"""María Constantina, de *Cinnamon Extract* (Remi): caminante ciega, vendas en los ojos y
en el pecho, ropa de mendiga, flauta travesera y guadaña de eslabones.

Dos dibujos por código: `cuerpo`, de perfil y por articulaciones, para caminar, y
`busto`, el mismo perfil de cerca. La cabeza es una sola función para los dos.
"""
import math
import random
import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "galeria"))
from dibujar import SS, Motivo, elipse, suave  # noqa: E402
from retrato import mezcla, rgb, trazo  # noqa: E402

TINTA = "#140b10"
PIEL, PIEL_LUZ, PIEL_SOMBRA = "#7d4a30", "#b9744a", "#43221e"
PELO = ("#0d0a10", "#1d1820", "#4a3b44")
VENDA, VENDA_LUZ, VENDA_SOMBRA = "#cdb995", "#efe1c0", "#8a6f58"
TRAPO, TRAPO_LUZ, TRAPO_SOMBRA = "#6f5a4c", "#94785f", "#3d2f30"
MANTO, MANTO_LUZ, MANTO_SOMBRA = "#25393d", "#41605f", "#131f26"
HIERRO, FILO, HIERRO_SOMBRA = "#4a4a50", "#d9d6c4", "#222228"
CITRINO = "#f0c52e"


class Pluma:
    """Una capa vista con su propia escala: el mismo dibujo sirve de lejos y de cerca."""

    def __init__(self, capa, k=1.0, ox=0.0, oy=0.0):
        self.capa, self.k, self.ox, self.oy, self.im = capa, k, ox, oy, capa.im

    def _a(self, puntos):
        return [(self.ox + x * self.k, self.oy + y * self.k) for x, y in puntos]

    def forma(self, puntos, color):
        self.capa.forma(self._a(puntos), color)
        return self

    def linea(self, puntos, grueso, color, afinar=False):
        self.capa.linea(self._a(puntos), grueso * self.k, color, afinar)
        return self

    def velo(self, puntos, color, fuerza, radio):
        """Mancha difusa que no se sale de lo pintado."""
        q = [(x * SS, y * SS) for x, y in self._a(puntos)]
        r = max(0.3, radio * self.k * SS)
        # Solo la caja de la mancha: en un lienzo grande, lo demás es tiempo perdido.
        x0, y0 = (max(0, int(min(p[k] for p in q) - 3 * r)) for k in (0, 1))
        x1, y1 = (min(self.im.size[k], int(max(p[k] for p in q) + 3 * r) + 1) for k in (0, 1))
        if x1 <= x0 or y1 <= y0:
            return self
        zona = self.im.crop((x0, y0, x1, y1))
        m = Image.new("L", zona.size, 0)
        ImageDraw.Draw(m).polygon([(x - x0, y - y0) for x, y in q], fill=round(255 * fuerza))
        m = m.filter(ImageFilter.GaussianBlur(r))
        alfa = zona.getchannel("A")
        zona.paste((rgb(color) if isinstance(color, str) else tuple(color)) + (255,), (0, 0) + zona.size, ImageChops.multiply(m, alfa))
        zona.putalpha(alfa)
        self.im.paste(zona, (x0, y0))
        return self

    def dentro(self, dibujar):
        """Lo que pinte `dibujar` solo se queda donde ya había pintura."""
        alfa = self.im.getchannel("A")
        dibujar()
        self.im.putalpha(ImageChops.darker(self.im.getchannel("A"), alfa))
        return self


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


def rasgado(a, b, azar, hondo, n=9):
    """Orilla rota de tela entre dos puntos: picos disparejos, no un zigzag."""
    dx, dy = b[0] - a[0], b[1] - a[1]
    l = math.hypot(dx, dy) or 1
    nx, ny = -dy / l, dx / l
    salida = [a]
    for i in range(1, n):
        t = (i + azar.uniform(-0.32, 0.32)) / n
        h = hondo * (azar.uniform(0.35, 1.0) if i % 2 else azar.uniform(-0.25, 0.2))
        salida.append((a[0] + dx * t + nx * h, a[1] + dy * t + ny * h))
    return salida + [b]


def vendas(c, a, b, ancho, paso, azar, sesgo=0.35, tonos=(VENDA, VENDA_LUZ, VENDA_SOMBRA)):
    """Vueltas de venda a lo largo de a-b: cada una pisa a la anterior y deja su sombra."""
    base, luz, sombra = tonos
    dx, dy = b[0] - a[0], b[1] - a[1]
    l = math.hypot(dx, dy)
    ux, uy = dx / l, dy / l

    def pintar():
        s = -paso
        while s < l + paso:
            inclina = sesgo * ancho * azar.uniform(0.6, 1.3)
            g = paso * azar.uniform(1.05, 1.4)
            def p(u, v):
                q = s + u + inclina * v
                return (a[0] + ux * q - uy * ancho * v, a[1] + uy * q + ux * ancho * v)
            comba = paso * 0.35
            arriba = suave([p(0, -1.1), p(comba, 0), p(0, 1.1)], 8, cerrada=False)
            abajo = suave([p(g, -1.1), p(g + comba, 0), p(g, 1.1)], 8, cerrada=False)
            c.forma(arriba + abajo[::-1], mezcla(base, azar.choice([luz, sombra]), azar.uniform(0.0, 0.38)))
            trazo(c, [p(g * 0.99, -1.1), p(g + comba, 0), p(g * 0.99, 1.1)], paso * 0.17, mezcla(sombra, TINTA, 0.25), lambda t: 1, pasos=8)
            trazo(c, [p(g * 0.12, -0.9), p(comba + g * 0.12, 0), p(g * 0.12, 0.7)], paso * 0.09, luz, pasos=8)
            s += paso * azar.uniform(0.75, 1.1)
    c.dentro(pintar)


def greca(c, puntos, color, n, azar, grueso):
    """Arrugas sueltas dentro de una tela."""
    xs, ys = [p[0] for p in puntos], [p[1] for p in puntos]
    def pintar():
        for _ in range(n):
            x, y = azar.uniform(min(xs), max(xs)), azar.uniform(min(ys), max(ys))
            d, g = azar.uniform(-0.5, 0.5), azar.uniform(0.5, 1) * grueso
            trazo(c, [(x, y), (x + 4 * g * d, y + 5 * g), (x + 10 * g * d, y + 11 * g)], g, color, pasos=6)
    c.dentro(pintar)


# --- Cabeza --------------------------------------------------------------------------
# En su propia medida: coronilla en y = 50, barbilla en 985, perfil a la derecha.

PERFIL = [(668, 150), (742, 235), (782, 330), (796, 398), (778, 448), (792, 490), (826, 548), (868, 600), (884, 632), (868, 662),
          (826, 674), (818, 692), (846, 716), (862, 744), (852, 766), (830, 776), (850, 792), (856, 820), (838, 846), (808, 866),
          (812, 898), (818, 936), (800, 976), (752, 1000), (690, 990), (600, 946), (500, 880), (430, 790), (400, 660)]


def cara(c):
    """Cráneo y perfil, con los planos que la luz de lado tiene que encontrar."""
    c.forma(suave(PERFIL + [(330, 620), (210, 560), (160, 420), (190, 250), (300, 120), (480, 60)], 10), PIEL)
    # Planos: sien, hueco de la mejilla, mandíbula, costado de la nariz.
    c.velo([(430, 640), (640, 700), (700, 830), (600, 900), (440, 800)], PIEL_SOMBRA, 0.5, 34)
    c.velo([(480, 860), (700, 950), (800, 960), (740, 1010), (580, 980), (440, 840)], PIEL_SOMBRA, 0.75, 20)
    c.velo([(640, 560), (770, 560), (800, 620), (720, 668), (620, 630)], PIEL_LUZ, 0.75, 26)
    c.velo([(776, 520), (826, 560), (872, 618), (846, 628), (800, 590)], PIEL_LUZ, 0.9, 8)
    c.velo([(812, 880), (826, 930), (806, 968), (776, 940)], PIEL_LUZ, 0.6, 14)
    c.velo([(764, 628), (800, 606), (836, 640), (820, 672), (780, 668)], PIEL_SOMBRA, 0.7, 8)
    # Aleta, narina y surco.
    trazo(c, [(792, 612), (772, 636), (780, 664), (806, 668)], 9, mezcla(PIEL_SOMBRA, TINTA, 0.3))
    trazo(c, [(818, 662), (838, 656), (856, 660)], 11, TINTA)
    trazo(c, [(762, 660), (744, 704), (742, 742)], 7, mezcla(PIEL, PIEL_SOMBRA, 0.75))
    # Labios: llenos y cerrados, la comisura apenas hacia abajo.
    c.dentro(lambda: c.forma(suave([(742, 778), (790, 742), (832, 716), (862, 730), (866, 762), (830, 777), (790, 776)]), "#6b2f2c"))
    c.dentro(lambda: c.forma(suave([(746, 780), (796, 777), (832, 777), (862, 800), (858, 832), (826, 842), (784, 820)]), "#8f4a3f"))
    c.velo(elipse(836, 808, 17, 9), "#d58d72", 0.8, 5)
    trazo(c, [(734, 786), (768, 777), (806, 778), (842, 775)], 8, TINTA, lambda t: 0.5 + 0.5 * math.sin(math.pi * t))
    trazo(c, [(776, 862), (800, 868), (814, 864)], 9, PIEL_SOMBRA)
    # Las tres marcas de Amari asoman bajo la venda.
    for k, (x, y, l) in enumerate(((690, 560, 92), (722, 560, 104), (752, 556, 74))):
        trazo(c, [(x, y), (x + 6, y + l * 0.5), (x - 4, y + l)], 10 - 2 * k % 3, "#c98a6a", lambda t: 1 - 0.8 * t)
        trazo(c, [(x + 7, y), (x + 13, y + l * 0.5), (x + 2, y + l)], 4, PIEL_SOMBRA, lambda t: 1 - 0.8 * t)


def oreja(c):
    c.forma(suave([(420, 560), (470, 530), (506, 560), (500, 625), (468, 680), (440, 712), (420, 690), (418, 620)]), mezcla(PIEL, PIEL_LUZ, 0.25))
    trazo(c, [(432, 590), (466, 552), (492, 572), (486, 625), (460, 668)], 9, PIEL_SOMBRA)
    trazo(c, [(446, 620), (468, 606), (466, 640), (446, 672)], 11, mezcla(PIEL_SOMBRA, TINTA, 0.35))


def venda_ojos(c, azar):
    """Cuatro vueltas que no coinciden, jaladas hacia el nudo de atrás."""
    franjas = [((150, 470), (810, 376), 74), ((150, 500), (806, 494), 78), ((146, 450), (812, 446), 84), ((152, 520), (800, 540), 46)]
    for (x0, y0), (x1, y1), g in franjas:
        tono = mezcla(VENDA, azar.choice([VENDA_LUZ, VENDA_SOMBRA]), azar.uniform(0, 0.3))
        m = ((x0 + x1) / 2, (y0 + y1) / 2 + 16)
        arriba = suave([(x0, y0 - g / 2), (m[0], m[1] - g / 2), (x1, y1 - g / 2)], 14, cerrada=False)
        abajo = suave([(x0, y0 + g / 2), (m[0], m[1] + g / 2 + 8), (x1 - 6, y1 + g / 2)], 14, cerrada=False)
        c.forma(arriba + abajo[::-1], tono)
        trazo(c, abajo[::7], 9, mezcla(VENDA_SOMBRA, TINTA, 0.35), lambda t: 1, pasos=4)
        trazo(c, [(x, y + 9) for x, y in arriba[::7]], 5, VENDA_LUZ, pasos=4)
        for _ in range(26):  # hilos
            t = azar.uniform(0.03, 0.97)
            i = int(t * (len(arriba) - 4))
            u = azar.uniform(0.15, 0.85)
            p, q = arriba[i], arriba[min(i + 5, len(arriba) - 1)]
            c.linea([(p[0], p[1] + g * u), (q[0], q[1] + g * u)], 2.2, mezcla(tono, VENDA_SOMBRA, azar.uniform(0.2, 0.7)))
    # La cuenca hundida bajo la tela, y mugre.
    c.velo(suave([(640, 440), (726, 418), (778, 462), (740, 520), (650, 512)]), "#6d5347", 0.62, 18)
    c.velo(elipse(380, 500, 90, 40), "#7a5f4c", 0.4, 30)


def mechones(c, lista, azar):
    """Pelo en bloques con punta, no hebra por hebra: cada uno con su lado claro."""
    oscuro, medio, claro = PELO
    perfil = lambda t: min(1, 0.5 + 2.4 * t) * (1 - t ** 2.1)
    for puntos, ancho in lista:
        trazo(c, puntos, ancho + 9, oscuro, perfil)
        trazo(c, puntos, ancho, medio, perfil)
        for k in range(3):
            d = azar.uniform(-0.3, 0.3) * ancho
            q = [(x + d * (1 - i / len(puntos)), y + d * 0.5) for i, (x, y) in enumerate(puntos)]
            trazo(c, q, azar.uniform(4, 10), mezcla(medio, claro, azar.uniform(0.3, 1)), pasos=8)


def cabeza(m, k, ox, oy, padre, pivote, venda=1.0):
    """Pelo de atrás, colas de la venda, cara, venda y mechones, en sus piezas."""
    """`venda`: ancho de las colas; de lejos se exageran o no se leen."""
    azar = random.Random(31)
    p = lambda x, y: [round(ox + x * k, 2), round(oy + y * k, 2)]

    def pluma(nombre, **a):
        return Pluma(m.pieza(nombre, **a), k, ox, oy)

    def onda(direccion, amplitud, largo, velocidad, fase):
        return dict(direccion=direccion, amplitud=round(amplitud * k, 2), largo=round(largo * k, 2), velocidad=velocidad, fase=fase)

    # Colas de la venda: salen del nudo y vuelan.
    for i, (dy, l, ang, fase) in enumerate(((0, 1500, 176, 0.0), (36, 1080, 168, 0.4))):
        c = pluma(f"cola venda {i + 1}", padre="cabeza", perfil="lamina", radio=max(2, 10 * k), pivote=p(170, 480 + dy),
                  onda=onda(180, 190 - 40 * i, 900 - 200 * i, 0.95 + 0.2 * i, fase))
        n = 12
        arriba = [(170 - l * t / n, 440 + dy + 10 * math.sin(t)) for t in range(n + 1)]
        abajo = [(x + azar.uniform(-12, 12), y + (78 - 2.2 * t) * venda + azar.uniform(-5, 5)) for t, (x, y) in enumerate(arriba)]
        punta = rasgado(arriba[-1], abajo[-1], azar, 60, 5)
        c.forma([(200, 440 + dy)] + arriba[1:] + punta[1:-1] + abajo[::-1], VENDA if i == 0 else mezcla(VENDA, VENDA_SOMBRA, 0.4))
        trazo(c, [(x, y - 12) for x, y in abajo[::2]], 10, VENDA_SOMBRA, lambda t: 1, pasos=5)
        trazo(c, [(x, y + 14) for x, y in arriba[::2]], 7, VENDA_LUZ, lambda t: 1, pasos=5)
        for t in range(1, 10):
            x = 170 - l * t / 10
            trazo(c, [(x, 455 + dy), (x - 16, 480 + dy), (x - 4, 505 + dy)], 6, mezcla(VENDA, VENDA_SOMBRA, 0.7), pasos=5)

    c = pluma("pelo atras", padre="cabeza", grosor=0.6)
    c.forma(suave([(300, 90), (520, 40), (640, 120), (520, 400), (420, 640), (330, 740), (220, 720), (120, 580), (90, 400), (150, 210)]), PELO[1])
    mechones(c, [([(260, 380), (190, 560), (170, 700), (205, 800)], 92), ([(340, 460), (300, 640), (290, 760), (330, 846)], 84),
                 ([(200, 300), (100, 440), (60, 570), (20, 640)], 88), ([(420, 520), (400, 660), (392, 750), (420, 806)], 60)], azar)

    c = pluma("cabeza", padre=padre, grosor=0.5, pivote=pivote,
              relieve=[dict(x=p(700, 610)[0], y=p(700, 610)[1], altura=26 * k, radio=110 * k), dict(x=p(690, 470)[0], y=p(690, 470)[1], altura=-24 * k, radio=90 * k)])
    cara(c)
    c = pluma("oreja", padre="cabeza", perfil="bisel", radio=max(2, 16 * k))
    oreja(c)
    # El arete: lo único citrino que se le ve.
    c = pluma("arete", padre="oreja", grosor=0.9, pivote=p(442, 706))
    c.forma(elipse(442, 716, 9, 12), "#c9a24a").forma(suave([(442, 722), (466, 768), (460, 812), (442, 826), (424, 812), (418, 768)]), CITRINO)
    c.forma([(440, 736), (452, 770), (442, 800), (432, 770)], "#fff2a6")

    c = pluma("venda", padre="cabeza", perfil="bisel", radio=max(2, 20 * k))
    venda_ojos(c, azar)
    c = pluma("nudo", padre="cabeza", grosor=0.8)
    c.forma(suave([(120, 440), (190, 430), (214, 480), (200, 540), (140, 548), (104, 500)]), mezcla(VENDA, VENDA_SOMBRA, 0.25))
    trazo(c, [(128, 452), (168, 490), (150, 540)], 12, VENDA_SOMBRA)

    # Copete: masa grande despeinada, con la raya rota.
    c = pluma("copete", padre="cabeza", grosor=0.55)
    c.forma(suave([(640, 92), (742, 190), (770, 300), (700, 360), (560, 372), (430, 420), (330, 520), (220, 500), (130, 400), (130, 240), (250, 90), (440, 10), (560, 24)]), PELO[1])
    mechones(c, [([(560, 130), (420, 60), (300, 10), (190, -50)], 96), ([(460, 110), (300, 70), (150, 70), (30, 20)], 104),
                 ([(380, 180), (210, 180), (80, 210), (-40, 190)], 100), ([(340, 280), (200, 320), (90, 390), (-10, 400)], 92),
                 ([(620, 140), (540, 60), (470, -20), (410, -90)], 70), ([(520, 250), (400, 330), (350, 440), (300, 560)], 78),
                 ([(640, 210), (520, 240), (440, 330), (420, 450)], 66)], azar)
    # Los de enfrente van sueltos: con viento se van atrás, sin él caen sobre la venda.
    frente = [((690, 170), [(690, 170), (770, 270), (800, 400), (778, 540)], 74, 0.0), ((640, 140), [(640, 140), (716, 280), (724, 430), (690, 590)], 88, 0.35),
              ((560, 190), [(560, 190), (620, 330), (612, 470), (566, 620)], 84, 0.7), ((700, 200), [(700, 200), (800, 250), (862, 340), (880, 430)], 50, 0.55)]
    for i, (raiz, puntos, ancho, fase) in enumerate(frente):
        c = pluma(f"mechon {i + 1}", padre="cabeza", perfil="bisel", radio=max(2, 16 * k), pivote=p(*raiz), onda=onda(80, 34, 420, 1.5 + 0.17 * i, fase))
        mechones(c, [(puntos, ancho)], azar)


# --- Cuerpo entero -------------------------------------------------------------------
# 600 px son un metro. Suelo en y = 1550, cadera en (1000, 1022).

METRO, SUELO = 600, 1550
CADERA, RODILLA, TOBILLO = (1000, 1022), (1000, 1274), (1000, 1502)
CINTURA, HOMBRO, CUELLO = (995, 905), (985, 740), (1003, 700)
PUNTA = (1074, 1546)  # la bola del pie
ANCHO, ALTO = 2100, 1700


def pierna(m, lado, azar, sombra):
    """Pantalón roto a media pantorrilla, tobillo y pie vendados."""
    t = lambda c: mezcla(c, TINTA, sombra)
    c = Pluma(m.pieza(f"pie {lado}", padre=f"pantorrilla-{lado}", grosor=0.8, pivote=list(TOBILLO)))
    c.forma(suave([(976, 1480), (1022, 1478), (1040, 1506), (1084, 1520), (1112, 1538), (1108, 1552), (1040, 1556), (980, 1556), (962, 1536), (966, 1506)]), t(VENDA))
    vendas(c, (970, 1500), (1104, 1544), 46, 17, azar, 0.25, tuple(t(x) for x in (VENDA, VENDA_LUZ, VENDA_SOMBRA)))
    c = Pluma(m.pieza(f"pantorrilla {lado}", padre=f"muslo-{lado}", grosor=0.7, pivote=list(RODILLA)))
    miembro(c, [(1000, 1270, 40), (994, 1350, 41), (999, 1440, 27), (1000, 1506, 25)], t(PIEL))
    vendas(c, (998, 1410), (1000, 1520), 36, 19, azar, 0.4, tuple(t(x) for x in (VENDA, VENDA_LUZ, VENDA_SOMBRA)))
    borde = rasgado((1066, 1398), (930, 1412), azar, -44, 11)
    c.forma([(946, 1256), (1054, 1256), (1062, 1330)] + borde + [(936, 1330)], t(TRAPO))
    c.velo([(940, 1250), (975, 1250), (965, 1420), (930, 1420)], t(TRAPO_SOMBRA), 0.85, 14)
    greca(c, [(950, 1270), (1050, 1390)], t(TRAPO_SOMBRA), 9, azar, 6)
    greca(c, [(990, 1270), (1055, 1390)], t(TRAPO_LUZ), 5, azar, 5)
    c = Pluma(m.pieza(f"muslo {lado}", padre="cadera", grosor=0.72, pivote=list(CADERA)))
    miembro(c, [(1000, 1010, 70), (1002, 1120, 66), (1000, 1274, 54)], t(TRAPO))
    c.velo([(930, 1000), (968, 1000), (966, 1300), (938, 1300)], t(TRAPO_SOMBRA), 0.8, 16)
    greca(c, [(950, 1040), (1060, 1270)], t(TRAPO_SOMBRA), 12, azar, 7)
    greca(c, [(1000, 1040), (1060, 1250)], t(TRAPO_LUZ), 6, azar, 6)
    # Remiendo con puntadas.
    q = [(1004, 1170), (1048, 1162), (1052, 1216), (1010, 1226)]
    c.dentro(lambda: c.forma(q, t("#7f3f35")))
    for a, b in zip(q, q[1:] + q[:1]):
        for k in range(4):
            x, y = a[0] + (b[0] - a[0]) * (k + 0.5) / 4, a[1] + (b[1] - a[1]) * (k + 0.5) / 4
            c.linea([(x - 4, y - 4), (x + 4, y + 4)], 2.5, t(VENDA))


# Guadaña: del puño al frente hasta la cabeza, sobre el hombro.
PUNO, CABEZA_G = (1176, 838), (470, 452)


def en_asta(s, d=0.0):
    """Punto a `s` del asta (0 el puño, 1 la cabeza) y a `d` pixeles hacia arriba."""
    dx, dy = CABEZA_G[0] - PUNO[0], CABEZA_G[1] - PUNO[1]
    l = math.hypot(dx, dy)
    return (PUNO[0] + dx * s - dy / l * d * -1 * -1, PUNO[1] + dy * s + dx / l * d)


def guadana(m, padre, azar):
    """Cuatro tramos de madera unidos por cadenas tensas; la cabeza es media luna, pico y
    lanza en una sola pieza de hierro."""
    c = Pluma(m.pieza("hoja", padre=padre, perfil="bisel", radio=7, pivote=list(HOMBRO)))
    fuera = suave([en_asta(1.0, -8), en_asta(1.03, 120), en_asta(0.97, 260), en_asta(0.80, 372), en_asta(0.53, 432)], 14, cerrada=False)
    dentro = suave([en_asta(0.53, 432), en_asta(0.78, 330), en_asta(0.90, 225), en_asta(0.935, 110), en_asta(0.93, -8)], 14, cerrada=False)
    c.forma(fuera + dentro[1:], HIERRO)
    c.forma(dentro + suave([en_asta(0.955, -4), en_asta(0.962, 112), en_asta(0.925, 236), en_asta(0.79, 345), en_asta(0.53, 432)], 14, cerrada=False), FILO)
    trazo(c, [en_asta(1.012, 30), en_asta(1.015, 120), en_asta(0.955, 256), en_asta(0.80, 356)], 5, HIERRO_SOMBRA)
    for k in range(9):  # mellas y óxido
        s = azar.uniform(0.1, 0.8)
        x, y = dentro[int((1 - s) * (len(dentro) - 1))]
        c.linea([(x, y), (x - azar.uniform(5, 12), y - azar.uniform(2, 9))], 2.5, HIERRO_SOMBRA)
    c.forma([en_asta(0.93, 4), en_asta(1.0, 4), en_asta(1.0, -60), en_asta(0.945, -150)], mezcla(HIERRO, HIERRO_SOMBRA, 0.3))  # pico
    c.forma([en_asta(1.0, 13), en_asta(1.07, 24), en_asta(1.26, 0), en_asta(1.07, -24), en_asta(1.0, -13)], HIERRO)  # lanza
    c.forma([en_asta(1.0, 3), en_asta(1.07, 4), en_asta(1.26, 0), en_asta(1.07, -22), en_asta(1.0, -12)], FILO)
    c.forma([en_asta(0.88, 17), en_asta(1.01, 20), en_asta(1.01, -20), en_asta(0.88, -17)], HIERRO_SOMBRA)

    c = Pluma(m.pieza("asta", padre=padre, grosor=0.8, pivote=list(HOMBRO)))
    c.linea([en_asta(-0.06), en_asta(0.93)], 13, "#3c3a3e")  # alma de cadena, debajo
    cortes = [(-0.10, 0.17), (0.21, 0.45), (0.49, 0.69), (0.73, 0.92)]
    for a, b in cortes:
        c.linea([en_asta(a), en_asta(b)], 25, "#4b2f26")
        c.linea([en_asta(a + 0.01, 5), en_asta(b - 0.01, 5)], 6, "#8a5b3f")
        for s in (a + 0.012, b - 0.012):
            c.linea([en_asta(s, 14), en_asta(s, -14)], 13, HIERRO)
            c.linea([en_asta(s, 13), en_asta(s, 3)], 5, "#9a988e")
    for (_, b), (a, _) in zip(cortes, cortes[1:]):
        for k in range(3):
            q = en_asta(b + (a - b) * (k + 0.5) / 3)
            c.linea([(q[0] - 6, q[1] - 3), (q[0] + 6, q[1] + 3)], 11 if k % 2 else 15, "#8c8a84")
    vendas(c, en_asta(0.22), en_asta(0.34), 15, 13, azar, 0.5)


def cadena(m, nombre, padre, x, y, n, azar):
    c = Pluma(m.pieza(nombre, padre=padre, perfil="bisel", radio=4, pivote=[x, y], onda=dict(direccion=90, amplitud=14, largo=260, velocidad=0.8, fase=0.2)))
    for k in range(n):
        q = y + k * 17
        if k % 2:
            c.linea([(x, q), (x, q + 15)], 7, "#7d7b76")
        else:
            c.forma(suave([(x, q - 2), (x + 8, q + 5), (x + 8, q + 15), (x, q + 22), (x - 8, q + 15), (x - 8, q + 5)]), "#8c8a84")
            c.linea([(x, q + 6), (x, q + 14)], 5, HIERRO_SOMBRA)
    q = y + n * 17
    c.forma([(x - 12, q), (x + 12, q), (x + 9, q + 40), (x, q + 62), (x - 9, q + 40)], HIERRO)
    c.forma([(x, q), (x + 12, q), (x + 9, q + 40), (x, q + 62)], "#8d8b86")


def tela(m, nombre, padre, raiz, puntos, tonos, onda, azar, orilla, **extra):
    """Trapo suelto: `puntos` va de la raíz a la punta por un lado; la orilla, rota."""
    base, luz, sombra = tonos
    c = Pluma(m.pieza(nombre, padre=padre, perfil="lamina", radio=5, pivote=list(raiz), onda=onda, **extra))
    a, b = puntos
    final = rasgado(a[-1], b[-1], azar, orilla, 9)
    c.forma(suave(a, 10, cerrada=False) + final[1:-1] + suave(b, 10, cerrada=False)[::-1], base)
    n = 7
    for i in range(1, n):
        t = i / n
        q = [(p[0] + (r[0] - p[0]) * t, p[1] + (r[1] - p[1]) * t) for p, r in zip(a, b)]
        c.dentro(lambda q=q, i=i: trazo(c, q, azar.uniform(7, 30), mezcla(base, azar.choice((sombra, sombra, luz)), azar.uniform(0.35, 1)), pasos=10))
    return c


def brazo(m, lado, azar, sombra, codo, mano, padre="torso"):
    t = lambda c: mezcla(c, TINTA, sombra)
    tonos = tuple(t(x) for x in (VENDA, VENDA_LUZ, VENDA_SOMBRA))
    c = Pluma(m.pieza(f"antebrazo {lado}", padre=f"brazo-{lado}", grosor=0.75, pivote=list(codo)))
    dx, dy = mano[0] - codo[0], mano[1] - codo[1]
    en = lambda s: (codo[0] + dx * s, codo[1] + dy * s)
    miembro(c, [(*codo, 25), (*en(0.3), 27), (*en(0.85), 17), (*en(1.0), 16)], t(PIEL))
    vendas(c, en(0.2), en(0.98), 30, 17, azar, 0.5, tonos)
    if lado == "lejano":  # mano suelta, a medio cerrar
        c.forma(suave([(mano[0] - 17, mano[1] - 4), (mano[0] + 16, mano[1] - 6), (mano[0] + 24, mano[1] + 24), (mano[0] + 18, mano[1] + 56), (mano[0] + 2, mano[1] + 64),
                       (mano[0] - 12, mano[1] + 44)]), t(PIEL))
        for k in range(3):
            trazo(c, [(mano[0] - 2 + 8 * k, mano[1] + 24), (mano[0] + 1 + 8 * k, mano[1] + 42), (mano[0] - 2 + 7 * k, mano[1] + 58)], 3, t(PIEL_SOMBRA))
    else:  # el puño cierra sobre el asta
        for k in range(4):
            q = en_asta(0.005 + 0.027 * k, -2)
            miembro(c, [(q[0] + 6, q[1] - 17, 10), (q[0] + 2, q[1] + 2, 11), (q[0] - 4, q[1] + 18, 9)], t(mezcla(PIEL, PIEL_LUZ, 0.15 * k)))
            trazo(c, [(q[0] - 5, q[1] - 14), (q[0] - 8, q[1] + 3), (q[0] - 13, q[1] + 16)], 3, t(PIEL_SOMBRA))
    c = Pluma(m.pieza(f"brazo {lado}", padre=padre, grosor=0.75, pivote=list(HOMBRO)))
    h = HOMBRO
    miembro(c, [(h[0], h[1] + 4, 33), ((h[0] * 0.5 + codo[0] * 0.5), (h[1] + codo[1]) / 2, 28), (*codo, 25)], t(PIEL))
    c.velo([(h[0] - 40, h[1]), (h[0] - 12, h[1]), (codo[0] - 8, codo[1] + 20), (codo[0] - 40, codo[1] + 10)], t(PIEL_SOMBRA), 0.7, 10)


def cuerpo(duracion):
    m = Motivo(ANCHO, ALTO, duracion)
    azar = random.Random(8)
    brazo(m, "lejano", azar, 0.35, (968, 892), (990, 1022))
    pierna(m, "lejana", azar, 0.32)
    # El manto: vuela desde los hombros y se deshace en tiras.
    tela(m, "manto 2", "torso", (985, 720), ([(990, 706), (880, 730), (740, 800), (590, 850)], [(975, 800), (900, 900), (800, 1010), (690, 1080)]),
         tuple(mezcla(x, TINTA, 0.3) for x in (MANTO, MANTO_LUZ, MANTO_SOMBRA)), dict(direccion=152, amplitud=46, largo=420, velocidad=0.8, fase=0.5), azar, 110)
    c = Pluma(m.pieza("cuello", padre="torso", grosor=0.75, pivote=[998, 730]))
    miembro(c, [(1004, 640, 25), (1003, 690, 26), (996, 752, 34)], PIEL)
    c.velo([(990, 630), (1040, 640), (1034, 676), (1000, 690)], PIEL_SOMBRA, 0.85, 8)
    cabeza(m, 0.176, 922, 512, "cuello", list(CUELLO), venda=1.5)

    c = Pluma(m.pieza("torso", padre="cadera", grosor=0.75, pivote=list(CINTURA)))
    c.forma(suave([(975, 706), (1022, 722), (1052, 770), (1054, 820), (1040, 872), (1046, 930), (1000, 946), (950, 930), (944, 880), (930, 810), (934, 745)]), VENDA)
    vendas(c, (992, 716), (996, 940), 76, 25, azar, 0.3)
    c.velo([(925, 720), (965, 720), (968, 940), (938, 940)], VENDA_SOMBRA, 0.75, 16)

    c = Pluma(m.pieza("cadera", grosor=0.75))
    c.forma(suave([(944, 902), (1050, 900), (1066, 960), (1072, 1030), (1050, 1080), (1000, 1094), (946, 1080), (926, 1030), (930, 950)]), TRAPO)
    c.velo([(920, 920), (962, 920), (960, 1090), (928, 1080)], TRAPO_SOMBRA, 0.8, 14)
    greca(c, [(940, 930), (1060, 1060)], TRAPO_SOMBRA, 9, azar, 7)
    pierna(m, "cercana", azar, 0.0)

    # Faldones rotos sobre la cadera, la faja y lo que cuelga.
    tela(m, "faldon atras", "cadera", (955, 925), ([(930, 918), (880, 1010), (830, 1130), (770, 1230)], [(1010, 930), (990, 1050), (950, 1190), (900, 1300)]),
         (mezcla(MANTO, TRAPO, 0.35), MANTO_LUZ, MANTO_SOMBRA), dict(direccion=112, amplitud=38, largo=330, velocidad=1.0, fase=0.15), azar, 80)
    tela(m, "faldon frente", "cadera", (1030, 925), ([(985, 925), (985, 1010), (990, 1090), (985, 1160)], [(1062, 922), (1076, 1010), (1080, 1090), (1070, 1150)]),
         (mezcla(MANTO, TRAPO, 0.2), MANTO_LUZ, MANTO_SOMBRA), dict(direccion=92, amplitud=22, largo=260, velocidad=1.1, fase=0.6), azar, 56)
    for i, (x, y, l, dy) in enumerate(((800, 985, 190, 60), (812, 990, 150, 90))):  # plumas de quetzal
        c = Pluma(m.pieza(f"pluma {i + 1}", padre="flauta", perfil="lamina", radio=3, pivote=[x, y - 28], onda=dict(direccion=140, amplitud=20, largo=200, velocidad=1.4, fase=0.3 * i)))
        eje = [(x, y - 28), (x - l * 0.45, y + dy * 0.4), (x - l, y + dy * 1.6)]
        trazo(c, eje, 26, ("#0f6b4f", "#148a73")[i], lambda t: 0.25 + 0.9 * math.sin(math.pi * min(1, t * 1.05)) ** 0.7)
        trazo(c, eje, 9, ("#37c489", "#4ed6b0")[i], lambda t: 1 - t)
    # La flauta, metida en la faja.
    a, b = (790, 946), (1128, 968)
    c = Pluma(m.pieza("flauta", padre="cadera", grosor=0.9, pivote=[1000, 950]))
    c.linea([a, b], 19, "#8f8a6a")
    en = lambda s, d=0: (a[0] + (b[0] - a[0]) * s + 0.065 * d, a[1] + (b[1] - a[1]) * s - d)
    c.linea([en(0.02, 4), en(0.98, 4)], 5, "#f3e9c0")
    for s in (0.0, 0.3, 0.97):
        c.linea([en(s, 9), en(s, -9)], 11, "#b89a4c")
    for k in range(7):
        c.linea([en(0.1 + 0.055 * k, 8), en(0.125 + 0.055 * k, 8)], 11, "#d8cfa4")
    c.linea([en(0.84, 9), en(0.90, 9)], 12, "#d8cfa4")
    c = Pluma(m.pieza("faja", padre="cadera", grosor=0.6))
    c.forma(suave([(934, 896), (1000, 910), (1054, 894), (1066, 930), (1062, 966), (1000, 984), (930, 968), (926, 930)]), "#7f3f35")
    vendas(c, (996, 892), (998, 984), 76, 21, azar, 0.2, ("#7f3f35", "#b0634c", "#47211f"))

    guadana(m, "torso", azar)
    cadena(m, "cadena", "asta", *[round(v) for v in en_asta(-0.1)], 6, azar)
    brazo(m, "cercano", azar, 0.0, (1030, 880), (1150, 852))
    # El embozo: manto enrollado al cuello, encima del asta y del hombro.
    tela(m, "manto", "torso", (990, 720), ([(1010, 690), (900, 715), (780, 770), (650, 790)], [(985, 800), (905, 860), (800, 930), (700, 960)]),
         (MANTO, MANTO_LUZ, MANTO_SOMBRA), dict(direccion=158, amplitud=40, largo=380, velocidad=0.9, fase=0.0), azar, 90)
    c = Pluma(m.pieza("embozo", padre="torso", grosor=0.7))
    c.forma(suave([(950, 690), (1000, 674), (1046, 682), (1062, 716), (1044, 762), (1010, 792), (966, 806), (930, 780), (924, 728)]), MANTO)
    for q, tono in (([(940, 712), (1000, 726), (1052, 700)], MANTO_LUZ), ([(932, 744), (990, 762), (1048, 736)], MANTO_SOMBRA), ([(938, 772), (985, 786), (1030, 764)], MANTO_LUZ),
                    ([(952, 694), (1000, 704), (1044, 688)], MANTO_SOMBRA)):
        c.dentro(lambda q=q, tono=tono: trazo(c, q, 13, tono))
    return m


def busto(duracion):
    """De cerca: cabeza, cuello, embozo y el asta que cruza detrás."""
    m = Motivo(2700, 1700, duracion)
    azar = random.Random(17)
    k, ox, oy = 0.8, 1230, 170
    c = Pluma(m.pieza("asta", padre="embozo", grosor=0.8))
    a, b = (1560, 1500), (230, 640)
    en = lambda s, d=0.0: (a[0] + (b[0] - a[0]) * s - 0.54 * d, a[1] + (b[1] - a[1]) * s - 0.84 * d)
    c.linea([en(0), en(1)], 44, "#3c3a3e")
    for s0, s1 in ((0.0, 0.42), (0.5, 1.0)):
        c.linea([en(s0), en(s1)], 84, "#4b2f26").linea([en(s0 + 0.01, 18), en(s1 - 0.01, 18)], 18, "#8a5b3f")
        for _ in range(14):
            s, d = azar.uniform(s0, s1 - 0.1), azar.uniform(-32, 26)
            trazo(c, [en(s, d), en(s + 0.04, d + 2), en(s + 0.09, d)], azar.uniform(3, 7), "#2f1b18", pasos=5)
        for s in (s0 + 0.012, s1 - 0.012):
            c.linea([en(s, 46), en(s, -46)], 42, HIERRO).linea([en(s, 42), en(s, 12)], 15, "#9a988e")
    for q in range(3):
        c.linea([en(0.435 + 0.025 * q), en(0.455 + 0.025 * q)], 34 if q % 2 else 48, "#8c8a84")
    c = Pluma(m.pieza("cuello", padre="embozo", grosor=0.7, pivote=[1560, 1250]))
    miembro(c, [(1600, 850, 128), (1580, 1080, 128), (1540, 1330, 190)], PIEL)
    c.velo([(1480, 800), (1800, 900), (1760, 1060), (1600, 1080), (1500, 980)], PIEL_SOMBRA, 0.9, 34)
    trazo(c, [(1500, 850), (1600, 1080), (1680, 1260)], 24, mezcla(PIEL, PIEL_LUZ, 0.4))
    trazo(c, [(1520, 860), (1618, 1080), (1700, 1260)], 14, PIEL_SOMBRA)
    cabeza(m, k, ox, oy, "cuello", [1570, 960])
    # Embozo: vueltas de manto que tapan hombros y barbilla baja.
    c = Pluma(m.pieza("embozo", grosor=0.45), 1.12, -186, -290)
    c.forma(suave([(1180, 1260), (1330, 1130), (1560, 1170), (1770, 1120), (1890, 1180), (1960, 1330), (2060, 1500), (2090, 1690), (900, 1690), (960, 1480), (1060, 1350)]), MANTO)
    pliegues = [([(1180, 1270), (1500, 1330), (1880, 1190)], 46, MANTO_SOMBRA), ([(1230, 1210), (1540, 1262), (1850, 1160)], 34, MANTO_LUZ), ([(1090, 1370), (1500, 1450), (1960, 1330)], 60, MANTO_SOMBRA),
                ([(1120, 1330), (1500, 1400), (1930, 1280)], 30, MANTO_LUZ), ([(1000, 1500), (1480, 1580), (2030, 1480)], 66, MANTO_SOMBRA), ([(1030, 1450), (1500, 1525), (2000, 1420)], 34, MANTO_LUZ),
                ([(1300, 1160), (1380, 1400), (1330, 1690)], 22, MANTO_SOMBRA), ([(1760, 1140), (1740, 1400), (1820, 1690)], 24, MANTO_SOMBRA)]
    for q, g, tono in pliegues:
        c.dentro(lambda q=q, g=g, tono=tono: trazo(c, q, g, mezcla(MANTO, tono, 0.85)))
    for _ in range(60):  # hilos jalados y polvo
        x, y = azar.uniform(960, 2050), azar.uniform(1180, 1680)
        c.dentro(lambda: c.linea([(x, y), (x + azar.uniform(10, 34), y + azar.uniform(-6, 6))], 3, mezcla(MANTO_LUZ, "#c0704f", azar.uniform(0, 0.8))))
    return m


def previa(m, ruta, fondo="#d8c070"):
    """Las capas apiladas como están en el dibujo, y su silueta en negro."""
    im = Image.new("RGBA", m.capas[0][1].im.size, (0, 0, 0, 0))
    for _, c in m.capas:
        im.alpha_composite(c.im)
    im = im.resize((m.ancho, m.alto), Image.LANCZOS)
    negro = Image.new("RGBA", im.size, (0, 0, 0, 255))
    negro.putalpha(im.getchannel("A"))
    hoja = Image.new("RGBA", (2 * m.ancho, m.alto), fondo)
    hoja.alpha_composite(im)
    hoja.alpha_composite(negro, (m.ancho, 0))
    hoja.convert("RGB").save(ruta)


if __name__ == "__main__":
    previa({"cuerpo": cuerpo, "busto": busto}[sys.argv[1]](1.0), sys.argv[2])
