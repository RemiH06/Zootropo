"""El brazo con su mano como una sola malla con huesos: el de MakeHuman (CC0), enderezado
y ajustado al dibujo.

El dibujo manda en lo que muestra: los largos y la silueta de perfil (`figura.BRAZO` y
`ANTEBRAZO`, adelante y atrás de cada hueso). La malla pone lo que no se ve: el fondo, el
codo, la muñeca y la mano. Se guarda en reposo anatómico, colgando derecho con la palma
hacia el cuerpo, así que los ángulos de sus huesos son los de `esqueleto.LIMITES`.
"""
import functools
import json
import math
from pathlib import Path

import numpy as np

from taller import musculos
from taller.actuacion import pista
from taller.esqueleto import angulos_de_la_mano, hueso, huesos_de_la_mano, limite
from taller.figura import ANTEBRAZO, BRAZO
from taller.manos import engrosar

DATOS = Path(__file__).with_name("datos") / "brazo-derecho.json"
AUXILIAR = 0.30  # el hueso auxiliar del codo reparte el giro a esta distancia (en húmeros) de cada lado: con 0.14 la punta salía en filos
CORTE = 0.25  # hasta aquí (del húmero) la malla sigue pegada al cuerpo: el hombro se cierra aparte
EN_MANO = np.array([[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]])  # (s, w, n) en columnas: abajo, adelante, afuera


def _base(y, x):
    """Matriz con `y` y la parte de `x` a 90° de él en sus dos primeras filas."""
    y = y / np.linalg.norm(y)
    x = x - y * (x @ y)
    x = x / np.linalg.norm(x)
    return np.array([x, y, np.cross(x, y)])


@functools.cache
def _derecho():
    """La malla enderezada, en largos de húmero: (vértices, vértices en los ejes de la
    mano, triángulos, huesos, pesos, largo del antebrazo)."""
    d = json.loads(DATOS.read_bytes())
    V, T = np.array(d["vertices"]), np.array(d["triangulos"])
    H = {k: dict(cabeza=np.array(b["cabeza"]), cola=np.array(b["cola"])) for k, b in d["huesos"].items()}
    P = {k: np.zeros(len(V)) for k in H}
    for k, l in d["pesos"].items():
        for v, w in l:
            P[k][v] = w
    total = sum(P.values())
    P = {k: w / total for k, w in P.items()}
    hombro, codo, muneca = (H[k]["cabeza"] for k in ("upperarm01.R", "lowerarm01.R", "wrist.R"))
    a, b = codo - hombro, muneca - codo
    L = np.linalg.norm(a)
    # Los ejes de la mano, como en `datos/makehuman.py`: s al nudillo medio, w al índice.
    s = H["finger3-1.R"]["cabeza"] - muneca
    mano = _base(s, H["finger2-1.R"]["cabeza"] - H["finger5-1.R"]["cabeza"])
    largo = (H["finger3-3.R"]["cola"] - muneca) @ mano[1]
    # Cada tramo se lleva a su lugar: el codo dobla hacia adelante y la palma ve al cuerpo.
    recto = [(("upperarm01.R", "upperarm02.R"), _base(a, b), hombro, 0.0),
             (("lowerarm01.R",), _base(b, -a), codo, 1.0),
             (("lowerarm02.R",), _base(b, mano[0]), codo, 1.0)]
    ya = {k for q in recto for k in q[0]}
    recto.append((tuple(k for k in H if k not in ya), mano, muneca, 1.0 + np.linalg.norm(b) / L))
    R = np.zeros_like(V)
    for huesos, M, centro, y in recto:
        w = sum(P[k] for k in huesos)
        R += w[:, None] * ((V - centro) @ M.T / L + [0.0, y, 0.0])
    en_mano = lambda p: ((p - muneca) @ mano.T / largo)[..., [1, 0, 2]]
    Hm = {k: dict(cabeza=en_mano(h["cabeza"]), cola=en_mano(h["cola"])) for k, h in H.items()}
    Vm = engrosar(en_mano(V), Hm, np.array(list(P.values())).argmax(0))
    T = _pedazo(T[R[T][:, :, 1].min(1) > CORTE], len(V))
    return R, Vm, T, Hm, P, np.linalg.norm(b) / L


def _pedazo(T, n):
    """De los pedazos sueltos que deja un corte, el más grande."""
    de = np.arange(n)
    while True:
        m = de[T].min(1)
        nuevo = de.copy()
        np.minimum.at(nuevo, T.ravel(), np.repeat(m, 3))
        if (nuevo == de).all():
            break
        de = nuevo
    return T[de[T[:, 0]] == np.bincount(de[T[:, 0]]).argmax()]


