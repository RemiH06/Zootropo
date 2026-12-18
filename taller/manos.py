"""Manos: sostener algo con las dos manos, puño cerrado sobre un asta y mano suelta, y
sus poses con nombre (`POSES`) con la mezcla entre ellas.

Al sostener, cada dedo es una pieza, así que su volumen y sus sombras los pone el motor.
"""
import functools
import json
import math
from pathlib import Path

import numpy as np
from PIL import Image

from taller.lienzo import SS, espejo, suave
from taller.paleta import mezcla, rgb
from taller.pincel import trazo

#        nudillo      punta        ancho, qué tanto se arquea
DEDOS = [((566, 1186), (684, 1166), 46, 10),
         ((560, 1232), (697, 1212), 48, 9),
         ((562, 1279), (691, 1262), 46, 7),
         ((570, 1323), (672, 1310), 40, 5)]
NOMBRES = ("indice", "medio", "anular", "menique")


def sostener(m, eje, padre, piel, unas, vestir, anillo=None):
    """Las dos manos alrededor de lo que está en `eje`, cosidas a `padre`: dorso y cuatro
    dedos por lado. La de la derecha es el espejo de la otra, un poco más abajo, para que
    los dedos se entrelacen en vez de toparse.

    `piel`: base, sombra y tinta; `unas`: borde, color y brillo. `vestir(m, nombre, e,
    padre)` viste cada lado al terminar su mano (`e` lleva un punto de la mano izquierda
    al lado que toca). `anillo`: (dedo, oro oscuro, oro claro) en la mano izquierda."""
    for lado in (-1, 1):
        nombre = "izquierda" if lado < 0 else "derecha"
        baja = 0 if lado < 0 else 23

        def e(puntos, lado=lado, baja=baja):
            puntos = [(x, y + baja) for x, y in puntos]
            return puntos if lado < 0 else espejo(puntos, eje)[::-1]
        mano(m, lado, nombre, e, padre, piel, unas, anillo if lado < 0 else None)
        vestir(m, nombre, e, padre)


def mano(m, lado, nombre, e, padre, piel, unas, anillo):
    PIEL, SOMBRA, TINTA = piel
    # Dorso: de la muñeca a los nudillos, con los tendones apenas marcados.
    c = m.pieza(f"mano {nombre}", grosor=0.55, padre=padre, pivote=e([(510, 1440)])[0])
    c.forma(e(suave([(612, 1180), (574, 1160), (536, 1178), (506, 1228), (482, 1300), (466, 1380), (452, 1470), (470, 1540), (552, 1540),
                     (574, 1450), (596, 1380), (616, 1340), (618, 1250)])), PIEL)
    c.velo(e([(610, 1330), (560, 1420), (540, 1540), (640, 1540), (640, 1300)]), SOMBRA, 0.55, 14)
    c.velo(e([(530, 1190), (500, 1260), (480, 1340), (500, 1350), (530, 1280), (552, 1210)]), "#ffdcbc", 0.5, 10)
    for (x, y), _, _, _ in DEDOS[:3]:
        trazo(c, e([(x - 12, y + 4), (x - 34, y + 48), (x - 48, y + 100)]), 5, mezcla(PIEL, SOMBRA, 0.45))

    # Dedos: del meñique al índice, para que cada uno monte un poco sobre el de abajo.
    for i in reversed(range(4)):
        (x0, y0), (x1, y1), ancho, arco = DEDOS[i]
        dx, dy = x1 - x0, y1 - y0
        largo = math.hypot(dx, dy)
        ux, uy = dx / largo, dy / largo

        def q(t, fuera=0.0):  # a lo largo del dedo y hacia su orilla de arriba
            s = arco * math.sin(math.pi * t)
            return (x0 + dx * t + uy * (fuera + s), y0 + dy * t - ux * (fuera + s))

        c = m.pieza(f"{NOMBRES[i]} {nombre}", grosor=0.62, padre=f"mano-{nombre}", pivote=e([q(0.1)])[0])
        r = ancho / 2

        def cuerpo(t):  # se adelgaza hacia la punta y engorda apenas en la articulación
            return r * (1 - 0.16 * t + 0.05 * math.exp(-((t - 0.42) / 0.1) ** 2))
        orilla = [q(k / 20, cuerpo(k / 20)) for k in range(21)]
        punta = []
        for k in range(1, 12):
            a = math.pi * k / 12
            b = cuerpo(1)
            punta.append((x1 + ux * b * 0.95 * math.sin(a) + uy * b * math.cos(a), y1 + uy * b * 0.95 * math.sin(a) - ux * b * math.cos(a)))
        c.forma(e(orilla + punta + [q(k / 20, -cuerpo(k / 20)) for k in range(20, -1, -1)] + [(x0 + ux * r * math.cos(a) * 0.9 + uy * r * math.sin(a), y0 + uy * r * math.cos(a) * 0.9 - ux * r * math.sin(a)) for a in (math.pi * (1.5 - k / 10) for k in range(1, 10))]), PIEL)
        c.velo(e([q(0.12, -r * 0.5), q(0.5, -r * 0.3), q(1.1, -r * 0.3), q(1.1, -r * 1.3), q(0.12, -r * 1.3)]), SOMBRA, 0.6, 5)
        c.velo(e([q(0.75, r), q(1.25, r), q(1.25, -r), q(0.75, -r)]), "#d98a72", 0.45, 8)
        for t in (0.40, 0.45, 0.74):  # pliegues de las articulaciones
            trazo(c, e([q(t, r * 0.55), q(t + 0.025, 0), q(t, -r * 0.5)]), 3, mezcla(PIEL, SOMBRA, 0.7))
        # Uña, en perspectiva: la punta ya rodea lo que sostiene.
        borde, color, brillo = unas
        n = [(0.90, 0.52), (1.02, 0.56), (1.12, 0.38), (1.145, 0.05), (1.11, -0.28), (1.0, -0.42), (0.9, -0.36), (0.87, 0.08)]
        c.forma(e(suave([q(t, v * r) for t, v in n], 8)), mezcla(borde, TINTA, 0.25))
        n = [(0.915, 0.44), (1.02, 0.48), (1.10, 0.32), (1.12, 0.05), (1.09, -0.22), (1.0, -0.34), (0.915, -0.28), (0.89, 0.08)]
        c.forma(e(suave([q(t, v * r) for t, v in n], 8)), color)
        trazo(c, e([q(0.95, 0.28 * r), q(1.02, 0.31 * r), q(1.08, 0.2 * r)]), 4, brillo)
        if anillo and i == NOMBRES.index(anillo[0]):
            for g, oro in ((11, anillo[1]), (7, anillo[2])):
                trazo(c, e([q(0.2, r * 1.0), q(0.225, 0), q(0.2, -r * 1.0)]), g, oro, lambda t: 1)


