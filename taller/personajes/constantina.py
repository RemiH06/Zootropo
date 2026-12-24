"""María Constantina, de *Cinnamon Extract* (Remi): caminante ciega, vendas en los ojos y
en el pecho, ropa de mendiga, flauta travesera y guadaña de eslabones.

Dos dibujos por código: `cuerpo`, de perfil y por articulaciones, para caminar, y
`busto`, el mismo perfil de cerca. La cabeza es una sola función para los dos. Aquí va
lo suyo: medidas, paleta, ropa, caminata y lo que solo ella tiene (perfil, marcas, venda,
guadaña, flauta); el cuerpo, la cara, las manos y la ropa en general son de `taller`.

    python -m taller.personajes.constantina busto salida.png
"""
import functools
import math
import random
import sys

import numpy as np

from taller.actuacion import pista
from taller.cara import OREJA, de_perfil, oreja
from taller.esqueleto import limitar
from taller.figura import ANTEBRAZO, BRAZO, CUELLO, DIBUJO, HOMBRO, SUBE, Figura, carne, miembro, sube, subidos
from taller.lienzo import Motivo, Pluma, elipse, previa, suave
from taller.manos import ASTA, puno
from taller import brazo3d, cabeza3d
from taller.calco import MUYBRIDGE, Calco
from taller.paleta import mezcla
from taller.pincel import mechones, perfil_mechon, trazo
from taller.ropa import arrugas, rasgado, tela, vendas

TINTA = "#140b10"
PIEL, PIEL_LUZ, PIEL_SOMBRA = "#7d4a30", "#b9744a", "#43221e"
PELO = ("#0d0a10", "#1d1820", "#4a3b44")
VENDA, VENDA_LUZ, VENDA_SOMBRA = "#cdb995", "#efe1c0", "#8a6f58"
TRAPO, TRAPO_LUZ, TRAPO_SOMBRA = "#6f5a4c", "#94785f", "#3d2f30"
MANTO, MANTO_LUZ, MANTO_SOMBRA = "#25393d", "#41605f", "#131f26"
HIERRO, FILO, HIERRO_SOMBRA = "#4a4a50", "#d9d6c4", "#222228"
CITRINO = "#f0c52e"
PIELES, VENDAS = (PIEL, PIEL_LUZ, PIEL_SOMBRA), (VENDA, VENDA_LUZ, VENDA_SOMBRA)
LABIOS = ("#6b2f2c", "#8f4a3f", "#d58d72")


# --- Cabeza --------------------------------------------------------------------------
# En su propia medida: coronilla en y = 50, barbilla en 985, perfil a la derecha.

PERFIL = [(668, 150), (742, 235), (782, 330), (796, 398), (778, 448), (792, 490), (826, 548), (868, 600), (884, 632), (868, 662),
          (826, 674), (818, 692), (846, 716), (862, 744), (852, 766), (830, 776), (850, 792), (856, 820), (838, 846), (808, 866),
          (812, 898), (818, 936), (800, 976), (752, 1000), (690, 990), (600, 946), (500, 880), (430, 790), (400, 660)]


# Dónde cae cada hito de `cabeza3d` en este dibujo: los del frente, por su punto de
# `PERFIL`; los demás, a ojo sobre el cráneo que tapa el pelo.
HITOS = dict(glabela=3, nasion=4, nariz=8, subnasal=10, labio_sup=13, boca=15, labio_inf=17, surco=19, menton=21)
OTROS_HITOS = dict(coronilla=(520, 52), nuca=(160, 420), frente_alta=(782, 300), oreja_arriba=OREJA[1], oreja_abajo=OREJA[5],
                   oreja_adelante=OREJA[2], oreja_atras=OREJA[7], comisura=(742, 778), base=(752, 1000), gonion=(440, 800))


@functools.cache
def cabeza_3d():
    """La cabeza de MakeHuman ajustada a `PERFIL`, en la medida de la cabeza."""
    return cabeza3d.ajustar(suave(PERFIL[:24], 6, cerrada=False), {n: PERFIL[i] for n, i in HITOS.items()}, OTROS_HITOS)


# Lo que la viste, en el perfil: el contorno de cada masa como está dibujada.
PELO_ATRAS = [(300, 90), (520, 40), (640, 120), (520, 400), (420, 640), (330, 740), (220, 720), (120, 580), (90, 400), (150, 210)]
COPETE = [(640, 92), (742, 190), (770, 300), (700, 360), (560, 372), (430, 420), (330, 520), (220, 500), (130, 400), (130, 240), (250, 90), (440, 10), (560, 24)]
# Las cuatro vueltas de la venda juntas: su orilla de arriba y la de abajo.
VENDA_ARRIBA, VENDA_ABAJO = [(100, 408), (480, 398), (860, 328)], [(100, 550), (480, 592), (860, 580)]
NUCA = [(60, 600), (160, 640), (240, 660), (370, 660)]  # donde acaba el pelo atrás
ARETE = OREJA[5][1] - 712  # el arete sigue al lóbulo
NACE_PELO = [(540, 405), (640, 372), (700, 312), (742, 258), (800, 235)]  # la línea del pelo en la frente
VENDA_ZONA = VENDA_ARRIBA + VENDA_ABAJO[::-1]


@functools.cache
def vestido():
    """Pelo, venda y arete sobre `cabeza_3d`, en la medida de la cabeza: cada uno
    (vértices, triángulos). El pelo crece hacia la coronilla y la nuca, delgado en la
    frente y bajo la venda; la venda se tiende sobre los ojos; el arete cuelga del
    lóbulo."""
    V, T = cabeza_3d()
    oreja_ = lambda m: cabeza3d.dentro(V[:, :2], [(x + m * (x - 462), y + m * (y - 560)) for x, y in OREJA]) & (np.abs(V[:, 2]) > 0.6 * V[:, 2].max())
    craneo = cabeza3d.alisar(V, T, oreja_(0.2))  # la venda y el pelo pasan por detrás de las orejas
    xy = craneo[:, :2]
    venda_ = cabeza3d.dentro(xy, VENDA_ZONA)
    pelo_ = np.where(V[:, 0] > 540, xy[:, 1] < np.interp(xy[:, 0], *zip(*NACE_PELO)), cabeza3d.dentro(xy, PELO_ATRAS) | cabeza3d.dentro(xy, COPETE) | venda_)
    pelo_ = pelo_ & ~((np.abs(xy[:, 0] - 462) < 90) & (xy[:, 1] > 560))  # ni bajo la oreja
    arriba = np.clip((410 - 0.1 * (V[:, 0] - 130) - V[:, 1]) / 260, 0, 1)
    atras = np.clip((790 - V[:, 0]) / 260, 0, 1)
    P, S = cabeza3d.casco(craneo, T, pelo_, np.where(venda_, 3, 8 + 32 * arriba * atras), suavizado=10)  # bajo la venda, aplastado
    P = cabeza3d.a_la_linea(P, S, NACE_PELO, 45, desde=540)
    pelo = cabeza3d.a_la_linea(P, S, NUCA, 90, hasta=375), S
    P, S = cabeza3d.casco(craneo, T, venda_, 16, suavizado=150)
    for linea in (VENDA_ARRIBA, VENDA_ABAJO):
        P = cabeza3d.a_la_linea(P, S, linea, 90)
    venda_casco = cabeza3d.asentar(P, S, craneo, T, 9), S
    lobulo = V[(np.hypot(V[:, 0] - OREJA[5][0], V[:, 1] - OREJA[5][1]) < 30) & (V[:, 2] > 0), 2].max()
    gota = [(y + ARETE, r) for y, r in [(704, 1.5), (708, 7), (716, 9), (724, 4), (732, 6), (746, 16), (768, 24), (790, 22), (812, 17), (822, 9), (826, 1.5)]]
    return pelo, venda_casco, cabeza3d.torno(gota, 442, lobulo + 5)