def _orilla(T):
    """La vuelta de vértices del borde abierto."""
    lados = {(a, b) for t in T for a, b in ((t[0], t[1]), (t[1], t[2]), (t[2], t[0]))}
    sigue = {a: b for a, b in lados if (b, a) not in lados}
    vuelta = [min(sigue)]
    while sigue[vuelta[-1]] != vuelta[0]:
        vuelta.append(sigue[vuelta[-1]])
    assert len(vuelta) == len(sigue), "el corte dejó más de una orilla"
    return vuelta


def _perfil(y, l1, l2):
    """(adelante, atrás) de la carne dibujada a la altura `y` bajo el hombro."""
    s = np.r_[[q[0] * l1 for q in BRAZO[:-1]], [l1 + q[0] * l2 for q in ANTEBRAZO]]
    return tuple(np.interp(y, s, np.r_[[q[k] * l1 for q in BRAZO[:-1]], [q[k] * l2 for q in ANTEBRAZO]]) for k in (1, 2))


def _anchos(V, T, ys):
    """De la x más chica a la más grande de la malla en cada altura."""
    lados = np.r_[T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]
    a, b = V[lados[:, 0]], V[lados[:, 1]]
    dy = np.where(a[:, 1] == b[:, 1], 1e-9, b[:, 1] - a[:, 1])
    salida = []
    for y in ys:
        t = (y - a[:, 1]) / dy
        m = (t >= 0) & (t <= 1)
        x = a[m, 0] + t[m] * (b[m, 0] - a[m, 0])
        salida.append((x.min(), x.max()))
    return np.array(salida).T


@functools.cache
def malla(l1, l2, mano, auxiliar=AUXILIAR):
    """(vértices, triángulos, huesos) de un brazo derecho con el hombro en el origen: `l1` y
    `l2`, los largos de húmero y antebrazo, y `mano`, el de la mano, en pixeles.
    `auxiliar`: la franja del codo en que lo reparte el hueso auxiliar (0, sin él)."""
    R, Vm, T, Hm, P, b = _derecho()
    # Lo largo, a los largos del dibujo; lo ancho, a su silueta; el fondo, en proporción.
    A = R * l1
    A[:, 1] = np.where(R[:, 1] < 1, R[:, 1] * l1, l1 + (R[:, 1] - 1) / b * l2)
    ys = np.linspace(CORTE * l1 + 12, l1 + 0.97 * l2, 60)
    x0, x1 = _anchos(A, T, ys)
    adelante, atras = _perfil(ys, l1, l2)
    cerca = lambda q: np.interp(A[:, 1], ys, q)
    k = (adelante + atras) / (x1 - x0)
    A[:, 0] = cerca(-atras) + (A[:, 0] - cerca(x0)) * cerca(k)
    A[:, 2] *= cerca(k)
    # De la muñeca en adelante, la mano tal cual es; en la muñeca se funden.
    M = np.array([0.0, l1 + l2, 0.0]) + Vm @ EN_MANO.T * mano
    t = np.clip((Vm[:, 0] + 0.12) / 0.2, 0, 1)
    t = np.where(R[:, 1] > 1 + 0.6 * b, t * t * (3 - 2 * t), 0.0)[:, None]
    V = A * (1 - t) + M * t
    # El hombro: del corte hacia arriba la carne dibujada, cerrada con media bola.
    vuelta = _orilla(T)
    f, a = _perfil(CORTE * l1, l1, l2)
    x, z = V[vuelta, 0], V[vuelta, 2].mean()
    radio0 = (f + a) / 2
    forma = np.c_[(x - (x.min() + x.max()) / 2) * 2 * radio0 / np.ptp(x), np.zeros(len(vuelta)), V[vuelta, 2] - z]
    V[vuelta] = forma + [(f - a) / 2, CORTE * l1, z]
    nuevos, tris, antes = [], [], vuelta
    def anillo(y, r, c):
        nonlocal antes
        ids = [len(V) + len(nuevos) + i for i in range(len(vuelta))]
        nuevos.extend(forma * [r / radio0, 0, r / radio0] + [c, y, z])
        n = len(vuelta)
        for i in range(n):  # al revés que la orilla: el lado de afuera sigue afuera
            j = (i + 1) % n
            tris.extend([[antes[j], antes[i], ids[i]], [antes[j], ids[i], ids[j]]])
        antes = ids
    for s in (0.19, 0.12, 0.06, 0.0):
        f, a = _perfil(s * l1, l1, l2)
        anillo(s * l1, (f + a) / 2, (f - a) / 2)
    r = BRAZO[0][1] * l1
    for g in (20, 40, 60, 78):
        anillo(-r * math.sin(math.radians(g)), r * math.cos(math.radians(g)), 0.0)
    punta = len(V) + len(nuevos)
    nuevos.append([0.0, -r, z])
    tris += [[antes[(i + 1) % len(antes)], antes[i], punta] for i in range(len(antes))]
    V, T = np.vstack([V, nuevos]), np.vstack([T, tris])
    # Solo lo que se usa, y los pesos de lo nuevo, al húmero.
    usados = np.unique(T)
    lugar = np.full(len(V), -1)
    lugar[usados] = np.arange(len(usados))
    W = {k: np.r_[w, np.zeros(len(nuevos))][usados] for k, w in P.items()}
    W["upperarm01.R"][usados >= len(R)] = 1.0
    # El codo: en vez de pasar de 0 a todo el giro entre dos huesos (la sección se pellizca
    # con cos(θ/2)), un auxiliar que dobla la mitad lleva el centro y cada vecino solo
    # difiere de él en θ/2. Fuera de la franja los pesos son los de siempre.
    del_brazo = ("upperarm01.R", "upperarm02.R", "lowerarm01.R", "lowerarm02.R")
    t = np.abs(V[usados][:, 1] - l1) / (max(auxiliar, 1e-9) * l1)
    m = np.clip(1 - t, 0, 1)
    m = m * m * (3 - 2 * m)
    codo = m * sum(W[k] for k in del_brazo)
    for k in del_brazo:
        W[k] = W[k] * (1 - m)
    peso = lambda *ks: [(i, w) for i, w in enumerate(sum(W[k] for k in ks))]
    muneca = np.array([0.0, l1 + l2, 0.0])
    huesos = [
        hueso("humero", None, (0, 0, 0), peso("upperarm01.R", "upperarm02.R"), flexion=((0, 0, -1), limite("hombro", "flexion")),
              abduccion=((1, 0, 0), limite("hombro", "abduccion")), torsion=((0, -1, 0), limite("hombro", "torsion"))),
        hueso("antebrazo", "humero", (0, l1, 0), peso("lowerarm01.R"), flexion=((0, 0, -1), limite("codo", "flexion"))),
        # El radio da la vuelta sobre el cúbito: la mitad de abajo del antebrazo va con la palma.
        hueso("radio", "antebrazo", (0, l1, 0), peso("lowerarm02.R"), torsion=((0, -1, 0), limite("antebrazo", "torsion"))),
        hueso("mano", "radio", muneca, peso("wrist.R", *(f"metacarpal{i}.R" for i in range(1, 5))), flexion=((-1, 0, 0), limite("muneca", "flexion")),
              abduccion=((0, 0, 1), limite("muneca", "abduccion"))),
        *huesos_de_la_mano(Hm, EN_MANO, lambda p: muneca + EN_MANO @ p * mano, lambda k: peso(k), "mano"),
        # Al final: quien cuenta los huesos de la mano desde el tercero no se entera.
        hueso("codo-medio", "humero", (0, l1, 0), list(enumerate(codo)), sigue=("antebrazo", 0.5), flexion=((0, 0, -1), None))]
    return V[usados], lugar[T], huesos


