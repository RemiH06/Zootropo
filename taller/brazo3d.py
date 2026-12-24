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
# El contacto del codo (A5): la carne del brazo y la del antebrazo que se juntan al doblar.
# `franja`: hasta dónde, en húmeros de cada lado del codo, hay carne que puede chocar
# (a 150° la cara del antebrazo cruza la bisectriz hasta unos 3.7 radios del codo);
# `ensancha`: cuánto de lo hundido sale de lado; `suaviza`: vueltas de reparto a la orilla.
CONTACTO = dict(franja=0.75, ensancha=1.0, suaviza=20)
# La piel sobre el olécranon (A5): va pegada al cúbito, así que gira con el antebrazo
# entero; el auxiliar la lleva solo en la transición hacia el tríceps. En húmeros desde el
# codo: `auxiliar` (de dónde a dónde pasa del húmero al auxiliar) y `cubito` (del auxiliar
# al antebrazo); `atras`: qué tan atrás empieza y acaba, en fracción del grueso de atrás.
OLECRANON = dict(auxiliar=(-0.18, -0.10), cubito=(-0.10, -0.03), atras=(0.3, 0.8))
AUXILIAR = 0.30  # el hueso auxiliar del codo reparte el giro a esta distancia (en húmeros) de cada lado: con 0.14 la punta salía en filos
CORTE = 0.25  # hasta aquí (del húmero) la malla sigue pegada al cuerpo: el hombro se cierra aparte
EN_MANO = np.array([[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]])  # (s, w, n) en columnas: abajo, adelante, afuera
# El omóplato: el brazo no sube solo en el hombro. De Ludewig y otros, JBJS 2009,
# 91(2):378 (12 personas, sensores en clavijas al hueso): de lo que sube el brazo respecto
# al tronco, el omóplato gira hacia arriba 1 / (1 + r), con r (el ritmo escapulohumeral) 2.4
# en flexión y 2.1 en abducción. Mientras gira sus 39° (promedio de los tres planos, de
# reposo a lo más alto) la clavícula sube de 11° a 17° y se retrae de 23° a 39°: lleva el
# hombro arriba y atrás. Hacia atrás (extensión) el paper no mide: el omóplato no se mueve.
# El largo de la clavícula es estimado, sin fuente.
RITMO = {"flexion": 2.4, "abduccion": 2.1}
GIRA_OMOPLATO, SUBE_CLAVICULA, RETRAE_CLAVICULA, CLAVICULA = 39.0, (11.0, 17.0), (23.0, 39.0), 0.14
EJES = {"abduccion": (1, 0, 0), "flexion": (0, 0, -1), "torsion": (0, -1, 0)}  # los del húmero; su orden, el del núcleo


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


def _suave(x, a, b):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


@functools.cache
def malla(l1, l2, mano, auxiliar=AUXILIAR, olecranon=True):
    """(vértices, triángulos, huesos) de un brazo derecho con el hombro en el origen: `l1` y
    `l2`, los largos de húmero y antebrazo, y `mano`, el de la mano, en pixeles.
    `auxiliar`: la franja del codo en que lo reparte el hueso auxiliar (0, sin él);
    `olecranon`: si la piel de atrás del codo va con el cúbito (`OLECRANON`)."""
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
    if olecranon and auxiliar:
        # Atrás del codo: del húmero al auxiliar y del auxiliar al cúbito, a lo alto.
        y, x = V[usados][:, 1], V[usados][:, 0]
        atras = _perfil(y, l1, l2)[1]
        b = _suave(-x / atras, *OLECRANON["atras"])
        t = (y - l1) / l1
        a, f = _suave(t, *OLECRANON["auxiliar"]), _suave(t, *OLECRANON["cubito"])
        hum = W["upperarm01.R"] + W["upperarm02.R"]
        S = hum + codo + W["lowerarm01.R"]
        parte = np.where(hum > 0, W["upperarm01.R"] / np.where(hum > 0, hum, 1), 0.0)
        hum = (1 - b) * hum + b * S * (1 - a)
        codo = (1 - b) * codo + b * S * a * (1 - f)
        W["lowerarm01.R"] = (1 - b) * W["lowerarm01.R"] + b * S * a * f
        W["upperarm01.R"], W["upperarm02.R"] = hum * parte, hum * (1 - parte)
    peso = lambda *ks: [(i, w) for i, w in enumerate(sum(W[k] for k in ks))]
    muneca = np.array([0.0, l1 + l2, 0.0])
    omoplato, hombro = limites_del_hombro()
    huesos = [
        # Sin pesos: lleva al húmero y donde se agarran los músculos del hombro (`ritmo`).
        hueso("omoplato", None, (0, 0, 0), [], flexion=(EJES["flexion"], omoplato["flexion"]), abduccion=(EJES["abduccion"], omoplato["abduccion"])),
        hueso("humero", "omoplato", (0, 0, 0), peso("upperarm01.R", "upperarm02.R"), **{g: (EJES[g], hombro[g]) for g in ("flexion", "abduccion", "torsion")}),
        hueso("antebrazo", "humero", (0, l1, 0), peso("lowerarm01.R"), flexion=((0, 0, -1), limite("codo", "flexion"))),
        # El radio da la vuelta sobre el cúbito: la mitad de abajo del antebrazo va con la palma.
        hueso("radio", "antebrazo", (0, l1, 0), peso("lowerarm02.R"), torsion=((0, -1, 0), limite("antebrazo", "torsion"))),
        hueso("mano", "radio", muneca, peso("wrist.R", *(f"metacarpal{i}.R" for i in range(1, 5))), flexion=((-1, 0, 0), limite("muneca", "flexion")),
              abduccion=((0, 0, 1), limite("muneca", "abduccion"))),
        *huesos_de_la_mano(Hm, EN_MANO, lambda p: muneca + EN_MANO @ p * mano, lambda k: peso(k), "mano"),
        # Al final: quien cuenta los huesos de la mano desde `mano` no se entera.
        hueso("codo-medio", "humero", (0, l1, 0), list(enumerate(codo)), sigue=("antebrazo", 0.5), flexion=((0, 0, -1), None))]
    return V[usados], lugar[T], huesos