def marcas(c):
    """Las tres marcas de Amari asoman bajo la venda."""
    for k, (x, y, l) in enumerate(((690, 560, 92), (722, 560, 104), (752, 556, 74))):
        trazo(c, [(x, y), (x + 6, y + l * 0.5), (x - 4, y + l)], 10 - 2 * k % 3, "#c98a6a", lambda t: 1 - 0.8 * t)
        trazo(c, [(x + 7, y), (x + 13, y + l * 0.5), (x + 2, y + l)], 4, PIEL_SOMBRA, lambda t: 1 - 0.8 * t)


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


def cabeza(m, k, ox, oy, padre, pivote, venda=1.0, malla=False):
    """Pelo de atrás, colas de la venda, cara, venda y mechones, en sus piezas.
    `venda`: ancho de las colas; de lejos se exageran o no se leen. `malla`: la cara
    toma su forma de `cabeza_3d` en vez de inflarse, y el dibujo solo le da color."""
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

    if malla:
        return _vestida(m, k, ox, oy, padre, pivote, pluma, p, onda, azar)
    pelo_atras(pluma("pelo atras", padre="cabeza", grosor=0.6), azar)

    c = pluma("cabeza", padre=padre, grosor=0.5, pivote=pivote,
              relieve=[dict(x=p(700, 610)[0], y=p(700, 610)[1], altura=26 * k, radio=110 * k), dict(x=p(690, 470)[0], y=p(690, 470)[1], altura=-24 * k, radio=90 * k)])
    de_perfil(c, PERFIL, PIELES, LABIOS, TINTA)
    marcas(c)
    c = pluma("oreja", padre="cabeza", perfil="bisel", radio=max(2, 16 * k))
    oreja(c, PIELES, TINTA)
    arete(pluma("arete", padre="oreja", grosor=0.9, pivote=p(442, 706 + ARETE)))
    c = pluma("venda", padre="cabeza", perfil="bisel", radio=max(2, 20 * k))
    venda_ojos(c, azar)
    nudo(pluma("nudo", padre="cabeza", grosor=0.8))
    copete(pluma("copete", padre="cabeza", grosor=0.55), azar)
    mechones_sueltos(pluma, k, p, onda, azar)


def _vestida(m, k, ox, oy, padre, pivote, pluma, p, onda, azar):
    """La cabeza en 3D (`cabeza_3d`) y lo que la viste (`vestido`), cada cosa en su
    pieza `malla` cosida a ella. El nudo sigue como pieza inflada en su plano medio,
    debajo de la cabeza: solo se ve lo que se sale atrás. Los mechones del copete y de la
    nuca nacen del pelo hacia los dos lados (`mechones_3d`); los sueltos del frente caen repartidos en la frente."""
    V, T = cabeza_3d()
    centro = V[np.unique(T)].mean(0)
    nudo(pluma("nudo", padre="cabeza", grosor=0.8))
    c = pluma("cabeza", padre=padre, pivote=pivote, malla=cabeza3d.asset(V, T, k, ox, oy))
    c.forma(cabeza3d.envolvente(V, T), PIEL)  # la malla se sale del dibujo: toda toma color
    de_perfil(c, PERFIL, PIELES, LABIOS, TINTA, malla=True)
    marcas(c)  # de lado, caen en las dos mejillas
    # Más clara que la cara: su lado recibe la luz rasante y se perdería en la sombra.
    oreja(c, (mezcla(PIEL, PIEL_LUZ, 0.75), mezcla(PIEL_LUZ, "#ffd9a8", 0.35), PIEL_SOMBRA), TINTA)  # sobre la oreja de la malla, que el ajuste puso bajo la dibujada
    pelo, venda_casco, gota = vestido()

    def casco(nombre, forma, color, abierta=True, **a):
        c = pluma(nombre, padre="cabeza", malla=cabeza3d.asset(*forma, k, ox, oy, centro if abierta else None), **a)
        return c.forma(cabeza3d.envolvente(*forma), color)
    c = casco("pelo", pelo, PELO[1])
    pelo_atras(c, random.Random(41))
    copete(c, random.Random(37))
    arriba, nuca = mechones_3d()
    for nombre, lista, semilla in (("copete", arriba, 37), ("pelo atras", nuca, 41)):
        c = casco(nombre, cabeza3d.juntar([cabeza3d.mecha(q, a + 9, perfil_mechon, g) for q, a, g in lista]), PELO[1], abierta=False)
        mechones(c, [([(x, y) for x, y, _ in q], a) for q, a, _ in lista], PELO, random.Random(semilla))
    venda_ojos(casco("venda", venda_casco, VENDA), random.Random(43))
    arete(casco("arete", gota, CITRINO, abierta=False, pivote=p(442, 706 + ARETE)))
    mechones_sueltos(pluma, k, p, onda, azar, casco)


# Los mechones del copete que se salen de la cabeza, y a qué z van la raíz y la punta. Cada
# uno tiene su par del otro lado, más corto, para que de perfil mande el dibujado.
PUAS = [([(560, 130), (420, 60), (300, 10), (190, -50)], 96, 30, 120), ([(460, 110), (300, 70), (150, 70), (30, 20)], 104, -60, -170),
        ([(380, 180), (210, 180), (80, 210), (-40, 190)], 100, 110, 210), ([(340, 280), (200, 320), (90, 390), (-10, 400)], 92, -170, -250),
        ([(620, 140), (540, 60), (470, -20), (410, -90)], 70, -10, -50)]


