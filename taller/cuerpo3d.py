"""Volúmenes para armar y vestir un cuerpo en malla, con ancho de verdad: de frente no se
vuelve una lámina, como lo dibujado de perfil en un solo plano.

Todo es (vértices, triángulos) en las medidas del dibujo (x adelante, y abajo, z hacia
quien mira, que es la derecha del personaje) y sólido cerrado, con las caras hacia el mismo
lado (volumen positivo): el núcleo no pinta la cara de atrás de un triángulo. `cabeza3d.asset` lo vuelve pieza.
"""
import math

import numpy as np

from taller.cabeza3d import juntar, mecha
from taller.lienzo import suave


def entre(nudos, pasos=6):
    """Una curva suave (Catmull-Rom) por `nudos` de cualquier dimensión: (n, d)."""
    N = np.array(nudos, float)
    return np.stack([[p[0] for p in suave([(float(v), 0.0) for v in N[:, k]], pasos, cerrada=False)] for k in range(N.shape[1])], 1)


def vuelta(theta, cuadra=2.4):
    """(cos, sen) de un corte del cuerpo: una elipse con `cuadra` 2, más cuadrada con más."""
    r = lambda v: np.sign(v) * np.abs(v) ** (2 / cuadra)
    return r(np.cos(theta)), r(np.sin(theta))


def cortes(nudos, lados=48, cuadra=2.4, z=0.0, pasos=6, pliegue=None):
    """Anillos horizontales de arriba abajo: `nudos` [(y, delante, atrás, medio ancho)], con
    delante y atrás en x. `pliegue`(y, ángulo) saca o mete el radio, en pixeles; el ángulo
    0 mira al frente y π/2 a la derecha del personaje."""
    y, delante, atras, ancho = entre(nudos, pasos).T[:, :, None]
    theta = np.linspace(0, 2 * math.pi, lados, endpoint=False)[None]
    c, s = vuelta(theta, cuadra)
    rx = (delante - atras) / 2
    mas = pliegue(y, theta) if pliegue else 0.0
    return np.stack([(delante + atras) / 2 + (rx + mas) * c, np.broadcast_to(y, (len(y), lados)), z + (ancho + mas) * s], -1)


def repartir(puntos, n):
    """`n` puntos parejos a lo largo de una línea (m, d), con las rectas entre los suyos."""
    P = np.asarray(puntos, float)
    s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(P[:, :3], axis=0), axis=1))]
    return np.stack([np.interp(np.linspace(0, s[-1], n), s, P[:, k]) for k in range(P.shape[1])], 1)


def _cuadros(m, n):
    i, j = np.meshgrid(np.arange(m - 1), np.arange(n), indexing="ij")
    a, b = (i * n + j).ravel(), (i * n + (j + 1) % n).ravel()
    return np.r_[np.c_[a, a + n, b], np.c_[b, a + n, b + n]]


def tubo(anillos):
    """Un sólido por anillos (m, n, 3), cerrado en las dos puntas."""
    A = np.asarray(anillos, float)
    m, n, _ = A.shape
    a, b, fin = np.arange(n), (np.arange(n) + 1) % n, (m - 1) * n
    T = np.r_[_cuadros(m, n), np.c_[np.full(n, m * n), a, b], np.c_[np.full(n, m * n + 1), fin + b, fin + a]]
    return np.r_[A.reshape(-1, 3), [A[0].mean(0), A[-1].mean(0)]], T


def pared(afuera, adentro):
    """Una tela con grueso entre dos rejillas (m, k, 3), abierta de lado a lado (un faldón)."""
    A, B = np.asarray(afuera, float), np.asarray(adentro, float)
    m, k, _ = A.shape
    n = 2 * k
    j = np.arange(k - 1)
    tapa = np.r_[np.c_[j, j + 1, n - 2 - j], np.c_[j, n - 2 - j, n - 1 - j]]
    return np.concatenate([A, B[:, ::-1]], 1).reshape(-1, 3), np.r_[_cuadros(m, n), tapa, tapa[:, ::-1] + (m - 1) * n]


def cordon(camino, radios, lados=14, arriba=(0.0, 1.0, 0.0), aplana=1.0):
    """Un tubo a lo largo de `camino` (n, 3). `radios`: uno o uno por punto; `arriba`: una
    dirección o una por punto; `aplana`: cuánto mide hacia ella contra lo que mide de lado
    (una correa: chica, con `arriba` saliendo del cuerpo)."""
    C = np.asarray(camino, float)
    d = np.gradient(C, axis=0)
    d /= np.linalg.norm(d, axis=1)[:, None]
    lado = np.cross(np.asarray(arriba, float), d)
    lado /= np.linalg.norm(lado, axis=1)[:, None]
    alto = np.cross(d, lado)
    r = np.broadcast_to(np.asarray(radios, float), (len(C),))[:, None, None]
    a = np.linspace(0, 2 * math.pi, lados, endpoint=False)[None, :, None]
    return tubo(C[:, None] + r * (np.cos(a) * lado[:, None] + aplana * np.sin(-a) * alto[:, None]))


def caja(centro, ejes, medio):
    """Una caja con sus filos: cada cara trae sus vértices. `ejes`: tres direcciones, filas
    de una base derecha; `medio`: la mitad de lo que mide en cada una."""
    E, c, h = np.asarray(ejes, float), np.asarray(centro, float), np.asarray(medio, float)
    V, T = [], []
    for k in range(3):
        for s in (1, -1):
            u, v = E[(k + 1) % 3] * h[(k + 1) % 3], E[(k + 2) % 3] * h[(k + 2) % 3] * s
            p, n = c + s * E[k] * h[k], len(V)
            V += [p - u - v, p + u - v, p + u + v, p - u + v]
            T += [(n, n + 1, n + 2), (n, n + 2, n + 3)]
    return np.array(V), np.array(T)