# --- Poses ---------------------------------------------------------------------------
# Grados por pieza, sin el lado: la pose de una mano es cuánto gira cada articulación.
# Solo las que usa alguna escena.
POSES = {
    # Alrededor del jarrito (azotea): sostiene, acomoda los dedos al levantarlo, tamborilea.
    "agarre": dict(indice=0, medio=0, anular=0, menique=0),
    "acomoda": dict(indice=-4, medio=-4, anular=-4, menique=-4),
    "tamborilea": dict(indice=-9, medio=-9, anular=-9, menique=-9),
    # La mano que cuelga al caminar (desierto): muñeca y dedos. Cuando el brazo va adelante
    # la mano se queda atrás, y al revés.
    "cuelga": dict(mano=0, dedos=0),
    "atras": dict(mano=16, dedos=10),
    "adelante": dict(mano=-10, dedos=-7),
}


def mezclar(a, b, t):
    """La pose a `t` del camino de `a` a `b` (nombres de `POSES`)."""
    a, b = POSES[a], POSES[b]
    return {k: a[k] + (b[k] - a[k]) * t for k in a}


# --- Mano de MakeHuman ----------------------------------------------------------------
# La malla de la mano derecha de MakeHuman (CC0; la saca `datos/makehuman.py`) en los
# ejes de la mano, con su largo (de la muñeca a la punta del medio) como unidad: `s` de
# la muñeca a los nudillos, `w` del meñique al índice, `n` hacia el dorso. Una pose es lo
# que gira cada articulación; la piel sigue a sus huesos según sus pesos (piel lineal).
# Se pinta por planos, como enseña Bridgman («Constructive Anatomy», 1920): tres tonos
# según la luz y la línea donde un dedo pasa sobre otro.
DATOS = Path(__file__).with_name("datos") / "mano-derecha.json"
DEDOS_MH = (2, 3, 4, 5)  # del índice al meñique; el 1 es el pulgar
LUZ = (-0.35, -0.6, 0.72)  # en la imagen (y hacia abajo): de arriba a la izquierda, de frente
BANDAS = (0.25, 0.6)  # de la sombra al tono y del tono a la luz

