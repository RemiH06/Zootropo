"""La carne de la bestia sobre su esqueleto: la piel del tronco con las costillas marcadas,
los brazos y las patas, cada uno una malla con huesos. El pelaje es de `bestia_pelaje`.

Las medidas de cada corte van en centímetros, sacadas del dibujo aprobado (`bestia`), y las
costillas que empujan la piel son las de la osamenta.
"""
import math

import numpy as np

from taller import cabeza3d
from taller.cuerpo3d import bola, cordon, entre, positiva, tubo, vuelta
from taller.esqueleto import hueso
from taller.personajes import bestia_esqueleto as E, bestia_osamenta as O
from taller.personajes.bestia_esqueleto import K, en_craneo, px, tr


def _s(x, a, b):
    """De 0 a 1 entre `a` y `b`, sin esquinas."""
    t = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def cadena(s, tramos):
    """[(hueso, pesos)] de una piel que pasa de un hueso al que sigue: `tramos`, (hueso,
    desde, hasta) en la medida de `s`. Lo de antes del primero queda para la pieza."""
    f = [_s(s, a, b) for _, a, b in tramos] + [np.zeros(np.shape(s))]
    return [(h, f[i] * (1 - f[i + 1])) for i, (h, _, _) in enumerate(tramos)]


def huesos_con(huesos, pesos):
    """Los huesos con sus `pesos`, [(hueso, desde qué vértice, uno por vértice)]."""
    junta = {h["id"]: [] for h in huesos}
    for h, n, w in pesos:
        w = np.round(np.asarray(w, float), 4)
        junta[h] += [[int(n + i), float(w[i])] for i in np.flatnonzero(w > 0)]
    return [dict(h, pesos=junta[h["id"]]) for h in huesos]


# --- Tronco ------------------------------------------------------------------------------
# Cortes de la cola a los hombros: (a, b) del lomo, (a, b) del vientre (`tr`) y medio ancho.
CORTES = [((-25, 6), (-27, -5), 5), ((-19, 17), (-26, -15), 14), ((-6, 26), (-17, -25), 19), ((14, 33), (5, -24), 21), ((34, 37), (27, -16), 18.5), ((56, 38), (54, -9), 13),
          ((72, 40), (74, -18), 15.5), ((87, 42), (90, -40), 23), ((106, 44), (110, -57), 26.5), ((124, 46), (128, -61), 27), ((141, 46), (147, -57), 25.5), ((156, 43), (163, -43), 23)]
# El cuello, del pecho a la nuca: lomo y garganta como en el dibujo (x, alto).
CUELLO = [((-9, 409), (53, 396), 20), ((10, 427), (62, 402), 15.5), ((36, 443), (71, 413), 12.5), ((57, 458), (83, 430), 11), ((74, 472), (93, 447), 10.5)]
# De dónde a dónde pasa la piel de una pieza del tronco a la que sigue, en `a`.
DOBLA = [("lomo", 16, 44), ("torax", 54, 82), ("cuello", 152, 178), ("cuello-alto", 0, 0), ("cabeza", 0, 0)]


def _cortes_tronco():
    """(lomo, vientre, medio ancho, a) de cada anillo; más seguidos sobre las costillas."""
    nudos = [[*tr(*u)[:2], *tr(*d)[:2], w * K, (u[0] + d[0]) / 2] for u, d, w in CORTES]
    largo = nudos[-1][-1]
    antes = (np.array(CUELLO[0][0]) + CUELLO[0][1]) / 2
    for u, d, w in CUELLO:
        medio = (np.array(u) + d) / 2
        largo += math.dist(medio, antes) if u != CUELLO[0][0] else 9
        antes = medio
        nudos.append([*px(*u)[:2], *px(*d)[:2], w * K, largo])
    for x, sube, baja, w in ((-6, 12, -13, 12), (6, 10, -10, 10), (13, 6, -6, 6)):  # acaba dentro del cráneo
        largo += 7
        nudos.append([*en_craneo(x - 2, sube)[:2], *en_craneo(x + 2, baja)[:2], w * K * 0.78, largo])
    densa = entre(nudos, 10)
    a = densa[:, 5]
    lugares = np.unique(np.r_[np.arange(a[0], 68, 4.0), np.arange(68, 158, 1.5), np.arange(158, a[-1], 4.0), a[-1]].round(3))
    return np.stack([np.interp(lugares, a, densa[:, k]) for k in range(6)], 1), nudos


