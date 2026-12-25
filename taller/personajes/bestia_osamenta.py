"""La osamenta de la bestia en malla, sobre el esqueleto de `bestia_esqueleto`: cráneo de
ciervo con astas, 7 vértebras en el cuello, 13 con costillas y 6 en el lomo, pelvis, brazos
de persona alargados y patas que pisan con los dedos.

    scripts/hoja.sh osamenta entero           # erguida
    scripts/hoja.sh osamenta-carrera entero   # a cuatro patas

El cráneo, las astas y las garras son los del muñeco final; lo demás guía la carne.
"""
import math

import numpy as np

from taller import brazo3d, cabeza3d
from taller.actuacion import pista
from taller.cuerpo3d import bola, cordon, entre, hueso_largo, placa, positiva, tubo
from taller.lienzo import Motivo, Pluma, elipse, suave
from taller.personajes import bestia_esqueleto as E
from taller.personajes.bestia import GRUESO_VIGA, HUESO, HUESO_LUZ, PUNTAS, TINTA, VIGA
from taller.personajes.bestia_esqueleto import K, en_craneo, px, tr
from taller.personajes.kushim_cuerpo import franja
from taller.proyecto import caja_de

COSTILLAS, LUMBARES, CERVICALES = 13, 6, 7


def _espejo(formas):
    """Las formas y las mismas del otro lado."""
    return formas + [positiva(V * [1, 1, -1], T) for V, T in formas]


# --- Cráneo ------------------------------------------------------------------------------
# (a lo largo, arriba, abajo, medio ancho), en centésimas de su largo.
CAJA = [(-3, 3, -5, 5), (0, 11, -10, 12), (8, 19, -13, 17), (20, 23.5, -13, 19), (32, 22.5, -11, 18), (40, 20, -11, 17), (50, 16, -12, 13), (62, 12.5, -13, 10.5),
        (76, 9.5, -10.5, 8), (90, 5.5, -7.5, 6.5), (101, 0.5, -7, 5.5), (106, -4, -7, 3)]
CUENCA = (40.4, 4.6)
# El ámbar del ojo, que tiene luz propia, y lo que alumbra de su cuenca.
OJO, OJO_CENTRO, BRASA = "#ffbe3a", "#ffeea6", "#e08a1c"
BOCA = [(12, -6), (40, -9), (72, -11), (72, -19), (56, -22), (38, -25), (20, -27), (12, -20)]  # lo oscuro detrás de los dientes


def _seccion(x, arriba, abajo, ancho, lados=20):
    """Un corte del cráneo, más ancho arriba que abajo."""
    a = np.linspace(0, 2 * math.pi, lados, endpoint=False)
    y = (arriba + abajo) / 2 + (arriba - abajo) / 2 * np.sin(a)
    z = ancho * np.cos(a) * (1 - 0.18 * np.maximum(-np.sin(a), 0))
    return [en_craneo(x, b, c) for b, c in zip(y, z)]


def _tira(puntos, radios, lados=8, **mas):
    """Un cordón por puntos del cráneo."""
    return cordon(entre([en_craneo(*q) for q in puntos], 4), np.interp(np.linspace(0, 1, 4 * (len(puntos) - 1) + 1), np.linspace(0, 1, len(radios)), radios) * K, lados, **mas)


def craneo():
    formas = [positiva(*tubo([_seccion(*q) for q in entre(CAJA, 3)]))]
    x, y = CUENCA
    aro = [(x + 10 * math.cos(a), y + 9 * math.sin(a), 16.5 - 2.5 * math.cos(a)) for a in np.linspace(0, 2 * math.pi, 13)]
    lado = [_tira(aro, [1.6]), _tira([(56, -5, 11), (46, -5.5, 17), (34, -5, 21), (22, -5, 21), (13, -3, 17)], [1.7, 1.9, 1.4]),  # cuenca y pómulo
            _tira([(22, 20, 9), (22, 25, 10.5)], [5.0, 5.6], arriba=(0, 0, 1))]  # la raíz del asta
    for i in range(6):  # muelas de carnívoro, en punta y hacia atrás: las del ciervo son planas
        x, z = 43 + 5.4 * i, 8.5 - 0.3 * i
        lado.append(_tira([(x, -9.5, z), (x - 0.2, -14, z), (x - 1.4, -20 + 1.6 * (i % 2), z - 0.6)], [2.8, 2.0, 0.2], 6, arriba=(0, 0, 1)))
    lado.append(_tira([(84, -5, 6), (83.5, -14, 8.8), (79, -25, 9.6)], [2.9, 2.3, 0.2], arriba=(0, 0, 1)))  # el colmillo
    return cabeza3d.juntar(formas + _espejo([positiva(*f) for f in lado]))


