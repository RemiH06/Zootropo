"""El esqueleto de la bestia: dónde gira cada hueso, hasta dónde, y los ángulos con que llega
a las posturas del dibujo que Remi aprobó (`bestia.CARRERA` y `bestia.ERGUIDA`).

El tronco es una cadena de piezas (`TRONCO`) y cada miembro, una malla con huesos. Los
brazos son de persona, alargados: mismos huesos, ejes y límites que `brazo3d`. Las patas
pisan con los dedos, como las de un perro. En reposo está erguida y los brazos cuelgan.

Las medidas van en centímetros con la altura hacia arriba, como en el dibujo; `px` las pasa
al lienzo (x adelante, y hacia abajo, z hacia quien mira, la derecha de la bestia).
"""
import functools
import math

import numpy as np
from scipy.optimize import least_squares

from taller import brazo3d
from taller.esqueleto import hueso, limite
from taller.personajes.bestia import CARRERA, ERGUIDA, HUESOS

K = 2.5  # pixeles del lienzo por centímetro
ANCHO, ALTO, OX, SUELO = 900, 1840, 300, 1700
POSTURAS = {"erguida": ERGUIDA, "carrera": CARRERA}
# Cuánto mete la pelvis bajo el lomo: sin esto, la pata que va adelante al correr pide más
# cadera de la que un perro tiene.
METE_PELVIS = {"erguida": 0.0, "carrera": 10.0}
ABRE_PIES = {"erguida": 22.0, "carrera": 45.0}  # cm de la línea media a cada planta, si se puede


def px(x, alto, z=0.0):
    return np.array([OX + x * K, SUELO - alto * K, z * K])


# --- Tronco -----------------------------------------------------------------------------
CADERA, HOMBROS = ERGUIDA["cadera"], ERGUIDA["hombro"]
_EJE = np.subtract(HOMBROS, CADERA) / math.dist(HOMBROS, CADERA)


def tr(a, b, z=0.0):
    """Un punto del tronco en reposo, al lienzo: `a` cm de la cadera hacia los hombros y `b`
    hacia el lomo."""
    return px(CADERA[0] + _EJE[0] * a - _EJE[1] * b, CADERA[1] + _EJE[1] * a + _EJE[0] * b, z)


NUCA = np.array(ERGUIDA["nuca"], float)
_CRANEO = math.radians(ERGUIDA["craneo"])


def en_craneo(x, y, z=0.0):
    """De centésimas del largo del cráneo (nuca en el origen, nariz hacia +x) al lienzo."""
    e, c, s = HUESOS["craneo"] / 100, math.cos(_CRANEO), math.sin(_CRANEO)
    return px(NUCA[0] + e * (x * c - y * s), NUCA[1] + e * (x * s + y * c), e * z)


# La línea de las vértebras: sacro, lomo, tórax y cuello, por sus articulaciones.
PIVOTES = {"cadera": px(*CADERA), "lomo": tr(30, 21), "torax": tr(78, 27), "cuello": tr(158, 20), "cuello-alto": px(44, 424), "cabeza": px(*NUCA), "quijada": en_craneo(18, -8)}
TRONCO = list(PIVOTES)  # cada una cuelga de la anterior
Z_CADERA, Z_HOMBRO = 15.0, 30.0
HOMBRO = px(24, 390)


def _baja(v):
    """Cuánto apunta hacia abajo un tramo, en grados desde el frente."""
    return math.degrees(math.atan2(v[1], v[0]))


def limites_del_tronco():
    """{pieza: rango de `rotacion`}; positiva, hacia adelante y abajo."""
    cuello = _baja(PIVOTES["cabeza"] - PIVOTES["cuello-alto"])
    return {"lomo": limite("lomo", "flexion"), "torax": limite("lomo", "flexion"),
            "cuello": limite("cruz", "flexion"), "cuello-alto": limite("cruz", "flexion"),
            "cabeza": limite("nuca", "flexion", -ERGUIDA["craneo"] - cuello), "quijada": limite("quijada", "flexion", -ERGUIDA["quijada"])}