def asset(l1, l2, mano, hombro, izquierdo=False, auxiliar=AUXILIAR, carne=True):
    """El asset `malla` del núcleo con el hombro en `hombro`. El izquierdo es el espejo:
    lo que está adelante sigue adelante y el fondo se voltea."""
    V, T, huesos = malla(l1, l2, mano, auxiliar)
    lado = np.array([1.0, 1.0, -1.0 if izquierdo else 1.0])
    pon = lambda p: (np.asarray(p) * lado + [hombro[0], hombro[1], 0.0]).round(2).tolist()
    giro = lambda g: dict(g, eje=[x * y or 0.0 for x, y in zip(g["eje"], (-1, -1, 1) if izquierdo else (1, 1, 1))])
    cuerpos = musculos.asset(V, l1, l2) if carne else []
    for m in cuerpos:  # el espejo voltea z; lo radial no lleva el hombro
        for e in ("origen", "insercion", "via"):
            if e in m:
                m[e]["punto"] = pon(m[e]["punto"])
        m["huella"] = [[i, w, (np.asarray(r) * lado).round(2).tolist()] for i, w, r in m["huella"]]
    return dict(vertices=pon(V), triangulos=T.tolist(),
                huesos=[{k: giro(v) if k in ("flexion", "abduccion", "torsion") else pon(v) if k == "cabeza" else v for k, v in h.items()} for h in huesos],
                musculos=cuerpos)


