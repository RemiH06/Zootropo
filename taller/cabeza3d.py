"""Cabeza en 3D ajustada a un perfil dibujado: la de MakeHuman (`datos/cabeza.json`)
llevada al dibujo con un thin-plate spline en el plano de perfil.

Los hitos se buscan en la línea media de la malla (glabela, nasion, punta de la nariz,
subnasal, labios, boca, surco mentolabial y mentón, de arriba abajo) y por geometría
(coronilla, nuca, frente alta, centro de la oreja, base de la barbilla y ángulo de la
quijada). El dibujo dice dónde cae cada uno; entre los del frente se reparten puntos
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

DATOS = Path(__file__).with_name("datos") / "cabeza.json"
FRENTE = ("glabela", "nasion", "nariz", "subnasal", "labio_sup", "boca", "labio_inf", "surco", "menton")
OTROS = ("coronilla", "nuca", "frente_alta", "oreja", "base", "gonion")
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
    lado = M[np.abs(M[:, 2]) > 0.92 * np.abs(M[:, 2]).max()]
    otros = {
        "coronilla": M[np.argmin(M[:, 1]), :2],
        "nuca": med[np.argmin(np.where(np.abs(med[:, 1] - g[1]) < 0.03, med[:, 0], 9)), :2],
        "frente_alta": F[extremo(g[1] - 0.25, g[1] - 0.12, np.argmax)],
        "oreja": lado[:, :2].mean(0),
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


def asset(vertices, triangulos, k=1.0, ox=0.0, oy=0.0):
    """El asset `malla` del núcleo, con la cabeza a escala `k` y desplazada (como
    `Pluma`), en centésimas de pixel: así no depende de los últimos bits del ajuste."""
    usados = np.unique(triangulos)
    nuevo = np.full(len(vertices), -1)
    nuevo[usados] = np.arange(len(usados))
    V = vertices[usados] * k + [ox, oy, 0.0]
    return dict(vertices=[[round(float(c), 2) for c in v] for v in V], triangulos=nuevo[triangulos].tolist())