# dedos: {dedo: (nudillo, medio, punta)} en grados hacia la palma; pulgar: (oposición,
# cierre hacia la palma, medio, punta).
SUELTA = dict(dedos={2: (15, 25, 10), 3: (22, 30, 15), 4: (28, 36, 18), 5: (34, 42, 20)}, pulgar=(-20, 10, 10, 15), junta=0.4)
AGARRE = dict(dedos={i: (60 + e, 75, 45) for i, e in zip(DEDOS_MH, (0, 2, 5, 8))}, pulgar=(-75, 15, 10, 60), junta=1.0)
# Con el asta en diagonal sobre la palma, la base del meñique queda más cerca de ella y con
# el mismo cierre le da la vuelta de más: anular y meñique se abren (búsqueda que deja su
# cara de adentro tocando el asta y lo menos posible colgando debajo).
DIAGONAL = dict(AGARRE, dedos={**AGARRE["dedos"], 4: (60, 65, 45), 5: (38, 75, 45)})
# Por dónde cruza el asta el agarre, en (s, n). El asta de la guadaña es gruesa para su
# mano (0.12 de radio; los dedos de la malla rodean a lo más 0.06): en 3D los dedos se
# meten en ella, y como el asta tapa lo que queda detrás, en la imagen no se ve.
ASTA = (0.42, -0.2)
GRUESO = 1.25  # los dedos de Constantina, más gruesos que los de la malla
CORTE = 0.06  # hasta aquí (en largos de mano desde la muñeca) la orilla no lleva línea


def _norma(v):
    l = math.sqrt(sum(x * x for x in v)) or 1.0
    return tuple(x / l for x in v)


class Vista:
    """Lleva los ejes de la mano a la imagen: `muneca` en pixeles, `largo` de la mano,
    `eje` (dx, dy) hacia donde apuntan los nudillos, y `giro`, grados que la mano rueda
    sobre ese eje (0: la palma de frente, el índice del lado de `frente`, (dx, dy))."""

    def __init__(self, muneca, largo, eje, giro, frente):
        sx, sy = _norma(eje)
        fx, fy = -sy, sx
        if fx * frente[0] + fy * frente[1] < 0:
            fx, fy = -fx, -fy
        c, r = math.cos(math.radians(giro)), math.sin(math.radians(giro))
        self.o, self.k = muneca, largo
        self.es, self.ew, self.en = (sx, sy, 0.0), (fx * c, fy * c, r), (fx * r, fy * r, -c)

    def lado(self):
        """«derecha» o «izquierda»: de qué mano son estos ejes. En una derecha, el dorso
        sale del producto cruz de los nudillos por el índice (con y hacia arriba)."""
        (sx, sy, sz), (wx, wy, wz), (nx, ny, nz) = ((a, -b, c) for a, b, c in (self.es, self.ew, self.en))
        cruz = (sy * wz - sz * wy) * nx + (sz * wx - sx * wz) * ny + (sx * wy - sy * wx) * nz
        return "derecha" if cruz > 0 else "izquierda"

    def __call__(self, p):
        """(x, y, z) en la imagen; z crece hacia quien mira."""
        s, w, n = p
        return tuple((self.o[i] if i < 2 else 0.0) + self.k * (s * self.es[i] + w * self.ew[i] + n * self.en[i]) for i in range(3))


@functools.cache
def _malla():
    d = json.loads(DATOS.read_bytes())
    huesos = {k: dict(padre=b["padre"], cabeza=np.array(b["cabeza"]), cola=np.array(b["cola"])) for k, b in d["huesos"].items()}
    pesos = {k: (np.array([v for v, _ in l], int), np.array([x for _, x in l])) for k, l in d["pesos"].items()}
    V, T = np.array(d["vertices"]), np.array(d["triangulos"])
    tabla = np.zeros((len(V), len(huesos)))
    for j, k in enumerate(huesos):
        tabla[pesos[k][0], j] = pesos[k][1]
    nombres = list(huesos)
    duenio = tabla.argmax(1)
    for j, k in enumerate(nombres):  # los dedos, más gruesos: la piel se aleja de su hueso
        if k.startswith("finger"):
            a, b = huesos[k]["cabeza"], huesos[k]["cola"]
            v = duenio == j
            t = np.clip((V[v] - a) @ (b - a) / ((b - a) @ (b - a)), 0, 1)
            eje = a + t[:, None] * (b - a)
            V[v] = eje + (V[v] - eje) * GRUESO
    dedo = np.array([nombres[j].startswith(tuple(f"finger{i}-" for i in DEDOS_MH)) for j in duenio])
    T = T[V[T][:, :, 0].min(1) > 0.0]  # de la muñeca para atrás lo pone el antebrazo
    return V, T, huesos, pesos, dedo[T].sum(1) >= 2  # el último: los triángulos de los cuatro dedos