@functools.cache
def mechones_3d():
    """Copete y nuca: dos listas de (puntos con z, ancho, grueso)."""
    arriba = []
    for puntos, ancho, z0, z1 in PUAS:
        z = [z0 + (z1 - z0) * t / 3 for t in range(4)]
        arriba.append(([(x, y, c) for (x, y), c in zip(puntos, z)], ancho, 0.7))
        (rx, ry), corto = puntos[0], 0.8
        arriba.append(([(rx + corto * (x - rx) + 30, ry + corto * (y - ry) + 24, -1.15 * c - 20) for (x, y), c in zip(puntos, z)], ancho * 0.9, 0.7))
    V, T = cabeza_3d()
    azar = random.Random(53)
    # El que vuela atrás, su par, y un fleco que nace bajo la venda, de oreja a oreja.
    nuca = [([(200, 300, 40), (100, 440, 60), (60, 570, 70), (20, 640, 80)], 88, 0.7), ([(210, 300, -60), (120, 440, -90), (85, 550, -100), (60, 610, -110)], 80, 0.7)]
    for i in range(-6, 7):
        z, largo = 42 * i + azar.uniform(-10, 10), azar.uniform(110, 230)
        ys = [545 + largo * t / 3 for t in range(4)]
        nuca.append(([(cabeza3d.espalda(V, T, y, z) + d, y, z + azar.uniform(-14, 14)) for y, d in zip(ys, (34, 10, 0, -6))], 40, 2.2))
    return arriba, nuca


def pelo_atras(c, azar):
    c.forma(suave(PELO_ATRAS), PELO[1])
    mechones(c, [([(260, 380), (190, 560), (170, 700), (205, 800)], 92), ([(340, 460), (300, 640), (290, 760), (330, 846)], 84),
                 ([(200, 300), (100, 440), (60, 570), (20, 640)], 88), ([(420, 520), (400, 660), (392, 750), (420, 806)], 60)], PELO, azar)


def arete(c):
    """Lo único citrino que se le ve."""
    en = lambda puntos: [(x, y + ARETE) for x, y in puntos]
    c.forma(elipse(442, 716 + ARETE, 9, 12), "#c9a24a").forma(suave(en([(442, 722), (466, 768), (460, 812), (442, 826), (424, 812), (418, 768)])), CITRINO)
    c.forma(en([(440, 736), (452, 770), (442, 800), (432, 770)]), "#fff2a6")


def nudo(c):
    c.forma(suave([(120, 440), (190, 430), (214, 480), (200, 540), (140, 548), (104, 500)]), mezcla(VENDA, VENDA_SOMBRA, 0.25))
    trazo(c, [(128, 452), (168, 490), (150, 540)], 12, VENDA_SOMBRA)


def copete(c, azar):
    """Masa grande despeinada, con la raya rota."""
    c.forma(suave(COPETE), PELO[1])
    mechones(c, [([(560, 130), (420, 60), (300, 10), (190, -50)], 96), ([(460, 110), (300, 70), (150, 70), (30, 20)], 104),
                 ([(380, 180), (210, 180), (80, 210), (-40, 190)], 100), ([(340, 280), (200, 320), (90, 390), (-10, 400)], 92),
                 ([(620, 140), (540, 60), (470, -20), (410, -90)], 70), ([(520, 250), (400, 330), (350, 440), (300, 560)], 78),
                 ([(640, 210), (520, 240), (440, 330), (420, 450)], 66)], PELO, azar)


# A qué z cae cada punto de los mechones sueltos, de su lado (z > 0) al lejano.
Z_MECHONES = ((60, 40, 20, 30), (120, 165, 205, 235), (200, 290, 320, 330), (-40, -90, -130, -150))


def mechones_sueltos(pluma, k, p, onda, azar, casco=None):
    """Los de enfrente van sueltos: con viento se van atrás, sin él caen sobre la venda.
    `casco`: con la cabeza en 3D, el que hace piezas `malla`; cada uno cae en su lugar de
    la frente (`Z_MECHONES`) y no todos en el plano medio."""
    frente = [((690, 170), [(690, 170), (770, 270), (800, 400), (778, 540)], 74, 0.0), ((640, 140), [(640, 140), (716, 280), (724, 430), (690, 590)], 88, 0.35),
              ((560, 190), [(560, 190), (620, 330), (612, 470), (566, 620)], 84, 0.7), ((700, 200), [(700, 200), (800, 250), (862, 340), (880, 430)], 50, 0.55)]
    for i, (raiz, puntos, ancho, fase) in enumerate(frente):
        ajustes = dict(pivote=p(*raiz), onda=onda(80, 34, 420, 1.5 + 0.17 * i, fase))
        if casco:
            forma = cabeza3d.mecha([(x, y, z) for (x, y), z in zip(puntos, Z_MECHONES[i])], ancho + 9, perfil_mechon)
            c = casco(f"mechon {i + 1}", forma, PELO[0], abierta=False, **ajustes)
        else:
            c = pluma(f"mechon {i + 1}", padre="cabeza", perfil="bisel", radio=max(2, 16 * k), **ajustes)
        mechones(c, [(puntos, ancho)], PELO, azar)


# --- Cuerpo entero -------------------------------------------------------------------

ANCHO, ALTO = 2100, 1700
MEDIDAS = DIBUJO  # el cuerpo de `taller.figura` está dibujado en las suyas
# Calcada de la mujer que camina en la lámina 13 de Muybridge, a paso lento: el mismo
# paso largo en sus piernas a 0.78 m/s y su brazo de codo doblado; la pelvis carga cada paso.
# La pelvis gira ±4° en planta y cae ±5° del lado de la pierna en el aire, lo típico de
# una marcha normal (no se ve en la lámina, que es de perfil): el sube y baja de la cadera
# pasa de 4.9 a 4.0 cm (en la lámina, 2.6).
PELVIS = (4.0, 5.0)
CAMINATA = Calco(MEDIDAS, MUYBRIDGE, velocidad=0.78, balanceo=2.5, pelvis=PELVIS, dedos=True)
INCLINA = 7.5  # grados que el torso va hacia adelante; en la lámina no se mece más que el ruido
# Los largos del brazo (V2-37), de Drillis y Contini con la estatura de Constantina (1.715
# m): de lo alto del hombro al codo 0.186, antebrazo 0.146 y mano 0.108; el húmero va de la
# articulación, 5 cm bajo lo alto del hombro. Estaban 1.9, 3.1 y 3.2 cm cortos.
HUMERO, ANTEBRAZO_L, MANO_L = 163.0, 150.0, 111.0


def _alarga(a, b, largo):
    """El punto a `largo` de `a`, hacia `b`."""
    l = math.dist(a, b)
    return tuple(p + (q - p) * largo / l for p, q in zip(a, b))


