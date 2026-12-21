"""Caras. De frente, por medidas (`Cara`): ojos con iris, párpados y bocas, cada uno en su
detalle para la mirada, el parpadeo y el habla. De perfil, en la medida de la cabeza
(coronilla en y = 50, barbilla en 985, nariz a la derecha): cráneo, planos, nariz, labios
y oreja.
"""
import math
from dataclasses import dataclass

from PIL import Image, ImageChops, ImageDraw, ImageFilter

from taller.lienzo import SS, elipse, suave
from taller.paleta import mezcla, rgb
from taller.pincel import parche, trazo


@dataclass(frozen=True)
class Cara:
    """Una cara de frente: `eje` vertical, altura de los ojos y de la boca, y sus colores."""
    eje: float
    ojos: float
    boca: float
    tinta: str
    sombra: str  # de la piel
    iris: tuple  # borde, centro, orilla, fibra oscura, fibra clara
    ceja: tuple  # oscuro, claro


# --- De frente ------------------------------------------------------------------------

def ojos(m, c, cara, actua, azar):
    """Blanco, iris, párpados y cejas sobre la capa `c`. Con `actua`, cada parte en su
    detalle: el iris entero, para que se corra dentro del blanco, y encima los párpados."""
    blanco, iris, linea, ceja = (m.detalle(n) if actua else c for n in ("ojos", "iris", "parpados", "cejas"))
    borde, centro, orilla, fibra, fibra_clara = cara.iris
    tinta, sombra_piel = cara.tinta, cara.sombra
    for l in (-1, 1):
        def p(dx, dy):
            return (cara.eje + l * dx, cara.ojos + dy)
        blanco.forma(suave([p(52, 8), p(78, -15), p(112, -24), p(146, -14), p(168, -2), p(146, 15), p(110, 22), p(74, 17)]), "#f1e6dd")
        cx, cy = p(109, -2)
        recorte = Image.new("L", c.im.size, 0)
        ImageDraw.Draw(recorte).polygon([(x * SS, y * SS) for x, y in suave([p(52, 8), p(78, -15), p(112, -24), p(146, -14), p(168, -2), p(146, 15), p(110, 22), p(74, 17)])], fill=255)
        ojo = Image.new("RGBA", c.im.size, (0, 0, 0, 0))
        d = ImageDraw.Draw(ojo)
        def circulo(x, y, r, color):
            d.ellipse([(x - r) * SS, (y - r) * SS, (x + r) * SS, (y + r) * SS], fill=color)
        circulo(cx, cy, 27, rgb(borde) + (255,))
        for k in range(24):
            circulo(cx, cy + k * 0.22, 25 - k * 0.55, mezcla(centro, orilla, k / 23) + (255,))
        for k in range(40):  # fibras
            a = 2 * math.pi * k / 40 + azar.uniform(-0.05, 0.05)
            r0, r1 = 11, azar.uniform(17, 24)
            d.line([((cx + math.cos(a) * r0) * SS, (cy + math.sin(a) * r0) * SS), ((cx + math.cos(a) * r1) * SS, (cy + math.sin(a) * r1) * SS)],
                   fill=mezcla(fibra, fibra_clara, azar.random()) + (255,), width=SS)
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
            trazo(ceja, [p(x, y + 6), p(x + 11, y - 1), p(x + 25, y - 4 + 5 * t)], azar.uniform(2.6, 4.6), mezcla(*cara.ceja, azar.random() * 0.6), pasos=4)