def contacto(V, l1, franja, ensancha, suaviza):
    """El contacto del codo de un brazo derecho en reposo: la carne de adelante (la de atrás
    no llega al plano) a `franja` húmeros del codo, del húmero arriba y del antebrazo abajo."""
    x, y, z = V.T
    cerca = (np.abs(y - l1) < franja * l1) & (x > 0)
    en_codo = np.abs(y - l1) < 0.05 * l1
    radio = float(np.abs(z[en_codo]).max())
    return dict(id="codo", proximal="humero", distal="antebrazo", punto=[0.0, l1, 0.0],
                hacia_proximal=[0.0, -1.0, 0.0], hacia_distal=[0.0, 1.0, 0.0],
                ensancha=ensancha, radio=round(radio, 2), suaviza=suaviza,
                lados=[[int(i), 1 if y[i] < l1 else -1] for i in np.flatnonzero(cerca)])


def asset(l1, l2, mano, hombro, izquierdo=False, auxiliar=AUXILIAR, carne=True, choque=CONTACTO, olecranon=True):
    """El asset `malla` del núcleo con el hombro en `hombro`. El izquierdo es el espejo:
    lo que está adelante sigue adelante y el fondo se voltea."""
    V, T, huesos = malla(l1, l2, mano, auxiliar, olecranon)
    lado = np.array([1.0, 1.0, -1.0 if izquierdo else 1.0])
    pon = lambda p: (np.asarray(p) * lado + [hombro[0], hombro[1], 0.0]).round(2).tolist()
    giro = lambda g: dict(g, eje=[x * y or 0.0 for x, y in zip(g["eje"], (-1, -1, 1) if izquierdo else (1, 1, 1))])
    cuerpos = musculos.asset(V, l1, l2) if carne else []
    for m in cuerpos:  # el espejo voltea z; lo radial no lleva el hombro
        for e in ("origen", "insercion", "via"):
            if e in m:
                m[e]["punto"] = pon(m[e]["punto"])
        m["huella"] = [[i, w, (np.asarray(r) * lado).round(2).tolist()] for i, w, r in m["huella"]]
    contactos = []
    if choque:
        c = contacto(V, l1, **choque)
        c["punto"] = pon(c["punto"])
        contactos.append(c)
    return dict(vertices=pon(V), triangulos=T.tolist(),
                huesos=[{k: giro(v) if k in ("flexion", "abduccion", "torsion") else pon(v) if k == "cabeza" else v for k, v in h.items()} for h in huesos],
                musculos=cuerpos, contactos=contactos)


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


def limites_del_hombro():
    """({giro: límite} del omóplato, ídem del húmero). El total es el de la tabla
    (`esqueleto`); el omóplato gira hasta su parte del máximo y el húmero, lo que queda."""
    omoplato, humero = {}, {"torsion": limite("hombro", "torsion")}
    for g, r in RITMO.items():
        a, b = limite("hombro", g)
        o = b / (1 + r)
        omoplato[g], humero[g] = [0.0, o], [a, b - o]
    return omoplato, humero