# El brazo suelto, en la dirección dibujada, con los largos de arriba; cuelga del hombro y sube con él.
CODO_LEJANO = _alarga(HOMBRO, (968, 920 - SUBE), HUMERO)
MANO_LEJANA = _alarga(CODO_LEJANO, (990 + CODO_LEJANO[0] - 968, 1050 + CODO_LEJANO[1] - 920 + SUBE), ANTEBRAZO_L)
# El cercano: el puño cierra a `AGARRE` del asta con los dedos a 90° de ella (`DIAGONAL`
# 0). Para eso el antebrazo también va a 90° del asta, y solo cabe con el brazo adelante
# (27°) si el asta se apoya en el trapecio, 50 px sobre la articulación del hombro: sobre
# ella, la única pose sin torcer la muñeca más de sus 20° era el puño pegado al hombro.
# El codo queda hacia la cámara lo que le falta al húmero para medir lo que el lejano; los
# ángulos los saca `brazo3d.alcanzar`.
AGARRE, DIAGONAL = 0.099, 0.0
# Cuánto rueda el puño sobre el asta: a -15° la muñeca queda recta (agarre de fuerza); a
# 25°, como estaba dibujado, se extendía 54.5° (Remi, 2026-12-21).
GIRO_PUNO = -15
# Como se dibujó el cercano: el codo (con el húmero de antes, 151.6 px) y la muñeca. El codo
# de verdad sale de los largos nuevos (`agarre`); `CODO_CERCANO` es su vista.
CODO_DIBUJO, MANO_CERCANA = (1054, 893 - SUBE), (1110, 793 - SUBE)
MANOS = dict(lejano=MANO_L, cercano=MANO_L)  # eran 92 y 105, como estaban dibujadas
VUELTA = 25  # grados que la palma de la mano suelta ve hacia adelante
HOMBRO_MECE = (5.0, 3.0)  # px que la clavícula lleva el hombro adelante y atrás: suelto, cargando
# Lo más que el asta se mece sobre el trapecio, en grados (estimado, sin fuente). Lo mueve
# el sube y baja del paso: el peso de la guadaña está lejos del hombro, atrás y arriba, y
# al acelerar el hombro hacia arriba la cabeza se queda abajo (`mece_asta`).
MECE_ASTA = 0.8


@functools.cache
def _aceleracion(n=240, normal=True):
    """La aceleración del sube y baja de la cadera en un ciclo, en `n` fases, a ±1 (o en
    m/s², sin `normal`): solo su armónico del paso (dos por ciclo). Entera son golpes en
    cada pisada; la mano que sostiene el asta los amortigua, y lo que queda es la fase."""
    y = np.array([v for _, v in CAMINATA.claves(CAMINATA.ciclo, n / CAMINATA.ciclo)[("mueve_y", "cadera")]])[:n]
    a = (np.roll(y, -1) - 2 * y + np.roll(y, 1)) / (CAMINATA.ciclo / n) ** 2 / MEDIDAS.metro  # hacia abajo, positivo
    f = np.fft.rfft(a)
    f[:2], f[3:] = 0, 0
    a = np.fft.irfft(f, n)
    return a / np.abs(a).max() if normal else a


# Lo que tensa cargar la guadaña (A5, la activación). El asta se apoya en el trapecio y la
# cabeza de hierro pesa atrás, lejos: el asta tiende a girar con la cabeza hacia abajo y
# el puño hacia arriba, así que la mano jala hacia abajo. Con el codo doblado y el puño
# adelante del hombro, eso lo aguantan los que extienden el codo y el hombro: el tríceps y
# el deltoides de atrás (no el bíceps). Pesos y fuerzas máximas, estimados, sin fuente:
# hoja de hierro 1.5 kg en la cabeza, asta con cadenas 1.5 kg a la mitad; un brazo de
# mujer extiende el codo con 30 N·m y el hombro con 45 N·m en una contracción máxima.
PESO_HOJA, PESO_ASTA = 1.5, 1.5
FUERZA = {"triceps": ("codo", 30.0), "deltoides-posterior": ("hombro", 45.0)}


def _apoyo():
    """Dónde se apoya el asta en el trapecio: su punto más cercano al hombro."""
    dx, dy = CABEZA_G[0] - PUNO[0], CABEZA_G[1] - PUNO[1]
    s = ((HOMBRO[0] - PUNO[0]) * dx + (HOMBRO[1] - PUNO[1]) * dy) / (dx * dx + dy * dy)
    return en_asta(s)


def tension(fase):
    """{músculo: de 0 a 1}, qué tan tenso va cada uno del brazo que carga. La mano jala lo
    que equilibra el peso de la guadaña sobre el apoyo, con la gravedad más la aceleración
    del paso (cuando el hombro acelera hacia arriba, pesa más); ese jalón por su palanca
    hasta el codo y hasta el hombro, entre lo más que dan, es la tensión."""
    a = _aceleracion(normal=False)
    n = len(a)
    g = 9.81 - float(np.interp((fase % 1) * n, np.arange(n + 1), np.r_[a, a[0]]))
    x0, metro = _apoyo()[0], MEDIDAS.metro
    momento = g * (PESO_HOJA * (x0 - CABEZA_G[0]) + PESO_ASTA * (x0 - (PUNO[0] + CABEZA_G[0]) / 2)) / metro
    mano = en_asta(AGARRE)
    jalon = momento / ((mano[0] - x0) / metro)  # N, hacia abajo en la mano
    palanca = {"codo": (mano[0] - codo_cercano()[0]) / metro, "hombro": (mano[0] - HOMBRO[0]) / metro}
    return {m: min(1.0, jalon * palanca[donde] / maximo) for m, (donde, maximo) in FUERZA.items()}


def mece_asta(fase):
    """Grados que gira el asta en el hombro (`rotacion`): cuando el hombro acelera hacia
    abajo, la cabeza de la guadaña, atrás y arriba, sube (a favor de las manecillas)."""
    a = _aceleracion()
    n = len(a)
    return MECE_ASTA * float(np.interp((fase % 1) * n, np.arange(n + 1), np.r_[a, a[0]]))


# La mano suelta es un péndulo colgado de la muñeca: la jalan la gravedad, el resorte de
# la muñeca hacia su ángulo dibujado, su amortiguamiento y la aceleración de la muñeca.
# Del segmento de la mano de Winter (*Biomechanics and Motor Control of Human Movement*,
# tabla 4.1, de Dempster 1955), de la muñeca al segundo nudillo: el centro de masa a 0.506
# y el radio de giro en la muñeca a 0.587; el nudillo, a 0.75 de la punta del medio
# (supuesto). `RESORTE` es la rigidez entre m·g·d, medida en la lámina 13 con el brazo
# lejano contra el fondo (cuadros 2 a 6, bordes con dos umbrales): de 0.4 a 2.3, mediana
# 1.3. `AMORTIGUA` (fracción del crítico) es estimado; cambia poco el resultado.
RESORTE, AMORTIGUA = 1.3, 0.3
DEDOS = 0.65  # cuánto siguen los dedos el mecido de la mano (16 y 10 de las poses de antes)