def _relieve(P, N):
    """Cuánto sale o se hunde la piel, en cm: tensa sobre cada costilla y hundida entre dos."""
    Q = np.concatenate([O.costilla(i) for i in range(O.COSTILLAS)]) / K
    p, n = P.reshape(-1, 3) / K, N.reshape(-1, 3)
    p, n = p.copy(), n.copy()
    lado = np.where(p[:, 2] < 0, -1.0, 1.0)
    p[:, 2] *= lado
    n[:, 2] *= lado
    d = Q[None] - p[:, None]
    alto = np.einsum("vqk,vk->vq", d, n)
    lejos = np.sqrt(np.maximum((d ** 2).sum(2) - alto ** 2, 0))
    lejos = np.where(np.abs(alto) < 16, lejos, 99.0)  # las del otro lado del cuerpo no cuentan
    w = np.exp(-(lejos / 5.0) ** 2)
    suma = w.sum(1)
    casco = np.where(suma > 1e-6, (w * alto).sum(1) / np.maximum(suma, 1e-9), 0.0)
    hay = np.clip(suma / 6, 0, 1)
    hay = hay * hay * (3 - 2 * hay)
    return (hay * (casco + 1.0)).reshape(P.shape[:2]), (hay * (np.exp(-(lejos.min(1) / 1.7) ** 2) * 3.6 - 2.0)).reshape(P.shape[:2])


LADOS = 52


def piel_tronco():
    """(asset, anillos, normales, a de cada anillo): del rabo al cráneo en una sola piel. Sus
    huesos giran donde giran las piezas del tronco, con los mismos ángulos."""
    D, nudos = _cortes_tronco()
    u, d = (np.c_[D[:, k:k + 2], np.zeros(len(D))] for k in (0, 2))
    c, medio, w, a = (u + d) / 2, (u - d) / 2, D[:, 4], D[:, 5]
    t = np.linspace(0, 2 * math.pi, LADOS, endpoint=False)
    cos, sen = vuelta(t, 2.25)
    P = c[:, None] + medio[:, None] * sen[None, :, None] + np.array([0, 0, 1.0]) * (w[:, None] * cos)[..., None]
    alto = np.linalg.norm(medio, axis=1)
    N = medio[:, None] / alto[:, None, None] * (np.sin(t) * w[:, None])[..., None] + np.array([0, 0, 1.0]) * (np.cos(t) * alto[:, None])[..., None]
    N /= np.linalg.norm(N, axis=2)[..., None]
    casco, costilla = _relieve(P, N)
    flanco = _s(-np.sin(t), -0.45, -0.05) * (1 - _s(-np.sin(t), 0.93, 1.0))  # arriba manda el lomo; abajo, el esternón
    en_torax = _s(a, 64, 74) * (1 - _s(a, 150, 164))
    P = P + N * ((casco + costilla) * flanco * en_torax[:, None] * K)[..., None]
    V, T = positiva(*tubo(P))
    de = {q[0]: i for i, q in enumerate(DOBLA)}
    en = lambda q: float(a[np.argmin(np.linalg.norm(c - E.PIVOTES[q], axis=1))])
    tramos = [(h, x, y) if y else (h, en(h) - 11, en(h) + 11) if h != "cabeza" else (h, a[-1] - 16, a[-1] - 6) for h, x, y in DOBLA]
    por_anillo = cadena(a, tramos)
    L = E.limites_del_tronco()
    antes = [None] + list(de)
    huesos = [hueso(h, antes[i], E.PIVOTES[h], [], flexion=((0, 0, 1), L[h])) for h, i in de.items()]
    pesos = [(h, 0, np.r_[np.repeat(w_, LADOS), w_[0], w_[-1]]) for h, w_ in por_anillo]
    return dict(cabeza3d.asset(V, T), huesos=huesos_con(huesos, pesos)), P, N, a