def _matriz(angulos, hueso_):
    from taller.esqueleto import rotacion
    R = np.eye(3)
    for g in ("abduccion", "flexion", "torsion"):
        R = R @ rotacion(EJES[g], angulos.get((hueso_, g), 0.0))
    return R


def _giros(H, cerca):
    """Los giros (abducción · flexión · torsión) de la matriz `H`, de las dos soluciones la
    más cercana a `cerca` (flexión, abducción, torsión): pasado 90° de flexión, la de
    `alcanzar` voltea la abducción y la torsión media vuelta."""
    a = H[:, 1]
    f = math.degrees(math.asin(float(np.clip(a[0], -1, 1))))
    b, t = math.degrees(math.atan2(a[2], a[1])), math.degrees(math.atan2(-H[0, 2], H[0, 0]))
    vuelta = lambda x: (x + 180) % 360 - 180
    otra = (180 - f, vuelta(b + 180), vuelta(t + 180))
    lejos = lambda s: sum(abs(vuelta(x - y)) for x, y in zip(s, cerca))
    return min((f, b, t), otra, key=lejos)


def ritmo(angulos):
    """La pose con el brazo respecto al tronco ({(hueso, giro): grados}, los del `humero`
    en total) repartida entre el omóplato y el húmero, con `RITMO`: el brazo apunta igual,
    pero el hombro mismo solo gira lo suyo. El resto de los huesos, igual.

    El omóplato gira alrededor del eje con que sube el brazo (del colgado a donde apunta)
    su parte de esa subida: la de flexión hacia adelante, la de abducción hacia afuera y,
    entre las dos, la mezcla por cuánto apunta a cada lado; hacia atrás o cruzando el
    cuerpo, nada. De ese giro quedan su flexión y su abducción (la vuelta sobre sí mismo
    que sobra la hace el húmero) y nunca hacia atrás."""
    from taller.esqueleto import rotacion
    salida = {q: v for q, v in angulos.items() if q[0] != "humero"}
    f, b, t = (angulos.get(("humero", g), 0.0) for g in ("flexion", "abduccion", "torsion"))
    R = _matriz(angulos, "humero")
    a = R[:, 1]
    sube = math.degrees(math.acos(float(np.clip(a[1], -1, 1))))
    eje = np.cross([0.0, 1.0, 0.0], a)
    if eje @ eje < 1e-12:  # colgado o hacia arriba: el plano lo dicen los ángulos
        eje = np.array(EJES["flexion"] if abs(f) >= abs(b) else EJES["abduccion"], float) * (1 if sube < 90 or f + b >= 0 else -1)
    adelante, afuera = max(a[0], 0.0) ** 2, max(a[2], 0.0) ** 2
    lados = adelante + afuera + min(a[0], 0.0) ** 2 + min(a[2], 0.0) ** 2
    if lados < 1e-12:
        adelante, afuera, lados = max(f, 0.0), max(b, 0.0), max(abs(f) + abs(b), 1e-12)
    parte = (adelante / (1 + RITMO["flexion"]) + afuera / (1 + RITMO["abduccion"])) / lados
    gf, gb, _ = _giros(rotacion(eje, parte * sube), (parte * max(f, 0.0), parte * max(b, 0.0), 0.0))
    omoplato = {("omoplato", "flexion"): max(gf, 0.0), ("omoplato", "abduccion"): max(gb, 0.0)}
    O = _matriz(omoplato, "omoplato")
    cerca = (f - omoplato["omoplato", "flexion"], b - omoplato["omoplato", "abduccion"], t)
    humero = dict(zip(("flexion", "abduccion", "torsion"), _giros(O.T @ R, cerca)))
    for g, v in humero.items():
        if ("humero", g) in angulos or abs(v) > 1e-9:
            salida["humero", g] = v
    salida.update({q: v for q, v in omoplato.items() if (("humero", q[1]) in angulos)})
    return salida