def mundo_tronco(giros):
    """{pieza: (R, t)} con cada pieza girada sobre su pivote (`rotacion` del núcleo, a favor
    de las manecillas)."""
    R, t, salida = np.eye(3), np.zeros(3), {}
    for pieza, c in PIVOTES.items():
        a = math.radians(giros.get(pieza, 0.0))
        r = np.array([[math.cos(a), -math.sin(a), 0], [math.sin(a), math.cos(a), 0], [0, 0, 1]])
        R, t = R @ r, R @ (c - r @ c) + t
        salida[pieza] = R, t
    return salida


# --- Patas ------------------------------------------------------------------------------
# En reposo, cuánto va hacia adelante de la vertical cada hueso: fémur, tibia y metatarso.
RUMBO = (26.0, -50.0, 18.0)
DEDOS_PATA = ((0.0, 10.0), (15.0, 5.5), (24.0, 4.5), (43.0, 0.5))  # (adelante, alto) de la planta a la punta de la garra


@functools.cache
def pata():
    """(huesos sin pesos, puntos en reposo) de la pata derecha: cadera, rodilla, corva,
    planta, y de los dedos `falange` y `punta`."""
    p = [px(*CADERA, Z_CADERA)]
    for g, l in zip(RUMBO, ("muslo", "cana", "metatarso")):
        a = math.radians(g)
        p.append(p[-1] + K * HUESOS[l] * np.array([math.sin(a), math.cos(a), 0.0]))
    cadera, rodilla, corva, planta = p
    falange, uña, punta = (np.array([planta[0] + x * K, SUELO - y * K, planta[2]]) for x, y in DEDOS_PATA[1:])
    femur = (rodilla - cadera) / np.linalg.norm(rodilla - cadera)
    sacro = tr(24, 22) - tr(-24, -2)  # del isquion al sacro
    recta = 90 - _baja(femur) - (90 - _baja(-sacro))  # el fémur contra la prolongación de la pelvis
    a, b, c = RUMBO
    dedos = _baja(planta - corva) - _baja(falange - planta)  # lo que ya van hacia arriba
    x, z = (1, 0, 0), np.array((0, 0, 1))
    huesos = [
        hueso("femur", None, cadera, [], flexion=(-z, limite("pata cadera", "flexion", recta)), abduccion=(x, limite("pata cadera", "abduccion")), torsion=(-femur, limite("pata cadera", "torsion"))),
        hueso("tibia", "femur", rodilla, [], flexion=(z, limite("rodilla", "flexion", a - b))),
        hueso("metatarso", "tibia", corva, [], flexion=(-z, limite("corva", "flexion", c - b))),
        hueso("dedos", "metatarso", planta, [], flexion=(z, limite("pata dedos", "flexion", -dedos))),
        hueso("garras", "dedos", uña, [], flexion=(z, limite("punta", "flexion"))),
    ]
    return huesos, dict(cadera=cadera, rodilla=rodilla, corva=corva, planta=planta, falange=falange, uña=uña, punta=punta)


# --- Brazos -----------------------------------------------------------------------------
DEDOS = {"indice": (10.5, 0.95), "medio": (3.5, 1.05), "anular": (-3.5, 1.0), "menique": (-10.5, 0.85)}  # (hacia el índice, escala)
FALANGES = (24.0, 20.0, 32.0)  # la última, con su garra


