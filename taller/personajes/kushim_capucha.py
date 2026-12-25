"""La capucha puesta de Kushim: la tela en arcos con bisagra a los lados del cuello, como un
quitasol, del que rodea la cara al de la nuca; adentro el forro de piel, oscuro, que enmarca
la cara, y el pelo asomado en la orilla.

Cuelga del torso y lleva dos huesos con los pivotes del cuello y la cabeza: `sigue` les copia
las pistas de esas dos piezas, así que voltea con la cara y la tela se tuerce sobre los hombros.
"""
import math

import numpy as np

from taller import cabeza3d, cuerpo3d
from taller.cuerpo3d import cordon, entre, pared, pelaje, peluche
from taller.esqueleto import _perfil, hueso
from taller.pincel import perfil_mechon

BISAGRA, ANCHO, CUADRA = np.array([1000.0, 724.0]), 80.0, 2.6
# La silueta de perfil, de la orilla (sobre la frente) a la nuca y a los hombros.
SILUETA = [(1064, 514), (1040, 497), (1006, 488), (966, 494), (928, 520), (906, 566), (902, 620), (904, 676), (902, 722), (910, 762)]
GRUESO, FORRO = 6.0, 3.0
# Entre qué alturas toma el giro de la cabeza y, más abajo, el del cuello.
CON_CABEZA, CON_CUELLO = (740, 640), (770, 715)
# Los de las piezas `cuello` y `cabeza`: primero `rotacion` y luego `giro`, como el núcleo.
EJES = {"rotacion": ("flexion", (0, 0, 1)), "giro": ("abduccion", (0, 1, 0))}
PIEZAS = ("capucha", "forro-capucha", "piel-capucha")


def _suave(y, desde, hasta):
    t = np.clip((y - desde) / (hasta - desde), 0, 1)
    return t * t * (3 - 2 * t)


def _con_huesos(V, T, pivote, quieta=0):
    """El asset con sus dos huesos; los últimos `quieta` vértices se quedan con el torso."""
    a = cabeza3d.asset(V, T)
    y = np.array(a["vertices"])[:, 1]
    cabeza = _suave(y, *CON_CABEZA)
    cuello = _suave(y, *CON_CUELLO) * (1 - cabeza)
    if quieta:
        cabeza[-quieta:] = cuello[-quieta:] = 0
    limites = _perfil()
    a["huesos"] = [hueso(n, padre, (*pivote, 0), enumerate(w), **{g: (eje, limites[n][p]) for p, (g, eje) in EJES.items()})
                   for n, padre, w in (("cuello", None, cuello), ("cabeza", "cuello", cabeza))]
    return a


def _rejilla(mete):
    """Los arcos, `mete` pixeles hacia adentro: (arco, a lo ancho, xyz)."""
    d = entre(SILUETA, 5) - BISAGRA
    r = np.linalg.norm(d, axis=1)[:, None]
    f = np.linspace(-math.pi / 2, math.pi / 2, 45)[None]
    c, s = cuerpo3d.vuelta(f, CUADRA)
    lejos = np.linspace(0, 1, len(d))[:, None]
    pliegue = 2.5 * np.sin(7 * f + 5 * lejos) * lejos + 2.0 * np.sin(26 * lejos) * lejos * np.abs(s)
    k = (r + pliegue - mete) / r * c
    return np.stack([BISAGRA[0] + d[:, :1] * k, BISAGRA[1] + d[:, 1:] * k, np.broadcast_to((ANCHO - mete) * s, k.shape)], -1)


def holgura(P):
    """Cuánto cabe cada punto: menos de 1, adentro de la tela; `nan`, delante de la orilla."""
    d, q = entre(SILUETA, 5) - BISAGRA, P[:, :2] - BISAGRA
    a = np.unwrap(np.arctan2(d[:, 1], d[:, 0]))
    b = np.arctan2(q[:, 1], q[:, 0])
    b = np.where(b > a[0] + math.pi / 2, b - 2 * math.pi, b)
    r = np.interp(-b, -a, np.linalg.norm(d, axis=1)) - GRUESO - FORRO
    cabe = ((np.linalg.norm(q, axis=1) / r) ** CUADRA + (np.abs(P[:, 2]) / (ANCHO - GRUESO - FORRO)) ** CUADRA) ** (1 / CUADRA)
    return np.where(b > a[0], np.nan, cabe)


def mallas(pivote, azar):
    """(tela, forro, piel), los tres assets, en el orden de `PIEZAS`."""
    fuera, medio, dentro = (_rejilla(m) for m in (0, GRUESO, GRUESO + FORRO))
    # El cuello de la parka cierra bajo la barba, de una bisagra a la otra.
    f = np.linspace(-math.pi / 2, math.pi / 2, 25)
    cierre = np.c_[1000 + 58 * np.cos(f), 716 + 12 * np.cos(f), ANCHO * np.sin(f)]
    rollo = cuerpo3d.positiva(*cordon(cierre, 11.0, 12, aplana=1.9))
    tela = cabeza3d.juntar([cuerpo3d.positiva(*pared(fuera, medio)), rollo])
    # El pelo: por la orilla sale hacia adelante y afuera; en el cierre, hacia afuera.
    orilla, hacia = (fuera[0] + medio[0]) / 2, fuera[0] - fuera[1]
    hacia /= np.maximum(np.linalg.norm(hacia, axis=1), 1e-9)[:, None]
    radial = orilla - [*BISAGRA, 0]
    hacia = hacia + 0.8 * radial / np.linalg.norm(radial, axis=1)[:, None]
    pelo = []
    for baja, n in ((0, 64), (5, 60)):
        q = cuerpo3d.repartir(np.c_[orilla - baja * hacia, hacia], n)
        pelo += peluche(q[:, :3], q[:, 3:], 22, 10, azar, cae=0.15, sale=0.7)
    arriba = pelaje(pelo, perfil_mechon)
    afuera = np.c_[np.cos(f), np.full(len(f), -0.3), np.sin(f)]
    pelo = []
    for baja in (-14, -4, 6):
        q = cuerpo3d.repartir(np.c_[cierre + afuera * 8 + [0, baja, 0], afuera], 34)
        pelo += peluche(q[:, :3], q[:, 3:], 25, 10, azar, cae=0.5)
    abajo = pelaje(pelo, perfil_mechon)
    return (_con_huesos(*tela, pivote, quieta=len(rollo[0])), _con_huesos(*cuerpo3d.positiva(*pared(medio, dentro)), pivote),
            _con_huesos(*cabeza3d.juntar([arriba, abajo]), pivote, quieta=len(abajo[0])))


def sigue(pistas):
    """Las pistas del cuello y la cabeza, copiadas a los huesos de la capucha."""
    return [{**p, "parametro": EJES[p["parametro"]][0], "pieza": q, "hueso": p["pieza"]}
            for p in pistas if p.get("pieza") in ("cuello", "cabeza") and p["parametro"] in EJES for q in PIEZAS]