def _giro(eje, grados):
    """Rotación de `grados` alrededor de `eje` (Rodrigues)."""
    x, y, z = eje / np.linalg.norm(eje)
    c, s = math.cos(math.radians(grados)), math.sin(math.radians(grados))
    K = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]])
    return np.eye(3) + s * K + (1 - c) * K @ K


def posar(dedos, pulgar, junta=0.0):
    """Los vértices de la mano en una pose (ver `SUELTA`). Cada dedo dobla en su
    articulación alrededor de su propio eje de flexión, n × el hueso, que en un dedo recto
    es `w`. `junta`: cuánto se cierra el abanico de los dedos (0: como en la malla, que los
    trae abiertos; 1: paralelos a `s`)."""
    V, _, H, P, _ = _malla()
    s, _, n = np.eye(3)
    local = {}
    for i, f in dedos.items():
        b = H[f"finger{i}-1.R"]
        d = b["cola"] - b["cabeza"]
        abre = _giro(n, -junta * math.degrees(math.atan2(d[1], d[0])))
        for j, g in zip((1, 2, 3), f):
            b = H[f"finger{i}-{j}.R"]
            local[f"finger{i}-{j}.R"] = _giro(np.cross(n, abre @ (b["cola"] - b["cabeza"])), g) @ (abre if j == 1 else np.eye(3))
    opone, cierra, medio, punta = pulgar
    local["finger1-1.R"] = _giro(s, opone) @ _giro(n, -cierra)
    for j, g in ((2, medio), (3, punta)):
        b = H[f"finger1-{j}.R"]
        local[f"finger1-{j}.R"] = _giro(np.cross(n, b["cola"] - b["cabeza"]), g)
    mundo = {}

    def lleva(k):  # (R, t) del hueso en el mundo: el del padre por el propio en su cabeza
        if k not in mundo:
            R, t = (np.eye(3), np.zeros(3)) if H[k]["padre"] is None else lleva(H[k]["padre"])
            r, h = local.get(k, np.eye(3)), H[k]["cabeza"]
            mundo[k] = (R @ r, R @ (h - r @ h) + t)
        return mundo[k]
    suma, pesa = np.zeros_like(V), np.zeros(len(V))
    for k, (idx, w) in P.items():
        R, t = lleva(k)
        suma[idx] += w[:, None] * (V[idx] @ R.T + t)
        pesa[idx] += w
    resto = np.clip(1 - pesa, 0, None)  # lo que pesa en el antebrazo no se mueve
    return (suma + resto[:, None] * V) / (pesa + resto)[:, None]


