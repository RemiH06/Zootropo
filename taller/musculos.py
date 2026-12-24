"""Los músculos del brazo (A5): masas que cambian de forma con la pose.

Un músculo va de un origen a una inserción, cada uno atado a un hueso (o a la pieza, que
para un brazo es el tronco). Con la pose cambia el largo del camino entre los dos:
`ρ = largo / largo en reposo`. El vientre es la fracción `vientre` de ese largo (el resto
es tendón) y la carne no cambia de volumen: su radio escala `1 / √ρ_vientre`. Los
vértices de su huella se corren por su vector radial en el reposo, antes de la piel.
El núcleo hace la cuenta (`volumen/musculos.rs`); aquí están la tabla, las huellas y la
misma cuenta para `brazo3d.posada`.

La carne no se desinfla: un músculo estirado se aplasta (adelgaza adelante y atrás y se
ensancha a los lados). La que aprieta en el pliegue del codo no es un músculo sino un
choque entre la del brazo y la del antebrazo: es el contacto de `brazo3d`.
`reparto` dice cuánto de su cambio de radio va a cada eje (adelante, a los lados); el signo
negativo ensancha cuando el radio baja.

Un tope manda sobre lo que diga el largo: la anatomía de los extremos es aproximada y un
vientre no engorda sin límite. Las cifras sin fuente van marcadas.

Tenso (la pista `activacion`, de 0 a 1, formato 13), el músculo no cambia de largo pero
sus fibras se acortan contra el tendón: el vientre se acorta `ENCOGE` de su largo cuando
va lo más tenso y su radio crece `1 / √(1 - encoge · activacion)`, encima del tope.
"""
import math

import numpy as np

BRIDGMAN = "Bridgman, Constructive Anatomy (1920), pp. 68 a 98"
M321 = "Muybridge, Animal Locomotion, lámina 321 (1887), cuadros 5 y 6 (codo de ~108° y ~150°)"
ESTIMADO = "estimado: sin fuente"
# Lo que se acortan las fibras contra el tendón en una contracción sin movimiento, lo más
# tensas. Estimado, sin fuente: es el orden de lo que se mide con ultrasonido en
# contracciones máximas, no una medida de este brazo.
ENCOGE = 0.15

# Posiciones en «unidades de brazo»: `s` va de 0 en el hombro a 1 en el codo y 2 en la
# muñeca (el húmero mide 1 y el antebrazo, `l2 / l1`). Los extremos: (hueso, x, s, z), con
# x adelante y z hacia afuera, medidos desde la línea del hueso y en largos de húmero. Sin
# hueso (`None`), el punto es de la pieza: no se mueve con la malla. Los que salen del
# omóplato (el bíceps arriba de la glenoide, el tríceps abajo, el deltoides de la espina y
# el acromion) van con él: ven solo lo que gira el hombro mismo, no lo que sube el brazo.
# `cara`: hacia dónde mira la masa, en grados desde adelante hacia afuera; `ancho`: hasta
# dónde llega a los lados; `tramo`: de qué `s` a cuál; `pico`: dónde engorda más, en
# fracción del tramo. `reparto`: (adelante, a los lados), por omisión (1, 1). `esfera`: la
# `s` de un centro (la cabeza del húmero): arriba de él el vector radial sale de ese punto
# y no del eje, para que la tapa del hombro se abombe hacia arriba y no solo de lado.
MUSCULOS = {
    "biceps": dict(
        tramo=(0.20, 0.92), pico=0.5, cara=-20, ancho=65,
        origen=("omoplato", 0.05, 0.02, -0.05), insercion=("antebrazo", 0.09, 1.13, -0.03), via=None,
        vientre=0.8, tope=0.20, fuente=f"{BRIDGMAN}; tope {M321}; extremos {ESTIMADO}"),
    "triceps": dict(
        tramo=(0.12, 0.90), pico=0.45, cara=180, ancho=70,
        origen=("omoplato", -0.06, 0.03, 0.0), insercion=("antebrazo", -0.07, 1.0, 0.0), via=None, reparto=(1.0, -1.0),
        vientre=0.8, tope=0.20, fuente=f"{BRIDGMAN}, «acaba plano en el olécranon»; extremos {ESTIMADO}"),
    "supinador": dict(
        tramo=(0.90, 1.50), pico=0.3, cara=25, ancho=50,
        origen=("humero", 0.06, 0.72, 0.06), insercion=("radio", 0.02, 1.92, 0.03), via=("antebrazo", 0.10, 1.0, 0.05),
        vientre=0.4, tope=0.20, fuente=f"{BRIDGMAN}, «supinador largo abultado adelante bajo el codo»; extremos {ESTIMADO}"),
    # El deltoides en tres: cada parte se acorta con un movimiento del hombro (la de adelante
    # al flexionar, la de en medio al abducir, la de atrás al extender). Salen de la
    # clavícula, el acromion y la espina del omóplato (todo con el omóplato) y se insertan
    # juntas a 0.42 del largo del húmero. En recta: un punto de paso atado al húmero sobre
    # la cabeza gira con él y deja a la de en medio igual al abducir (ρ 0.98 a 90°).
    "deltoides-anterior": dict(
        tramo=(-0.22, 0.48), pico=0.35, cara=40, ancho=55, esfera=0.0,
        origen=("omoplato", 0.10, -0.10, 0.06), insercion=("humero", 0.03, 0.42, 0.09), via=None,
        vientre=0.85, tope=0.20, fuente=f"{BRIDGMAN}, «el deltoides cubre el hombro como una charretera»; extremos {ESTIMADO}"),
    "deltoides-medio": dict(
        tramo=(-0.22, 0.48), pico=0.35, cara=95, ancho=55, esfera=0.0,
        origen=("omoplato", 0.0, -0.13, 0.12), insercion=("humero", 0.02, 0.42, 0.10), via=None,
        vientre=0.85, tope=0.20, fuente=f"{BRIDGMAN}; extremos {ESTIMADO}"),
    "deltoides-posterior": dict(
        tramo=(-0.22, 0.48), pico=0.35, cara=150, ancho=55, esfera=0.0,
        origen=("omoplato", -0.10, -0.10, 0.06), insercion=("humero", 0.0, 0.42, 0.09), via=None,
        vientre=0.85, tope=0.20, fuente=f"{BRIDGMAN}; extremos {ESTIMADO}"),
}


