"""La bestia vestida: su pelaje, sus colores y el muñeco entero.

    scripts/hoja.sh bestia entero           # erguida
    scripts/hoja.sh bestia-carrera entero   # a cuatro patas

El pelo va en mechones con cuerpo: naranja quemado y largo en lomo y hombros, rojizo en los
flancos y la garganta, ralo y casi negro en brazos y patas. Cada mechón se pinta también en
la imagen de su pieza, con su orilla oscura y su hebra clara, como en el dibujo de perfil.
"""
import functools
import math
import random
from dataclasses import dataclass

import numpy as np

from taller import cabeza3d
from taller.cuerpo3d import cordon, entre, positiva
from taller.paleta import mezcla, rgb, tono
from taller.personajes import bestia_carne as C, bestia_esqueleto as E, bestia_osamenta as O
from taller.personajes.bestia import FLANCO as DEL_FLANCO, HUESO, LOMO as DEL_LOMO
from taller.personajes.bestia_esqueleto import K
from taller.pincel import perfil_mechon, trazo



def apaga(tonos, cuanto=0.2):
    """Los tonos con menos saturación y la misma luz: el paso de luz a sombra del acabado
    `pintado` los aviva y salían más vivos que el dibujo (Remi, 2026-12-25)."""
    gris = lambda c: (round(sum(p * v for p, v in zip((0.3, 0.59, 0.11), rgb(c)))),) * 3
    return tuple(tono(c, gris(c), cuanto) for c in tonos)


# El casi negro del dibujo, con más rojo: `rayado.color` conserva desde una saturación y lo
# demás lo vuelve papel o tinta, que borra la forma de brazos y patas.
PATA = apaga(("#100403", "#240c08", "#8a3a1c"), 0.12)
FLANCO = apaga(DEL_FLANCO)
LOMO = apaga((*DEL_LOMO[:2], "#d0722c"))


@dataclass
class Mechon:
    puntos: np.ndarray  # de la raíz a la punta
    afuera: np.ndarray  # hacia dónde mira la piel en su raíz
    ancho: float
    tonos: tuple  # oscuro, medio y claro


def mechon(raiz, afuera, hacia, largo, ancho, alza, tonos, cae=0.1, pasos=3):
    """Sale de `raiz` hacia `hacia`, se separa `alza` veces su largo de la piel y `cae` otro
    tanto. Medidas en cm."""
    n, d = afuera / np.linalg.norm(afuera), hacia / np.linalg.norm(hacia)
    l, abajo = largo * K, np.array([0.0, 1.0, 0.0])
    q = [raiz - n * 2.5 * K, raiz + d * l * 0.45 + n * l * alza * 0.55, raiz + d * l * 0.95 + n * l * alza + abajo * l * cae]
    return Mechon(entre(q, pasos), n, ancho * K, tonos)


def cuerpo_del_mechon(m):
    """Aplanado contra la piel y acabado en punta."""
    t = np.linspace(0, 1, len(m.puntos))
    r = np.array([max(perfil_mechon(v), 0.04) for v in t]) * m.ancho / 2
    return positiva(*cordon(m.puntos, r, 6, m.afuera, aplana=0.55))


def pinta(c, lista, azar):
    """Los mechones sobre la imagen de su pieza, los de más afuera al final."""
    capa = c.capa
    for m in sorted(lista, key=lambda m: abs(m.puntos[0, 2])):
        q, (oscuro, medio, claro) = [tuple(p[:2]) for p in m.puntos[::2]], m.tonos
        trazo(capa, q, m.ancho * 1.35, oscuro, perfil=perfil_mechon, pasos=4)
        trazo(capa, q, m.ancho * 0.95, mezcla(medio, oscuro, azar.uniform(0, 0.35)), perfil=perfil_mechon, pasos=4)
        d = azar.uniform(-0.2, 0.2) * m.ancho
        trazo(capa, [(x + d, y + d) for x, y in q], m.ancho * 0.24, mezcla(medio, claro, azar.uniform(0.3, 1)), pasos=4)


# --- Tronco --------------------------------------------------------------------------------
PIEZAS = ("cadera", "lomo", "torax", "cuello", "cuello-alto")


