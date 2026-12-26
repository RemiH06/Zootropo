"""Kushim, de *Blueberry Extract* (Remi): mago del tiempo, anciano, hombre trans, de piel
morena algo azulada. Delgado y fibroso; pelo blanco largo atado, barba corta canosa y cejas
pobladas. De su ficha («similar a una tortuga caimán») salen la nariz de gancho y los
párpados caídos.

Va en blanco y negro (`estilo.MAR`): el rayado mide qué tan oscuro es cada tono, así que
los colores de aquí se eligen por su claridad.
"""
import functools
import math
import random

import numpy as np

from taller import cabeza3d
from taller.cabeza3d import adelante, mecha
from taller.cara import OREJA, oreja
from taller.lienzo import Motivo, Pluma, suave
from taller.paleta import mezcla
from taller.personajes import kushim_gesto
from taller.pincel import mechones, perfil_mechon, trazo

TINTA = "#101014"
PIEL, PIEL_LUZ, PIEL_SOMBRA = "#877a82", "#bcaaab", "#50465e"
PELO = ("#8f8f9a", "#e6e5e6", "#ffffff")
BARBA = ("#6a6a74", "#c4c2c4", "#f4f3f2")
CLARO = ("#c2c0c4", "#dddbdc", "#ffffff")  # las mechas en 3D: sus líneas las pone el contorno
CUERO = "#3a2c2a"

# --- Cabeza --------------------------------------------------------------------------
# En su propia medida: coronilla en y = 50, barbilla en 985, perfil a la derecha.

# Frente que se va hacia atrás, ceja saliente, puente con giba y punta que cae, labio de
# arriba largo y delgado, mentón que sale (la edad acorta la boca).
PERFIL = [(640, 146), (716, 226), (764, 316), (800, 398), (772, 452), (806, 500), (852, 552), (884, 612), (890, 650), (866, 676),
          (822, 680), (812, 706), (830, 744), (836, 758), (808, 780), (828, 798), (832, 812), (800, 842), (812, 884),
          (828, 926), (808, 972), (752, 1000), (690, 990), (600, 946), (500, 880), (430, 790), (400, 660)]
HITOS = dict(glabela=3, nasion=4, nariz=8, subnasal=10, labio_sup=13, boca=14, labio_inf=16, surco=17, menton=19)
OTROS_HITOS = dict(coronilla=(510, 56), nuca=(160, 420), frente_alta=(752, 292), oreja_arriba=OREJA[1], oreja_abajo=OREJA[5],
                   oreja_adelante=OREJA[2], oreja_atras=OREJA[7], comisura=(738, 786), base=(752, 1000), gonion=(440, 800))
# Lo que el perfil no dice, visto de frente: (x, y, radio, cuánto sale de lado). Sienes y
# mejillas hundidas, pómulos salientes.
FORMA = [(620, 330, 70, -16), (640, 740, 75, -34), (690, 590, 55, 12), (520, 820, 80, -10)]


@functools.cache
def cabeza_3d():
    """La cabeza de MakeHuman ajustada a `PERFIL`, más angosta y con la cara hundida."""
    V, T = cabeza3d.ajustar(suave(PERFIL[:22], 6, cerrada=False), {n: PERFIL[i] for n, i in HITOS.items()}, OTROS_HITOS)
    lado = np.clip(V[:, 2] / 60, -1, 1)  # en la línea media no cambia nada
    for x, y, r, sale in FORMA:
        V[:, 2] += lado * sale * np.exp(-((V[:, 0] - x) ** 2 + (V[:, 1] - y) ** 2) / (2 * r * r))
    V[:, 2] *= 0.95
    return V, T


# La línea del pelo, de la patilla a la frente: las entradas suben atrás de la sien.
NACE_PELO = [(470, 520), (545, 440), (585, 350), (604, 270), (630, 205), (660, 196), (700, 232), (760, 262)]
NUCA = [(60, 640), (160, 690), (300, 720), (400, 700)]  # donde acaba el pelo atrás
# La barba en el perfil: la orilla de la mejilla (de la patilla al bigote) y la del cuello.
MEJILLA = [(500, 560), (560, 600), (606, 700), (660, 752), (706, 736), (752, 700), (800, 690), (850, 686)]
CUELLO_BARBA = [(860, 1030), (700, 1040), (600, 985), (500, 900), (450, 780), (470, 640)]
LABIOS = [(728, 786), (770, 758), (812, 742), (850, 744), (850, 822), (810, 826), (765, 812)]
NUDO = (128, 560)  # donde se ata el pelo


