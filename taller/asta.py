"""Un asta rígida en las dos manos (la guadaña de Constantina, alzada): dónde va cada puño
cuadro a cuadro, con qué pose del brazo llega y cuánto carga cada mano.

El asta es una pieza plana que gira sobre su pivote y luego se corre (`rotacion`,
`mueve_x`, `mueve_y`, como el núcleo). Cada puño la agarra en un punto `s` (0 en el puño
del dibujo, 1 en la cabeza) y rueda sobre ella; el brazo llega con `brazo3d.alcanzar`.
Lo que la mano no fija, el codo en su círculo alrededor de la línea del hombro a la
muñeca y cuánto rueda el puño, se busca: lo que menos se pasa de los límites, lo que
menos tuerce la muñeca y lo que menos se aparta del cuadro anterior.

La carga: las manos y el hombro (si el asta se apoya en él) equilibran el peso y lo que
cuesta acelerar el asta (`inercia`, por diferencias finitas de su pose), y de todas las
formas de hacerlo se toma la de menor esfuerzo (la suma de las fuerzas al cuadrado; el
hueso del hombro cuesta poco). Lo que jala cada mano, por su palanca, da lo que aguanta
cada articulación: la flexión y la abducción del hombro y la flexión del codo.
"""
import math

import numpy as np

from taller import brazo3d
from taller.manos import ASTA, puno

G = 9.81
# Lo que cuesta, contra una mano, que el hombro empuje y que la tela roce (estimado, sin
# fuente: el hueso aguanta sin esfuerzo; el roce, a medias).
ROCE = (0.05, 0.5)
ESPEJO = np.diag([1.0, 1.0, -1.0])  # el brazo izquierdo es el derecho con z volteada


def _cruz(a, b):
    return float(a[0] * b[1] - a[1] * b[0])


def _giro(grados):
    """Rotación del plano a favor de las manecillas con y hacia abajo, como el núcleo."""
    s, c = math.sin(math.radians(grados)), math.cos(math.radians(grados))
    return np.array([[c, -s], [s, c]])


class Asta:
    """El asta del dibujo: del `puno_` a la `cabeza`, que gira sobre `pivote`."""

    def __init__(self, puno_, cabeza, pivote):
        self.p, self.c, self.pivote = (np.array(q, float) for q in (puno_, cabeza, pivote))

    def en(self, s, pose=(0.0, 0.0, 0.0)):
        """El punto `s` con la pose (grados, x, y)."""
        r, x, y = pose
        return self.pivote + _giro(r) @ (self.p + (self.c - self.p) * s - self.pivote) + (x, y)

    def hacia(self, pose):
        """Del puño a la cabeza, con la pose."""
        return _giro(pose[0]) @ (self.c - self.p)

    def sobre(self, punto, grados):
        """La pose que gira el asta `grados` alrededor de `punto`."""
        d = (np.eye(2) - _giro(grados)) @ (np.asarray(punto, float) - self.pivote)
        return (grados, float(d[0]), float(d[1]))


def puno_en(asta, pose, s, antebrazo, giro, largo, lado="derecha", al_reves=False):
    """(la `Vista` del puño que cierra en `s`, la muñeca (x, y, z)), con el asta en z = 0.
    `al_reves`: el índice va hacia el puño del dibujo y no hacia la cabeza."""
    d = asta.hacia(pose) * (-1 if al_reves else 1)
    g = tuple(asta.en(s, pose))
    vista = puno(g, antebrazo, (tuple(asta.en(0, pose)), tuple(d)), largo, giro, lado=lado, agarre=g)
    return vista, (*vista.o, -vista((ASTA[0], 0.0, ASTA[1]))[2])


def codo(hombro, muneca, l1, l2, fi):
    """El codo a `l1` del hombro y `l2` de la muñeca, `fi` grados en su círculo desde
    afuera (+z) hacia adelante; `None` si la muñeca no se alcanza."""
    S, W = np.asarray(hombro, float), np.asarray(muneca, float)
    d = np.linalg.norm(W - S)
    if not abs(l1 - l2) < d < 0.999 * (l1 + l2):
        return None
    n = (W - S) / d
    a = (l1 * l1 - l2 * l2 + d * d) / (2 * d)
    u = np.array([0.0, 0.0, 1.0]) - n[2] * n
    if u @ u < 1e-9:
        u = np.array([1.0, 0.0, 0.0]) - n[0] * n
    u /= np.linalg.norm(u)
    v = np.cross(n, u)
    f = math.radians(fi)
    return S + a * n + math.sqrt(l1 * l1 - a * a) * (math.cos(f) * u + math.sin(f) * v)


