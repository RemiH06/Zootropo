"""Kushim de cerca: la cabeza con todos sus mechones, la capucha y los hombros, dibujados
`ESCALA` veces más grandes que en `kushim_cuerpo`, donde la cara mide 150 pixeles y no aguanta
un corte cercano. Se mueve con las mismas pistas del cuerpo entero (`del_cuerpo`), así que un
corte de lejos a cerca cae en la misma pose.
"""
import functools
import random

import numpy as np

from taller import cabeza3d
from taller.actuacion import pista
from taller.cuerpo3d import cortes, tubo
from taller.esqueleto import limitar, rotacion
from taller.figura import CINTURA, DIBUJO, HOMBRO
from taller.lienzo import Motivo, Pluma
from taller.personajes import kushim, kushim_capucha
from taller.personajes.kushim import PIEL
from taller.personajes.kushim_cuerpo import CABEZA, CUELLO, MANGA, PARKA, PELO_PARKA, TORSO, _pliegue_torso, brazo, cierre, franja

ESCALA = 3.5


def agranda(a, k=ESCALA):
    """Un asset `malla` a otra escala, con sus huesos y contactos."""
    por = lambda p: (np.array(p) * k).round(2).tolist()
    return {**a, "vertices": por(a["vertices"]), "huesos": [dict(h, cabeza=por(h["cabeza"])) for h in a.get("huesos", [])],
            **({"contactos": [dict(c, punto=por(c["punto"]), radio=round(c["radio"] * k, 2)) for c in a["contactos"]]} if a.get("contactos") else {})}


def busto(duracion, actua=()):
    """De los codos hacia arriba, con la capucha puesta. `actua`: pistas ya pasadas por
    `del_cuerpo`."""
    m, azar = Motivo(round(2100 * ESCALA), round(1000 * ESCALA), duracion), random.Random(17)
    en = lambda p: [round(v * ESCALA, 2) for v in p]

    def pon(nombre, forma, color, **ajustes):
        a = forma if isinstance(forma, dict) else cabeza3d.asset(*forma, ESCALA)
        return franja(Pluma(m.pieza(nombre, malla=a, justa=True, **ajustes)), a, color)

    pon("torso", tubo(cortes(TORSO, 72, 2.4, pasos=9, pliegue=_pliegue_torso)), PARKA, pivote=en(CINTURA))
    pon("cuello", tubo(cortes([(650, 1034, 962, 27), (700, 1034, 958, 30), (738, 1040, 950, 42)], 40, 2.0)), PIEL, padre="torso", piel=True, pivote=en(CUELLO))
    k, ox, oy = (v * ESCALA for v in CABEZA)
    kushim.cabeza(m, k, ox, oy, "cuello", en(CUELLO), cola=False)
    for nombre, a, color in zip(kushim_capucha.PIEZAS, kushim_capucha.mallas(CUELLO, azar), (PARKA, PELO_PARKA, PELO_PARKA)):
        pon(nombre.replace("-", " "), agranda(a), color, padre="torso")
    cierre(functools.partial(pon))
    for nombre, lado in (("lejano", -1), ("cercano", 1)):
        pon(f"brazo {nombre}", agranda(brazo(lado)), PARKA, padre="torso", pivote=en(HOMBRO))
    m.pistas += [p for p in actua if p.get("pieza") in m.piezas]
    m.pistas += kushim_capucha.sigue(m.pistas)
    return limitar(m)


def del_cuerpo(pistas, duracion, fps):
    """Las pistas de `kushim_cuerpo` para el busto: lo que la cadera le hacía al torso se
    junta en el torso, que aquí no cuelga de nadie, y lo demás pasa igual."""
    de = {(p["parametro"], p["pieza"]): ([k["t"] for k in p["keyframes"]], [k["valor"] for k in p["keyframes"]]) for p in pistas if "hueso" not in p}
    v = lambda parametro, pieza, t: float(np.interp(t, *de[parametro, pieza])) if (parametro, pieza) in de else 0.0
    c, cintura, claves = np.array(DIBUJO.cadera, float), np.array(CINTURA, float), {"rotacion": [], "mueve_x": [], "mueve_y": []}
    for i in range(round(duracion * fps) + 1):
        t = i / fps
        g = v("rotacion", "cadera", t)
        d = c + rotacion((0, 0, 1), g)[:2, :2] @ (cintura - c) + [v("mueve_x", "cadera", t), v("mueve_y", "cadera", t)] - cintura
        for q, x in zip(claves, (g + v("rotacion", "torso", t), d[0] * ESCALA, d[1] * ESCALA)):
            claves[q].append((t, round(float(x), 3)))
    return [pista(q, *ks, pieza="torso", curva="lineal") for q, ks in claves.items()] + [p for p in pistas if p.get("pieza") not in ("cadera", "torso", *kushim_capucha.PIEZAS)]