def quijada():
    lado = [_tira([(18, -3, 16), (17, -14, 16), (22, -25, 15), (40, -23, 11), (62, -20, 7.5), (84, -16.5, 4.5), (103, -11.5, 2.2)], [2.2, 3.2, 3.4, 3.2, 2.6, 2.2, 2.0])]
    for i in range(6):
        x, z = 40 + 5.4 * i, 10.5 - 0.7 * i
        lado.append(_tira([(x, -21 + 0.4 * i, z), (x - 0.2, -17.5 + 0.2 * i, z - 0.3), (x - 1.2, -12.5 - 1.4 * (i % 2), z - 0.5)], [2.6, 1.9, 0.2], 6, arriba=(0, 0, 1)))
    lado.append(_tira([(91, -15, 4.2), (92.5, -9, 6.6), (91, -1.5, 7.4)], [2.4, 1.8, 0.2], arriba=(0, 0, 1)))  # el colmillo de abajo, delante del otro
    for i in (0, 1, 2):  # incisivos
        lado.append(_tira([(103 - 2 * i, -11, 1 + 1.4 * i), (105 - 2 * i, -6.5, 1.1 + 1.5 * i), (105 - 2 * i, -2.5, 1.2 + 1.6 * i)], [1.4, 1.0, 0.15], 6, arriba=(0, 0, 1)))
    return cabeza3d.juntar(_espejo([positiva(*f) for f in lado]))


def asta():
    """Las dos astas, con la viga y las puntas del dibujo; de frente se abren en lira."""
    raiz = np.array(en_craneo(22, 24, 9))
    abre = np.array([0.0, 7, 22, 37, 44, 40, 32])  # cuánto se aleja del centro cada punto de la viga
    viga = entre([(x, y, z) for (x, y), z in zip(VIGA, abre)], 12)
    lugar = lambda q: raiz + np.asarray(q) * [K, -K, K]
    afila = lambda n: np.maximum((1 - np.linspace(0, 1, n)) ** 0.7, 0.05)
    fila = viga[::4]
    lado = [cordon(lugar(fila), afila(len(fila)) * GRUESO_VIGA / 2 * K, 12, (0, 0, 1))]
    for s, dx, dy, g in PUNTAS:
        p = viga[round(s * (len(viga) - 1))]
        fuera = 0.22 * math.hypot(dx, dy)
        punta = entre([p, p + [dx * 0.55, dy * 0.3, fuera * 0.6], p + [dx * 0.95, dy * 0.7, fuera], p + [dx, dy, fuera * 0.9]], 4)
        lado.append(cordon(lugar(punta), afila(len(punta)) * g / 2 * K, 9, (0, 0, 1)))
    return cabeza3d.juntar(_espejo([positiva(*f) for f in lado]))


# --- Columna, costillas y pelvis -----------------------------------------------------------
def _vertebra(p, d, atras, cuerpo, espina, lados=0.0, inclina=0.0):
    """El cuerpo en `p` a lo largo de `d`; la espina sale hacia `atras` y se `inclina` a la
    cola; `lados`: el largo de las que salen de costado."""
    d, atras = d / np.linalg.norm(d), atras / np.linalg.norm(atras)
    r, l = cuerpo
    formas = [cordon(p + d * l * K * np.array([[-0.5], [-0.42], [0.0], [0.42], [0.5]]), np.array([0.8, 1.0, 0.78, 1.0, 0.8]) * r * K, 10, (0, 0, 1))]
    sale = atras - d * inclina
    if espina:
        q = p + atras * r * 0.7 * K + sale * espina * K * np.array([[0.0], [0.5], [0.94], [1.0]])
        formas.append(cordon(q, np.array([2.6, 2.0, 2.3, 1.2]) * K, 8, (0, 0, 1), aplana=0.5))
    for s in (1, -1) if lados else ():
        q = p + np.array([0, 0, s]) * K * np.array([[r * 0.6], [r + lados * 0.5], [r + lados]]) - d * lados * 0.15 * K * np.array([[0.0], [0.5], [1.0]])
        formas.append(cordon(q, np.array([2.4, 2.0, 1.2]) * K, 8, d, aplana=1.6))
    return [positiva(*f) for f in formas]