@functools.cache
def vestido():
    """Pelo y barba sobre `cabeza_3d`, en la medida de la cabeza, cada uno (vértices,
    triángulos)."""
    V, T = cabeza_3d()
    oreja_ = lambda m: cabeza3d.dentro(V[:, :2], [(x + m * (x - 462), y + m * (y - 560)) for x, y in OREJA]) & (np.abs(V[:, 2]) > 0.6 * V[:, 2].max())
    craneo = cabeza3d.alisar(V, T, oreja_(0.2))  # el pelo pasa por detrás de las orejas
    x, y = craneo[:, 0], craneo[:, 1]
    pelo_ = np.where(x > 470, y < np.interp(x, *zip(*NACE_PELO)), y < np.interp(x, *zip(*NUCA)))
    pelo_ &= ~((np.abs(x - 470) < 80) & (y > 520))  # ni bajo la oreja ni encima de la patilla
    arriba = np.clip((520 - y) / 300, 0, 1)
    P, S = cabeza3d.casco(craneo, T, pelo_, 8 + 20 * arriba * np.clip((720 - x) / 200, 0, 1), suavizado=14)
    P = cabeza3d.a_la_linea(P, S, NACE_PELO, 50, desde=480)
    pelo = cabeza3d.a_la_linea(P, S, NUCA, 90, hasta=380), S
    barba_ = cabeza3d.dentro(V[:, :2], MEJILLA + CUELLO_BARBA) & ~cabeza3d.dentro(V[:, :2], LABIOS) & ~oreja_(0.05)
    P, S = cabeza3d.casco(V, T, barba_, 8 + 22 * np.clip((V[:, 1] - 700) / 200, 0, 1), suavizado=8)
    return pelo, (cabeza3d.a_la_linea(P, S, MEJILLA, 40, hasta=720), S)


@functools.cache
def mechas_3d():
    """Lo que sale de la cabeza, en listas de (puntos con z, ancho, grueso): cejas, barba,
    bigote, cola y el peinado. La raíz de cada una va bajo la piel."""
    V, T = cabeza_3d()
    x_en, z_en = adelante(V, T), adelante(V[:, ::-1], T)  # lo más al frente en (y, z) y lo más afuera en (y, x)
    azar = random.Random(5)
    u = azar.uniform
    cejas, barba, bigote = [], [], []
    for l in (1, -1):
        for i in range(13):  # de la glabela a la sien: arriba en medio, caídas afuera
            z, y = 26 + 13 * i, 402 - 16 * math.sin(math.pi * i / 12) + u(-5, 5)
            x, sale, sube = x_en(y, l * z), u(4, 14), u(6, 26) - 3.2 * max(0, i - 4)
            cejas.append(([(x - 16, y + 6, l * (z - 6)), (x + sale * 0.6, y - sube * 0.4, l * (z + 8)), (x + sale, y - sube, l * (z + 24)),
                           (x + sale * 0.8, y - sube * 0.7 + 10, l * (z + 46))], u(15, 23), 0.8))
    for i in range(-8, 9):  # el bigote nace bajo la nariz, se abre a los lados y tapa el labio
        z, lejos = 5 * i, abs(i)
        x = x_en(702, z) + 7 * (i % 2)  # unos más afuera que otros: entre ellos queda la línea
        bigote.append(([(x - 18, 682 + 3 * lejos, z), (x + 3, 706 + 4 * lejos, 1.35 * z), (x + 10 - 2 * lejos, 742 + 6 * lejos, 2.1 * z),
                        (x + 2 - 6 * lejos, 778 + 11 * lejos + u(-8, 8), 2.9 * z + u(-5, 5))], u(20, 27), 0.8))
    b = random.Random(8).uniform  # aparte: retocar la barba no mueve la cola
    for fila, y in enumerate((775, 825, 875, 920, 960)):  # la quijada: larga y abultada hacia el mentón, corta en la patilla
        for x in range(486, 800, 24):
            if y - 34 > np.interp(x, *zip(*MEJILLA)):
                for l in (1, -1):
                    x0, y0, f = x + b(-8, 8), y + b(-12, 12), (x - 486) / 300
                    z, cae, sale = z_en(y0, x0), (46 + 62 * f) * b(0.75, 1.25), 4 + 4 * fila
                    barba.append(([(x0 - 8, y0 - 40, l * (z - 14)), (x0, y0 - 10, l * (z + sale)), (x0 + 12, y0 + cae * 0.5, l * (z + sale - 10 * f)),
                                   (x0 + 30 + b(-8, 8), y0 + cae, l * (z - 12 - 46 * f))], b(23, 32), 0.8))
    for y, n, paso, largo in ((842, 8, 21, 74), (890, 9, 20, 88), (940, 8, 20, 112)):
        for i in range(-n, n + 1):  # el mentón, en tres filas; la punta se junta hacia el centro
            z = paso * i + b(-7, 7)
            x, l = x_en(y, z) + 8 * (i % 2), largo * b(0.7, 1.25) * (1.25 - 0.5 * abs(i) / n)
            barba.append(([(x - 22, y - 44, z), (x + 8, y - 14, z), (x + 18, y + l * 0.5, z * 0.94), (x + 4 + b(-10, 10), y + l, z * 0.74)], b(23, 32), 0.8))
    nx, ny = NUDO
    cola = []
    for i in range(9):  # sale apretada del nudo, se abre y cada mechón acaba a su altura
        a, largo = i - 4, u(480, 680)
        cola.append(([(nx + 26, ny - 4, 6 * a), (nx - 44, ny + 50, 10 * a), (nx - 60 + u(-14, 14), ny + 0.38 * largo, 17 * a),
                      (nx - 34 + u(-20, 20), ny + 0.7 * largo, 20 * a + u(-14, 14)), (nx - 56 + u(-34, 34), ny + largo, 15 * a + u(-24, 24))], u(34, 50), 0.9))
    return dict(cejas=cejas, bigote=bigote, barba=barba, cola=cola, peinado=peinado())