@functools.cache
def _muneca(n=240, ciclos=6, pasos=8):
    """Grados de la mano respecto al antebrazo en el plano de la imagen, en `n` fases del
    ciclo; negativos con la mano atrás. El brazo, de la lámina, en el mundo; el hombro
    sube y baja con la cadera."""
    cam, r = CAMINATA, np.radians
    g, largo = 9.81 * cam.medidas.metro, 0.75 * MANOS["lejano"]
    d, giro = 0.506 * largo, 0.587 * largo
    u = np.arange(n) / n
    cadera = np.array([v for _, v in cam.claves(cam.ciclo, n / cam.ciclo)[("mueve_y", "cadera")]])[:n]
    hombro, antebrazo = r(np.array([cam.brazo(f) for f in u])).T
    l2 = math.dist(CODO_LEJANO, MANO_LEJANA)
    x = HUMERO * np.sin(hombro) + l2 * np.sin(antebrazo)
    y = cadera + HUMERO * np.cos(hombro) + l2 * np.cos(antebrazo)
    dt = cam.ciclo / n

    def derivada(s, orden):
        # Periódica y sin el ruido de las claves: seis armónicos.
        s = (np.roll(s, -1) - np.roll(s, 1)) / (2 * dt) if orden == 1 else (np.roll(s, -1) - 2 * s + np.roll(s, 1)) / dt ** 2
        f = np.fft.rfft(s)
        f[7:] = 0
        return np.fft.irfft(f, n)
    ax, ay, va = derivada(x, 2), derivada(y, 2), derivada(antebrazo, 1)
    inercia = giro ** 2 / d  # todo entre m·d
    c = 2 * AMORTIGUA * math.sqrt(g * (1 + RESORTE) / inercia) * inercia

    def aceleracion(j, p, v):
        return (-g * math.sin(p) - RESORTE * g * (p - antebrazo[j]) - c * (v - va[j])
                - (ax[j] * math.cos(p) - ay[j] * math.sin(p))) / inercia
    p, v, h, salida = antebrazo[0], 0.0, dt / pasos, np.zeros(n)
    for _ in range(ciclos):  # el amortiguamiento borra el arranque en menos de un ciclo
        for j in range(n):
            for _ in range(pasos):  # Runge-Kutta 4
                k1 = aceleracion(j, p, v)
                k2 = aceleracion(j, p + h / 2 * v, v + h / 2 * k1)
                k3 = aceleracion(j, p + h / 2 * (v + h / 2 * k1), v + h / 2 * k2)
                k4 = aceleracion(j, p + h * (v + h / 2 * k2), v + h * k3)
                p, v = p + h * (v + h / 6 * (k1 + k2 + k3)), v + h / 6 * (k1 + 2 * k2 + 2 * k3 + k4)
            salida[j] = p
    return np.degrees(salida - antebrazo)


def muneca(fase):
    """La mano suelta respecto al antebrazo, en grados del plano de la imagen (`_muneca`)."""
    m = _muneca()
    n = len(m)
    return float(np.interp((fase % 1) * n, np.arange(n + 1), np.r_[m, m[0]]))


def caminar(duracion, fps, inicio=0.0):
    """Pistas de su caminata: las piernas y la cadera, el torso derecho aunque la pelvis
    se mece, la cabeza, el brazo suelto calcado con su mano y la guadaña que se mece,
    cuadro a cuadro."""
    k = CAMINATA.claves(duracion, fps, inicio)

    def pon(parametro, pieza, t, v):
        k.setdefault((parametro, pieza), []).append((t, round(v, 3)))
    huesos, carga, tensa, suelta = {}, {}, {}, brazo3d.pose_de_la_mano("SUELTA")
    media = -float(_muneca().mean()) / math.cos(math.radians(VUELTA))
    dibujado = brazo3d.cintura(agarre()[0], MEDIDAS.metro)  # el cercano, como se dibujó

    def dobla(hueso, giro, t, v):
        huesos.setdefault((hueso, giro), []).append((t, round(v, 3)))
    for i in range(round(duracion * fps) + 1):
        t = i / fps
        fase = t / CAMINATA.ciclo + inicio
        doble = math.sin(4 * math.pi * fase + 0.6)
        # El torso descuenta la pelvis que hereda: en el mundo va siempre igual de inclinado.
        pon("rotacion", "torso", t, INCLINA - CAMINATA.giro(fase))
        pon("rotacion", "cuello", t, -1.5 - 0.6 * doble)
        pon("rotacion", "cabeza", t, -2.5 - 0.9 * math.sin(4 * math.pi * fase + 0.1))
        # El brazo, a los ángulos de la lámina en el mundo: se descuenta lo que se inclina
        # el torso que lo lleva.
        hombro, antebrazo = CAMINATA.brazo(fase)
        suelto = brazo3d.ritmo({("humero", "flexion"): hombro + INCLINA})
        for (h, g), v in suelto.items():
            dobla(h, g, t, v)
        dobla("antebrazo", "flexion", t, antebrazo - hombro)
        # La mano cuelga de la muñeca como péndulo; con la palma girada `VUELTA`, cada
        # grado de abducción mueve cos(VUELTA) en la imagen. Los dedos se mecen con ella
        # (0.65 de lo que se aparta de su promedio), como antes.
        mano = -muneca(fase) / math.cos(math.radians(VUELTA))
        dobla("mano", "abduccion", t, mano)
        for q in ("indice-1", "medio-1", "anular-1", "menique-1"):
            dobla(q, "abduccion", t, suelta[q, "abduccion"] - DEDOS * (mano - media))
        # El asta se mece con el paso y el brazo que la carga gira con ella en el hombro.
        asta = round(mece_asta(fase), 3)
        pon("rotacion", "asta", t, asta)
        for (h, g), v in agarre(asta)[0].items():
            if (h, g) in AGARRE_ALCANZA:
                carga.setdefault((h, g), []).append((t, round(v, 3)))
        # La clavícula adelanta el hombro con el brazo; el cercano, que carga, va al revés y
        # menos. Encima, lo que la lleva el omóplato (`brazo3d.cintura`), desde como se dibujó.
        x, y = brazo3d.cintura(suelto, MEDIDAS.metro)
        pon("mueve_x", "clavicula-lejano", t, -HOMBRO_MECE[0] * CAMINATA.vaiven(fase) + x)
        pon("mueve_y", "clavicula-lejano", t, y)
        x, y = (a - b for a, b in zip(brazo3d.cintura(agarre(asta)[0], MEDIDAS.metro), dibujado))
        pon("mueve_x", "clavicula-cercano", t, HOMBRO_MECE[1] * CAMINATA.vaiven(fase) + x)
        pon("mueve_y", "clavicula-cercano", t, y)
        for m, v in tension(fase).items():
            tensa.setdefault(m, []).append((t, round(v, 4)))
        pon("rotacion", "cadena", t, 5 * math.sin(4 * math.pi * fase - 1.2) - 6)
    k[("rotacion", "hoja")] = k[("rotacion", "asta")]
    quietos = {q: v for q, v in {**suelta, ("radio", "torsion"): VUELTA}.items() if q not in huesos}
    return ([pista(p, *v, pieza=q, curva="lineal") for (p, q), v in k.items()]
            + [dict(pista(g, *v, pieza="brazo-lejano", curva="lineal"), hueso=h) for (h, g), v in huesos.items()]
            + [dict(pista(g, *v, pieza="brazo-cercano", curva="lineal"), hueso=h) for (h, g), v in carga.items()]
            + [dict(pista("activacion", *v, pieza="brazo-cercano", curva="lineal"), musculo=m) for m, v in tensa.items()]
            + brazo3d.pose("brazo-lejano", quietos)
            + brazo3d.pose("brazo-cercano", {q: v for q, v in agarre()[0].items() if q not in AGARRE_ALCANZA}))


