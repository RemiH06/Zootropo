"""Cabeza en 3D ajustada a un perfil dibujado: la de MakeHuman (`datos/cabeza.json`)
llevada al dibujo con un thin-plate spline en el plano de perfil.

Los hitos se buscan en la línea media de la malla (glabela, nasion, punta de la nariz,
subnasal, labios, boca, surco mentolabial y mentón, de arriba abajo) y por geometría
(coronilla, nuca, frente alta, los cuatro extremos de la oreja, comisura, base de la barbilla y
ángulo de la quijada). El dibujo dice dónde cae cada uno; entre los del frente se reparten puntos
por largo de arco, así el perfil de la malla sigue al dibujado y no solo pasa por los
hitos. La profundidad escala con el ajuste (la raíz del determinante de su parte
lineal). El cuello se corta con una recta de la nuca a bajo la barbilla: lo pone su
propia pieza.
"""
import functools
import json
import math
from pathlib import Path

import numpy as np

from taller.lienzo import suave

DATOS = Path(__file__).with_name("datos") / "cabeza.json"
FRENTE = ("glabela", "nasion", "nariz", "subnasal", "labio_sup", "boca", "labio_inf", "surco", "menton")
OTROS = ("coronilla", "nuca", "frente_alta", "oreja_arriba", "oreja_abajo", "oreja_adelante", "oreja_atras", "comisura", "base", "gonion")
PASOS = 6  # puntos por tramo entre hitos del frente


@functools.cache
def _malla():
    d = json.loads(DATOS.read_bytes())
    return np.array(d["vertices"]), np.array(d["triangulos"])


def _frente(M):
    """Perfil del frente en la línea media: lo más adelante a cada altura, de arriba abajo."""
    med = M[(np.abs(M[:, 2]) < 0.012) & (M[:, 0] > 0.0)]
    salida = []
    for h in np.linspace(med[:, 1].min(), med[:, 1].max(), 400):
        cerca = med[np.abs(med[:, 1] - h) < 0.006]
        if len(cerca):
            salida.append((cerca[:, 0].max(), h))
    return np.array(salida)


@functools.cache
def hitos():
    """Los hitos en la malla (x adelante, y abajo) y el perfil del frente con el índice
    de cada hito del frente en él."""
    M, _ = _malla()
    F = _frente(M)
    fx, fy = F[:, 0], F[:, 1]

    def extremo(desde, hasta, cual):  # en y de `desde` a `hasta` (hacia abajo)
        i = np.where((fy >= desde) & (fy <= hasta))[0]
        return int(i[cual(fx[i])])
    nariz = int(np.argmax(np.where(fy > fy.min() + 0.3, fx, -9)))
    h = fy[nariz]
    i = {"nariz": nariz}
    i["nasion"] = extremo(h - 0.2, h - 0.02, np.argmin)
    i["glabela"] = extremo(fy[i["nasion"]] - 0.12, fy[i["nasion"]] - 0.01, np.argmax)
    i["subnasal"] = extremo(h + 0.01, h + 0.1, np.argmin)
    i["labio_sup"] = extremo(fy[i["subnasal"]] + 0.01, fy[i["subnasal"]] + 0.1, np.argmax)
    i["boca"] = extremo(fy[i["labio_sup"]] + 0.005, fy[i["labio_sup"]] + 0.06, np.argmin)
    i["labio_inf"] = extremo(fy[i["boca"]] + 0.005, fy[i["boca"]] + 0.08, np.argmax)
    i["surco"] = extremo(fy[i["labio_inf"]] + 0.005, fy[i["labio_inf"]] + 0.05, np.argmin)
    i["menton"] = extremo(fy[i["surco"]] + 0.005, fy[i["surco"]] + 0.07, np.argmax)
    g = F[i["glabela"]]
    med = M[np.abs(M[:, 2]) < 0.012]
    # La oreja: lo que sale más de lado cerca de lo más de lado.
    centro = M[M[:, 2] > 0.92 * M[:, 2].max(), :2].mean(0)
    o = M[(M[:, 2] > 0.85 * M[:, 2].max()) & (np.linalg.norm(M[:, :2] - centro, axis=1) < 0.12), :2]
    # La comisura: el nudo de vértices más apretado a la altura de la boca, fuera de la
    # línea media. Así la boca mide de ancho lo que en la malla, no lo que cae al proyectar.
    q = M[(np.abs(M[:, 1] - fy[i["boca"]]) < 0.03) & (M[:, 2] > 0.03) & (M[:, 0] > fx[i["boca"]] - 0.12)]
    comisura = q[np.argmax((np.linalg.norm(q[:, None] - q[None], axis=2) < 0.02).sum(1)), :2]
    otros = {
        "comisura": comisura,
        "coronilla": M[np.argmin(M[:, 1]), :2],
        "nuca": med[np.argmin(np.where(np.abs(med[:, 1] - g[1]) < 0.03, med[:, 0], 9)), :2],
        "frente_alta": F[extremo(g[1] - 0.25, g[1] - 0.12, np.argmax)],
        "oreja_arriba": o[np.argmin(o[:, 1])], "oreja_abajo": o[np.argmax(o[:, 1])],
        "oreja_adelante": o[np.argmax(o[:, 0])], "oreja_atras": o[np.argmin(o[:, 0])],
    }
    return F, i, otros