def peinado(n=27, centro=(430, 330, 0)):
    """Mechones echados hacia atrás, de la línea del pelo al nudo, medio hundidos en el
    pelo: vistos de frente y de arriba, sus orillas son las líneas del peinado. Los de en
    medio pasan por la coronilla y los de los lados, sobre la oreja."""
    Q = cabeza3d.puntos(*vestido()[0]) - centro
    R = np.linalg.norm(Q, axis=1)
    U = Q / R[:, None]
    orilla = U[(np.abs(Q[:, 1] + centro[1] - np.interp(Q[:, 0] + centro[0], *zip(*NACE_PELO))) < 14) & (Q[:, 0] + centro[0] > 500)]
    nudo, azar, salida = np.array([*NUDO, 0.0]) - centro, random.Random(29), []
    nudo /= np.linalg.norm(nudo)
    angulo = np.arctan2(orilla[:, 2], 0.5 - orilla[:, 1])  # de una patilla a la otra, pasando por la frente
    for i in range(n):
        s = 2 * i / (n - 1) - 1
        d0 = orilla[np.argmin(np.abs(angulo - angulo.max() * s))]
        medio = np.array([0.0, -2.5 * max(0.0, 1 - 1.5 * s * s), 1.3 * d0[2]])  # por arriba, más mientras más al centro
        puntos = []
        for t in np.linspace(0, azar.uniform(0.88, 0.97), 7):  # una curva de Bézier entre direcciones, a la altura del pelo
            d = (1 - t) ** 2 * d0 + 2 * t * (1 - t) * medio + t * t * nudo
            d /= np.linalg.norm(d)
            puntos.append(tuple(d * (R[np.argsort(-(U @ d))[:12]].mean() + 5 * (i % 2)) + centro))
        salida.append((puntos, azar.uniform(32, 42), 1.0))
    return salida