# --- Miembros ----------------------------------------------------------------------------
def carne(camino, radios, s, bultos=(), lados=30, cuadra=2.1):
    """Anillos a lo largo de `camino` (n, 3). `radios` (n, 4): adelante, atrás, afuera y
    adentro. `bultos`: (s, grados, largo, ancho, alto), los músculos, tendones y huesos que
    se marcan: 0 grados mira adelante y 90 hacia afuera. Regresa (P, normales, grados)."""
    C, R = np.asarray(camino, float), np.asarray(radios, float) * K
    d = np.gradient(C, axis=0)
    d /= np.linalg.norm(d, axis=1)[:, None]
    f = np.c_[d[:, 1], -d[:, 0], np.zeros(len(C))]
    f /= np.linalg.norm(f, axis=1)[:, None]
    z = np.cross(f, d)
    z *= np.sign(z[:, 2])[:, None]
    t = np.linspace(0, 2 * math.pi, lados, endpoint=False)
    cos, sen = vuelta(t, cuadra)
    g = np.degrees(t)
    mas = np.zeros((len(C), lados))
    for donde, hacia, largo, ancho, alto in bultos:
        mas += alto * K * np.exp(-((s - donde) / largo) ** 2)[:, None] * np.exp(-(((g - hacia + 180) % 360 - 180) / ancho) ** 2)
    x = np.where(cos > 0, R[:, :1], R[:, 1:2]) * cos + mas * np.cos(t)
    y = np.where(sen > 0, R[:, 2:3], R[:, 3:4]) * sen + mas * np.sin(t)
    N = f[:, None] * np.cos(t)[None, :, None] + z[:, None] * np.sin(t)[None, :, None]
    return C[:, None] + f[:, None] * x[..., None] + z[:, None] * y[..., None], N, np.broadcast_to(g, (len(C), lados))


def _doble(s, en, banda, antes, medio, despues):
    """Los pesos alrededor de una articulación que dobla mucho: un hueso auxiliar hace la
    mitad del giro y la piel no se pellizca (como el codo de `brazo3d`)."""
    m = 1 - np.clip(np.abs(s - en) / banda, 0, 1)
    m = m * m * (3 - 2 * m)
    return [(antes, (1 - m) * (s < en)), (medio, m), (despues, (1 - m) * (s >= en))]


class Miembro:
    """Junta los volúmenes de un miembro con sus pesos y lo espeja si es del lado lejano."""

    def __init__(self, huesos):
        self.huesos, self.formas, self.pesos, self.n = huesos, [], [], 0

    def pon(self, forma, *pesos):
        """`pesos`: (hueso, uno por vértice o un número)."""
        V, T = positiva(*forma)
        self.formas.append((V, T))
        for h, w in pesos:
            w = np.broadcast_to(np.asarray(w, float), (len(V),)) if np.ndim(w) == 0 else np.asarray(w, float)
            assert len(w) == len(V), (h, len(w), len(V))
            self.pesos.append((h, self.n, w))
        self.n += len(V)

    def piel(self, P, *pesos):
        """Un tubo de anillos con sus dos tapas, que pesan lo que su anillo."""
        self.pon(tubo(P), *((h, np.r_[w.ravel(), w[0].mean(), w[-1].mean()]) for h, w in pesos))

    def asset(self, lado):
        V, T = cabeza3d.juntar([positiva(V * [1, 1, lado], T) for V, T in self.formas])
        return dict(cabeza3d.asset(V, T), huesos=huesos_con(self.huesos if lado > 0 else E.espejo(self.huesos), self.pesos))