def fi_de(hombro, muneca, l1, l2, codo_):
    """El `fi` de un codo dado (el inverso de `codo`)."""
    S, W, E = (np.asarray(q, float) for q in (hombro, muneca, codo_))
    n = (W - S) / np.linalg.norm(W - S)
    u = np.array([0.0, 0.0, 1.0]) - n[2] * n
    u /= np.linalg.norm(u)
    e = E - S - ((E - S) @ n) * n
    return math.degrees(math.atan2(e @ np.cross(n, u), e @ u))


def angulos(hombro, codo_, muneca, vista, izquierdo=False):
    """Los ángulos repartidos con el omóplato (`brazo3d.ritmo`); el izquierdo, en su espejo."""
    M = ESPEJO if izquierdo else np.eye(3)
    p = [tuple(M @ np.asarray(q, float)) for q in (hombro, codo_, muneca)]
    return brazo3d.ritmo(brazo3d.alcanzar(*p, tuple(tuple(M @ np.asarray(e)) for e in (vista.es, vista.ew, vista.en))))


def limites(asset_):
    """{(hueso, giro): [de, a]} del asset."""
    return {(h["id"], g): h[g]["limite"] for h in asset_["huesos"] for g in ("flexion", "abduccion", "torsion") if h.get(g, {}).get("limite")}


def exceso(angulos_, limites_):
    """Grados que la pose se pasa de los límites, sumados."""
    return sum(max(0.0, limites_[q][0] - v, v - limites_[q][1]) for q, v in angulos_.items() if q in limites_)


def tuerce(angulos_):
    """Lo que la muñeca y el antebrazo se apartan de lo cómodo, en fracciones de su rango."""
    return (abs(angulos_.get(("mano", "flexion"), 0.0)) / 70 + abs(angulos_.get(("mano", "abduccion"), 0.0) - 5) / 25
            + abs(angulos_.get(("radio", "torsion"), 0.0)) / 85)


def alcanzar(asta, pose, s, hombro, l1, l2, largo, antes, limites_, lado="derecha", al_reves=False, busca=True):
    """El brazo que lleva el puño a `s` del asta: (ángulos, codo, muñeca, giro, fi).
    `antes`: (giro, fi, antebrazo (dx, dy)) del cuadro anterior; sin `busca`, esos mismos."""
    giros = [antes[0] + d for d in ((0, -3, 3, -8, 8, -16, 16, -30, 30, -50, 50) if busca else (0,))]
    fis = [antes[1] + d for d in ((0, -4, 4, -10, 10, -20, 20, -40, 40, -70, 70) if busca else (0,))]
    mejor = None
    for g in giros:
        vista, w = puno_en(asta, pose, s, antes[2], g, largo, lado, al_reves)
        for f in fis:
            e = codo(hombro, w, l1, l2, f)
            if e is None:
                continue
            a = angulos(hombro, e, w, vista, lado == "izquierda")
            costo = 10 * exceso(a, limites_) + tuerce(a) + 0.02 * (abs(g - antes[0]) + abs(f - antes[1]))
            if mejor is None or costo < mejor[0]:
                mejor = (costo, a, e, w, g, f)
    if mejor is None:
        raise ValueError(f"el puño en s = {s:.3f} no se alcanza desde {tuple(round(x) for x in hombro)}")
    return mejor[1:]


def inercia(asta, pose_en, t, masas, paso, metro=600.0, propia=0.0):
    """Lo que hay que hacer sobre el asta para acelerarla en `t`, además del peso: (la
    fuerza m·a en N, con y hacia abajo; dH/dt alrededor del origen en N·m, con el signo de
    `_cruz`). `pose_en(t)`: la pose (grados, x, y); `masas`: [(s, kg)], puntuales; `propia`:
    el momento de inercia del asta alrededor de su propio centro, kg·m². Diferencias
    finitas centradas con un `paso` fijo en segundos: el mismo `t` da lo mismo."""
    poses = [pose_en(t + k * paso) for k in (-1, 0, 1)]
    fuerza, giro = np.zeros(2), 0.0
    for s, m in masas:
        a, b, c = (asta.en(s, p) / metro for p in poses)
        acel = (a - 2 * b + c) / paso ** 2
        fuerza += m * acel
        giro += _cruz(b, m * acel)
    alfa = math.radians(poses[0][0] - 2 * poses[1][0] + poses[2][0]) / paso ** 2
    return (float(fuerza[0]), float(fuerza[1])), giro + propia * alfa