def _fila(nudos, n):
    """`n` lugares parejos por una curva, con su dirección: [(punto, dirección)]."""
    C = entre(nudos, 12)
    s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(C, axis=0), axis=1))]
    en = lambda t: np.array([np.interp(t, s, C[:, k]) for k in range(3)])
    paso = s[-1] / n
    return [(en((i + 0.5) * paso), en((i + 0.9) * paso) - en((i + 0.1) * paso)) for i in range(n)]


ATRAS = tr(0, 1) - tr(0, 0)  # hacia el lomo


def costilla(i):
    """La línea de la costilla derecha `i`, contada de la cola a la cabeza: once llegan al
    esternón o se juntan antes y dos flotan."""
    f = i / (COSTILLAS - 1)
    a = 82 + 72 * f
    ancho = 25 - 9 * max(f - 0.45, 0) ** 1.2 * 2 - 4 * (1 - f) ** 3
    fondo = [-14, -30, -46, -53, -56, -57, -57, -56, -54, -51, -47, -42, -35][i]
    curva = [tr(a, 24, 4), tr(a - 2, 24, ancho * 0.6), tr(a - 7, 10, ancho), tr(a - 11, -12, ancho * 1.02), tr(a - 9, fondo * 0.62, ancho * 0.86)]
    curva += [tr(a + 1 + 8 * (1 - f), fondo, 5.0 if i > 4 else 9.0)] if i > 1 else [tr(a - 6, fondo - 4, ancho * 0.8)]
    return entre(curva, 5)


def torax():
    formas = []
    for i, (p, d) in enumerate(_fila([tr(78, 27), tr(108, 30), tr(136, 27), tr(158, 20)], COSTILLAS)):  # de la cola a la cabeza
        f = i / (COSTILLAS - 1)
        cruz = math.exp(-((f - 0.72) / 0.25) ** 2)  # las espinas largas de la cruz, donde se agarra la melena
        formas += _vertebra(p, d, ATRAS, (4.2, 5.6), 7 + 13 * cruz, inclina=0.55)
        c = costilla(i)
        lado = [positiva(*cordon(c, np.interp(np.linspace(0, 1, len(c)), [0, 0.1, 0.9, 1], [1.4, 1.9, 1.8, 1.2]) * K, 8, (0, 0, 1), aplana=0.7))]
        formas += _espejo(lado)
    formas.append(positiva(*cordon(entre([tr(96, -56), tr(120, -59), tr(144, -54), tr(163, -38)], 5), np.r_[[1.5], np.full(14, 3.2), [1.8]] * K, 10, (0, 0, 1), aplana=0.7)))  # esternón
    clavicula = entre([tr(163, -34, 3), tr(166, -26, 14), px(26, 398, 25), px(24, 397, E.Z_HOMBRO)], 5)
    formas += _espejo([positiva(*cordon(clavicula, 1.7 * K, 8))])
    return cabeza3d.juntar(formas)


def lomo():
    return cabeza3d.juntar([f for p, d in _fila([tr(30, 21), tr(54, 26), tr(78, 27)], LUMBARES) for f in _vertebra(p, d, ATRAS, (4.8, 7.4), 8, 9)])


def cuello(desde, hasta):
    """Las cervicales de la `desde` a la `hasta`, contadas del tórax al cráneo."""
    arriba = E.PIVOTES["cabeza"] - E.PIVOTES["cuello"]
    lomo_ = np.array([arriba[1], -arriba[0], 0.0])
    fila = _fila([E.PIVOTES["cuello"], tr(172, 12), E.PIVOTES["cuello-alto"], en_craneo(-10, 1)], CERVICALES)
    return cabeza3d.juntar([f for i, (p, d) in enumerate(fila) if desde <= i < hasta for f in _vertebra(p, d, lomo_, (5.0 - 0.15 * i, 14.0), 6.5 - 0.6 * i, 5, 0.3)])


