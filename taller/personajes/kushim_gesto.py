"""El gesto de Kushim: huesos en la cara (quijada, párpados, cejas y ojos) y las pistas que los
mueven. La malla trae los labios separados y los párpados sobre el globo, así que abrir la
boca o los ojos es girar piel, no cambiar de dibujo; la barba va con la quijada.

Un gesto son cinco perillas en el tiempo (`GIROS`): `boca` y `ojos` se abren, `cejas` se alzan,
`pena` sube la punta de adentro de cada ceja (lo que separa el miedo de la sorpresa) y
`mirada` lleva los ojos a un lado, en grados y con el signo de `giro`. Todo en las medidas de
la cabeza (`kushim.PERFIL`).
"""
import math

import numpy as np

from taller import cabeza3d, cuerpo3d
from taller.actuacion import pista
from taller.esqueleto import hueso

SIEN = (480.0, 600.0)  # donde gira la quijada, delante de la oreja
LABIOS = (766.0, 782.0, 86.0)  # la rendija: hasta dónde entra (x), su altura y su medio ancho
HUECO = 12.0  # media altura de lo hueco con la boca cerrada
CRANEO = (430.0, 420.0)  # alrededor de él resbala la piel de la frente
CEJA = (740.0, 405.0, 85.0, 150.0)  # x, y y z de su mitad, y la z de su punta de afuera

# Perilla: [(hueso, giro, grados con la perilla en 1)]. El signo: a favor de las manecillas.
GIROS = {
    "boca": [("quijada", "flexion", 22.0)],
    "ojos": [("parpado-arriba", "flexion", -24.0), ("parpado-abajo", "flexion", 8.0)],
    "cejas": [("cejas", "flexion", -7.0)],
    "pena": [("ceja-derecha", "flexion", 16.0), ("ceja-izquierda", "flexion", 16.0)],
    "mirada": [("ojo-derecho", "abduccion", 1.0), ("ojo-izquierdo", "abduccion", 1.0)],
}
# Hasta dónde, estimado: la quijada abre unos 5 cm entre dientes, que con su largo son 28°.
LIMITES = {"quijada": [0.0, 28.0], "parpado-arriba": [-30.0, 25.0], "parpado-abajo": [-10.0, 12.0], "cejas": [-10.0, 5.0],
           "ceja-derecha": [-15.0, 22.0], "ceja-izquierda": [-15.0, 22.0], "ojo-derecho": [-40.0, 40.0], "ojo-izquierdo": [-40.0, 40.0]}
LADOS = {"derech": 1, "izquierd": -1}


def _suave(x, desde, hasta):
    t = np.clip((x - desde) / (hasta - desde), 0, 1)
    return t * t * (3 - 2 * t)


def _quijada(P, redonda=True):
    """Cuánto va cada punto con la quijada: un corte limpio en la rendija de los labios, que
    se difumina hacia las mejillas, y nada detrás de la sien ni en la garganta. `redonda`:
    los dos labios se juntan a medio camino en la comisura, y la boca se abre en óvalo."""
    x, y, z = P.T
    dentro, alto, ancho = LABIOS
    lejos = np.hypot(np.maximum(np.abs(z) - ancho, 0), np.maximum(dentro - x, 0))
    linea = np.interp(x, (SIEN[0], dentro), (SIEN[1] + 60, alto))
    difumina = np.clip(0.8 * lejos, 1.0, 120.0)
    w = _suave(y - linea, -difumina, difumina)
    if redonda:
        w = w + (0.5 - w) * np.minimum((z / ancho) ** 2, 1) * (1 - _suave(np.abs(y - linea), 0, 90))
    return w * _suave(x, 440, 620) * (1 - _suave(y, 1010, 1180))


def _parpados(P, centro, radio, z_ojo):
    """(arriba, abajo): de 1 en el filo a 0 donde el párpado se vuelve cuenca."""
    x, y, z = P.T
    r = np.sqrt((x - centro[0]) ** 2 + (y - centro[1]) ** 2 + (np.abs(z) - z_ojo) ** 2) / radio
    cerca = (1 - _suave(r, 1.12, 1.5)) * _suave(x, centro[0] - 10, centro[0] + 20)
    # El filo está a la altura del centro o un poco abajo; de ahí a la ceja, cada vez menos.
    arriba = _suave(y, centro[1] - 1.05 * radio, centro[1] - 0.35 * radio) * (y < centro[1] + 0.16 * radio)
    abajo = (1 - _suave(y, centro[1] + 0.45 * radio, centro[1] + 1.0 * radio)) * (y >= centro[1] + 0.16 * radio)
    return cerca * arriba, cerca * abajo


def _cejas(P):
    """Cuánto resbala la piel de la frente, más en la ceja y nada en el ojo ni en el pelo."""
    x, y, _ = P.T
    return _suave(x, 560, 680) * _suave(y, 190, 330) * (1 - _suave(y, 408, 436))