# (s desde el hombro, adelante, atrás, afuera, adentro).
BRAZO = [(-19, 3, 3, 3, 3), (-16, 9, 10, 8, 7), (-8, 15.5, 17, 12.5, 10), (6, 18, 19, 13.5, 11), (38, 15.5, 16.5, 11.5, 9.5), (78, 11.5, 12, 9.5, 8.5), (108, 9, 9.5, 8.5, 7.5), (126, 7.8, 8, 7.8, 7),
         (140, 7.8, 8, 8, 7.2), (156, 10, 11, 9.2, 8), (194, 10, 8.5, 8, 7.2), (248, 6.6, 6, 5.6, 5), (288, 6, 5.6, 4.8, 4.6), (303, 7.6, 7.6, 5.2, 5), (322, 11.5, 11.5, 4.8, 4.6), (344, 14.2, 14.2, 4.8, 5),
         (353, 14.2, 14.2, 4.4, 4.8), (359, 11.5, 11.5, 2.8, 3), (361, 8, 8, 1, 1)]
MUSCULOS_BRAZO = [(6, 85, 24, 45, 4.2), (42, 90, 16, 20, 2.0), (62, -10, 26, 34, 3.2), (56, 180, 30, 34, 3.0), (128, 95, 7, 26, 2.6), (128, -95, 7, 26, 2.2), (126, 180, 9, 26, 3.0),
                  (160, 45, 20, 30, 2.8), (168, 235, 26, 34, 2.4), (225, 180, 60, 10, 1.3), (255, 30, 50, 10, 1.3), (255, 330, 50, 10, 1.3), (299, 150, 6, 24, 2.2)]


def brazo():
    """El brazo derecho en reposo: un `Miembro`, para que el pelaje le agregue lo suyo."""
    huesos, P = E.brazo()
    h, l1, l2 = P["hombro"], E.HUESOS["humero"], E.HUESOS["antebrazo"]
    medio = hueso("codo-medio", "humero", P["codo"], [], sigue=("antebrazo", 0.5), flexion=((0, 0, -1), None))
    m = Miembro(huesos + [medio])
    s = np.unique(np.r_[np.arange(-19, 100, 5.0), np.arange(100, 170, 3.0), np.arange(170, 295, 6.0), np.arange(295, 361, 3.0), 361])
    q = np.array(BRAZO, float)
    fino = entre(q, 8)
    R = np.stack([np.interp(s, fino[:, 0], fino[:, k]) for k in range(1, 5)], 1)
    piel, N, g = carne(h + np.outer(s * K, [0, 1.0, 0]), R, s, MUSCULOS_BRAZO)
    # El dorso de la mano: un tendón hacia cada nudillo.
    x = (piel[..., 0] - h[0]) / K
    alza = sum(np.exp(-((x - w * _s(s, 300, 350)[:, None]) / 1.5) ** 2) for w, _ in E.DEDOS.values()) * (_s(s, 306, 322) * (1 - _s(s, 352, 360)))[:, None]
    piel[..., 2] += 1.5 * K * alza * (np.sin(np.radians(g)) > 0.2)
    S = np.broadcast_to(s[:, None], g.shape)
    atras = np.clip(-np.cos(np.radians(g)), 0, 1)
    codo = _doble(S + 12 * atras, l1, 26, "humero", "codo-medio", "antebrazo")  # la piel del olécranon va con el cúbito
    sube, gira, mano = _s(S, -10, 12), _s(S, l1 + 12, l1 + l2 - 14), _s(S, l1 + l2 - 11, l1 + l2 + 11)
    pesos = dict(codo)
    m.piel(piel, ("omoplato", 1 - sube), ("humero", pesos["humero"] * sube), ("codo-medio", pesos["codo-medio"]), ("antebrazo", pesos["antebrazo"] * (1 - gira)), ("radio", pesos["antebrazo"] * gira * (1 - mano)), ("mano", mano))
    # La punta del codo: el olécranon va con el cúbito y al doblar sale, filosa, como en el dibujo.
    punta = P["codo"] + np.outer([26, 14, 4, -5, -13, -18, -20], [0, K, 0]) - np.outer([2.5, 4.5, 5.5, 6.5, 7.4, 7.6, 7.4], [K, 0, 0])
    m.pon(cordon(punta, np.array([2.0, 4.6, 5.4, 4.6, 3.0, 1.5, 0.4]) * K, 14, (0, 0, 1)), ("antebrazo", 1.0))
    for d in E.DEDOS:
        a, b, c, e = (P[f"{d}-{j}"] for j in (1, 2, 3, "punta"))
        largos = np.cumsum([0] + [np.linalg.norm(q - p) / K for p, q in ((a, b), (b, c), (c, e))])
        s = np.unique(np.r_[np.arange(-9, largos[2] + 9, 2.0), largos[2] + 9.5])
        r = np.interp(s, [-9, -6, 0, 7, largos[1] - 5, largos[1], largos[1] + 6, largos[2] - 4, largos[2], largos[2] + 6, largos[2] + 9, largos[2] + 9.5],
                      [2.0, 3.6, 4.1, 3.2, 3.0, 3.6, 2.7, 2.6, 3.1, 2.6, 1.9, 0.9])
        dedo, _, _ = carne(a + np.outer(s * K, [0, 1.0, 0]), np.c_[r, r, r * 0.95, r * 1.05], s, lados=14)
        cerca = cadena(np.broadcast_to(s[:, None], dedo.shape[:2]), [("mano", -99, -98), (f"{d}-1", -4, 4), (f"{d}-2", largos[1] - 4, largos[1] + 4), (f"{d}-3", largos[2] - 4, largos[2] + 4)])
        m.piel(dedo, *cerca)
        m.pon(O._garra(c + [0, 5 * K, 0], e, 2.7, np.array([0, 0, 1.8 * K])), (f"{d}-3", 1.0))
    return m, dict(piel=piel, normales=N, s=S, puntos=P)