@functools.cache
def brazo():
    """(huesos sin pesos, puntos en reposo) del brazo derecho: colgando, con la palma hacia
    el cuerpo. Los cuatro dedos, sin pulgar."""
    hombro = HOMBRO + [0, 0, Z_HOMBRO * K]
    baja = lambda p, l: p + [0, l * K, 0]
    codo = baja(hombro, HUESOS["humero"])
    muneca = baja(codo, HUESOS["antebrazo"])
    palma = baja(muneca, HUESOS["palma"])
    E = brazo3d.EJES
    omoplato, humero = brazo3d.limites_del_hombro()
    huesos = [
        hueso("omoplato", None, hombro, [], **{g: (E[g], omoplato[g]) for g in ("flexion", "abduccion")}),
        hueso("humero", "omoplato", hombro, [], **{g: (E[g], humero[g]) for g in ("flexion", "abduccion", "torsion")}),
        hueso("antebrazo", "humero", codo, [], flexion=((0, 0, -1), limite("codo", "flexion"))),
        hueso("radio", "antebrazo", codo, [], torsion=((0, -1, 0), limite("antebrazo", "torsion"))),
        hueso("mano", "radio", muneca, [], flexion=((-1, 0, 0), limite("muneca", "flexion")), abduccion=((0, 0, 1), limite("muneca", "abduccion"))),
    ]
    puntos = dict(hombro=hombro, codo=codo, muneca=muneca, palma=palma)
    for d, (w, e) in DEDOS.items():
        p, antes = palma + [w * K, 0, 0], "mano"
        for j, (l, giro) in enumerate(zip(FALANGES, ("garra nudillo", "medio", "punta")), 1):
            huesos.append(hueso(f"{d}-{j}", antes, p, [], flexion=((-1, 0, 0), limite(giro, "flexion"))))
            puntos[f"{d}-{j}"], antes = p, f"{d}-{j}"
            p = baja(p, l * e)
        puntos[f"{d}-punta"] = p
    return huesos, puntos


def espejo(huesos):
    """Los del otro lado: el fondo se voltea y los ángulos de la anatomía quedan iguales."""
    voltea = lambda v, s: [round(a * b, 5) or 0.0 for a, b in zip(v, s)]
    return [{k: dict(v, eje=voltea(v["eje"], (-1, -1, 1))) if k in ("flexion", "abduccion", "torsion") else voltea(v, (1, 1, -1)) if k == "cabeza" else v for k, v in h.items()} for h in huesos]


# --- Posturas ---------------------------------------------------------------------------
def _llevado(mundo, de, p):
    R, t = mundo[de]
    return R @ p + t


def _posador(huesos):
    """`brazo3d._mundo` con los ejes ya calculados: el resolvedor posa miles de veces."""
    plan = []
    for h in huesos:
        ejes = []
        for g in ("abduccion", "flexion", "torsion"):
            if g in h:
                x, y, z = np.array(h[g]["eje"]) / np.linalg.norm(h[g]["eje"])
                C = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]])
                ejes.append(((h["id"], g), C, C @ C))
        plan.append((h["id"], h.get("padre"), np.array(h["cabeza"], float), ejes))
    I, cero = np.eye(3), np.zeros(3)

    def mundo(angulos):
        salida = {}
        for ident, padre, c, ejes in plan:
            R, t = salida.get(padre, (I, cero))
            r = I
            for q, C, CC in ejes:
                a = math.radians(angulos.get(q, 0.0))
                if a:
                    r = r @ (I + math.sin(a) * C + (1 - math.cos(a)) * CC)
            salida[ident] = R @ r, R @ (c - r @ c) + t
        return salida
    return mundo


def _resolver(huesos, libres, faltan, arranques):
    """Los ángulos {(hueso, giro): grados} de `libres`, dentro de sus límites, que hacen más
    chico lo que `faltan(mundo, ángulos)` mide en cm. Prueba cada arranque y deja el mejor."""
    por_id, usa = {h["id"]: h for h in huesos}, set()
    for h, _ in libres:  # solo los huesos que se mueven y de los que cuelgan
        while h:
            usa.add(h)
            h = por_id[h].get("padre")
    huesos = [h for h in huesos if h["id"] in usa]
    rangos = []
    for h, g in libres:
        a, b = por_id[h][g]["limite"]
        if h == "humero":  # el total: el omóplato pone su parte después (`brazo3d.ritmo`)
            a, b = limite("hombro", g)
        rangos.append((a, b))
    a, b = np.array(rangos).T
    mundo = _posador(huesos)

    def mide(v):
        q = dict(zip(libres, v.tolist()))
        return faltan(mundo(q), q)
    mejor = min((least_squares(mide, np.clip(x0, a + 1e-3, b - 1e-3), bounds=(a, b), x_scale=20.0, xtol=1e-5, ftol=1e-6, max_nfev=80) for x0 in arranques), key=lambda s: s.cost)
    return {q: round(float(v), 2) for q, v in zip(libres, mejor.x)}