def pintar(c, vista, V, T, piel, sombra, luz, asta=None):
    """Pinta la malla `V`, `T` (en los ejes de la mano) a través de `vista`, para la capa
    `c`. Cada pixel se queda con lo más cercano y toma uno de tres tonos según la luz; la
    línea va en el borde y donde salta la profundidad (un dedo sobre otro). `asta`: (s, n,
    radio[, diagonal]), un cilindro a lo largo de `w` (o girado `diagonal` radianes hacia
    `s`) que tapa lo que queda detrás y no se pinta (lo pinta su pieza). La línea no va
    en el corte de la muñeca: ahí sigue el antebrazo. Devuelve la imagen, qué triángulo
    quedó en cada pixel (-1: ninguno) y la esquina, para `pegar`."""
    _, k, ox, oy = c.pixeles()
    if asta is not None:  # el asta entra a la profundidad como triángulos con índice -1
        s0, n0, r, b = (*asta, 0.0)[:4]
        a = np.linspace(0, 2 * np.pi, 33)[:-1]
        d, u = np.array([math.sin(b), math.cos(b), 0.0]), np.array([math.cos(b), -math.sin(b), 0.0])
        anillo = np.array([s0, 0.0, n0]) + r * (np.cos(a)[:, None] * u + np.sin(a)[:, None] * [0.0, 0.0, 1.0])
        tubo = np.vstack([anillo - 0.8 * d, anillo + 0.8 * d])
        m, b = len(a), len(V)
        T = np.vstack([T, [[b + i, b + (i + 1) % m, b + m + i] for i in range(m)] + [[b + (i + 1) % m, b + m + (i + 1) % m, b + m + i] for i in range(m)]])
        V = np.vstack([V, tubo])
        mano = len(T) - 2 * m
    else:
        mano = len(T)
    M = np.array([vista.es, vista.ew, vista.en])
    Q = V @ M * vista.k
    Q[:, 0] = (ox + (vista.o[0] + Q[:, 0]) * k) * SS
    Q[:, 1] = (oy + (vista.o[1] + Q[:, 1]) * k) * SS
    Q[:, 2] *= k * SS
    N = np.zeros_like(V)
    cara = np.cross(V[T[:, 1]] - V[T[:, 0]], V[T[:, 2]] - V[T[:, 0]])
    if np.sum(cara[:mano] * (V[T[:mano]].mean(1) - V[T[:mano]].mean((0, 1)))) < 0:  # hacia afuera
        cara = -cara
    for i in range(3):
        np.add.at(N, T[:, i], cara)
    N = N / np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-12) @ M
    usados = Q[np.unique(T[:mano])]
    x0, y0 = np.floor(usados[:, :2].min(0)).astype(int) - 2
    x1, y1 = np.ceil(usados[:, :2].max(0)).astype(int) + 2
    alto, ancho = y1 - y0, x1 - x0
    zb, nb, ids = np.full((alto, ancho), -np.inf), np.zeros((alto, ancho, 3)), np.full((alto, ancho), -2)
    sb = np.zeros((alto, ancho))  # qué tan lejos de la muñeca, en largos de mano
    X, Y, Z = Q[:, 0] - x0, Q[:, 1] - y0, Q[:, 2]
    for t, (a, b_, d) in enumerate(T):
        xs, ys = X[[a, b_, d]], Y[[a, b_, d]]
        det = (xs[1] - xs[0]) * (ys[2] - ys[0]) - (xs[2] - xs[0]) * (ys[1] - ys[0])
        xa, xb = max(int(xs.min()), 0), min(int(xs.max()) + 1, ancho)
        ya, yb = max(int(ys.min()), 0), min(int(ys.max()) + 1, alto)
        if abs(det) < 1e-9 or xa >= xb or ya >= yb:
            continue
        gx, gy = np.meshgrid(np.arange(xa, xb) + 0.5, np.arange(ya, yb) + 0.5)
        l1 = ((gx - xs[0]) * (ys[2] - ys[0]) - (xs[2] - xs[0]) * (gy - ys[0])) / det
        l2 = ((xs[1] - xs[0]) * (gy - ys[0]) - (ys[1] - ys[0]) * (gx - xs[0])) / det
        l0 = 1 - l1 - l2
        z = l0 * Z[a] + l1 * Z[b_] + l2 * Z[d]
        zona = (slice(ya, yb), slice(xa, xb))
        gana = (l0 >= 0) & (l1 >= 0) & (l2 >= 0) & (z > zb[zona])
        zb[zona][gana] = z[gana]
        nb[zona][gana] = (l0[..., None] * N[a] + l1[..., None] * N[b_] + l2[..., None] * N[d])[gana]
        sb[zona][gana] = (l0 * V[a, 0] + l1 * V[b_, 0] + l2 * V[d, 0])[gana]
        ids[zona][gana] = t if t < mano else -1
    lleno = ids >= 0
    foco = np.array(LUZ) / np.linalg.norm(LUZ)
    brillo = np.clip((nb / np.maximum(np.linalg.norm(nb, axis=2, keepdims=True), 1e-12)) @ foco, 0, 1)
    color = lambda x: rgb(x) if isinstance(x, str) else tuple(x)[:3]
    im = np.zeros((alto, ancho, 4), np.uint8)
    im[..., :3] = np.array([color(x) for x in (sombra, piel, luz)])[np.digitize(brillo, BANDAS)]
    im[..., 3] = lleno * 255
    algo = ids > -2
    zf = np.where(algo, zb, -1e18)
    salto = 0.06 * vista.k * k * SS  # 6 % del largo de la mano
    borde = np.zeros_like(lleno)
    for dy, dx in ((0, 1), (1, 0), (0, -1), (-1, 0), (1, 1), (-1, -1), (1, -1), (-1, 1)):
        vecino = np.roll(np.roll(zf, dy, 0), dx, 1)
        borde |= lleno & ((zf - vecino > salto) | ~np.roll(np.roll(algo, dy, 0), dx, 1) & (sb > CORTE))
    im[borde, :3] = color(mezcla(sombra, "#000000", 0.55))
    return im, np.where(lleno, ids, -1), (int(x0), int(y0))