@functools.cache
def _corte():
    """Triángulos sin el cuello y la base de la barbilla y el ángulo de la quijada que
    quedan."""
    M, T = _malla()
    F, i, _ = hitos()
    menton = F[i["menton"]]
    nuca, bajo = (-0.25, 0.12), menton[1] + 0.13
    pendiente = (bajo - nuca[1]) / (menton[0] - nuca[0])
    vivo = (M[:, 1] - nuca[1]) - pendiente * (M[:, 0] - nuca[0]) < 0.02
    T = T[vivo[T].all(1)]
    resto = M[np.unique(T)]
    costado = resto[np.abs(resto[:, 2]) > 0.75 * np.abs(resto[:, 2]).max()]
    return T, resto[np.argmax(resto[:, 1] + 0.3 * resto[:, 0]), :2], costado[np.argmax(costado[:, 1] - 0.5 * costado[:, 0]), :2]


def _remuestra(C, n):
    d = np.r_[0, np.cumsum(np.linalg.norm(np.diff(C, axis=0), axis=1))]
    t = np.linspace(0, d[-1], n)
    return np.c_[np.interp(t, d, C[:, 0]), np.interp(t, d, C[:, 1])]


def _tps(src, dst, lam=1e-4):
    """Thin-plate spline de `src` a `dst` (2D) y la escala de su parte lineal."""
    n = len(src)
    U = lambda d: np.where(d > 0, d * d * np.log(np.maximum(d, 1e-12)), 0.0)
    K = U(np.linalg.norm(src[:, None] - src[None], axis=2)) + lam * np.eye(n)
    P = np.c_[np.ones(n), src]
    A = np.zeros((n + 3, n + 3))
    A[:n, :n], A[:n, n:], A[n:, :n] = K, P, P.T
    W = np.linalg.solve(A, np.r_[dst, np.zeros((3, 2))])

    def f(q):
        return U(np.linalg.norm(q[:, None] - src[None], axis=2)) @ W[:n] + np.c_[np.ones(len(q)), q] @ W[n:]
    return f, math.sqrt(abs(np.linalg.det(W[n + 1:])))


def ajustar(perfil, en_perfil, otros):
    """La cabeza en las medidas del dibujo: (vértices, triángulos). `perfil`: la línea
    dibujada de la frente a bajo la barbilla, ya suavizada; `en_perfil`: el punto del
    perfil (x, y) más cercano a cada hito del frente; `otros`: (x, y) de los demás
    hitos (`OTROS`). Los vértices van con z hacia quien mira (la izquierda de quien
    ve a la derecha) en las mismas unidades."""
    M, _ = _malla()
    F, i, propios = hitos()
    T, base, gonion = _corte()
    propios = {**propios, "base": base, "gonion": gonion}
    P = np.array(perfil, float)
    cerca = lambda q: int(np.argmin(np.linalg.norm(P - np.array(q, float), axis=1)))
    src, dst = [], []
    for a, b in zip(FRENTE, FRENTE[1:]):
        j0, j1 = sorted((i[a], i[b]))
        k0, k1 = cerca(en_perfil[a]), cerca(en_perfil[b])
        src += list(_remuestra(F[j0:j1 + 1], PASOS)[:-1])
        dst += list(_remuestra(P[k0:k1 + 1], PASOS)[:-1])
    src.append(F[i[FRENTE[-1]]])
    dst.append(en_perfil[FRENTE[-1]])
    for n in OTROS:
        src.append(propios[n])
        dst.append(otros[n])
    f, escala = _tps(np.array(src), np.array(dst, float))
    return np.c_[f(M[:, :2]), M[:, 2] * escala], T