# (hueso, en qué parte de él, adelante, atrás, afuera, adentro): 0, muslo; 1, caña; 2, metatarso.
PATA = [(0, -0.24, 5, 5, 4, 4), (0, -0.19, 14, 15, 9, 8), (0, -0.08, 21, 23, 12, 10), (0, 0.1, 22.5, 24, 13, 10), (0, 0.35, 19, 21, 11.5, 9.5), (0, 0.7, 12.5, 14.5, 9.5, 8.5), (0, 0.92, 10.5, 9.5, 8.5, 8),
        (1, 0.08, 9.5, 9.5, 8.5, 7.8), (1, 0.22, 8.8, 13.5, 7.8, 7.2), (1, 0.45, 6.8, 10.5, 6.2, 6), (1, 0.75, 5, 6, 4.8, 4.6), (1, 0.94, 6, 6, 5.4, 5.2),
        (2, 0.07, 6.2, 6.4, 5.6, 5.4), (2, 0.4, 4.8, 5, 5.2, 5.2), (2, 0.8, 5.4, 5.4, 7.6, 7.6), (2, 1.0, 6, 6.2, 9.4, 9.4), (2, 1.12, 3, 3, 6, 6)]
MUSCULOS_PATA = [(20, 60, 26, 40, 2.6), (30, 0, 30, 30, 2.0), (45, 200, 26, 34, 2.4), (101, 0, 6, 34, 2.6), (128, 200, 16, 34, 2.0), (165, 20, 40, 12, 1.1), (216, 90, 6, 28, 1.8), (216, -90, 6, 28, 1.6)]