def alcanzar(hombro, codo, muneca, mano):
    """Los ángulos de un brazo derecho con sus articulaciones en esos puntos (x, y, z) y la
    `mano` apuntando a (es, ew, en), los ejes de una `manos.Vista`: {(hueso, giro):
    grados}."""
    g = math.degrees
    a, b = (np.subtract(q, p) for p, q in ((hombro, codo), (codo, muneca)))
    a, b = a / np.linalg.norm(a), b / np.linalg.norm(b)
    dobla = math.acos(float(np.clip(a @ b, -1, 1)))
    x = (b - math.cos(dobla) * a) / math.sin(dobla)
    H = np.array([x, a, np.cross(x, a)]).T
    # H = abducción (x) · flexión (-z) · torsión (-y)
    flexion, abduccion = math.asin(a[0]), math.atan2(a[2], a[1])
    # La torsión se lee en la fila de x: Rx no la toca.
    torsion = math.atan2(-H[0, 2], H[0, 0])
    F = H @ np.array([[math.cos(dobla), math.sin(dobla), 0], [-math.sin(dobla), math.cos(dobla), 0], [0, 0, 1]])
    es, ew, en = (np.array(q) for q in mano)
    Q = F.T @ np.array([ew, es, en]).T
    # Q = torsión (-y) · desviación (z) · flexión (-x)
    return {("humero", "flexion"): g(flexion), ("humero", "abduccion"): g(abduccion), ("humero", "torsion"): g(torsion),
            ("antebrazo", "flexion"): g(dobla), ("radio", "torsion"): g(math.atan2(Q[2, 0], Q[0, 0])),
            ("mano", "abduccion"): g(math.asin(Q[1, 0])), ("mano", "flexion"): g(math.atan2(Q[1, 2], Q[1, 1]))}


def pose(pieza, angulos):
    """Pistas quietas para una pose: {(hueso, giro): grados}."""
    return [dict(pista(g, (0, round(v, 3)), pieza=pieza, curva="lineal"), hueso=h) for (h, g), v in angulos.items()]


def pose_de_la_mano(nombre):
    from taller import manos
    return angulos_de_la_mano(**getattr(manos, nombre))


def _mundo(asset_, angulos):
    """La transformación de cada hueso (R, t) en una pose, con el auxiliar que sigue a otro."""
    from taller.esqueleto import rotacion
    mundo = {}
    for h in asset_["huesos"]:
        r, c = np.eye(3), np.array(h["cabeza"], float)
        sigue = h.get("sigue")
        for g in ("abduccion", "flexion", "torsion"):
            if g in h:
                a = angulos.get((h["id"], g), 0.0)
                if sigue and g == "flexion":
                    a = sigue["fraccion"] * angulos.get((sigue["hueso"], "flexion"), 0.0)
                r = r @ rotacion(h[g]["eje"], a)
        R, t = mundo.get(h.get("padre"), (np.eye(3), np.zeros(3)))
        mundo[h["id"]] = R @ r, R @ (c - r @ c) + t
    return mundo


def largos(asset_, angulos, mundo=None):
    """{músculo: ρ}, su largo en la pose entre su largo en reposo."""
    mundo = mundo or _mundo(asset_, angulos)
    llevado = lambda hueso, p: mundo[hueso][0] @ p + mundo[hueso][1] if hueso else p
    salida = {}
    for m in asset_.get("musculos", []):
        if "por_angulo" in m:
            continue
        puntos = [m[k] for k in ("origen", "via", "insercion") if k in m]
        camino = lambda f: sum(np.linalg.norm(f(a) - f(b)) for a, b in zip(puntos, puntos[1:]))
        salida[m["id"]] = camino(lambda e: llevado(e.get("hueso"), np.array(e["punto"], float))) / camino(lambda e: np.array(e["punto"], float))
    return salida


def posada(asset_, angulos):
    """Los vértices del asset en una pose, con las mismas cuentas que el núcleo: los huesos
    (con el auxiliar que sigue a otro), la carne que cambia en el reposo y la piel."""
    V = np.array(asset_["vertices"], float)
    mundo = _mundo(asset_, angulos)
    base = V.copy()
    for m in asset_.get("musculos", []):
        if "por_angulo" in m:
            a = m["por_angulo"]
            d = musculos.por_flexion(dict(angulo=(a["hueso"], a["desde"], a["hasta"]), tope=m["tope"]), angulos.get((a["hueso"], "flexion"), 0.0))
        else:
            d = musculos.cambio(largos(dict(asset_, musculos=[m]), angulos, mundo)[m["id"]], m["vientre"], m["tope"])
        if d:
            for i, w, r in m["huella"]:
                base[i] += w * d * np.array(r)
    # Como el núcleo: lo que pesa más de 1 en un vértice se normaliza.
    suma = np.zeros(len(V))
    for h in asset_["huesos"]:
        for i, w in h["pesos"]:
            suma[int(i)] += w
    suma = np.maximum(suma, 1.0)
    salida, resto = np.zeros_like(V), np.ones(len(V))
    for h in asset_["huesos"]:
        R, t = mundo[h["id"]]
        if h["pesos"]:
            i, w = np.array(h["pesos"]).T
            i = i.astype(int)
            w = w / suma[i]
            np.add.at(salida, i, w[:, None] * (base[i] @ R.T + t))
            np.add.at(resto, i, -w)
    return salida + np.maximum(resto, 0.0)[:, None] * base