def cara(c, lejos=False):
    """El color de la piel, con lo que la edad marca: cuencas, bolsas, patas de gallo, el
    surco de la nariz a la boca y la frente arrugada. Vistas de frente, las líneas cruzan
    la cara de lado a lado. `lejos`: menos líneas y más gruesas."""
    raya = lambda c, q, grueso, *a: trazo(c, q, grueso * (1.7 if lejos else 1), *a)
    hondo = mezcla(PIEL_SOMBRA, TINTA, 0.5)
    c.velo([(600, 420), (740, 400), (786, 440), (770, 510), (660, 540), (590, 490)], PIEL_SOMBRA, 0.15, 20)  # cuenca
    c.velo([(560, 640), (690, 690), (690, 800), (560, 800)], PIEL_SOMBRA, 0.35, 30)  # mejilla hundida
    c.velo([(560, 260), (640, 260), (650, 380), (570, 420)], PIEL_SOMBRA, 0.5, 26)  # sien
    c.velo([(630, 560), (740, 556), (740, 620), (640, 640)], PIEL_LUZ, 0.9, 16)  # pómulo
    c.velo([(700, 230), (790, 330), (800, 390), (720, 380), (670, 280)], PIEL_LUZ, 0.7, 16)  # frente
    c.velo([(790, 480), (850, 540), (892, 620), (876, 650), (820, 590)], PIEL_LUZ, 0.9, 8)  # puente
    for k, y in enumerate((262, 340) if lejos else (262, 300, 340)):
        raya(c, [(640 + 14 * k, y + 8), (720 + 10 * k, y - 4), (800, y + 6)], 8, hondo)
    raya(c, [(770, 380), (778, 410), (768, 440)], 9, hondo)  # entrecejo
    for dy in () if lejos else (-14, 6, 26):  # patas de gallo
        trazo(c, [(668, 470 + dy * 0.5), (636, 474 + dy * 1.4), (606, 480 + dy * 2.2)], 6, hondo)
    raya(c, [(690, 512), (730, 534), (770, 530)], 8, hondo)  # bolsa
    if lejos:
        trazo(c, [(680, 448), (730, 436), (790, 452)], 26, TINTA)  # la sombra de la ceja: ahí van los ojos
    else:
        trazo(c, [(704, 540), (738, 560), (772, 552)], 5, hondo)
        trazo(c, [(640, 600), (620, 680), (640, 760)], 8, hondo)
    raya(c, [(798, 622), (778, 644), (784, 672), (806, 676)], 9, hondo)  # aleta
    trazo(c, [(820, 678), (842, 672), (858, 674)], 11, TINTA)  # narina
    raya(c, [(772, 640), (738, 690), (712, 760), (706, 830)], 7, hondo)  # surco
    c.forma(suave([(738, 786), (782, 764), (826, 750), (850, 762), (826, 780), (782, 782)]), mezcla(PIEL, PIEL_SOMBRA, 0.3))
    c.forma(suave([(740, 788), (786, 784), (826, 782), (850, 804), (822, 822), (782, 812)]), mezcla(PIEL, PIEL_LUZ, 0.3))
    trazo(c, [(734, 786), (772, 782), (810, 781), (846, 780)], 9, TINTA, lambda t: 0.6 + 0.4 * math.sin(math.pi * t))


def hebras(c, lineas, azar, ancho=0.0, grueso=1.0):
    """Hebras en tinta sobre el pelo: en `papel` solo lo casi negro se lee como línea.
    `ancho`: cuánto se apartan de la línea, a los dos lados."""
    def pintar():
        for q in lineas:
            d = azar.uniform(-ancho, ancho)
            trazo(c, [(x + d, y + 0.4 * d) for x, y in q], azar.uniform(2.5, 5) * grueso, TINTA, pasos=8)
    c.dentro(pintar)