# Los ángulos de `brazo3d.alcanzar`: los que cambian cuando el asta se mece.
AGARRE_ALCANZA = {("omoplato", "flexion"), ("omoplato", "abduccion"), ("humero", "flexion"), ("humero", "abduccion"), ("humero", "torsion"), ("antebrazo", "flexion"),
                  ("radio", "torsion"), ("mano", "abduccion"), ("mano", "flexion")}


def _codo(hombro, muneca, cerca):
    """El codo a `HUMERO` del hombro y `ANTEBRAZO_L` de la muñeca (un círculo alrededor
    de la línea entre los dos): el punto del círculo más cercano a `cerca`."""
    S, W, P = (np.array(q, float) for q in (hombro, muneca, cerca))
    d = np.linalg.norm(W - S)
    n = (W - S) / d
    a = (HUMERO ** 2 - ANTEBRAZO_L ** 2 + d * d) / (2 * d)
    v = P - S - a * n
    v -= (v @ n) * n
    return tuple(float(q) for q in S + a * n + math.sqrt(HUMERO ** 2 - a * a) * v / np.linalg.norm(v))


@functools.cache
def agarre(mece=0.0):
    """El brazo cercano con el puño en el asta: (ángulos por hueso, largo del antebrazo).
    El asta va en el plano del hombro (z = 0). `mece`: grados que el asta gira en el
    hombro (`rotacion`, como el núcleo: a favor de las manecillas con y hacia abajo); el
    brazo entero gira lo mismo alrededor del hombro, así el puño no se sale del asta."""
    vista, muneca, codo = _cercano()
    s, c = math.sin(math.radians(mece)), math.cos(math.radians(mece))
    gira = lambda v: (c * v[0] - s * v[1], s * v[0] + c * v[1], v[2])
    en_hombro = lambda p: tuple(h + q for h, q in zip((*HOMBRO, 0.0), gira([p[0] - HOMBRO[0], p[1] - HOMBRO[1], p[2]])))
    codo, muneca = en_hombro(codo), en_hombro(muneca)
    angulos = brazo3d.alcanzar((*HOMBRO, 0.0), codo, muneca, tuple(gira(e) for e in (vista.es, vista.ew, vista.en)))
    return brazo3d.ritmo({**angulos, **brazo3d.pose_de_la_mano("DIAGONAL" if DIAGONAL else "AGARRE")}), math.dist(codo, muneca)


def _cercano():
    """El brazo que carga sin mecer: la `Vista` del puño en el asta, la muñeca y el codo
    (x, y, z), con el codo hacia la cámara lo más cerca del dibujado."""
    antebrazo = [b - a for a, b in zip(CODO_DIBUJO, MANO_CERCANA)]
    vista = puno(MANO_CERCANA, antebrazo, (en_asta(0), (CABEZA_G[0] - PUNO[0], CABEZA_G[1] - PUNO[1])), MANOS["cercano"], GIRO_PUNO, diagonal=DIAGONAL, agarre=en_asta(AGARRE))
    muneca = (*vista.o, -vista((ASTA[0], 0.0, ASTA[1]))[2])
    return vista, muneca, _codo((*HOMBRO, 0.0), muneca, (*CODO_DIBUJO, math.sqrt(151.6 ** 2 - math.dist(HOMBRO, CODO_DIBUJO) ** 2)))


def codo_cercano():
    """Dónde se ve el codo del brazo que carga."""
    return _cercano()[2][:2]


def pierna(fig, lado, azar, sombra):
    """Pantalón roto a media pantorrilla, tobillo y pie vendados."""
    t = lambda c: mezcla(c, TINTA, sombra)
    c = fig.dedos(lado, t(VENDA))  # antes que el pie, que tapa la unión en la bola
    vendas(c, (1066, 1532), (1110, 1546), 22, 13, azar, 0.25, tuple(t(x) for x in VENDAS), TINTA)
    c = fig.pie(lado, t(VENDA), dedos=True)
    vendas(c, (970, 1500), (1086, 1538), 46, 17, azar, 0.25, tuple(t(x) for x in VENDAS), TINTA)
    c = fig.pantorrilla(lado, t(PIEL))
    vendas(c, (991, 1410), (999, 1520), 27, 19, azar, 0.4, tuple(t(x) for x in VENDAS), TINTA)
    borde = rasgado((1066, 1398), (930, 1412), azar, -44, 11)
    c.forma([(955, 1256), (1043, 1256), (1060, 1330)] + borde + [(938, 1330)], t(TRAPO))  # sigue al muslo en la rodilla
    c.velo([(940, 1250), (975, 1250), (965, 1420), (930, 1420)], t(TRAPO_SOMBRA), 0.85, 14)
    arrugas(c, [(950, 1270), (1050, 1390)], t(TRAPO_SOMBRA), 9, azar, 6)
    arrugas(c, [(990, 1270), (1055, 1390)], t(TRAPO_LUZ), 5, azar, 5)
    c = fig.muslo(lado, t(TRAPO))
    c.velo([(930, 1000), (968, 1000), (966, 1300), (938, 1300)], t(TRAPO_SOMBRA), 0.8, 16)
    arrugas(c, [(950, 1040), (1060, 1270)], t(TRAPO_SOMBRA), 12, azar, 7)
    arrugas(c, [(1000, 1040), (1060, 1250)], t(TRAPO_LUZ), 6, azar, 6)
    # Remiendo con puntadas.
    q = [(1004, 1170), (1048, 1162), (1052, 1216), (1010, 1226)]
    c.dentro(lambda: c.forma(q, t("#7f3f35")))
    for a, b in zip(q, q[1:] + q[:1]):
        for k in range(4):
            x, y = a[0] + (b[0] - a[0]) * (k + 0.5) / 4, a[1] + (b[1] - a[1]) * (k + 0.5) / 4
            c.linea([(x - 4, y - 4), (x + 4, y + 4)], 2.5, t(VENDA))


# Guadaña: del puño al frente hasta la cabeza, sobre el hombro.
PUNO, CABEZA_G = (1200, 795 - SUBE), (496, 405 - SUBE)  # el asta va en el trapecio: sube con el hombro


def en_asta(s, d=0.0):
    """Punto a `s` del asta (0 el puño, 1 la cabeza) y a `d` pixeles hacia arriba."""
    dx, dy = CABEZA_G[0] - PUNO[0], CABEZA_G[1] - PUNO[1]
    l = math.hypot(dx, dy)
    return (PUNO[0] + dx * s - dy / l * d * -1 * -1, PUNO[1] + dy * s + dx / l * d)


def guadana(fig, padre, azar):
    """Cuatro tramos de madera unidos por cadenas tensas; la cabeza es media luna, pico y
    lanza en una sola pieza de hierro."""
    c = fig.pieza("hoja", padre=padre, perfil="bisel", radio=7, pivote=HOMBRO)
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

    # Misma piel que el brazo: entre la mano y el asta decide la geometría, dedo por dedo.
    c = fig.pieza("asta", padre=padre, grosor=0.8, piel=True, pivote=HOMBRO)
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
    vendas(c, en_asta(0.22), en_asta(0.34), 15, 13, azar, 0.5, VENDAS, TINTA)
    return c