def pata():
    huesos, P = E.pata()
    nudos = [P[q] for q in ("cadera", "rodilla", "corva", "planta")]
    largo = np.r_[0, np.cumsum([np.linalg.norm(b - a) / K for a, b in zip(nudos, nudos[1:])])]
    rodilla, corva, planta = largo[1:]
    eje = {h["id"]: h["flexion"]["eje"] for h in huesos if "flexion" in h}
    m = Miembro(huesos + [hueso("rodilla-media", "femur", P["rodilla"], [], sigue=("tibia", 0.5), flexion=(eje["tibia"], None)),
                          hueso("corva-media", "tibia", P["corva"], [], sigue=("metatarso", 0.5), flexion=(eje["metatarso"], None))])
    filas = [[*(nudos[i] + (nudos[i + 1] - nudos[i]) * f), *r, largo[i] + f * (largo[i + 1] - largo[i])] for i, f, *r in PATA]
    fino = entre(filas, 8)
    s = np.unique(np.r_[np.arange(fino[0, 7], fino[-1, 7], 4.5), fino[-1, 7]])
    fino = np.stack([np.interp(s, fino[:, 7], fino[:, k]) for k in range(8)], 1)
    piel, N, g = carne(fino[:, :3], fino[:, 3:7], s, MUSCULOS_PATA)
    S = np.broadcast_to(s[:, None], g.shape)
    r, c = dict(_doble(S, rodilla, 24, "femur", "rodilla-media", "tibia")), dict(_doble(S, corva, 13, "tibia", "corva-media", "metatarso"))
    dedos = _s(S, planta - 5, planta + 5)
    cadera = _s(S, -22, -4)  # arriba se queda con la pelvis: la ingle no se despega
    m.piel(piel, ("femur", r["femur"] * cadera), ("rodilla-media", r["rodilla-media"]), ("tibia", r["tibia"] * (S < (rodilla + corva) / 2) + c["tibia"] * (S >= (rodilla + corva) / 2)),
           ("corva-media", c["corva-media"]), ("metatarso", c["metatarso"] * (1 - dedos)), ("dedos", dedos))
    # El talón: la palanca del salto, con el tendón que baja de la pantorrilla.
    ro, co, pl = nudos[1:]
    atras = np.array([-(co - ro)[1], (co - ro)[0], 0.0]) / np.linalg.norm(co - ro)
    punta = co - (pl - co) / np.linalg.norm(pl - co) * 12 * K + [-3 * K, 0, 0]
    camino = entre([ro + (co - ro) * 0.4 + atras * 6 * K, ro + (co - ro) * 0.72 + atras * 7 * K, punta, (punta + co) / 2 - [2 * K, 0, 0], co + (pl - co) * 0.12], 5)
    t = np.linspace(0, 1, len(camino))
    V, T = cordon(camino, np.interp(t, [0, 0.25, 0.48, 0.75, 1], [3.0, 2.4, 3.7, 4.6, 3.6]) * K, 14, (0, 0, 1), aplana=0.8)
    w = np.r_[np.repeat(_s(t, 0.2, 0.5), 14), 0.0, 1.0]
    m.pon((V, T), ("tibia", 1 - w), ("metatarso", w))
    fa, un, pu = (P[q] for q in ("falange", "uña", "punta"))
    for z in (-6.8, 0.0, 6.8):
        lleva = lambda q: pl + (q - pl) * [1 - 0.12 * abs(z) / 6.8, 1, 1] + [0, 0, z * K]
        camino = entre([co + (pl - co) * 0.86 + [0, 0, z * 0.9 * K], lleva(pl), lleva(fa), lleva(un), lleva(un) + (lleva(pu) - lleva(un)) * 0.22], 5)
        t = np.linspace(0, 1, len(camino))
        V, T = cordon(camino, np.interp(t, [0, 0.25, 0.5, 0.75, 0.92, 1], [2.5, 4.6, 3.6, 3.9, 3.0, 1.2]) * K, 14, (0, 0, 1))
        w = np.r_[np.repeat(_s(t, 0.12, 0.38), 14), 0.0, 1.0]
        m.pon((V, T), ("metatarso", 1 - w), ("dedos", w))
        m.pon(O._garra(lleva(un), lleva(pu), 2.9, np.array([0, -2.4 * K, 0])), ("garras", 1.0))
    m.pon(bola(pl + [1 * K, 2 * K, 0], (6 * K, 4.6 * K, 9.5 * K), 16, 9), ("dedos", 0.5), ("metatarso", 0.5))  # el cojinete
    return m, dict(piel=piel, normales=N, s=S, puntos=P, largo=largo)