def pelvis():
    formas = []
    for i in range(4):  # sacro, y dos de la cola
        formas += _vertebra(tr(22 - 8 * i, 20 - 1.5 * i), tr(1, 0) - tr(0, 0.18), ATRAS, (5.2 - 0.9 * i, 7.5), 5 - i, 5 - 1.6 * i)
    z = E.Z_CADERA
    ala = [tr(34, 14, 9), tr(38, 24, 15), tr(30, 30, 21), tr(20, 25, 20), tr(8, 6, z), tr(2, -1, z - 1), tr(6, -5, z - 2), tr(20, 4, 10)]
    lado = [placa(ala, 3.4 * K), positiva(*bola(tr(0, 0, z - 2), 6.2 * K)),
            cordon(entre([tr(0, 0, z), tr(-14, 0, z - 1), tr(-26, -4, z - 4)], 4), np.linspace(3.4, 4.2, 9) * K, 9),  # isquion
            cordon(entre([tr(2, -3, z - 1), tr(0, -14, 8), tr(-4, -17, 0.5)], 4), 2.6 * K, 9),  # pubis
            cordon(entre([tr(-25, -5, z - 4), tr(-16, -14, 6), tr(-6, -17, 0.5)], 4), 2.2 * K, 9)]
    return cabeza3d.juntar(formas + _espejo([positiva(*f) for f in lado]))


# --- Miembros ----------------------------------------------------------------------------
def _malla(huesos, partes, lado):
    """El asset de un miembro: `partes`, [(hueso, formas)], cada una rígida con el suyo."""
    formas, pesos, n = [], {h["id"]: [] for h in huesos}, 0
    for h, fs in partes:
        for V, T in fs:
            formas.append(positiva(V * [1, 1, lado], T))
            pesos[h] += [[i, 1.0] for i in range(n, n + len(V))]
            n += len(V)
    huesos = huesos if lado > 0 else E.espejo(huesos)
    return dict(cabeza3d.asset(*cabeza3d.juntar(formas)), huesos=[dict(h, pesos=pesos[h["id"]]) for h in huesos])


def _garra(a, b, radio, arquea):
    """La última falange: hueso corto y uña larga en punta, arqueada hacia `arquea`."""
    d = b - a
    return cordon(entre([a, a + d * 0.35 + arquea, a + d * 0.7 + np.asarray(arquea) * 0.9, b], 4), np.interp(np.linspace(0, 1, 13), [0, 0.12, 0.3, 1], [0.9, 1.2, 1.0, 0.06]) * radio * K, 9, (0, 0, 1) if abs(d[2]) < abs(d[1]) + abs(d[0]) else (0, 1, 0))


def brazo(lado):
    huesos, P = E.brazo()
    h, c, m, p = (P[k] for k in ("hombro", "codo", "muneca", "palma"))
    en = lambda q, x=0.0, y=0.0, z=0.0: q + np.array([x, y, z]) * K
    omoplato = [placa([en(h, -2, -4, -1), en(h, -4, -11, -3), en(h, -14, -15, -6), en(h, -25, -11, -8), en(h, -28, 6, -7), en(h, -25, 42, -4), en(h, -14, 22, -2), en(h, -5, 6, -1)], 2.4 * K),
                cordon([en(h, -27, 0, -6), en(h, -14, -5, -2), en(h, -1, -8, 2), en(h, 3, -6, 3)], np.array([1.2, 1.9, 2.2, 1.6]) * K, 8), bola(en(h, -3, -1, -2), 4.6 * K)]
    humero = [hueso_largo(en(h, 0, 1), en(c, 0, -1), 3.6 * K, 6.6 * K, 5.0 * K), bola(en(c, 0, 0, 3.4), 4.2 * K), bola(en(c, 0, 0, -3.4), 4.0 * K)]
    # El cúbito, con su olécranon atrás; el radio cruza sobre él al voltear la palma.
    cubito = [hueso_largo(en(c, -3, 0, -1.5), en(m, -4, -3, 0), 2.3 * K, 4.4 * K, 2.8 * K, 10), cordon([en(c, -2, 6, -1), en(c, -6, -2, -1), en(c, -7.5, -11, -1)], np.array([3.0, 3.6, 2.4]) * K, 9)]
    radio = [hueso_largo(en(c, 3, 5, 1.5), en(m, 3, -2, 0), 2.6 * K, 3.8 * K, 4.6 * K, 10)]
    mano = [bola(en(m, x, y, 0), 2.9 * K, 8, 5) for x, y in ((-5, 2), (0, 1), (5, 2), (-3, 6), (3, 6))]
    partes = [("omoplato", omoplato), ("humero", humero), ("antebrazo", cubito), ("radio", radio)]
    for d, (w, _) in E.DEDOS.items():
        mano.append(hueso_largo(en(m, w * 0.55, 7), P[f"{d}-1"], 1.7 * K, 2.4 * K, 2.8 * K, 9))
        partes += [(f"{d}-1", [hueso_largo(P[f"{d}-1"], P[f"{d}-2"], 1.6 * K, 2.5 * K, 2.2 * K, 9)]), (f"{d}-2", [hueso_largo(P[f"{d}-2"], P[f"{d}-3"], 1.5 * K, 2.2 * K, 2.0 * K, 9)]),
                   (f"{d}-3", [_garra(P[f"{d}-3"], P[f"{d}-punta"], 2.1, np.array([0, 0, 1.6 * K]))])]
    return _malla(huesos, partes + [("mano", mano)], lado)