def pegar(c, pintura, cuales=None):
    """Pone en la capa `c` lo que dio `pintar`; con `cuales` (máscara de triángulos), solo
    sus pixeles: así dos piezas se reparten una sola mano sin línea en el corte."""
    im, ids, esquina = pintura
    if cuales is not None:
        im = im.copy()
        im[~((ids >= 0) & cuales[np.maximum(ids, 0)]), 3] = 0
    c.pixeles()[0].im.alpha_composite(Image.fromarray(im), esquina)


def mano_suelta(pieza, lado, codo, mano, piel, sombra, luz, largo=92, giro=-25):
    """La mano que cuelga a medio cerrar, vista desde la palma (es la del lado lejano): la
    palma con el pulgar (pieza `mano-<lado>`, gira en la muñeca, misma piel que el
    antebrazo) y los cuatro dedos
    (pieza `dedos-<lado>`, giran en los nudillos, encima). El antebrazo va del `codo` a
    la `mano`."""
    _, T, H, _, dedos = _malla()
    vista = Vista(mano, largo, (mano[0] - codo[0], mano[1] - codo[1]), giro, (1, 0))
    c = pieza(f"mano {lado}", padre=f"antebrazo-{lado}", grosor=0.6, piel=True, pivote=list(mano))
    pintura = pintar(c, vista, posar(**SUELTA), T, piel, sombra, luz)
    pegar(c, pintura, ~dedos)
    nudillo = vista(H["finger3-1.R"]["cabeza"])
    pegar(pieza(f"dedos {lado}", padre=f"mano-{lado}", grosor=0.6, pivote=[nudillo[0], nudillo[1]]), pintura, dedos)


def puno(c, muneca, antebrazo, asta, radio, piel, sombra, luz, largo=105, giro=25, lado="derecha", diagonal=0.0, agarre=None):
    """Puño cerrado sobre un asta (`asta`: un punto y hacia dónde sigue; el índice va de ese
    lado), que cruza el agarre por `ASTA`. La mano agarra el asta donde le queda más cerca
    la `muneca`, del lado del `antebrazo` (dx, dy). `giro`: grados que el puño rueda sobre
    el asta (positivo: se ven más los nudillos). `lado`: qué mano es; con el índice hacia la
    cabeza del asta, eso decide si se ve el dorso o la palma. `radio` es el del asta: la
    pose `AGARRE` deja ese hueco. `diagonal`: grados que el asta cruza la palma en
    diagonal (agarre de fuerza), girando la mano hacia el antebrazo. `agarre`: el punto
    del asta que cierra el puño, si no es el más cercano a la muñeca."""
    (ox, oy), d = asta
    ax, ay = _norma(d)
    if agarre is None:
        t = (muneca[0] - ox) * ax + (muneca[1] - oy) * ay
        agarre = (ox + ax * t, oy + ay * t)
    bx, by = antebrazo
    px, py = (-ay, ax) if -ay * bx + ax * by > 0 else (ay, -ax)
    g = math.radians(giro)
    vista = Vista((0.0, 0.0), largo, (px, py), 0, (ax, ay))
    vista.es = (px * math.cos(g), py * math.cos(g), math.sin(g))
    vista.ew = (ax, ay, 0.0)
    vista.en = (px * math.sin(g), py * math.sin(g), -math.cos(g))
    if vista.lado() != lado:
        vista.en = tuple(-x for x in vista.en)
    # La mano gira sobre el dorso, hacia el antebrazo: el asta, fija, le cruza la palma en
    # diagonal (en los ejes de la mano va girada `b` hacia `s`).
    b = math.radians(diagonal)
    if px * by - py * bx > 0:
        b = -b
    es, ew = vista.es, vista.ew
    vista.es = tuple(math.cos(b) * x + math.sin(b) * y for x, y in zip(es, ew))
    vista.ew = tuple(-math.sin(b) * x + math.cos(b) * y for x, y in zip(es, ew))
    q = vista((ASTA[0], 0.0, ASTA[1]))
    vista.o = (agarre[0] - q[0], agarre[1] - q[1])
    pintura = pintar(c, vista, posar(**(DIAGONAL if diagonal else AGARRE)), _malla()[1], piel, sombra, luz, asta=(*ASTA, radio / largo, b))
    pegar(c, pintura)
    return pintura
