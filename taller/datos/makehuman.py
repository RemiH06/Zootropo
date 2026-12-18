"""Saca la mano derecha de la malla base de MakeHuman (CC0) a `mano-derecha.json`.

    python -m taller.datos.makehuman <carpeta>

`<carpeta>` tiene `base.obj`, `default.mhskel` y `default_weights.mhw`, de
`makehuman/data/3dobjs` y `makehuman/data/rigs` en github.com/makehumancommunity/makehuman
(licencia de los assets: CC0 1.0). Se guarda solo lo que pinta la mano: los vértices
de las caras que pesan más de 0.2 en sus huesos, en los ejes de la mano (s de la
muñeca al nudillo medio, w del meñique al índice, n = s × w hacia el dorso) y con el
largo de la mano, de la muñeca a la punta del medio, como unidad.
"""
import json
import sys
from pathlib import Path

import numpy as np

SALIDA = Path(__file__).with_name("mano-derecha.json")
HUESOS = ["wrist.R"] + [f"metacarpal{i}.R" for i in range(1, 5)] + [f"finger{i}-{j}.R" for i in range(1, 6) for j in range(1, 4)]


def sacar(carpeta):
    vs, caras, grupo = [], [], None
    for linea in open(carpeta / "base.obj", encoding="utf-8"):
        if linea.startswith("v "):
            vs.append([float(x) for x in linea.split()[1:4]])
        elif linea.startswith("g "):
            grupo = linea.split()[1]
        elif linea.startswith("f ") and grupo == "body":
            caras.append([int(t.split("/")[0]) - 1 for t in linea.split()[1:]])
    V = np.array(vs)
    esqueleto = json.loads((carpeta / "default.mhskel").read_text(encoding="utf-8"))
    junta = {k: V[v].mean(0) for k, v in esqueleto["joints"].items()}
    huesos = {k: esqueleto["bones"][k] for k in HUESOS}
    pesos = json.loads((carpeta / "default_weights.mhw").read_text(encoding="utf-8"))["weights"]

    def punto(k, cual):
        return junta[huesos[k][cual]]
    m = punto("wrist.R", "head")
    s = punto("finger3-1.R", "head") - m
    s /= np.linalg.norm(s)
    w = punto("finger2-1.R", "head") - punto("finger5-1.R", "head")
    w -= s * (w @ s)
    w /= np.linalg.norm(w)
    n = np.cross(s, w)
    largo = (punto("finger3-3.R", "tail") - m) @ s
    local = lambda p: [round(float(x), 5) for x in (np.array([s, w, n]) @ (p - m)) / largo]

    peso = np.zeros(len(V))
    for k in HUESOS:
        for v, x in pesos[k]:
            peso[v] += x
    tris = [t for f in caras if peso[f].min() > 0.2 for t in ([f[0], f[1], f[2]], [f[0], f[2], f[3]])]
    usados = sorted({v for t in tris for v in t})
    nuevo = {v: i for i, v in enumerate(usados)}
    return dict(
        fuente="MakeHuman, malla base y esqueleto por defecto (CC0 1.0), mano derecha",
        vertices=[local(V[v]) for v in usados],
        triangulos=[[nuevo[v] for v in t] for t in tris],
        huesos={k: dict(padre=huesos[k]["parent"] if huesos[k]["parent"] in HUESOS else None,
                        cabeza=local(punto(k, "head")), cola=local(punto(k, "tail"))) for k in HUESOS},
        pesos={k: [[nuevo[v], round(x, 4)] for v, x in pesos[k] if v in nuevo] for k in HUESOS},
    )


if __name__ == "__main__":
    datos = sacar(Path(sys.argv[1]))
    SALIDA.write_bytes(json.dumps(datos, ensure_ascii=False, separators=(",", ":")).encode("utf-8"))
    print(f"{SALIDA.name}: {len(datos['vertices'])} vértices, {len(datos['triangulos'])} triángulos")
