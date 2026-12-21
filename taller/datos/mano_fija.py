"""La mano de referencia de RF-A-06: la malla con huesos como la lee el núcleo y, por cada
pose, la silueta que pinta `manos.pintar`. La prueba `mano.rs` del núcleo la posa por su
cuenta y compara.

    python -m taller.datos.mano_fija   # reescribe la fija
"""
import json
from types import SimpleNamespace

import numpy as np

from taller import manos
from taller.esqueleto import angulos_de_la_mano, huesos_de_la_mano
from taller.lienzo import SS
from taller.proyecto import RAIZ

FIJA = RAIZ / "crates/zootropo-core/tests/fixtures/mano.json"
LADO = 720  # pixeles del cuadro; la malla va en ellos
POSES = ("SUELTA", "AGARRE")


def fija():
    # Casi de canto: cerrar los dedos cambia mucho la silueta.
    vista = manos.Vista((150.0, 450.0), 450.0, (1, -0.25), 55, (0, -1))
    V, T, H, P, _ = manos._malla()
    usados = np.unique(T)
    lugar = np.full(len(V), -1)
    lugar[usados] = np.arange(len(usados))
    pon = lambda p: [round(x, 2) for x in vista(p)]
    pesos = lambda k: [(lugar[v], w) for v, w in zip(*P[k]) if lugar[v] >= 0]
    huesos = huesos_de_la_mano(H, np.array([vista.es, vista.ew, vista.en]).T, vista, pesos)
    malla = dict(vertices=[pon(V[i]) for i in usados], triangulos=lugar[T].tolist(), huesos=huesos)
    capa = SimpleNamespace(pixeles=lambda: (None, 1 / SS, 0.0, 0.0))  # un pixel de la capa por pixel del cuadro
    poses = {}
    for nombre in POSES:
        pose = getattr(manos, nombre)
        _, ids, (x0, y0) = manos.pintar(capa, vista, manos.posar(**pose), T, "#c08060", "#805040", "#f0c0a0")
        ys, xs = np.nonzero(ids >= 0)
        filas = []  # [y, x, largo] de cada tramo lleno
        for y in np.unique(ys):
            x = np.sort(xs[ys == y])
            for tramo in np.split(x, np.nonzero(np.diff(x) > 1)[0] + 1):
                filas.append([int(y) + y0, int(tramo[0]) + x0, len(tramo)])
        angulos = [[h, g, round(v, 3)] for (h, g), v in angulos_de_la_mano(**pose).items()]
        poses[nombre] = dict(angulos=angulos, silueta=filas)
    return json.dumps(dict(lado=LADO, malla=malla, poses=poses), separators=(",", ":")) + "\n"


if __name__ == "__main__":
    FIJA.write_text(fija(), encoding="utf-8", newline="\n")