def cabeza(m, k, ox, oy, padre, pivote, lejos=False, cola=True):
    """La cabeza en 3D y lo que la viste, cada cosa en su pieza `malla` cosida a ella.
    `lejos`: menos pelo y más grueso, para el cuerpo entero: el contorno mide lo mismo a
    cualquier escala, y con todos los mechones la barba se volvería tinta. Sin `cola`, el
    pelo atado va dentro de la capucha."""
    pocas, grueso = (3, 3.0) if lejos else (1, 1.0)
    p = lambda x, y: [round(ox + x * k, 2), round(oy + y * k, 2)]
    V, T = cabeza_3d()
    centro = V[np.unique(T)].mean(0)

    def pieza(nombre, forma, color, abierta=False, **a):
        a = {"padre": "cabeza", **a}
        malla = kushim_gesto.poner(nombre, cabeza3d.asset(*forma, k, ox, oy, centro if abierta else None), k, ox, oy)
        c = Pluma(m.pieza(nombre, malla=malla, justa=True, **a), k, ox, oy)
        return c.forma(cabeza3d.envolvente(*forma), color)

    def pelos(nombre, lista, tonos, semilla, tinta=0, perfil=perfil_mechon, **a):
        """`tinta`: cuántas hebras en tinta. Pocas: el perfil junta en el mismo lugar las
        mechas de lado a lado, y muchas lo vuelven una mancha."""
        if lejos:
            lista = [(q, ancho * 1.8, g) for q, ancho, g in lista[::3 if len(lista) > 60 else 2]]
        c = pieza(nombre, cabeza3d.juntar([mecha(q, ancho + 9, perfil, g, 4, 8) for q, ancho, g in lista]), tonos[1], **a)
        azar = random.Random(semilla)
        planos = [([(x, y) for x, y, _ in q], ancho) for q, ancho, _ in lista]
        mechones(c, planos, tonos, azar)
        hebras(c, [q for q, _ in azar.sample(planos, min(tinta, len(planos)) // pocas)], azar, ancho=lista[0][1] * 0.3, grueso=grueso)

    # De lejos la cara va más clara: a esa escala el rayado de la piel tapa los rasgos.
    c = pieza("cabeza", (V, T), mezcla(PIEL, PIEL_LUZ, 0.35) if lejos else PIEL, padre=padre, pivote=pivote)
    cara(c, lejos)
    oreja(c, (mezcla(PIEL, PIEL_LUZ, 0.5), PIEL_LUZ, PIEL_SOMBRA), TINTA)
    globos, (cx, cy), r = cabeza3d.ojos(V)
    c = pieza("ojos", globos, "#e4ded8")
    c.forma([(cx + r * 0.84, cy - r), (cx + r * 1.2, cy - r), (cx + r * 1.2, cy + r), (cx + r * 0.84, cy + r)], "#1c2a3c")  # iris: ve al frente
    # Lo de adentro de la boca, que solo asoma si la quijada baja.
    for nombre, forma, color in zip(("boca", "dientes"), kushim_gesto.boca(), (TINTA, "#efe9dd")):
        pieza(nombre, forma, color)
    pelo, barba = vestido()
    c = pieza("barba", barba, BARBA[1], abierta=True)
    azar = random.Random(3)
    cortas = [(azar.uniform(470, 850), azar.uniform(560, 1000), azar.uniform(26, 64)) for _ in range(170)]
    hebras(c, [[(x, y), (x + l * 0.2, y + l * 0.6), (x + l * 0.24, y + l)] for x, y, l in cortas[::pocas]], azar, grueso=grueso)  # hacia abajo y adelante
    c = pieza("pelo", pelo, PELO[1], abierta=True)
    # Peinado hacia el nudo: unas hebras nacen en la frente y otras a medio camino.
    salen = [(x + azar.uniform(-8, 4), y - azar.uniform(0, 14)) for x, y in suave(NACE_PELO, 7, cerrada=False)]
    salen += [(azar.uniform(240, 640), azar.uniform(60, 520)) for _ in range(45)]
    salen += [(x + azar.uniform(-6, 6), y + 8) for x, y in suave(NUCA[1:], 9, cerrada=False)]
    en = lambda a, b, t: (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t - 0.8 * (a[0] - b[0]) * t * (1 - t))
    hebras(c, [[en(q, NUDO, t * hasta) for t in (0, 0.25, 0.5, 0.75, 1)] for q in salen[::pocas] for hasta in (azar.uniform(0.3, 1.0),)], azar, grueso=grueso)
    listas = mechas_3d()
    if cola:
        pelos("cola", listas["cola"], PELO, 11, tinta=5, pivote=p(*NUDO),
              onda=dict(direccion=95, amplitud=round(40 * k, 2), largo=round(700 * k, 2), velocidad=0.7, fase=0.2))
        nx, ny = NUDO
        pieza("atadura", mecha([(nx + 44, ny - 26, 0), (nx + 10, ny + 4, 0), (nx - 26, ny + 40, 0)], 96, lambda t: 1, 1.0), CUERO)
    # Se afina al llegar al nudo, donde se juntan todos.
    pelos("peinado", listas["peinado"], CLARO, 31, perfil=lambda t: min(1, 0.25 + 4 * t) * (1 - 0.65 * t))
    pelos("mechas barba", listas["barba"], CLARO, 13)
    pelos("bigote", listas["bigote"], CLARO, 17, tinta=2)
    pelos("cejas", listas["cejas"], CLARO, 19)


def sola(duracion):
    """La cabeza sin cuerpo, para la hoja de modelo (`taller.hoja`)."""
    k, ox, oy = 0.8, 80, 30
    m = Motivo(900, 1120, duracion)
    cabeza(m, k, ox, oy, None, [ox + k * 470, oy + k * 640])
    return m