@functools.cache
def melena():
    """{pieza del tronco: sus mechones}: la crin del lomo, que baja por los hombros; el pelo
    del cuello, la garganta y el pecho; y uno corto en vientre y flancos, menos sobre las
    costillas. Los de un lado son el espejo de los del otro."""
    _, P, N, a = C.piel_tronco()
    azar = random.Random(23)
    n = P.shape[1]
    centro = P.mean(1)
    unit = lambda v: v / np.linalg.norm(v, axis=-1)[..., None]
    eje = unit(-np.gradient(centro, axis=0))[:, None]
    # En el pecho la piel mira al frente: el pelo que siguiera el eje del cuerpo se metería en
    # él, así que sigue a la piel. Se mide a 6 cm, para no seguir a las costillas.
    en = lambda u: np.array([np.argmin(np.abs(a - v)) for v in u])
    baja = unit(P[en(a - 6)] - P[en(a + 6)])
    cara = unit(np.cross(baja, np.roll(P, -2, 1) - np.roll(P, 2, 1)))
    cara *= np.sign((cara * N).sum(2))[..., None]
    pecho = C._s(a, 126, 142)[:, None, None] * C._s(-np.sin(np.linspace(0, 2 * math.pi, n, endpoint=False))[None, :, None], 0.0, 0.4)
    hacia, cara = unit(eje + (baja - eje) * pecho), unit(N + (cara - N) * pecho)
    limites = [-1e9] + [float(a[np.argmin(np.linalg.norm(centro - E.PIVOTES[q], axis=1))]) for q in PIEZAS[1:]]
    salida = {q: [] for q in PIEZAS}
    fin = a[-1] - 9
    puntos, normales = P.reshape(-1, 3), N.reshape(-1, 3)

    def asoma(p):
        """Cuántos cm queda un punto afuera de la piel."""
        k = int(np.argmin(((puntos - p) ** 2).sum(1)))
        return float((p - puntos[k]) @ normales[k]) / K

    def planta(u, grados, largo, ancho, alza, tonos, cae=0.1, pasos=3):
        """Un mechón en el corte `u` y a `grados` de la horizontal (90: lo alto del lomo)."""
        i = int(np.argmin(np.abs(a - u)))
        j = round(grados / 360 * n) % n
        q = PIEZAS[max(k for k, x in enumerate(limites) if u >= x)]
        for s in (1, -1):
            e = np.array([1, 1, s])
            hebra = functools.partial(mechon, P[i, j] * e, cara[i, j] * e, hacia[i, j] * e + [0, 0, 0.12 * azar.uniform(-1, 1)], largo, ancho, tonos=tonos, cae=cae, pasos=pasos)
            m, sube = hebra(alza=alza), alza
            for _ in range(12):  # donde el cuerpo se ensancha la punta se metería en él: se peina hacia afuera
                falta = 1.0 - asoma(m.puntos[-1])
                if falta <= 0:
                    break
                sube += falta / largo
                m = hebra(alza=sube)
            salida[q].append(m)
            if abs(P[i, j, 2]) < 2:
                break
    # De la cadera a la nuca y de abajo a arriba.
    for fila, g in enumerate((90, 74, 58, 43, 29, 15, 1, -13, -27, -41, -55)):
        u = -16.0 + 4 * (fila % 2)
        while u < fin:
            crin = math.exp(-((u - 162) / 44) ** 2)  # la más larga, sobre los hombros
            if g >= (90 - 22 - 58 * crin if u < 168 else -60):
                largo = (17 + 25 * crin) * azar.uniform(0.75, 1.25)
                tonos = LOMO if g > 50 or azar.random() < (g - 10) / 45 else FLANCO
                planta(u + azar.uniform(-2, 2), g + azar.uniform(-4, 4), largo, 7 + 3 * crin, (0.42 if g > 65 else 0.24) * azar.uniform(0.6, 1.3), tonos)
            u += 8.5
    for g in (90, 62, 34, 6, -22, -50):  # la grupa
        for u, sale in ((-25, 0.02), (-22, 0.1), (-17, 0.12)):
            planta(u, g + azar.uniform(-8, 8), 26 * azar.uniform(0.7, 1.2), 8, sale, LOMO if g > 40 else FLANCO)
    for fila, u in enumerate(np.arange(140, 176, 3.4)):
        for g in range(-90 + 8 * (fila % 2), -24, 16):
            tonos = tuple(mezcla(f, q, 0.45) for f, q in zip(FLANCO, PATA))
            planta(u, g + azar.uniform(-3, 3), 20 * azar.uniform(0.75, 1.25), 7, 0.2 * azar.uniform(0.6, 1.4), tonos, 0.1, 2)
    # Corto: el vientre y los flancos hasta donde empiezan las costillas, y el esternón.
    for fila, g in enumerate(range(66, -91, -13)):
        oscuro = min(max(-g / 90, 0), 1) * 0.75
        tonos = tuple(mezcla(f, q, oscuro) for f, q in zip(FLANCO, PATA))
        for u in np.arange(-10.0 + 4 * (fila % 2), 158, 8.5):
            if u < 68 + 14 * max(g, 0) / 66 or g < -76:
                planta(u + azar.uniform(-1.5, 1.5), g + azar.uniform(-3, 3), 14 * azar.uniform(0.75, 1.25), 6.5, 0.14 * azar.uniform(0.6, 1.4), tonos, 0.05, 2)
    # Garganta y pecho: cuelga y se oscurece hacia abajo.
    for fila, g in enumerate((270, 287, 304)):
        u = 158.0 + 4 * fila
        while u < fin - 10:  # lo demás de la garganta ya va dentro de la quijada
            s = min(max((u - 158) / (fin - 158), 0), 1)
            tonos = tuple(mezcla(f, q, 0.6 * (1 - s)) for f, q in zip(FLANCO, PATA))
            planta(u, g + azar.uniform(-4, 4), (30 - 12 * s - 5 * fila) * azar.uniform(0.7, 1.2), 7, 0.4 * azar.uniform(0.6, 1.3), tonos, 0.25)
            u += 8.0
    return salida


