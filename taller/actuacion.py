"""Actuación por reglas: pistas de mirada, parpadeo y boca a partir de una lista corta
de momentos. Nada se aprende ni se graba: el mismo guion da las mismas pistas.
"""
import unicodedata

CUADRO = 1 / 12  # las sustituciones van a doses


def bezier(x1, x2, u):
    """cubic-bezier(x1, 0, x2, 1) en u, como las pistas."""
    a, b = 0.0, 1.0
    for _ in range(50):
        s = (a + b) / 2
        if 3 * (1 - s) ** 2 * s * x1 + 3 * (1 - s) * s * s * x2 + s ** 3 < u:
            a = s
        else:
            b = s
    return 3 * (1 - s) * s * s + s ** 3


def pista(parametro, *claves, pieza=None, curva="ease-in-out"):
    return {"parametro": parametro, **({"pieza": pieza} if pieza else {}), "keyframes": [dict(t=round(t, 4), valor=v, curva=curva) for t, v in claves]}


def valor(pistas, parametro, t, pieza=None, fijo=0.0):
    """Lo que vale una pista lineal o `ease-in-out` en `t`, como en el núcleo."""
    ks = next((p["keyframes"] for p in pistas if p["parametro"] == parametro and p.get("pieza") == pieza), None)
    if ks is None:
        return fijo
    if t <= ks[0]["t"]:
        return ks[0]["valor"]
    for a, b in zip(ks, ks[1:]):
        if t < b["t"]:
            u = (t - a["t"]) / (b["t"] - a["t"])
            return a["valor"] + (b["valor"] - a["valor"]) * (u if a["curva"] == "lineal" else bezier(0.42, 0.58, u))
    return ks[-1]["valor"]


def sustituir(nombres, cual, duracion):
    """Pistas `visible` de varios dibujos que se turnan: `cual(t)` dice cuál toca (o
    ninguno) en cada dibujo de la toma."""
    n = round(duracion / CUADRO)
    toca = [cual((i + 0.5) * CUADRO) for i in range(n)]
    salida = []
    for nombre in nombres:
        ve = [int(x == nombre) for x in toca]
        claves = [(i * CUADRO, v) for i, v in enumerate(ve) if i == 0 or v != ve[i - 1]]
        salida.append(pista("visible", *claves, pieza=nombre, curva="escalon"))
    return salida


def mirada(*momentos, pieza="iris", salto=1 / 12):
    """Los ojos no se deslizan: saltan en un par de cuadros y se quedan. Cada momento es
    (t, x, y) en pixeles del lienzo; con un cuarto valor, ese salto dura eso (para
    seguir la cara mientras gira sin dejar de ver lo mismo)."""
    xs, ys = [momentos[0][:2]], [(momentos[0][0], momentos[0][2])]
    for t, x, y, *resto in momentos[1:]:
        d = resto[0] if resto else salto
        xs += [(t, xs[-1][1]), (t + d, x)]
        ys += [(t, ys[-1][1]), (t + d, y)]
    return [pista("mueve_x", *xs, pieza=pieza), pista("mueve_y", *ys, pieza=pieza)]


def parpadeo(cierres, bajos=(), cerrados=()):
    """`cual` para los párpados: en cada cierre, medio, cerrado, medio. `bajos` y
    `cerrados`: tramos (desde, hasta) con el párpado a medias o cerrado."""
    def cual(t):
        if any(a <= t < b for a, b in cerrados) or any(CUADRO <= t - c < 2 * CUADRO for c in cierres):
            return "parpado-cerrado"
        if any(a <= t < b for a, b in bajos) or any(0 <= t - c < 3 * CUADRO for c in cierres):
            return "parpado-medio"
        return None
    return cual


def visemas(texto):
    """Qué boca lleva cada sonido y cuánto pesa su duración. En español casi basta la
    ortografía: la h no suena y la u de que, qui, gue, gui tampoco."""
    t = texto.lower()
    salida = []
    for i, letra in enumerate(t):
        base = unicodedata.normalize("NFD", letra)[0]
        sigue = unicodedata.normalize("NFD", t[i + 1:i + 2] or " ")[0]
        if base == "h" or (base == "u" and t[i - 1:i] in ("q", "g") and sigue in "ei" and letra != "ü"):
            continue
        tonica = 1.5 if letra in "áéíóú" else 1.0
        if base in "aou":
            salida.append((f"boca-{base}", 1.25 * tonica))
        elif base in "ei":
            salida.append(("boca-e", 1.15 * tonica))
        elif base in "bpm":
            salida.append((None, 0.9))  # labios juntos: la boca del rostro
        elif base.isalpha():
            salida.append(("boca-n", 0.6))
        elif base in ",.":
            salida.append((None, 2.0))
    return salida


def habla(texto, inicio, duracion):
    """`cual` de una frase: reparte la duración entre sus sonidos."""
    v = visemas(texto)
    total = sum(p for _, p in v)
    cortes, t = [], inicio
    for nombre, peso in v:
        t += duracion * peso / total
        cortes.append((t, nombre))
    return lambda t: next((n for fin, n in cortes if t < fin), None) if inicio <= t < inicio + duracion else None
