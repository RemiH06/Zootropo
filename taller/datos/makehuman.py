"""Saca la mano derecha, el brazo derecho y la cabeza de la malla base de MakeHuman (CC0)
a `mano-derecha.json`, `brazo-derecho.json` y `cabeza.json`.

    python -m taller.datos.makehuman <carpeta>

`<carpeta>` tiene `base.obj`, `default.mhskel` y `default_weights.mhw`, de
`makehuman/data/3dobjs` y `makehuman/data/rigs` en github.com/makehumancommunity/makehuman
(licencia de los assets: CC0 1.0). Se guarda solo lo que pinta la mano: los vértices
de las caras que pesan más de 0.2 en sus huesos, en los ejes de la mano (s de la
muñeca al nudillo medio, w del meñique al índice, n = s × w hacia el dorso) y con el
largo de la mano, de la muñeca a la punta del medio, como unidad.

De la cabeza, las caras que pesan algo (más de 0.02) en el hueso `head` o en los que
cuelgan de él (quijada, lengua, párpados, labios), sin ojos, dientes ni lengua, que
son otros grupos: el cuello lo corta quien la usa (`taller.cabeza3d`), por los hitos
del dibujo.

Del brazo, del hombro a la punta de los dedos, las caras que pesan más de la mitad en él,
en la pose de la malla (separado del cuerpo, con el codo doblado): lo endereza quien lo
usa (`taller.brazo3d`). Mismos ejes que la cabeza, pero z hacia su derecha.

La cabeza: ejes como un dibujo de perfil que ve a la derecha: x hacia adelante, y
hacia abajo, z hacia su izquierda; origen en la base del hueso `head`, y el alto de la
cabeza (de la coronilla a lo más bajo que pesa) como unidad.
"""
import json
import sys
from pathlib import Path

import numpy as np

SALIDA = Path(__file__).with_name("mano-derecha.json")
CABEZA = Path(__file__).with_name("cabeza.json")
BRAZO = Path(__file__).with_name("brazo-derecho.json")
HUESOS = ["wrist.R"] + [f"metacarpal{i}.R" for i in range(1, 5)] + [f"finger{i}-{j}.R" for i in range(1, 6) for j in range(1, 4)]


def _cargar(carpeta):
    """Vértices, caras del cuerpo (cuadros), esqueleto, junturas y pesos."""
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
    pesos = json.loads((carpeta / "default_weights.mhw").read_text(encoding="utf-8"))["weights"]
    return V, caras, esqueleto["bones"], junta, pesos


def _peso(V, pesos, huesos):
    peso = np.zeros(len(V))
    for k in huesos:
        for v, x in pesos.get(k, []):
            peso[v] += x
    return peso


def _triangulos(caras, elegida):
    return [t for f in caras if elegida(f) for t in ([f[0], f[1], f[2]], [f[0], f[2], f[3]])]


def sacar(carpeta):
    V, caras, todos, junta, pesos = _cargar(carpeta)
    huesos = {k: todos[k] for k in HUESOS}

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

    peso = _peso(V, pesos, HUESOS)
    tris = _triangulos(caras, lambda f: peso[f].min() > 0.2)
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


def sacar_brazo(carpeta):
    V, caras, todos, junta, pesos = _cargar(carpeta)
    huesos = ["upperarm01.R", "upperarm02.R", "lowerarm01.R", "lowerarm02.R"] + HUESOS
    peso = _peso(V, pesos, huesos)
    tris = _triangulos(caras, lambda f: peso[f].min() > 0.5)
    usados = sorted({v for t in tris for v in t})
    nuevo = {v: i for i, v in enumerate(usados)}
    # (x de MakeHuman, y, z) es (su izquierda, arriba, adelante).
    local = lambda p: [round(float(x), 5) for x in np.asarray(p)[[2, 1, 0]] * [1, -1, -1]]
    return dict(
        fuente="MakeHuman, malla base y esqueleto por defecto (CC0 1.0), brazo derecho",
        vertices=[local(V[v]) for v in usados],
        triangulos=[[nuevo[v] for v in t] for t in tris],
        huesos={k: dict(padre=todos[k]["parent"] if todos[k]["parent"] in huesos else None,
                        cabeza=local(junta[todos[k]["head"]]), cola=local(junta[todos[k]["tail"]])) for k in huesos},
        pesos={k: [[nuevo[v], round(x, 4)] for v, x in pesos[k] if v in nuevo] for k in huesos},
    )


def sacar_cabeza(carpeta):
    V, caras, todos, junta, pesos = _cargar(carpeta)
    hijos = {}
    for k, b in todos.items():
        hijos.setdefault(b["parent"], []).append(k)
    huesos, pila = [], ["head"]
    while pila:
        k = pila.pop()
        huesos.append(k)
        pila += hijos.get(k, [])
    peso = _peso(V, pesos, huesos)
    tris = _triangulos(caras, lambda f: peso[f].min() > 0.02)
    usados = sorted({v for t in tris for v in t})
    # (x de MakeHuman, y, z) es (su izquierda, arriba, adelante).
    L = (V[usados] - junta[todos["head"]["head"]])[:, [2, 1, 0]] * [1, -1, 1]
    L /= np.ptp(L[:, 1])
    nuevo = {v: i for i, v in enumerate(usados)}
    return dict(
        fuente="MakeHuman, malla base y esqueleto por defecto (CC0 1.0), cabeza",
        vertices=[[round(float(x), 5) for x in p] for p in L],
        triangulos=[[nuevo[v] for v in t] for t in tris],
    )


if __name__ == "__main__":
    for salida, datos in ((SALIDA, sacar(Path(sys.argv[1]))), (BRAZO, sacar_brazo(Path(sys.argv[1]))), (CABEZA, sacar_cabeza(Path(sys.argv[1])))):
        salida.write_bytes(json.dumps(datos, ensure_ascii=False, separators=(",", ":")).encode("utf-8"))
        print(f"{salida.name}: {len(datos['vertices'])} vértices, {len(datos['triangulos'])} triángulos")