@functools.cache
def postura(nombre):
    """(giros del tronco, {miembro: ángulos}, cuánto baja la cadera en pixeles)."""
    p = POSTURAS[nombre]
    baja = px(*p["cadera"]) - PIVOTES["cadera"]
    meta = lambda q: px(*q) - baja  # la cadera no se mueve: se mueve el mundo
    suelo = SUELO - baja[1]
    rumbo = lambda q: _baja(meta(q["hombro"]) - meta(q["cadera"]))
    pelvis = 0.0 if nombre == "erguida" else _baja(meta(p["hombro"]) - meta(p["cadera"])) - _baja(px(*HOMBROS) - px(*CADERA)) - METE_PELVIS[nombre]

    def cadena(mueven, fijos, de, punto, destino):
        """Los giros de dos piezas que llevan `punto` a `destino`, parejos si se puede."""
        L = limites_del_tronco()
        a, b = np.array([L[q] for q in mueven]).T
        def mide(v):
            q = _llevado(mundo_tronco({**fijos, **dict(zip(mueven, v))}), de, punto) - destino
            return [q[0] / K, q[1] / K, 0.01 * (v[0] - v[1])]
        return {**fijos, **{q: round(float(v), 2) for q, v in zip(mueven, least_squares(mide, [0.0, 0.0], bounds=(a, b), x_scale=10.0).x)}}
    giros = dict(cadera=round(pelvis, 2))
    if nombre != "erguida":  # erguida es el reposo
        giros = cadena(("lomo", "torax"), giros, "torax", px(*HOMBROS), meta(p["hombro"]))
        giros = cadena(("cuello", "cuello-alto"), giros, "cuello-alto", PIVOTES["cabeza"], meta(p["nuca"]))
        giros["cabeza"] = round(ERGUIDA["craneo"] - p["craneo"] - sum(giros.values()), 2)
        giros["quijada"] = round(ERGUIDA["quijada"] - p["quijada"], 2)
    mundo = mundo_tronco(giros)

    def al_reposo(pieza, puntos):
        """Los puntos del dibujo, vistos desde la pieza en reposo."""
        R, t = mundo[pieza]
        return [None if q is None else R.T @ (meta(q) - t) for q in puntos], R.T, lambda q: (suelo - (R @ q + t)[1]) / K
    apoyada = nombre == "carrera"
    miembros = {}
    for lado, sufijo in (("cercano", ""), ("lejano", "_lejos")):
        huesos, P = brazo()
        (_, codo, muneca, palma), R, alto = al_reposo("torax", p["brazo" + sufijo])
        libres = [("humero", "flexion"), ("humero", "abduccion"), ("humero", "torsion"), ("antebrazo", "flexion"), ("radio", "torsion"), ("mano", "flexion"), ("mano", "abduccion"), ("medio-1", "flexion"), ("medio-2", "flexion")]
        x, y = p["brazo" + sufijo][-1]  # del dibujo: hasta dónde llegan las garras
        punta = al_reposo("torax", [None, (x + 51, 0.5) if apoyada else (x - 10, y - 70)])[0][1]

        def mide_brazo(m, q):
            falta = lambda de, a, b, peso: peso * (_llevado(m, de, P[a]) - b)[:2] / K
            r = [*falta("humero", "codo", codo, 0.5), *falta("radio", "muneca", muneca, 1.0), *falta("mano", "palma", palma, 1.0)]
            indice = m["mano"][0] @ [1.0, 0.0, 0.0]
            r += [*falta("medio-2", "medio-punta", punta, 0.3)]
            if apoyada:  # la palma hacia el suelo, el índice hacia adentro y las garras en el hielo
                r += [6 * indice @ R[:, 1], 3 * (indice[2] + 1), 2 * (alto(_llevado(m, "medio-2", P["medio-punta"])) - 0.5)]
                r += [0.03 * (q["medio-1", "flexion"] + 50), 0.03 * (q["medio-2", "flexion"] - 50)]
            else:  # colgando: el dorso al frente y afuera, así los dedos caen y se ven los cuatro
                r += [*(4 * (m["mano"][0] @ [0.0, 0.0, 1.0] - R @ [0.6, -0.3, 0.74]))]
                r += [0.2 * min(_llevado(m, "mano", P["palma"])[2] / K - Z_HOMBRO, 0.0)]  # de su lado del cuerpo
                r += [0.03 * (q["medio-1", "flexion"] - 25), 0.03 * (q["medio-2", "flexion"] - 30)]
            return r + [0.005 * v for v in q.values()]
        q = _resolver(huesos, libres, mide_brazo, [(60, 60, 0, 90, -30, 0, 0, -50, 50), (100, 40, 60, 90, 0, 0, 0, -50, 50), (10, 15, 0, 50, 0, 0, 0, 25, 30)])
        q.update({(f"{d}-{j}", "flexion"): q[f"medio-{j}", "flexion"] for d in DEDOS for j in (1, 2)})
        miembros[f"brazo-{lado}"] = {h: round(float(v), 2) for h, v in brazo3d.ritmo(q).items()}

        huesos, Q = pata()
        (_, rodilla, corva, planta), R, alto = al_reposo("cadera", p["pierna" + sufijo])

        def mide_pata(m, q, alto=alto, R=R):
            falta = lambda de, a, b, peso: peso * (_llevado(m, de, Q[a]) - b)[:2] / K
            pie = _llevado(m, "dedos", Q["punta"]) - _llevado(m, "metatarso", Q["planta"])
            fondo = _llevado(m, "metatarso", Q["planta"])[2] / K
            return [20 * (1 - pie @ R[:, 0] / np.linalg.norm(pie)), 0.15 * (fondo - ABRE_PIES[nombre]),  # el pie al frente y de su lado
                    0.3 * min(_llevado(m, "femur", Q["rodilla"])[2] / K - Z_CADERA, 0.0),  # la rodilla no cruza al otro
                    *falta("femur", "rodilla", rodilla, 0.4), *falta("tibia", "corva", corva, 0.7), *(falta("metatarso", "planta", planta, 1.0) * [0.35, 1.0]),
                    2 * (alto(_llevado(m, "dedos", Q["punta"])) - 0.5), 2 * min(alto(_llevado(m, "metatarso", Q["planta"])) - 9, 0.0), *(0.005 * v for v in q.values())]
        libres = [("femur", "flexion"), ("femur", "abduccion"), ("femur", "torsion"), ("tibia", "flexion"), ("metatarso", "flexion"), ("dedos", "flexion")]
        miembros[f"pata-{lado}"] = _resolver(huesos, libres, mide_pata, [(0, 10, 0, 0, 0, 0), (40, 10, 0, 0, -30, -30), (105, 40, 40, 60, 0, 0)])
    return giros, miembros, float(baja[1])