def _tronco(q):
    lista = melena()[q]
    a = cabeza3d.asset(*cabeza3d.juntar([cuerpo_del_mechon(m) for m in lista]))
    return a, FLANCO[1], lambda c: pinta(c, lista, random.Random(31))


def _piel():
    asset, P, N, a = C.piel_tronco()
    n = P.shape[1]
    lado = lambda i, g: tuple(P[i, round(g / 360 * n) % n, :2])

    def tira(desde, hasta, u0, u1):
        i = np.flatnonzero((a >= u0) & (a <= u1))[::3]
        return [lado(k, desde) for k in i] + [lado(k, hasta) for k in i[::-1]]

    def pinta_piel(c):
        c.velo(tira(20, 100, -30, 400), LOMO[1], 0.85, 8 * K)
        c.velo(tira(-42, -100, -30, 400), PATA[1], 0.95, 8 * K)
        for i in range(O.COSTILLAS):  # lo hundido entre dos costillas y el filo de cada una
            hasta = 24 if i > 3 else 18  # sin llegar al frente: saldría una raya de lado a lado
            q = O.costilla(i)[5:hasta]
            if i < O.COSTILLAS - 1:
                otra = O.costilla(i + 1)[5:hasta]
                trazo(c.capa, [tuple(p[:2]) for p in ((q + otra) / 2)[::3]], 3.6 * K, PATA[0])
            trazo(c.capa, [tuple(p[:2] + [0.6 * K, 0.4 * K]) for p in q[::3]], 1.5 * K, FLANCO[2])
    return asset, FLANCO[1], pinta_piel


# --- Miembros ------------------------------------------------------------------------------
def _mata(m, datos, hueso, desde, hasta, cuantos, largo, ancho, tonos, azar, grados=(0, 360), alza=0.3, cae=0.15):
    """Pelo sobre la piel de un miembro, entre dos alturas; cada mechón sigue a su `hueso`:
    una función de la altura que da sus pesos."""
    P, N, s = datos["piel"], datos["normales"], datos["s"][:, 0]
    lista = []
    for k in range(cuantos):
        u = desde + (hasta - desde) * (k + azar.random()) / cuantos
        g = azar.uniform(*grados)
        i, j = int(np.argmin(np.abs(s - u))), round(g / 360 * P.shape[1]) % P.shape[1]
        baja = P[min(i + 1, len(P) - 1)].mean(0) - P[max(i - 1, 0)].mean(0)
        q = mechon(P[i, j], N[i, j], baja, largo(u) * azar.uniform(0.7, 1.2), ancho, alza * azar.uniform(0.6, 1.4), tonos(u, azar), cae)
        forma = cuerpo_del_mechon(q)
        m.pon(forma, *hueso(u))
        lista.append(q)
    return lista


def _del_hombro(u, azar):
    return LOMO if u < 2 + azar.uniform(-8, 8) else FLANCO if u < 26 + azar.uniform(-8, 8) else PATA


@functools.cache
def _brazo():
    m, d = C.brazo()
    azar, l1 = random.Random(5), E.HUESOS["humero"]
    hombro = lambda u: [("omoplato", 1 - float(C._s(u, -12, 12))), ("humero", float(C._s(u, -12, 12)))]
    lista = _mata(m, d, hombro, -19, -13, 30, lambda u: 30, 6.5, _del_hombro, azar, alza=0.2)  # la corona, que tapa la junta con el tronco
    lista += _mata(m, d, hombro, -14, 34, 70, lambda u: 32 - 0.2 * u, 8.5, _del_hombro, azar)
    # Ralo: del antebrazo cuelga por atrás, más largo junto al codo.
    lista += _mata(m, d, lambda u: [("antebrazo", 1 - float(C._s(u, l1 + 12, l1 + 156))), ("radio", float(C._s(u, l1 + 12, l1 + 156)))], l1 + 24, l1 + 112, 22, lambda u: 40 - 0.25 * (u - l1), 6.5,
                   lambda u, azar: PATA, azar, (150, 215), 0.45, 0.0)
    lista += _mata(m, d, lambda u: [("humero", 1.0)], 44, 92, 8, lambda u: 18, 6, lambda u, azar: PATA, azar, (150, 215), 0.3, 0.0)
    return m, d, lista