def cargas(asta, pose, masas, manos, apoyo=None, metro=600.0, inercia_=((0.0, 0.0), 0.0)):
    """Las fuerzas que hacen las manos sobre el asta, en N con y hacia abajo: [(fx, fy)]
    por mano, y la del apoyo (por su normal, a lo largo). `masas`: [(s, kg)]; `manos`: [(s,
    activa de 0 a 1)]; `apoyo`: (punto en pixeles, normal hacia afuera del hombro, activo),
    que solo empuja. Mínimo esfuerzo: la suma de los cuadrados, con el apoyo barato y la
    mano que aún no agarra cara (`ROCE`). `inercia_`: lo de `inercia`, que las manos y el
    apoyo ponen además de sostener el peso (sin ella, cuasiestática)."""
    en = lambda s: asta.en(s, pose) / metro
    peso = np.array([0.0, sum(m for _, m in masas) * G])
    momento = sum(_cruz(en(s), (0.0, m * G)) for s, m in masas)
    filas, costo = [], []
    for s, activa in manos:
        r = en(s)
        filas += [(1.0, 0.0, -r[1]), (0.0, 1.0, r[0])]
        costo += [1.0 / max(activa, 1e-6) ** 2] * 2
    con_apoyo = apoyo is not None and apoyo[2] > 1e-6
    if con_apoyo:  # empuja por su normal y roza a lo largo, más caro
        r, n = np.asarray(apoyo[0], float) / metro, np.asarray(apoyo[1], float)
        filas += [(n[0], n[1], _cruz(r, n)), (-n[1], n[0], _cruz(r, (-n[1], n[0])))]
        costo += [ROCE[0] / apoyo[2] ** 2, ROCE[1] / apoyo[2] ** 2]
    A, C = np.array(filas).T, np.diag(1.0 / np.array(costo))
    # Lo de afuera más el peso da m·a y dH/dt.
    u = C @ A.T @ np.linalg.solve(A @ C @ A.T, np.r_[np.asarray(inercia_[0]) - peso, inercia_[1] - momento])
    if con_apoyo and u[-2] < 0:  # el hombro no jala: sin él
        return cargas(asta, pose, masas, manos, None, metro, inercia_)
    return [tuple(u[2 * i:2 * i + 2]) for i in range(len(manos))], ((float(u[-2]), float(u[-1])) if con_apoyo else (0.0, 0.0))


def momentos(hombro, codo_, muneca, fuerza, masas, metro=600.0, izquierdo=False):
    """Lo que tienen que hacer los músculos del brazo, en N·m: (en el hombro, a favor de la
    flexión; en el hombro, a favor de la abducción; en el codo, a favor de la flexión).
    `fuerza`: la que la mano hace sobre el asta (el asta empuja la mano al revés); `masas`:
    (kg del brazo, kg del antebrazo con la mano), con su centro a 0.436 y 0.682 de cada
    tramo (Winter, tabla 4.1). Los ejes del hombro son los del tronco: la flexión gira
    alrededor de -z y la abducción alrededor de +x (-x en el izquierdo, que es el espejo);
    lo que queda, alrededor del húmero, es rotación y no lo hace el deltoides."""
    S, E, W = (np.asarray(q, float) / metro for q in (hombro, codo_, muneca))
    sobre_mano = -np.array([fuerza[0], fuerza[1], 0.0])
    cu, cf = S + 0.436 * (E - S), E + 0.682 * (W - E)
    pu, pf = np.array([0.0, masas[0] * G, 0.0]), np.array([0.0, masas[1] * G, 0.0])
    hombro_ = np.cross(W - S, sobre_mano) + np.cross(cu - S, pu) + np.cross(cf - S, pf)
    codo_m = np.cross(W - E, sobre_mano) + np.cross(cf - E, pf)
    a, b = (E - S) / np.linalg.norm(E - S), (W - E) / np.linalg.norm(W - E)
    k = np.cross(a, b)
    k = k / np.linalg.norm(k) if k @ k > 1e-6 else np.array([0.0, 0.0, -1.0])
    # Lo que hacen los músculos es lo contrario de lo que jala lo de afuera. La flexión del
    # hombro sube el brazo hacia adelante: gira alrededor de -z; la abducción lo sube de
    # lado, hacia afuera (+z en el derecho): alrededor de +x; la del codo aleja el
    # antebrazo del brazo: alrededor de a × b.
    abduce = np.array([-1.0 if izquierdo else 1.0, 0.0, 0.0])
    return float(-hombro_ @ [0.0, 0.0, -1.0]), float(-hombro_ @ abduce), float(-codo_m @ k)