def cintura(angulos, metro):
    """(x, y) en pixeles que la clavícula lleva el hombro con el omóplato de `angulos` (ya
    repartidos con `ritmo`), desde el reposo: hacia arriba y atrás (−x, viendo a la derecha)."""
    O = _matriz(angulos, "omoplato")
    psi = math.degrees(math.acos(float(np.clip((np.trace(O) - 1) / 2, -1, 1)))) / GIRA_OMOPLATO
    s = lambda a: math.sin(math.radians(a))
    sube = CLAVICULA * (s(SUBE_CLAVICULA[1]) - s(SUBE_CLAVICULA[0]))
    atras = CLAVICULA * math.cos(math.radians(sum(SUBE_CLAVICULA) / 2)) * (s(RETRAE_CLAVICULA[1]) - s(RETRAE_CLAVICULA[0]))
    return -atras * psi * metro, -sube * psi * metro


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
        puntos = [m[k] for k in ("origen", "via", "insercion") if k in m]
        camino = lambda f: sum(np.linalg.norm(f(a) - f(b)) for a, b in zip(puntos, puntos[1:]))
        salida[m["id"]] = camino(lambda e: llevado(e.get("hueso"), np.array(e["punto"], float))) / camino(lambda e: np.array(e["punto"], float))
    return salida


def posada(asset_, angulos, activos=None):
    """Los vértices del asset en una pose, con las mismas cuentas que el núcleo: los huesos
    (con el auxiliar que sigue a otro), la carne que cambia en el reposo y la piel.
    `activos`: {músculo: de 0 a 1}, qué tan tenso va cada uno (los que falten, sueltos)."""
    V = np.array(asset_["vertices"], float)
    mundo = _mundo(asset_, angulos)
    base = V.copy()
    for m in asset_.get("musculos", []):
        d = musculos.cambio(largos(dict(asset_, musculos=[m]), angulos, mundo)[m["id"]], m["vientre"], m["tope"], (activos or {}).get(m["id"], 0.0), m["encoge"])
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
    salida = salida + np.maximum(resto, 0.0)[:, None] * base
    for c in asset_.get("contactos", []):
        aplastar(salida, c, V, asset_["triangulos"], mundo)
    return salida


def _de_lado(r, d):
    return r - np.outer(r @ d, d) if r.ndim == 2 else r - (r @ d) * d


def aplastar(P, c, V, triangulos, mundo):
    """El contacto `c` sobre los vértices ya posados `P` (`V`, los del reposo), como el
    núcleo (`contacto.rs`): la carne de adentro que la piel metió hacia el hueso vuelve a su
    grosor de reposo, hacia afuera de su hueso; lo que cruzó la bisectriz al lado del otro
    hueso vuelve a ella y sale de lado."""
    (Rp, tp), (Rd, _) = mundo[c["proximal"]], mundo[c["distal"]]
    unit = lambda v: v / np.linalg.norm(v)
    centro = Rp @ np.array(c["punto"], float) + tp
    u, v = unit(Rp @ np.array(c["hacia_proximal"], float)), unit(Rd @ np.array(c["hacia_distal"], float))
    eje = np.cross(u, v)
    if eje @ eje < 1e-12:
        return
    eje, adentro, normal = unit(eje), unit(u + v), unit(u - v)
    ids = np.array([i for i, _ in c["lados"]], int)
    lado = np.array([s for _, s in c["lados"]], float)
    up, ud = (unit(np.array(c[k], float)) for k in ("hacia_proximal", "hacia_distal"))
    r0 = V[ids] - np.array(c["punto"], float)
    grosor = np.linalg.norm(np.where(lado[:, None] > 0, _de_lado(r0, up), _de_lado(r0, ud)), axis=1)
    r = P[ids] - centro
    dentro = r @ adentro > 0
    vuelve = np.zeros_like(r)
    for k in np.flatnonzero(dentro):
        p = _de_lado(r[k], u if lado[k] > 0 else v)
        l = np.linalg.norm(p)
        if 1e-9 <= l < grosor[k]:
            vuelve[k] = p * (grosor[k] - l) / l
    r = r + vuelve
    hundido = np.where(dentro, -(r @ normal) * lado, 0.0)
    hundido = np.maximum(hundido, 0.0)
    empuje = hundido * lado
    sale = c["ensancha"] * hundido * np.clip(r @ eje / c["radio"], -1, 1)
    lugar = {int(i): k for k, i in enumerate(ids)}
    vecinos = [set() for _ in ids]
    for t in triangulos:
        for a, b in ((t[0], t[1]), (t[1], t[2]), (t[2], t[0])):
            if a in lugar and b in lugar:
                vecinos[lugar[a]].add(lugar[b])
                vecinos[lugar[b]].add(lugar[a])
    vecinos = [sorted(vs) for vs in vecinos]
    for _ in range(c.get("suaviza", 0)):
        antes = sale.copy()
        sale = np.array([0.5 * antes[k] + 0.5 * antes[vs].mean() if vs else antes[k] for k, vs in enumerate(vecinos)])
    P[ids] += vuelve + empuje[:, None] * normal + sale[:, None] * eje