def envolvente(vertices, triangulos):
    """Envolvente convexa de la cabeza vista de perfil: lo que su imagen tiene que
    cubrir para que toda la malla tome color."""
    q = sorted({(round(float(x), 2), round(float(y), 2)) for x, y in vertices[np.unique(triangulos), :2]})
    cruz = lambda o, a, b: (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    medias = []
    for puntos in (q, q[::-1]):
        h = []
        for p in puntos:
            while len(h) >= 2 and cruz(h[-2], h[-1], p) <= 0:
                h.pop()
            h.append(p)
        medias.append(h[:-1])
    return medias[0] + medias[1]


def asset(vertices, triangulos, k=1.0, ox=0.0, oy=0.0, centro=None):
    """El asset `malla` del núcleo, con la cabeza a escala `k` y desplazada (como
    `Pluma`), en centésimas de pixel: así no depende de los últimos bits del ajuste.
    `centro`: de dónde se alejan sus caras, si es abierta (un cascarón)."""
    usados = np.unique(triangulos)
    nuevo = np.full(len(vertices), -1)
    nuevo[usados] = np.arange(len(usados))
    a = lambda V: np.round(np.asarray(V, float) * k + [ox, oy, 0.0], 2)
    salida = dict(vertices=a(vertices[usados]).tolist(), triangulos=nuevo[triangulos].tolist())
    if centro is not None:
        salida["centro"] = a(centro).tolist()
    return salida


# --- Vestir: cascarones sobre la cabeza --------------------------------------------
# Lo que va pegado a la cabeza (pelo, venda, una marca de un solo lado) es un cascarón:
# los triángulos de la cabeza en una región del perfil, separados de la piel por su
# grueso. Cada uno es su propia pieza `malla` cosida a la cabeza, con su dibujo de color.


def normales(V, T):
    """Normales por vértice, pesadas por área y hacia afuera."""
    f = np.cross(V[T[:, 1]] - V[T[:, 0]], V[T[:, 2]] - V[T[:, 0]])
    n = np.zeros_like(V)
    for j in range(3):
        np.add.at(n, T[:, j], f)
    if np.sum(f * (V[T].mean(1) - V[np.unique(T)].mean(0))) < 0:
        n = -n
    return n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)


def dentro(P, poligono):
    """Qué puntos (x, y) caen dentro del polígono (par-impar)."""
    x, y = P[:, 0], P[:, 1]
    q = np.array(poligono, float)
    a, b = q, np.roll(q, -1, axis=0)
    salida = np.zeros(len(P), bool)
    for (x0, y0), (x1, y1) in zip(a, b):
        cruza = (y0 > y) != (y1 > y)
        salida ^= cruza & (x < x0 + (y - y0) * (x1 - x0) / np.where(y1 == y0, 1e-12, y1 - y0))
    return salida


def casco(V, T, cuales, grueso, suavizado=8, alguno=False):
    """El cascarón sobre los triángulos con sus tres vértices en `cuales` (con
    `alguno`, con uno: tapa la orilla del de abajo), a `grueso`
    de la piel (un número o uno por vértice). El suavizado lo tiende sobre los huecos
    (la cuenca de los ojos bajo una venda) sin dejar que se meta a menos de la mitad
    del grueso. Devuelve (vértices, triángulos), con los que no usa sin tocar."""
    n = normales(V, T)
    g = np.broadcast_to(np.asarray(grueso, float), (len(V),))
    S = T[cuales[T].any(1) if alguno else cuales[T].all(1)]
    P = V + n * g[:, None]
    # Laplaciano sobre los vértices de adentro; la orilla se queda.
    aristas = np.r_[S[:, [0, 1]], S[:, [1, 2]], S[:, [2, 0]]]
    cuenta = np.zeros(len(V))
    np.add.at(cuenta, aristas.ravel(), 1)
    pares, veces = np.unique(np.sort(aristas, 1), axis=0, return_counts=True)
    orilla = np.zeros(len(V), bool)
    orilla[pares[veces == 1].ravel()] = True
    for _ in range(suavizado):
        suma = np.zeros_like(P)
        np.add.at(suma, aristas[:, 0], P[aristas[:, 1]])
        np.add.at(suma, aristas[:, 1], P[aristas[:, 0]])
        vecinos = np.zeros(len(V))
        np.add.at(vecinos, aristas[:, 0], 1)
        np.add.at(vecinos, aristas[:, 1], 1)
        mover = (vecinos > 0) & ~orilla
        P[mover] = 0.5 * P[mover] + 0.5 * suma[mover] / vecinos[mover, None]
        falta = np.maximum(0.0, 0.5 * g - np.sum((P - V) * n, 1))
        P += n * falta[:, None]
    return P, S