def bola(centro, radio, lados=12, pasos=7):
    """Una esfera, o un elipsoide si `radio` son tres (x, y, z)."""
    rx, ry, rz = np.broadcast_to(np.asarray(radio, float), 3)
    a, f = np.linspace(0, 2 * math.pi, lados, endpoint=False), np.linspace(0.12, math.pi - 0.12, pasos)[:, None]
    forma = np.stack([rx * np.sin(f) * np.cos(a), np.broadcast_to(-ry * np.cos(f), (pasos, lados)), rz * np.sin(f) * np.sin(a)], -1)
    return tubo(np.asarray(centro, float) + forma)


def hueso_largo(a, b, radio, cabeza, pie, lados=12):
    """Un hueso de `a` a `b`: la caña de `radio` y las puntas abultadas a `cabeza` y `pie`."""
    s = np.array([-0.02, 0.0, 0.05, 0.12, 0.25, 0.5, 0.75, 0.88, 0.95, 1.0, 1.02])
    r = [cabeza * 0.5, cabeza * 0.92, cabeza, radio * 1.35, radio, radio * 0.92, radio, radio * 1.35, pie, pie * 0.92, pie * 0.5]
    a, b = np.asarray(a, float), np.asarray(b, float)
    d = b - a
    return cordon(a + s[:, None] * d, r, lados, (0.0, 0.0, 1.0) if abs(d[2]) < 0.9 * np.linalg.norm(d) else (0.0, 1.0, 0.0))


def placa(contorno, grueso):
    """Un hueso plano: el `contorno` (n, 3), visto desde su centro, con `grueso`."""
    C = np.asarray(contorno, float)
    c, n = C.mean(0), len(C)
    normal = np.linalg.svd(C - c)[2][2] * grueso / 2
    j, k = np.arange(n), (np.arange(n) + 1) % n
    V = np.r_[C + normal, C - normal, [c + normal * 1.6, c - normal * 1.6]]
    T = np.r_[np.c_[np.full(n, 2 * n), j, k], np.c_[np.full(n, 2 * n + 1), k + n, j + n], np.c_[j, j + n, k], np.c_[k, j + n, k + n]]
    return positiva(V, T)


def positiva(V, T):
    """El mismo sólido con las caras hacia afuera (volumen positivo)."""
    a, b, c = (V - V.mean(0))[T].transpose(1, 0, 2)
    return V, T if np.einsum("ij,ij->i", a, np.cross(b, c)).sum() > 0 else T[:, ::-1]


def peluche(puntos, afuera, largo, ancho, azar, cae=0.9, sale=0.55):
    """Piel con pelo: un mechón corto en cada punto, que sale hacia `afuera` y cae. Da la
    lista de `cabeza3d.mecha` (puntos, ancho, grueso)."""
    salida = []
    for p, n in zip(np.asarray(puntos, float), np.asarray(afuera, float)):
        n = n / np.linalg.norm(n)
        l = largo * azar.uniform(0.75, 1.25)
        chueco = np.array([azar.uniform(-0.2, 0.2) * l, 0.0, azar.uniform(-0.2, 0.2) * l])
        abajo = np.array([0.0, l, 0.0])
        q = (p - n * ancho * 0.5, p + n * l * sale * 0.8 + abajo * cae * 0.35, p + n * l * sale + abajo * cae + chueco)
        salida.append(([tuple(v) for v in q], ancho * azar.uniform(0.85, 1.2), 0.8))
    return salida


def pelaje(lista, perfil, pasos=3, lados=5):
    """Los mechones de `peluche` en una sola malla. `mecha` da las caras al revés que lo de
    aquí: se voltean, para poder juntarla con lo demás en una pieza."""
    V, T = juntar([mecha(q, ancho, perfil, grueso, pasos, lados) for q, ancho, grueso in lista])
    return V, T[:, ::-1]


def encima(V, T, x, y, lado=1):
    """La z de la superficie en (x, y), la que más sale hacia `lado` (1: hacia quien mira), o
    `None` si ahí no hay."""
    P = V[T][:, :, :2]
    a, b, c = P[:, 0], P[:, 1], P[:, 2]
    det = (b[:, 1] - c[:, 1]) * (a[:, 0] - c[:, 0]) + (c[:, 0] - b[:, 0]) * (a[:, 1] - c[:, 1])
    with np.errstate(divide="ignore", invalid="ignore"):  # los triángulos de canto no cuentan
        u = ((b[:, 1] - c[:, 1]) * (x - c[:, 0]) + (c[:, 0] - b[:, 0]) * (y - c[:, 1])) / det
        v = ((c[:, 1] - a[:, 1]) * (x - c[:, 0]) + (a[:, 0] - c[:, 0]) * (y - c[:, 1])) / det
        cae = (u >= -1e-9) & (v >= -1e-9) & (u + v <= 1 + 1e-9)
    u, v, z = u[cae], v[cae], V[T][cae][:, :, 2]
    return float(lado * (lado * (u * z[:, 0] + v * z[:, 1] + (1 - u - v) * z[:, 2])).max()) if cae.any() else None