def poner(nombre, asset, k, ox, oy):
    """Le pone a una pieza de la cabeza (`kushim.cabeza`, a escala `k` y corrida) los huesos
    que la mueven. Las que no son de la cara se quedan igual."""
    from taller.personajes.kushim import cabeza_3d
    P = (np.array(asset["vertices"]) - [ox, oy, 0]) / k
    globos, centro, radio = cabeza3d.ojos(cabeza_3d()[0])
    z_ojo = float(np.abs(globos[0][:, 2]).max() - radio)
    lado = np.sign(P[:, 2])
    pesos = {}
    if nombre in ("cabeza", "barba", "mechas barba"):
        pesos["quijada"] = _quijada(P)
    if nombre == "boca":
        pesos["quijada"] = np.clip((P[:, 1] - LABIOS[1] + HUECO) / (2 * HUECO), 0, 1)
    if nombre == "cabeza":
        # La piel que une los labios se corta: abierta la boca, taparía los dientes.
        T = np.array(asset["triangulos"])
        lejos = np.abs(P[T].mean(1) - [LABIOS[0] + 20, LABIOS[1], 0]) > [60, 40, LABIOS[2]]
        asset["triangulos"] = T[lejos.any(1) | (np.ptp(_quijada(P, False)[T], axis=1) < 0.5)].tolist()
        pesos["parpado-arriba"], pesos["parpado-abajo"] = _parpados(P, centro, radio, z_ojo)
    if nombre in ("cabeza", "cejas"):
        alza = _cejas(P) * 0.85 if nombre == "cabeza" else np.ones(len(P))
        # La piel se reparte: arriba resbala con la frente, en la ceja también gira con ella.
        gira = alza * (_suave(P[:, 1], 300, 390) if nombre == "cabeza" else 1.0)
        pesos["cejas"] = alza - gira
        for n, l in LADOS.items():
            pesos[f"ceja-{n}a"] = gira * (0.5 + 0.5 * np.clip(l * P[:, 2] / 14, -1, 1))
    if nombre == "ojos":
        for n, l in LADOS.items():
            pesos[f"ojo-{n}o"] = (lado == l) * 1.0
    if not pesos:
        return asset
    eje_z, en = (0, 0, 1), lambda x, y, z=0.0: (ox + k * x, oy + k * y, k * z)
    donde = {"quijada": (en(*SIEN), eje_z), "parpado-arriba": (en(*centro), eje_z), "parpado-abajo": (en(*centro), eje_z), "cejas": (en(*CRANEO), eje_z)}
    for n, l in LADOS.items():
        donde[f"ceja-{n}a"] = (en(CEJA[0], CEJA[1], l * CEJA[3]), (-l, 0, 0))  # positivo: sube la punta de adentro
        donde[f"ojo-{n}o"] = (en(*centro, l * z_ojo), (0, 1, 0))
    asset["huesos"] = [hueso(h, "cejas" if h.startswith("ceja-") else None, donde[h][0], enumerate(w),
                             **{"abduccion" if h.startswith("ojo") else "flexion": (donde[h][1], LIMITES[h])}) for h, w in pesos.items()]
    return asset


def boca():
    """Lo de adentro, que solo se ve con la boca abierta: (hueco, dientes de arriba),
    cada uno (vértices, triángulos). Cerrada, caben dentro de los labios; el hueco se estira
    entre los dos al bajar la quijada (`poner`)."""
    dentro, alto, ancho = LABIOS
    z = np.linspace(-ancho - 5, ancho + 5, 15)
    corte = np.r_[np.c_[dentro - 2 - 25 * (z / ancho) ** 2, z],  # el arco de los labios visto desde arriba
                   np.c_[np.full(7, dentro - 130), np.linspace(ancho, -ancho, 7)]]
    hueco = cuerpo3d.tubo(np.stack([np.c_[corte[:, 0], np.full(len(corte), y), corte[:, 1]] for y in np.linspace(alto - HUECO, alto + HUECO, 5)]))
    z = np.linspace(-50, 50, 17)
    arco = lambda y, x: np.c_[x - 25 * (z / 50) ** 2, np.full(17, y), z]
    dientes = cuerpo3d.pared(*(np.stack([arco(y, x) for y in np.linspace(alto - 32, alto + 24, 3)]) for x in (dentro + 34, dentro + 22)))
    return cuerpo3d.positiva(*hueco), cuerpo3d.positiva(*dientes)


HUESOS = {"cabeza": ("quijada", "parpado-arriba", "parpado-abajo", "cejas", "ceja-derecha", "ceja-izquierda"), "barba": ("quijada",),
          "mechas-barba": ("quijada",), "boca": ("quijada",), "cejas": ("cejas", "ceja-derecha", "ceja-izquierda"), "ojos": ("ojo-derecho", "ojo-izquierdo")}


def gesto(**perillas):
    """Las pistas de un gesto: por perilla, sus claves [(segundo, valor)]."""
    salida = []
    for n, claves in perillas.items():
        for h, giro, grados in GIROS[n]:
            ks = [(t, round(grados * v, 3)) for t, v in claves]
            salida += [dict(pista(giro, *ks, pieza=q), hueso=h) for q, suyos in HUESOS.items() if h in suyos]
    return salida


def jadeo(duracion, fps, cada=0.6, entre=0.35, hasta=1.0, inicio=0.0):
    """La boca al respirar corriendo, una vez por ciclo (`cada`): entra el aire de golpe y sale
    despacio. Claves de `boca`, entre `entre` y `hasta`."""
    onda = lambda f: (1 - math.cos(math.pi * f / 0.35)) / 2 if f < 0.35 else (1 + math.cos(math.pi * (f - 0.35) / 0.65)) / 2
    return [(i / fps, round(entre + (hasta - entre) * onda((i / fps / cada + inicio) % 1), 3)) for i in range(round(duracion * fps) + 1)]
