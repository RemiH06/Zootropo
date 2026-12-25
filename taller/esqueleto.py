"""El esqueleto: hasta dónde gira cada articulación, con su fuente, y los huesos de una
malla en el formato del núcleo.

Los ángulos son los de la anatomía: 0 es la postura de pie con el brazo colgando y la
palma hacia el cuerpo. Un límite marca lo imposible, no lo típico: donde las fuentes no
coinciden va la más amplia. Quien recorta es el núcleo (`capas/limites.rs`), para que
ninguna pista se lo salte; aquí se escriben y se pasan al cero de cada dibujo.
"""
import math

import numpy as np

AAOS = "AAOS, tabla de Hendriks y otros, PRS Global Open 2020, suplemento 1"
CDC = "CDC, Normal Joint Range of Motion Study (Soucie y otros, 2011)"
NASA = "FAA HFDS 14.3.3.2.1 (NASA-STD-3000), percentil 95"
JBCR = "J. Burn Care Res. 2018, 39(4):604, tabla 1"
WIKEM = "WikEM, de Luttgens y Hamilton, 1997"
V232 = "resolvedor del agarre, plan.md V2-32"
ESTIMADO = "estimado: sin fuente"
PERRO = "Formenton y otros, Front. Vet. Sci. 2019, 6:424, tabla 2 (20 perros, goniómetro)"

# (articulación, giro): (de, a, fuente), en grados.
LIMITES = {
    ("cuello", "giro"): (-80, 80, WIKEM),  # lo que suman el cuello y la cabeza
    ("cuello", "flexion"): (-75, 60, WIKEM),
    ("hombro", "flexion"): (-60, 180, AAOS),
    ("hombro", "abduccion"): (-40, 180, AAOS),
    ("hombro", "torsion"): (-90, 90, WIKEM),  # positiva, hacia afuera
    ("codo", "flexion"): (0, 150, V232),
    ("antebrazo", "torsion"): (-80, 90, CDC),  # positiva, supinación
    ("muneca", "flexion"): (-70, 80, V232),
    ("muneca", "abduccion"): (-20, 30, V232),  # positiva, hacia el meñique
    ("nudillo", "flexion"): (-20, 90, JBCR),
    ("nudillo", "abduccion"): (-25, 25, ESTIMADO),
    ("medio", "flexion"): (0, 100, JBCR),
    ("punta", "flexion"): (0, 70, JBCR),
    ("pulgar", "flexion"): (-60, 0, AAOS),  # abducción radial: 0, junto a la palma
    ("pulgar", "abduccion"): (0, 120, ESTIMADO),  # vuelta de la oposición: 0, en el plano de la palma
    ("pulgar medio", "flexion"): (0, 60, JBCR),
    ("pulgar punta", "flexion"): (0, 80, JBCR),
    ("cadera", "flexion"): (-30, 120, f"{WIKEM}; {AAOS}"),
    ("rodilla", "flexion"): (0, 145, NASA),
    ("tobillo", "flexion"): (-50, 30, f"{AAOS}; {WIKEM}"),  # positiva, dorsal
    ("dedos del pie", "flexion"): (-70, 45, AAOS),
    # La bestia: brazos de persona (arriba) y patas que pisan con los dedos. En cadera y
    # corva, 0 es el hueso en línea con el de antes (180° en el goniómetro de la fuente; en la
    # cadera, con la recta del isquion al sacro) y va lo más amplio entre perro y persona.
    ("pata cadera", "flexion"): (-30, 122, f"{PERRO}; {WIKEM}"),
    ("pata cadera", "abduccion"): (-25, 45, ESTIMADO),
    ("pata cadera", "torsion"): (-45, 50, ESTIMADO),
    ("corva", "flexion"): (-8, 141, PERRO),
    ("pata dedos", "flexion"): (-90, 45, ESTIMADO),
    ("garra nudillo", "flexion"): (-80, 90, f"{JBCR}; hacia atrás, {ESTIMADO}"),  # camina en las yemas
    ("lomo", "flexion"): (-20, 25, ESTIMADO),  # cada una de sus dos articulaciones
    ("cruz", "flexion"): (-60, 45, ESTIMADO),  # la base del cuello, y otro tanto a la mitad
    ("nuca", "flexion"): (-15, 100, ESTIMADO),  # 0, la cara en línea con el cuello
    ("quijada", "flexion"): (0, 40, ESTIMADO),
}


def limite(articulacion, giro, dibujado=0.0):
    """El rango contado desde como está dibujada (`dibujado`, grados anatómicos). El
    dibujo manda: si ya se pasa, el límite se abre hasta él."""
    a, b, _ = LIMITES[articulacion, giro]
    return [round(min(a - dibujado, 0.0), 2), round(max(b - dibujado, 0.0), 2)]


def _al_reves(l):
    return [-l[1] or 0.0, -l[0] or 0.0]


# De perfil, viendo a la derecha: `rotacion` va a favor de las manecillas. Doblar la
# rodilla o el cuello hacia adelante la sube; levantar el muslo o el pie, la baja.
def _perfil():
    pierna = {"muslo": _al_reves(limite("cadera", "flexion")), "pantorrilla": limite("rodilla", "flexion"),
              "pie": _al_reves(limite("tobillo", "flexion")), "dedos-pie": limite("dedos del pie", "flexion")}
    piezas = {f"{q}-{lado}": dict(rotacion=l) for q, l in pierna.items() for lado in ("cercana", "lejana")}
    # El cuello se reparte entre dos piezas; la cabeza voltea más que la base (estimado).
    flexion = [v / 2 for v in limite("cuello", "flexion")]
    for pieza, parte in (("cabeza", 50 / 80), ("cuello", 30 / 80)):
        piezas[pieza] = dict(giro=[v * parte for v in limite("cuello", "giro")], rotacion=flexion)
    return piezas