def cambio(rho, vientre, tope, activo=0.0, encoge=ENCOGE):
    """Cuánto cambia el radio (en fracción) cuando el largo pasa a `rho` veces el de reposo
    y el músculo va tenso `activo` (de 0 a 1). Es la cuenta de `Musculo::cambio` en el núcleo."""
    largo = 0.0
    if rho != 1.0:
        v = max(0.25, 1.0 + (rho - 1.0) / vientre)
        largo = min(max(1.0 / math.sqrt(v) - 1.0, -tope), tope)
    if activo == 0.0:
        return largo
    return (1.0 + largo) / math.sqrt(1.0 - encoge * min(max(activo, 0.0), 1.0)) - 1.0


def _y(s, l1, l2):
    return s * l1 if s <= 1 else l1 + (s - 1) * l2


def _punto(extremo, l1, l2):
    hueso, x, s, z = extremo
    return hueso, [x * l1, _y(s, l1, l2), z * l1]


def _anillos(V, l1, l2, n=90):
    """Centro (x, z) de la sección del brazo a `n` alturas: [(y, x, z)]."""
    ys = np.linspace(0.04 * l1, l1 + 0.9 * l2, n)
    centros = []
    for y in ys:
        m = np.abs(V[:, 1] - y) < 0.03 * l1
        centros.append((y, *V[m][:, [0, 2]].mean(0)) if m.sum() > 8 else (y, 0.0, 0.0))
    return np.array(centros).T


def huella(V, l1, l2, m):
    """[vértice, peso, vector radial] de lo que mueve el músculo `m` de `MUSCULOS`: lo que
    está en su tramo y del lado al que mira, con un perfil de seno en lo largo y de coseno
    cuadrado a lo ancho. El vector es del eje del miembro al vértice: mover por él cambia
    el radio."""
    ys, xc, zc = _anillos(V, l1, l2)
    s0, s1 = (_y(s, l1, l2) for s in m["tramo"])
    u = (V[:, 1] - s0) / (s1 - s0)
    dentro = (u > 0) & (u < 1)
    gamma = math.log(0.5) / math.log(m["pico"])
    largo = np.sin(math.pi * np.clip(u, 0, 1) ** gamma)
    rx = V[:, 0] - np.interp(V[:, 1], ys, xc)
    rz = V[:, 2] - np.interp(V[:, 1], ys, zc)
    ry = np.minimum(V[:, 1] - _y(m["esfera"], l1, l2), 0.0) if "esfera" in m else np.zeros(len(V))
    fi = np.degrees(np.arctan2(rz, rx))
    d = (fi - m["cara"] + 180) % 360 - 180
    ancho = np.where(np.abs(d) < m["ancho"], np.cos(np.pi / 2 * d / m["ancho"]) ** 2, 0.0)
    w = np.where(dentro, largo * ancho, 0.0)
    gx, gz = m.get("reparto", (1.0, 1.0))
    return [[int(i), round(float(w[i]), 3), [round(float(rx[i] * gx), 2), round(float(ry[i]), 2), round(float(rz[i] * gz), 2)]] for i in np.flatnonzero(w > 0.02)]


def asset(V, l1, l2):
    """Los músculos del brazo para el asset de la malla, sobre sus vértices en reposo `V`."""
    salida = []
    for nombre, m in MUSCULOS.items():
        def ancla(e):
            hueso, punto = _punto(e, l1, l2)
            return dict(**({"hueso": hueso} if hueso else {}), punto=[round(float(p), 2) for p in punto])
        extremos = dict(origen=ancla(m["origen"]), insercion=ancla(m["insercion"]), **({"via": ancla(m["via"])} if m["via"] else {}))
        salida.append(dict(id=nombre, **extremos, vientre=m["vientre"], tope=m["tope"], encoge=m.get("encoge", ENCOGE), huella=huella(V, l1, l2, m)))
    return salida