@functools.cache
def _pata():
    m, d = C.pata()
    azar = random.Random(9)
    rodilla, corva = d["largo"][1:3]
    femur = lambda u: [("femur", float(C._s(u, -22, -4)))]
    lista = _mata(m, d, femur, -22, -15, 24, lambda u: 26, 6.5, _del_hombro, azar, alza=0.2)
    lista += _mata(m, d, femur, -16, 34, 64, lambda u: 28 - 0.15 * u, 8, _del_hombro, azar)
    lista += _mata(m, d, lambda u: [("tibia", 1.0)], corva - 48, corva - 12, 9, lambda u: 20, 5.5, lambda u, azar: PATA, azar, (150, 210), 0.35, 0.0)
    return m, d, lista


def _garras(es_pata, P):
    """Dónde la imagen es garra: [(x0, y0, x1, y1)]."""
    if es_pata:
        return [(P["planta"][0] + 26.5 * K, P["planta"][1] - 20 * K, P["punta"][0] + 9 * K, P["punta"][1] + 9 * K)]
    return [(P[f"{d}-3"][0] - 3.5 * K, P[f"{d}-3"][1] + 9 * K, P[f"{d}-3"][0] + 3.5 * K, P[f"{d}-punta"][1] + 9 * K) for d in E.DEDOS]


def _miembro(q):
    es_pata = q.startswith("pata")
    m, d, lista = (_pata if es_pata else _brazo)()
    P, s = d["piel"], d["s"][:, 0]
    n = P.shape[1]
    en = lambda u, g: tuple(P[int(np.argmin(np.abs(s - u))), round(g / 360 * n) % n, :2])
    # Los tendones y el filo del hueso, en rojizo: lo que separa la forma de la tinta.
    # Lejos de la orilla: la imagen se ve de perfil y ahí la raya se embarraría en todo el frente.
    filos = ((90, 40, 95), (72, 122, 200), (90, 222, 270), (112, 118, 160)) if es_pata else ((66, 142, 300), (290, 60, 118), (84, 205, 298), (112, 150, 235))
    Q = d["puntos"]
    desde = 225 if es_pata else 268  # de aquí a la punta, lo más oscuro
    if es_pata:
        dedos = [[Q[q][:2] - [0, k] for q in ("planta", "falange", "uña")] for k in (4.5 * K, 0.0)]
    else:
        dedos = [[[Q["muneca"][0] + w * 0.5 * K, Q["muneca"][1] + 8 * K], Q[f"{e}-1"][:2], Q[f"{e}-2"][:2], Q[f"{e}-3"][:2] + [0, 7 * K]] for e, (w, _) in E.DEDOS.items()]

    def pinta_miembro(c):
        c.velo([en(u, 0) for u in (-14, 6, 26)] + [en(u, 180) for u in (26, 6, -14)], FLANCO[1], 0.95, 9 * K)
        x0, x1, y = P[..., 0].min() - 60 * K, P[..., 0].max() + 60 * K, P[int(np.argmin(np.abs(s - desde)))].mean(0)[1]
        c.velo([(x0, y), (x1, y), (x1, E.SUELO + 200), (x0, E.SUELO + 200)], PATA[0], 1.0, 14 * K)
        for g, u0, u1 in filos:
            trazo(c.capa, [en(u, g) for u in np.linspace(u0, u1, 5)], 2.4 * K, PATA[2])
        for q in dedos:
            trazo(c.capa, [tuple(v) for v in q], 1.8 * K, PATA[2])
        pinta(c, lista, random.Random(37))
        for x0, y0, x1, y1 in _garras(es_pata, d["puntos"]):
            c.forma([(x0, y0), (x1, y0), (x1, y1), (x0, y1)], HUESO)
    return m.asset(1 if q.endswith("cercano") else -1), PATA[1], pinta_miembro


def viste(q):
    return _piel() if q == "piel" else _tronco(q) if q in PIEZAS else _miembro(q)


cuerpo = functools.partial(O.cuerpo, viste=viste)