def limitar(m):
    """Pone sus `limites` a las piezas infladas del motivo que son una articulación."""
    for pieza, limites in _perfil().items():
        if pieza in m.piezas:
            m.piezas[pieza]["limites"] = limites
    return m


def rotacion(eje, grados):
    """Matriz de `grados` alrededor de `eje` (Rodrigues), como en el núcleo."""
    x, y, z = np.asarray(eje, float) / np.linalg.norm(eje)
    c, s = math.cos(math.radians(grados)), math.sin(math.radians(grados))
    K = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]])
    return np.eye(3) + s * K + (1 - c) * K @ K


def hueso(ident, padre, cabeza, pesos, sigue=None, **giros):
    """Un hueso para el asset de la malla. `giros`: flexion, abduccion o torsion, cada uno
    (eje, límite). `sigue`: (hueso, fracción) para un auxiliar que no se anima y hace esa
    fracción de la flexión de otro."""
    h = dict(id=ident, **({"padre": padre} if padre else {}), cabeza=[round(float(x), 2) for x in cabeza])
    for g, (eje, l) in giros.items():
        h[g] = dict(eje=[round(float(x), 5) for x in eje], limite=l)
    if sigue:
        h["sigue"] = dict(hueso=sigue[0], fraccion=sigue[1])
    h["pesos"] = [[int(v), round(float(w), 4)] for v, w in pesos if w > 0]
    return h


# --- La mano -------------------------------------------------------------------------
# Los huesos de los dedos de `manos.posar`: mismos ejes y el mismo orden de giros. `M`
# lleva los ejes de la mano (s, w, n) al dibujo, en columnas; si los voltea (una mano en
# el lienzo, con y hacia abajo), el eje de un giro cambia de signo.


def _angulo(d, n, e):
    """Cuánto dobla `d` hacia la palma desde el plano de la mano, en grados."""
    return math.degrees(math.atan2(-(d @ n), d @ e))


def huesos_de_la_mano(H, M, lugar, pesos, padre=None):
    """Los de los cinco dedos. `H`: los de `manos._malla`; `lugar(p)`: un punto de la mano
    en el dibujo; `pesos(k)`: los (vértice, peso) del hueso `k`."""
    signo = 1 if np.linalg.det(M) > 0 else -1
    eje = lambda a: signo * (M @ a)
    s, _, n = np.eye(3)
    salida = []
    for i in range(1, 6):
        antes = 0.0  # lo que ya dobla el hueso anterior en la malla en reposo
        for j in (1, 2, 3):
            k = f"finger{i}-{j}.R"
            d = H[k]["cola"] - H[k]["cabeza"]
            plano = d - n * (d @ n)
            dobla = _angulo(d, n, plano / np.linalg.norm(plano))
            abre = math.degrees(math.atan2(d[1], d[0]))
            if i == 1 and j == 1:
                vuelta = math.degrees(math.atan2(-d[2], d[1]))
                giros = dict(flexion=(eje(-n), limite("pulgar", "flexion", -abre)), abduccion=(eje(-s), limite("pulgar", "abduccion", vuelta)))
            elif i == 1:
                giros = dict(flexion=(eje(np.cross(n, d)), limite(("pulgar medio", "pulgar punta")[j - 2], "flexion", dobla - antes)))
            else:
                giros = dict(flexion=(eje(np.cross(n, d)), limite(("nudillo", "medio", "punta")[j - 1], "flexion", dobla - antes)))
                if j == 1:
                    giros["abduccion"] = (eje(n), limite("nudillo", "abduccion", abre))
            antes = dobla
            salida.append(hueso(dedo(i, j), padre if j == 1 else dedo(i, j - 1), lugar(H[k]["cabeza"]), pesos(k), **giros))
    return salida


def dedo(i, j):
    """El hueso `j` (1, el nudillo) del dedo `i` (1, el pulgar)."""
    return f"{('pulgar', 'indice', 'medio', 'anular', 'menique')[i - 1]}-{j}"


def angulos_de_la_mano(dedos, pulgar, junta=0.0):
    """Una pose de `manos` (ver `manos.SUELTA`) en ángulos por hueso: {(hueso, giro):
    grados}."""
    from taller.manos import _malla
    H = _malla()[2]
    salida = {}
    for i, f in dedos.items():
        d = H[f"finger{i}-1.R"]["cola"] - H[f"finger{i}-1.R"]["cabeza"]
        salida[dedo(i, 1), "abduccion"] = -junta * math.degrees(math.atan2(d[1], d[0]))
        salida.update({(dedo(i, j), "flexion"): g for j, g in zip((1, 2, 3), f)})
    opone, cierra, medio, punta = pulgar
    salida.update({(dedo(1, 1), "abduccion"): -opone, (dedo(1, 1), "flexion"): cierra, (dedo(1, 2), "flexion"): medio, (dedo(1, 3), "flexion"): punta})
    return salida