def parpado(m, cara, nombre, piel, linea, pestanas):
    """Detalle que tapa los dos ojos con la piel de antes de dibujarlos (`piel`) hasta la
    `linea` del párpado. Se prende y apaga con una pista `visible`."""
    c = m.detalle(nombre)

    def p(l, dx, dy):
        return (cara.eje + l * dx, cara.ojos + dy)
    mascara = Image.new("L", c.im.size, 0)
    tapa = [(38, 12), (62, -26), (96, -40), (130, -42), (176, -30), (212, -34), (206, 2), (184, 8)] + linea[::-1]
    for l in (-1, 1):
        ImageDraw.Draw(mascara).polygon([(x * SS, y * SS) for x, y in (p(l, *q) for q in tapa)], fill=255)
    parche(c, piel, mascara.filter(ImageFilter.GaussianBlur(2.5 * SS)))
    for l in (-1, 1):
        def p(dx, dy, l=l):
            return (cara.eje + l * dx, cara.ojos + dy)
        # Luz sobre el globo del ojo, pliegue, orilla y pestañas.
        c.velo(elipse(*p(106, linea[2][1] - 18), 34, 9), "#f3c8a4", 0.45, 6)
        trazo(c, [p(62, -14), p(92, -27), p(126, -30), p(160, -20), p(184, -6)], 4, "#8d4a40")
        trazo(c, [p(*q) for q in linea], 11, cara.tinta, lambda t: 0.3 + 0.85 * t * (1.15 - t) * 2)
        for k in range(8):
            t = k / 7
            x, y = linea[2][0] + (linea[-1][0] - linea[2][0]) * t, linea[2][1] + (linea[-1][1] - linea[2][1]) * t ** 1.6
            trazo(c, [p(x, y), p(x + 8, y + pestanas * 0.6), p(x + 17 + 5 * t, y + pestanas)], 4, cara.tinta, lambda t: 1 - t, pasos=5)


def recortado(capa, color, puntos, mascara):
    """Pinta la forma solo donde `mascara` (imagen L) lo deja."""
    m = Image.new("L", capa.im.size, 0)
    ImageDraw.Draw(m).polygon([(x * SS, y * SS) for x, y in puntos], fill=255)
    capa.im.paste(Image.new("RGBA", capa.im.size, rgb(color) + (255,)), (0, 0), ImageChops.multiply(m, mascara))


def boca(m, cara, nombre, piel, ancho, abre=0, sonrie=0, dientes=False, lengua=False):
    """Una boca dibujada sobre la piel limpia, para cambiarla por la del rostro con una
    pista `visible`. `ancho`: del centro a la comisura; `abre`: hueco entre los labios."""
    eje, tinta = cara.eje, cara.tinta
    c = m.detalle(nombre)
    mascara = Image.new("L", c.im.size, 0)
    ImageDraw.Draw(mascara).polygon([(x * SS, y * SS) for x, y in elipse(eje, cara.boca + 2, 92, 36)], fill=255)
    mascara = mascara.filter(ImageFilter.GaussianBlur(5 * SS))
    parche(c, piel, mascara)
    y, a = cara.boca, ancho
    izq, der = (eje - a, y - 3 - sonrie), (eje + a, y - 4 - sonrie)
    def curva(hondo, s):  # de comisura a comisura, bajando `hondo` al centro
        return [izq] + [(eje + a * u, y + 1 + hondo * (1 - abs(u) ** 2.6) - (3 + s) * abs(u) ** 1.7) for u in (-0.85, -0.6, -0.3, 0, 0.3, 0.6, 0.85)] + [der]
    arriba, abajo = curva(-0.34 * abre, sonrie), curva(0.78 * abre, sonrie)
    arriba, abajo = (suave(q, 12, cerrada=False) for q in (arriba, abajo))
    sube = 0.36 * abre
    arco = suave([izq, (eje - a * 0.46, y - 13 - sube - sonrie * 0.2), (eje - 11, y - 20 - sube), (eje, y - 16 - sube), (eje + 11, y - 20 - sube),
                  (eje + a * 0.48, y - 13 - sube - sonrie * 0.2), der], 12, cerrada=False)
    grueso = 29 - 0.08 * abre - 0.3 * sonrie
    base = suave(curva(0.78 * abre + grueso, sonrie), 12, cerrada=False)
    c.forma(arco + arriba[::-1], "#a3433f").forma(abajo + base[::-1], "#c96557")
    c.velo(elipse(eje - 4, y + 0.78 * abre + grueso * 0.5, a * 0.36, 4.5), "#f5b09a", 0.75, 4)
    if abre:
        hueco = arriba + abajo[::-1]
        dentro = Image.new("L", c.im.size, 0)
        ImageDraw.Draw(dentro).polygon([(x * SS, y * SS) for x, y in hueco], fill=255)
        c.forma(hueco, "#3a141c")
        if lengua:
            recortado(c, "#b1525a", elipse(eje, y + abre * 0.86, a * 0.6, abre * 0.42), dentro)
        if dientes:
            alto = y - 0.34 * abre + min(11, abre * 0.55)
            recortado(c, "#f3e9de", [(eje - a * 0.82, y - 60), (eje + a * 0.82, y - 60), (eje + a * 0.7, alto - 2), (eje, alto + 2), (eje - a * 0.7, alto - 2)], dentro)
        trazo(c, arriba[::6] + [der], 5, tinta)
        trazo(c, abajo[::6] + [der], 3, mezcla("#7c2f30", tinta, 0.4))
    else:
        trazo(c, [(izq[0] - 5, izq[1] - 2)] + arriba[8:-8:8] + [(der[0] + 5, der[1] - 2)], 6, tinta)
    if sonrie:  # el hoyuelo en cada comisura
        for (x, yy), l in ((izq, -1), (der, 1)):
            trazo(c, [(x + l * 5, yy - 9), (x + l * 11, yy - 1), (x + l * 7, yy + 8)], 4, mezcla(rgb(cara.sombra), tinta, 0.3))