def lugares(nombre):
    """{articulación: (x, y, z)} en cm, como en el dibujo, de la postura resuelta. Los del
    lado lejano, con el fondo negativo."""
    giros, miembros, baja = postura(nombre)
    tronco = mundo_tronco(giros)
    dibujo = POSTURAS[nombre]["cadera"][0] - CADERA[0]
    cm = lambda q, s=1: (round(float((q[0] - OX) / K + dibujo), 1), round(float((SUELO - baja - q[1]) / K), 1), round(float(s * q[2] / K), 1))
    salida = {q: cm(_llevado(tronco, q, c)) for q, c in PIVOTES.items()}
    de = {"brazo": (brazo, "torax", dict(hombro="omoplato", codo="humero", muneca="radio", palma="mano", punta="medio-3")),
          "pata": (pata, "cadera", dict(cadera="femur", rodilla="femur", corva="tibia", planta="metatarso", punta="garras"))}
    for miembro, angulos in miembros.items():
        cual, pieza, donde = de[miembro.split("-")[0]]
        huesos, P = cual()
        m = brazo3d._mundo(dict(huesos=huesos), angulos)
        for a, h in donde.items():
            q = P["medio-punta" if (a, cual) == ("punta", brazo) else a]
            salida[f"{miembro}:{a}"] = cm(_llevado(tronco, pieza, _llevado(m, h, q)), 1 if miembro.endswith("cercano") else -1)
    return salida