def a_la_linea(P, S, linea, alcance, desde=-math.inf, hasta=math.inf):
    """Lleva en vertical a la `linea` dibujada ([(x, y)], x creciente) los vértices de la
    orilla del cascarón que estén a menos de `alcance` de ella: la orilla deja de seguir
    a los triángulos de la malla en zigzag. Solo entre x = `desde` y `hasta`."""
    pares, veces = np.unique(np.sort(np.r_[S[:, [0, 1]], S[:, [1, 2]], S[:, [2, 0]]], 1), axis=0, return_counts=True)
    orilla = np.unique(pares[veces == 1])
    x, y = np.array(linea, float).T
    meta = np.interp(P[orilla, 0], x, y)
    cerca = (np.abs(P[orilla, 1] - meta) < alcance) & (P[orilla, 0] > desde) & (P[orilla, 0] < hasta)
    P = P.copy()
    P[orilla[cerca], 1] = meta[cerca]
    return P


def alisar(V, T, cuales):
    """Los vértices en `cuales` llevados a la membrana que tensan sus vecinos: el cráneo
    sin la oreja, para que una venda pase por detrás de ella."""
    libres = np.where(cuales & np.isin(np.arange(len(V)), T))[0]
    lugar = {int(k): i for i, k in enumerate(libres)}
    A, b = np.zeros((len(libres),) * 2), np.zeros((len(libres), 3))
    for u, v in np.unique(np.sort(np.r_[T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]], 1), axis=0):
        for p, q in ((int(u), int(v)), (int(v), int(u))):
            if p in lugar:
                A[lugar[p], lugar[p]] += 1
                if q in lugar:
                    A[lugar[p], lugar[q]] -= 1
                else:
                    b[lugar[p]] += V[q]
    salida = V.copy()
    salida[libres] = np.linalg.solve(A, b)
    return salida


def asentar(P, S, V, T, alto):
    """Pega la orilla del cascarón a la superficie (`V`, `T`), a `alto` de ella: si no,
    de canto se ve el hueco entre los dos."""
    w = np.random.default_rng(0).dirichlet((1, 1, 1), 40)
    n = normales(V, T)
    Q, N = (np.einsum("nk,tkd->tnd", w, X[T]).reshape(-1, 3) for X in (V, n))
    pares, veces = np.unique(np.sort(np.r_[S[:, [0, 1]], S[:, [1, 2]], S[:, [2, 0]]], 1), axis=0, return_counts=True)
    P = P.copy()
    for k in np.unique(pares[veces == 1]):
        # A su misma altura: la orilla no se sale de la línea dibujada.
        c = np.argmin(((Q - P[k]) ** 2 * [1, 9, 1]).sum(1))
        P[k, [0, 2]] = (Q[c] + N[c] / np.linalg.norm(N[c]) * alto)[[0, 2]]
    return P