def pata(lado):
    huesos, P = E.pata()
    ca, ro, co, pl, fa, un, pu = (P[k] for k in ("cadera", "rodilla", "corva", "planta", "falange", "uña", "punta"))
    en = lambda q, x=0.0, y=0.0, z=0.0: q + np.array([x, y, z]) * K
    femur = [bola(en(ca, 0, 0, -1), 4.8 * K), cordon([en(ca), en(ca, 0, 3, 4), en(ca, 1, 8, 6)], np.array([3.4, 3.0, 3.6]) * K, 9), bola(en(ca, -2, 1, 7.5), (4.2 * K, 6 * K, 3.6 * K)),
             hueso_largo(en(ca, 1, 6, 5), en(ro, 0, -1), 3.7 * K, 5.4 * K, 6.2 * K), bola(en(ro, -2, 0, 3.6), 4.6 * K), bola(en(ro, -2, 0, -3.6), 4.6 * K), bola(en(ro, 7.5, -1), (2.6 * K, 4 * K, 3.4 * K))]
    tibia = [hueso_largo(en(ro, 0, 5), en(co, 1, -2), 3.3 * K, 6.4 * K, 4.2 * K), hueso_largo(en(ro, -3, 9, 5), en(co, 0, -3, 3.4), 1.3 * K, 2.2 * K, 2.2 * K, 8)]
    talon = co - (pl - co) / np.linalg.norm(pl - co) * 13 * K  # el calcáneo: la palanca del salto
    metatarso = [bola(en(co, 1, 1), 4.6 * K), cordon([en(co, -1, 3), (co + talon) / 2 + [-3 * K, 0, 0], talon + [-3.5 * K, 0, 0]], np.array([4.0, 2.9, 3.4]) * K, 9)]
    dedos, garras = [], []
    for z in (-6.0, 0.0, 6.0):
        largo = 1 - 0.12 * abs(z) / 6
        lleva = lambda q: pl + (q - pl) * [largo, 1, 1] + [0, 0, z * K]
        metatarso.append(hueso_largo(en(co, 0, 4, z * 0.4), lleva(pl), 1.9 * K, 2.8 * K, 3.2 * K, 9))
        dedos.append(hueso_largo(lleva(pl), lleva(un), 1.8 * K, 2.9 * K, 2.4 * K, 9))
        garras.append(_garra(lleva(un), lleva(pu), 2.3, np.array([0, -2.2 * K, 0])))
    return _malla(huesos, [("femur", femur), ("tibia", tibia), ("metatarso", metatarso), ("dedos", dedos), ("garras", garras)], lado)


# --- El muñeco ---------------------------------------------------------------------------
def huesos_de(q):
    """(asset, color) de una pieza del tronco o de un miembro con su lado."""
    solidos = {"cadera": pelvis, "lomo": lomo, "torax": torax, "cuello": lambda: cuello(0, 4), "cuello-alto": lambda: cuello(4, CERVICALES)}
    if q in solidos:
        return cabeza3d.asset(*solidos[q]()), HUESO
    return (pata if q.startswith("pata") else brazo)(1 if q.endswith("cercano") else -1), HUESO