def sombra_de_puno(asta, malla):
    """Sombra de contacto: el asta se oscurece donde entra y sale del puño, como si la
    mano la apretara. Una franja difusa del tramo que tapa la mano, un poco más ancha:
    lo de debajo no se ve y a los lados queda la sombra que se desvanece."""
    dx, dy = CABEZA_G[0] - PUNO[0], CABEZA_G[1] - PUNO[1]
    l = math.hypot(dx, dy)
    desde = next(i for i, h in enumerate(malla["huesos"]) if h["id"] == "mano")
    mano = np.unique([v for h in malla["huesos"][desde:] for v, w in h["pesos"] if w > 0.5])
    x, y = brazo3d.posada(malla, agarre()[0])[mano, :2].T - np.array([PUNO]).T
    tramo = ((x * dx + y * dy) / l / l)[np.abs(x * dy - y * dx) / l < 12.5]
    a, b = tramo.min() - 0.012, tramo.max() + 0.012
    asta.velo([en_asta(a, 14), en_asta(b, 14), en_asta(b, -14), en_asta(a, -14)], TINTA, 0.75, 7)


def cadena(fig, nombre, padre, x, y, n):
    c = fig.pieza(nombre, padre=padre, perfil="bisel", radio=4, pivote=[x, y], onda=dict(direccion=90, amplitud=14, largo=260, velocidad=0.8, fase=0.2))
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


def brazo(fig, lado, azar, sombra):
    """El brazo entero, del hombro a los dedos, con el antebrazo vendado: una malla en
    reposo que cuelga derecha. La pose, el brazo suelto o el puño en el asta, va en las
    pistas de sus huesos (`caminar`). Devuelve la malla."""
    t = lambda c: mezcla(c, TINTA, sombra)
    largo = agarre()[1] if lado == "cercano" else math.dist(CODO_LEJANO, MANO_LEJANA)
    visto = math.dist(*((codo_cercano(), MANO_CERCANA) if lado == "cercano" else (CODO_LEJANO, MANO_LEJANA)))
    hombro = fig.punto(HOMBRO)
    malla = brazo3d.asset(HUMERO, largo, MANOS[lado], hombro, izquierdo=lado == "lejano")
    c = fig.pieza(f"brazo {lado}", padre=f"clavicula-{lado}", piel=True, pivote=HOMBRO, malla=malla)
    # La imagen da el color (la venda, a las mismas vueltas que escorzada): cubre la silueta de la malla con 3 px de más.
    (x, y), codo, mano = HOMBRO, (HOMBRO[0], HOMBRO[1] + HUMERO), (HOMBRO[0], HOMBRO[1] + HUMERO + largo)
    V, T = np.array(malla["vertices"]) - [fig.dx, fig.dy, 0], np.array(malla["triangulos"])
    c.linea(cabeza3d.envolvente(V, T[V[T][:, :, 1].min(1) > mano[1] - 8]) * 2, 6, t(PIEL))
    c.forma(cabeza3d.envolvente(V, T[V[T][:, :, 1].min(1) > mano[1] - 8]), t(PIEL))
    miembro(c, carne(codo, mano, ANTEBRAZO, 3), t(PIEL))
    vendas(c, (x, codo[1] + largo * 0.33), (x, codo[1] + largo * 0.98), 24, 17 * largo / visto, azar, 0.5, tuple(t(q) for q in VENDAS), TINTA)
    miembro(c, carne(HOMBRO, codo, BRAZO, 3), t(PIEL))
    return malla