def mecha(puntos, ancho, perfil, grueso=0.6, pasos=8, lados=10):
    """Un mechón con cuerpo a lo largo de `puntos` [(x, y, z)]: `ancho` en el plano del
    dibujo por `perfil(t)` (de 0 a 1, de la raíz a la punta) y `grueso` veces eso de
    fondo. Devuelve (vértices, triángulos), cerrado en las dos puntas."""
    P = np.array(puntos, float)
    lista = lambda a, b: suave([(float(x), float(y)) for x, y in zip(a, b)], pasos, cerrada=False)
    C = np.c_[np.array(lista(P[:, 0], P[:, 1])), np.array(lista(P[:, 2], P[:, 2]))[:, 0]]
    V, T, n = [], [], len(C)
    for i, c in enumerate(C):
        d = C[min(i + 1, n - 1)] - C[max(i - 1, 0)]
        d /= np.linalg.norm(d)
        lado = np.array([-d[1], d[0], 0.0])
        lado /= max(np.linalg.norm(lado), 1e-9)
        fondo = np.cross(d, lado)
        r = ancho / 2 * max(perfil(i / (n - 1)), 0.02)
        for j in range(lados):
            a = 2 * math.pi * j / lados
            V.append(c + r * math.cos(a) * lado + grueso * r * math.sin(a) * fondo)
    for i in range(n - 1):
        for j in range(lados):
            a, b = i * lados + j, i * lados + (j + 1) % lados
            T += [(a, a + lados, b), (b, a + lados, b + lados)]
    for i, orden in ((0, 1), (n - 1, -1)):  # las tapas
        T += [(i * lados, i * lados + j, i * lados + j + 1)[::orden] for j in range(1, lados - 1)]
    return np.array(V), np.array(T)


def juntar(formas):
    """Varias mallas (vértices, triángulos) en una."""
    V, T, n = [], [], 0
    for v, t in formas:
        V.append(v)
        T.append(t + n)
        n += len(v)
    return np.concatenate(V), np.concatenate(T)


def puntos(V, T):
    """Puntos dentro de cada triángulo, siempre los mismos."""
    w = np.random.default_rng(0).dirichlet((1, 1, 1), 40)
    return np.einsum("nk,tkd->tnd", w, V[T]).reshape(-1, 3)


def espalda(V, T, y, z, cerca=14):
    """Lo más atrás (x) de la superficie a la altura `y` y la profundidad `z`."""
    Q = puntos(V, T)
    return float(Q[(np.abs(Q[:, 1] - y) < cerca) & (np.abs(Q[:, 2] - z) < cerca), 0].min())


def adelante(V, T, cerca=14):
    """La función (y, z) → lo más adelante (x) de la superficie ahí."""
    Q = puntos(V, T)
    return lambda y, z: float(Q[(np.abs(Q[:, 1] - y) < cerca) & (np.abs(Q[:, 2] - z) < cerca), 0].max())


# El hueco del ojo en la malla: centro (x, y, |z|) y radio de la esfera que lo llena, medidos
# entre su fondo (x = 0.325) y el filo de los párpados (0.432).
OJO, RADIO_OJO = (0.378, -0.108, 0.112), 0.052


def ojos(V, lados=28):
    """Los dos globos en su cuenca de la cabeza ajustada `V`: la malla solo trae los
    párpados. Cada uno sigue a su hueco, con la transformación afín que mejor lleva los
    vértices que lo rodean a donde los dejó el ajuste. Devuelve ((vértices, triángulos),
    centro, radio), con el centro y el radio en el perfil, para pintar el iris."""
    M, _ = _malla()
    formas = []
    for lado in (1, -1):
        c = np.array(OJO) * [1, 1, lado]
        cerca = np.linalg.norm(M - c, axis=1) < 1.3 * RADIO_OJO
        A = np.linalg.lstsq(np.c_[M[cerca], np.ones(cerca.sum())], V[cerca], rcond=None)[0]
        perfil = [(c[1] - RADIO_OJO * math.cos(math.pi * i / 14), RADIO_OJO * max(math.sin(math.pi * i / 14), 0.01)) for i in range(15)]
        E, T = torno(perfil, c[0], c[2], lados)
        formas.append((np.c_[E, np.ones(len(E))] @ A, T))
    E = formas[0][0]
    return juntar(formas), tuple((E.min(0) + E.max(0))[:2] / 2), float(np.ptp(E[:, 1]) / 2)


def torno(perfil, centro, z, lados=12):
    """Un sólido de revolución alrededor del eje vertical que pasa por `centro` (x) a
    profundidad `z`: `perfil`, [(y, radio)] de arriba abajo, con radio 0 en las puntas.
    Devuelve (vértices, triángulos)."""
    V, T = [], []
    for y, r in perfil:
        for j in range(lados):
            a = 2 * math.pi * j / lados
            V.append((centro + r * math.cos(a), y, z + r * math.sin(a)))
    for i in range(len(perfil) - 1):
        for j in range(lados):
            a, b = i * lados + j, i * lados + (j + 1) % lados
            T += [(a, a + lados, b), (b, a + lados, b + lados)]
    return np.array(V, float), np.array(T)