def cuerpo(duracion, malla=True, postura="erguida", viste=huesos_de):
    """La bestia entera en una postura; `viste` da lo que lleva cada pieza, menos el cráneo:
    (asset, color y, si se pinta más, la función que lo hace). Siempre es de malla, como
    `kushim_cuerpo.cuerpo`."""
    m = Motivo(E.ANCHO, E.ALTO, duracion)
    limites = E.limites_del_tronco()
    en = lambda p: p[:2].round(2).tolist()

    def pon(nombre, a, color, pinta=None, **ajustes):
        if nombre in limites:
            ajustes["limites"] = dict(rotacion=limites[nombre])
        c = franja(Pluma(m.pieza(nombre, malla=a, justa=True, **ajustes)), a, color)
        if pinta:
            c.dentro(lambda: pinta(c))
    padres = dict(zip(E.TRONCO[1:], E.TRONCO))
    del_craneo = {"cabeza": lambda: (cabeza3d.asset(*craneo()), HUESO, _pinta_craneo), "quijada": lambda: (cabeza3d.asset(*quijada()), HUESO, _pinta_quijada)}
    for q in E.TRONCO:
        pon(q, *(del_craneo[q]() if q in del_craneo else viste(q)), **(dict(padre=padres[q]) if q in padres else {}), pivote=en(E.PIVOTES[q]))
    pon("astas", cabeza3d.asset(*asta()), HUESO_LUZ, padre="cabeza", pivote=en(E.PIVOTES["cabeza"]))
    ojo = en_craneo(CUENCA[0], CUENCA[1], 13.8)
    pon("ojos", cabeza3d.asset(*cabeza3d.juntar(_espejo([positiva(*bola(ojo, 5.4 * K))]))), OJO, lambda c: c.forma(_plano(elipse(*CUENCA, 3.2, 3.2)), OJO_CENTRO), luz_propia=True, padre="cabeza", pivote=en(E.PIVOTES["cabeza"]))
    pon("boca", cabeza3d.asset(*placa([en_craneo(*q) for q in BOCA], 3 * K)), TINTA, padre="cabeza", pivote=en(E.PIVOTES["cabeza"]))
    giros, miembros, baja = E.postura(postura)
    if viste is not huesos_de:  # la piel del tronco: sus huesos giran lo que sus piezas
        pon("piel", *viste("piel"), padre="cadera", pivote=en(E.PIVOTES["cadera"]))
        miembros = {**miembros, "piel": {(q, "flexion"): v for q, v in giros.items() if q not in ("cadera", "quijada")}}
    for lado in ("lejano", "cercano"):
        pon(f"pata-{lado}", *viste(f"pata-{lado}"), padre="cadera", pivote=en(E.PIVOTES["cadera"]))
        pon(f"brazo-{lado}", *viste(f"brazo-{lado}"), padre="torax", pivote=en(E.HOMBRO))
    for miembro, angulos in miembros.items():
        m.pistas += brazo3d.pose(miembro, angulos)
    m.pistas += [pista("rotacion", (0, v), pieza=q, curva="lineal") for q, v in giros.items()]
    # Los pies en el suelo y, de lado a lado, a la mitad de su caja: ahí gira la vista.
    x0, _, x1, _ = caja_de(m)
    xs = [q[0] for q in E.lugares(postura).values()]
    medio = px((min(xs) + max(xs)) / 2 - E.POSTURAS[postura]["cadera"][0] + E.CADERA[0], 0)[0]
    m.pistas += [pista(q, (0, round(v, 2)), pieza="cadera", curva="lineal") for q, v in (("mueve_x", (x0 + x1) / 2 - medio), ("mueve_y", baja))]
    return m


def _plano(q):
    return [tuple(en_craneo(x, y)[:2]) for x, y in q]


def _pinta_craneo(c):
    """Lo hueco del cráneo, en tinta: la cuenca, el lagrimal, la nariz y, entre muela y muela,
    la raya que las separa (hueso sobre hueso no se ven)."""
    c.forma(_plano(elipse(*CUENCA, 8.6, 7.8)), TINTA)
    c.velo(_plano(elipse(*CUENCA, 6.6, 6.0)), BRASA, 1.0, 1.2 * K)  # lo que el ojo alumbra de su cuenca
    for q in (suave([(70, 5), (82, 3), (99, -2.5), (103, -5), (90, -4.5), (76, -1)]), suave([(56, 6), (63, 4), (64, 1), (57, 1.5)])):
        c.forma(_plano(q), TINTA)
    for i in range(7):
        x = 40.3 + 5.4 * i
        c.forma(_plano([(x - 0.4, -11.5), (x + 0.4, -11.5), (x + 0.9, -21), (x - 1.1, -21)]), TINTA)
    c.forma(_plano([(39, -11.2), (72, -11.6), (72, -12.4), (39, -12.2)]), TINTA)  # la encía


def _pinta_quijada(c):
    for i in range(7):
        x, y = 37.3 + 5.4 * i, -20.4 + 0.4 * i
        c.forma(_plano([(x - 0.5, y), (x + 0.5, y), (x + 1.0, -11), (x - 1.0, -11)]), TINTA)
    c.forma(_plano([(36, -20.2), (70, -17.8), (70, -18.6), (36, -21.2)]), TINTA)