def cuerpo(duracion, malla=False, alzada=False):
    """De perfil, entera. `alzada`: para la guardia (`taller.escenas.guardia`); el asta va
    con el torso y no con la clavícula, y como deja el hombro, sin lo que la marca bajo el
    embozo ni la sombra del puño, que se corre por ella."""
    m = Motivo(ANCHO, ALTO, duracion)
    fig = Figura(m, MEDIDAS)
    pieza = fig.pieza
    azar = random.Random(8)
    fig.clavicula("lejano", mezcla(PIEL, TINTA, 0.35))
    brazo(fig, "lejano", azar, 0.35)
    pierna(fig, "lejana", azar, 0.32)
    # El manto: vuela desde los hombros y se deshace en tiras.
    tela(pieza, "manto 2", "torso", sube((985, 720)), (subidos([(990, 706), (880, 730), (740, 800), (590, 850)]), subidos([(975, 800), (900, 900), (800, 1010), (690, 1080)])),
         tuple(mezcla(x, TINTA, 0.3) for x in (MANTO, MANTO_LUZ, MANTO_SOMBRA)), dict(direccion=152, amplitud=46, largo=420, velocidad=0.8, fase=0.5), azar, 110)
    fig.cuello(PIEL, PIEL_SOMBRA)
    cabeza(m, 0.176, 922 + fig.dx, 512 + fig.dy, "cuello", fig.punto(CUELLO), venda=1.5, malla=malla)

    c = torso = fig.torso(VENDA)
    vendas(c, sube((992, 716)), (996, 940), 76, 25, azar, 0.3, VENDAS, TINTA)
    c.velo(subidos([(925, 720), (965, 720), (968, 940), (938, 940)]), VENDA_SOMBRA, 0.75, 16)

    c = fig.cadera(TRAPO)
    c.velo([(920, 920), (962, 920), (960, 1090), (928, 1080)], TRAPO_SOMBRA, 0.8, 14)
    arrugas(c, [(940, 930), (1060, 1060)], TRAPO_SOMBRA, 9, azar, 7)
    pierna(fig, "cercana", azar, 0.0)

    # Faldones rotos sobre la cadera, la faja y lo que cuelga.
    tela(pieza, "faldon atras", "cadera", (955, 925), ([(930, 918), (880, 1010), (830, 1130), (770, 1230)], [(1010, 930), (990, 1050), (950, 1190), (900, 1300)]),
         (mezcla(MANTO, TRAPO, 0.35), MANTO_LUZ, MANTO_SOMBRA), dict(direccion=112, amplitud=38, largo=330, velocidad=1.0, fase=0.15), azar, 80)
    tela(pieza, "faldon frente", "cadera", (1030, 925), ([(985, 925), (985, 1010), (990, 1090), (985, 1160)], [(1062, 922), (1076, 1010), (1080, 1090), (1070, 1150)]),
         (mezcla(MANTO, TRAPO, 0.2), MANTO_LUZ, MANTO_SOMBRA), dict(direccion=92, amplitud=22, largo=260, velocidad=1.1, fase=0.6), azar, 56)
    for i, (x, y, l, dy) in enumerate(((800, 985, 190, 60), (812, 990, 150, 90))):  # plumas de quetzal
        c = pieza(f"pluma {i + 1}", padre="flauta", perfil="lamina", radio=3, pivote=[x, y - 28], onda=dict(direccion=140, amplitud=20, largo=200, velocidad=1.4, fase=0.3 * i))
        eje = [(x, y - 28), (x - l * 0.45, y + dy * 0.4), (x - l, y + dy * 1.6)]
        trazo(c, eje, 26, ("#0f6b4f", "#148a73")[i], lambda t: 0.25 + 0.9 * math.sin(math.pi * min(1, t * 1.05)) ** 0.7)
        trazo(c, eje, 9, ("#37c489", "#4ed6b0")[i], lambda t: 1 - t)
    # La flauta, metida en la faja.
    a, b = (790, 946), (1128, 968)
    c = pieza("flauta", padre="cadera", grosor=0.9, pivote=[1000, 950])
    c.linea([a, b], 19, "#8f8a6a")
    en = lambda s, d=0: (a[0] + (b[0] - a[0]) * s + 0.065 * d, a[1] + (b[1] - a[1]) * s - d)
    c.linea([en(0.02, 4), en(0.98, 4)], 5, "#f3e9c0")
    for s in (0.0, 0.3, 0.97):
        c.linea([en(s, 9), en(s, -9)], 11, "#b89a4c")
    for k in range(7):
        c.linea([en(0.1 + 0.055 * k, 8), en(0.125 + 0.055 * k, 8)], 11, "#d8cfa4")
    c.linea([en(0.84, 9), en(0.90, 9)], 12, "#d8cfa4")
    c = pieza("faja", padre="cadera", grosor=0.6)
    c.forma(suave([(934, 896), (1000, 910), (1054, 894), (1066, 930), (1062, 966), (1000, 984), (930, 968), (926, 930)]), "#7f3f35")
    vendas(c, (996, 892), (998, 984), 76, 21, azar, 0.2, ("#7f3f35", "#b0634c", "#47211f"), TINTA)

    fig.clavicula("cercano", PIEL)
    asta = guadana(fig, "torso" if alzada else "clavicula-cercano", azar)
    cadena(fig, "cadena", "asta", *[round(v) for v in en_asta(-0.1)], 6)
    malla_cercana = brazo(fig, "cercano", azar, 0.0)
    if not alzada:
        sombra_de_puno(asta, malla_cercana)
    # El embozo: manto enrollado al cuello, encima del asta y del hombro.
    tela(pieza, "manto", "torso", sube((990, 720)), (subidos([(1010, 690), (900, 715), (780, 770), (650, 790)]), subidos([(985, 800), (905, 860), (800, 930), (700, 960)])),
         (MANTO, MANTO_LUZ, MANTO_SOMBRA), dict(direccion=158, amplitud=40, largo=380, velocidad=0.9, fase=0.0), azar, 90)
    c = pieza("embozo", padre="torso", grosor=0.7)
    embozo = suave(subidos([(950, 690), (1000, 674), (1046, 682), (1062, 716), (1044, 762), (1010, 792), (966, 806), (930, 780), (924, 728)]))
    c.forma(embozo, MANTO)
    for q, tono in (([(940, 712), (1000, 726), (1052, 700)], MANTO_LUZ), ([(932, 744), (990, 762), (1048, 736)], MANTO_SOMBRA), ([(938, 772), (985, 786), (1030, 764)], MANTO_LUZ),
                    ([(952, 694), (1000, 704), (1044, 688)], MANTO_SOMBRA)):
        c.dentro(lambda q=q, tono=tono: trazo(c, subidos(q), 13, tono))
    if not alzada:
        asta_bajo_tela(asta, c, embozo, torso)
    return limitar(m)


def cruces(poligono):
    """Dónde entra y sale el eje del asta de un polígono, en `s`."""
    dentro = lambda p: sum((a[1] > p[1]) != (b[1] > p[1]) and p[0] < a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1])
                           for a, b in zip(poligono, poligono[1:] + poligono[:1])) % 2 == 1
    s = [k / 1000 for k in range(-100, 1001)]
    return [b for a, b in zip(s, s[1:]) if dentro(en_asta(a)) != dentro(en_asta(b))]


def asta_bajo_tela(asta, tela_, poligono, torso):
    """El asta pasa bajo el embozo y sobre el pecho como algo que pesa ahí, no pegado
    encima: la tela se arquea sobre ella en cada orilla y marca su lomo; el asta se
    oscurece donde entra bajo la tela, y le hace sombra al torso (la luz viene de arriba y
    de la izquierda)."""
    sale, entra = cruces(poligono)[:2]  # del lado del puño y del lado de la cabeza
    for s, hacia in ((sale, -1), (entra, 1)):
        # La orilla de la tela se monta sobre el asta: un arco que la cubre un poco más.
        tela_.forma(suave([en_asta(s - hacia * 0.004, 19), en_asta(s + hacia * 0.012, 16), en_asta(s + hacia * 0.022, 0),
                           en_asta(s + hacia * 0.012, -16), en_asta(s - hacia * 0.004, -19)], 6, cerrada=False), MANTO)
        tela_.forma(suave([en_asta(s + hacia * 0.004, 14), en_asta(s + hacia * 0.018, 6), en_asta(s + hacia * 0.018, -6), en_asta(s + hacia * 0.004, -14)], 6, cerrada=False), MANTO_LUZ)
        afuera = s + hacia * 0.02
        asta.velo([en_asta(afuera, 14), en_asta(afuera + hacia * 0.035, 14), en_asta(afuera + hacia * 0.035, -14), en_asta(afuera, -14)], TINTA, 0.7, 5)
    # El lomo del asta bajo la tela: luz arriba, sombra abajo.
    tela_.velo([en_asta(sale, 12), en_asta(entra, 12), en_asta(entra, 2), en_asta(sale, 2)], MANTO_LUZ, 0.55, 5)
    tela_.velo([en_asta(sale, -10), en_asta(entra, -10), en_asta(entra, -24), en_asta(sale, -24)], MANTO_SOMBRA, 0.7, 6)
    # Su sombra sobre el pecho, del puño a la tela.
    torso.velo([en_asta(0.03, -16), en_asta(sale, -16), en_asta(sale, -40), en_asta(0.03, -40)], TINTA, 0.45, 6)


def sola(duracion):
    """La cabeza en 3D sin cuerpo ni colas de la venda, para la hoja de modelo (`taller.hoja`)."""
    m = Motivo(2100, 1300, duracion)
    cabeza(m, 0.8, 1300, 160, None, [1300 + 0.8 * 470, 160 + 0.8 * 640], malla=True)
    for q in ("cola venda 1", "cola venda 2"):  # largas: taparían la vista de al lado
        m.capas = [c for c in m.capas if c[0] != q]
        del m.piezas[q.replace(" ", "-")]
    return m


def busto(duracion, malla=False):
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
    cabeza(m, k, ox, oy, "cuello", [1570, 960], malla=malla)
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
    return limitar(m)


if __name__ == "__main__":
    previa({"cuerpo": cuerpo, "busto": busto}[sys.argv[1]](1.0), sys.argv[2])