# --- De perfil, en la medida de la cabeza ------------------------------------------------

def de_perfil(c, perfil, piel, labios, tinta, malla=False):
    """Cráneo por el `perfil` (de la frente a la nuca), con los planos que la luz de lado
    tiene que encontrar, nariz y labios llenos y cerrados. `piel`: base, luz y sombra;
    `labios`: arriba, abajo y brillo. `malla`: el dibujo da color a una cabeza en 3D, que
    ya trae el pliegue bajo el labio: su línea, vista de frente, cruzaría la barbilla."""
    base, luz, sombra = piel
    c.forma(suave(perfil + [(330, 620), (210, 560), (160, 420), (190, 250), (300, 120), (480, 60)], 10), base)
    # Planos: sien, hueco de la mejilla, mandíbula, costado de la nariz.
    c.velo([(430, 640), (640, 700), (700, 830), (600, 900), (440, 800)], sombra, 0.5, 34)
    c.velo([(480, 860), (700, 950), (800, 960), (740, 1010), (580, 980), (440, 840)], sombra, 0.75, 20)
    c.velo([(640, 560), (770, 560), (800, 620), (720, 668), (620, 630)], luz, 0.75, 26)
    c.velo([(776, 520), (826, 560), (872, 618), (846, 628), (800, 590)], luz, 0.9, 8)
    c.velo([(812, 880), (826, 930), (806, 968), (776, 940)], luz, 0.6, 14)
    c.velo([(764, 628), (800, 606), (836, 640), (820, 672), (780, 668)], sombra, 0.7, 8)
    # Aleta, narina y surco.
    trazo(c, [(792, 612), (772, 636), (780, 664), (806, 668)], 9, mezcla(sombra, tinta, 0.3))
    trazo(c, [(818, 662), (838, 656), (856, 660)], 11, tinta)
    trazo(c, [(762, 660), (744, 704), (742, 742)], 7, mezcla(base, sombra, 0.75))
    # Labios: la comisura apenas hacia abajo.
    arriba, abajo, brillo = labios
    c.dentro(lambda: c.forma(suave([(742, 778), (790, 742), (832, 716), (862, 730), (866, 762), (830, 777), (790, 776)]), arriba))
    c.dentro(lambda: c.forma(suave([(746, 780), (796, 777), (832, 777), (862, 800), (858, 832), (826, 842), (784, 820)]), abajo))
    c.velo(elipse(836, 808, 17, 9), brillo, 0.8, 5)
    trazo(c, [(752, 782) if malla else (734, 786), (768, 777), (806, 778), (842, 775)], 8, tinta, lambda t: 0.5 + 0.5 * math.sin(math.pi * t))
    if not malla:
        trazo(c, [(776, 862), (800, 868), (814, 864)], 9, sombra)


def _en_oreja(puntos):
    """De como se dibujó a su lugar: de poco abajo de la ceja a la base de la nariz."""
    return [(round(462 + (x - 462) * 1.15), round(440 + (y - 530) * 1.32)) for x, y in puntos]


OREJA = _en_oreja([(420, 560), (470, 530), (506, 560), (500, 625), (468, 680), (440, 712), (420, 690), (418, 620)])


def oreja(c, piel, tinta):
    base, luz, sombra = piel
    c.forma(suave(OREJA), mezcla(base, luz, 0.25))
    trazo(c, _en_oreja([(432, 590), (466, 552), (492, 572), (486, 625), (460, 668)]), 10, sombra)
    trazo(c, _en_oreja([(446, 620), (468, 606), (466, 640), (446, 672)]), 12, mezcla(sombra, tinta, 0.35))
