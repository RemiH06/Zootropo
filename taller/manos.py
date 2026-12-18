"""Manos: sostener algo con las dos manos, puño cerrado sobre un asta y mano suelta, y
sus poses con nombre (`POSES`) con la mezcla entre ellas.

Al sostener, cada dedo es una pieza, así que su volumen y sus sombras los pone el motor.
"""
import functools
import math
import statistics

from taller.figura import miembro
from taller.lienzo import elipse, espejo, suave
from taller.paleta import mezcla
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


# --- Mano construida ------------------------------------------------------------------
# La construcción de George Bridgman («Constructive Anatomy», 1920, dominio público): la
# palma es una cuña y cada dedo tres falanges que se doblan en el mismo plano. Las medidas,
# en largos de mano (de la muñeca a la punta del medio). Los ejes de la mano: `s` de la
# muñeca a los nudillos, `w` del meñique al índice, `n` hacia el dorso.
PALMA = 0.53
FALANGES = (0.47, 0.30, 0.23)  # de lo que mide el dedo
#          largo, nudillo más cerca de la muñeca, dónde cruza la palma, radio, se abre (grados)
DEDO = dict(indice=(0.42, 0.03, 0.16, 0.052, 4), medio=(0.47, 0.0, 0.055, 0.055, 0),
            anular=(0.44, 0.025, -0.05, 0.05, -3), menique=(0.35, 0.075, -0.15, 0.043, -8))
PULGAR = ((0.08, 0.17, -0.06), (0.25, 0.17, 0.14), 0.058)  # base, largos (metacarpo, falanges), radio


def _norma(v):
    l = math.sqrt(sum(x * x for x in v)) or 1.0
    return tuple(x / l for x in v)


def _cadena(base, largos, direcciones):
    puntos = [base]
    for l, d in zip(largos, direcciones):
        puntos.append(tuple(p + l * q for p, q in zip(puntos[-1], d)))
    return puntos


def esqueleto(flexion, pulgar):
    """Puntos de la mano en sus ejes: {dedo: [nudillo, articulaciones, punta]}. `flexion`:
    {dedo: (nudillo, medio, punta)} en grados hacia la palma; `pulgar`: tres direcciones
    (metacarpo, falange, punta)."""
    huesos = {}
    for nombre, (largo, arco, w, _, abre) in DEDO.items():
        a, b, dirs = 0.0, math.radians(abre), []
        for f in flexion[nombre]:
            a += math.radians(f)
            dirs.append((math.cos(a) * math.cos(b), math.cos(a) * math.sin(b), -math.sin(a)))
        huesos[nombre] = _cadena((PALMA - arco, w, 0.0), [largo * f for f in FALANGES], dirs)
    base, largos, _ = PULGAR
    huesos["pulgar"] = _cadena(base, largos, [_norma(d) for d in pulgar])
    return huesos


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

    def __call__(self, p):
        """(x, y, z) en la imagen; z crece hacia quien mira."""
        s, w, n = p
        return tuple((self.o[i] if i < 2 else 0.0) + self.k * (s * self.es[i] + w * self.ew[i] + n * self.en[i]) for i in range(3))


def dibujar_mano(c, vista, huesos, piel, sombra, luz, dedos=None, palma=True, oculto=None, grueso=1.3, muneca=None):
    """Palma y dedos, del más lejano al más cercano. Cada dedo es un solo cuerpo que se
    angosta hacia la punta, con un filo oscuro que lo separa del de atrás, la luz por
    arriba y la sombra por abajo; se oscurece mientras más lejos queda. `dedos`: cuáles
    (todos con el pulgar si no se dice). `oculto(p)`: los puntos que no se ven (detrás de
    lo que agarran): el dedo se corta ahí. `grueso`: cuánto más gruesos que en la anatomía
    van los dedos (el estilo). `muneca`: puntos de la imagen que la palma también cubre
    (donde acaba el antebrazo, para que no quede un hueco)."""
    k = vista.k
    dorso = vista.en[2] > 0  # se ve el dorso: nudillos y uñas; si no, la palma
    partes = []
    if palma:
        caja = [(0.0, w, n) for w in (-0.15, 0.17) for n in (-0.06, 0.07)] + \
               [(PALMA - DEDO[d][1], DEDO[d][2] + e * grueso, n) for d, e in (("indice", 0.045), ("menique", -0.04)) for n in (-0.05, 0.06)]
        puntos = [vista(p) for p in caja]
        z = statistics.fmean(p[2] for p in puntos)
        partes.append((z, "palma", puntos + [(x, y, z) for x, y in (muneca or [])]))
        tenar = [vista(p) for p in ((0.05, 0.13, -0.08), (0.3, 0.17, -0.1), (0.2, 0.22, -0.09), (0.08, 0.2, -0.08), (0.18, 0.08, -0.08))]
        partes.append((statistics.fmean(p[2] for p in tenar), "tenar", tenar))
    for nombre in (dedos if dedos is not None else list(DEDO) + ["pulgar"]):
        puntos = [vista(p) for p in huesos[nombre]]
        corte = next((j for j, p in enumerate(puntos[1:], 1) if oculto and oculto(tuple((x + y) / 2 for x, y in zip(p, puntos[j - 1])))), len(puntos))
        puntos = puntos[:corte]
        if len(puntos) < 2:
            continue
        r = (PULGAR[2] if nombre == "pulgar" else DEDO[nombre][3]) * k * grueso
        radios = [r * (1.0, 0.92, 0.84, 0.74)[j] for j in range(len(puntos))]
        partes.append((statistics.fmean(p[2] for p in puntos), nombre, (puntos, radios)))
    zs = [z for z, _, _ in partes]
    lejos, cerca = min(zs), max(zs)
    for z, que, datos in sorted(partes, key=lambda t: t[0]):
        tono = mezcla(piel, sombra, 0.0 if cerca == lejos else 0.4 * (cerca - z) / (cerca - lejos))
        if que == "palma":
            c.forma(suave(_envolvente([(x, y) for x, y, _ in datos]), 6), tono)
            continue
        if que == "tenar":
            if not dorso:
                c.forma(suave(_envolvente([(x, y) for x, y, _ in datos]), 6), mezcla(tono, luz, 0.2))
            continue
        puntos, radios = datos
        eje = [(x, y) for x, y, _ in puntos]
        miembro(c, [(x, y, rr + max(1.5, 0.12 * rr)) for (x, y), rr in zip(eje, radios)], mezcla(tono, sombra, 0.75), 8)  # el filo
        cuerpo = miembro(c, [(x, y, rr) for (x, y), rr in zip(eje, radios)], tono, 8)
        if len(cuerpo) > 2:
            arriba, abajo = [], []
            for i, (x, y) in enumerate(cuerpo):
                a_, b_ = cuerpo[max(i - 1, 0)], cuerpo[min(i + 1, len(cuerpo) - 1)]
                dx, dy = b_[0] - a_[0], b_[1] - a_[1]
                l = math.hypot(dx, dy) or 1.0
                nx, ny = -dy / l, dx / l
                if ny > 0:  # la luz viene de arriba
                    nx, ny = -nx, -ny
                rr = radios[0] + (radios[-1] - radios[0]) * i / (len(cuerpo) - 1)
                arriba.append((x + nx * rr * 0.5, y + ny * rr * 0.5))
                abajo.append((x - nx * rr * 0.55, y - ny * rr * 0.55))
            trazo(c, arriba, max(2.0, radios[0] * 0.4), mezcla(tono, luz, 0.35), lambda t: 1 - 0.5 * t)
            trazo(c, abajo, max(2.0, radios[0] * 0.45), mezcla(tono, sombra, 0.45))
        for j in range(1, len(eje) - 1):  # las articulaciones: una arruga corta
            (x, y), rr = eje[j], radios[j]
            dx, dy = eje[j + 1][0] - eje[j - 1][0], eje[j + 1][1] - eje[j - 1][1]
            l = math.hypot(dx, dy) or 1.0
            trazo(c, [(x - dy / l * rr * 0.55, y + dx / l * rr * 0.55), (x + dx / l * rr * 0.15, y + dy / l * rr * 0.15), (x + dy / l * rr * 0.55, y - dx / l * rr * 0.55)], 2.0, mezcla(tono, sombra, 0.55))
        if dorso and nombre != "pulgar":  # el nudillo
            c.forma(elipse(eje[0][0], eje[0][1], radios[0] * 0.75, radios[0] * 0.6), mezcla(tono, luz, 0.3))
        if dorso and len(eje) == len(huesos[nombre]):  # la uña, sobre la punta
            (x0, y0), (x1, y1) = eje[-2], eje[-1]
            l = math.hypot(x1 - x0, y1 - y0) or 1.0
            q = (x1 - (x1 - x0) / l * radios[-1] * 0.6, y1 - (y1 - y0) / l * radios[-1] * 0.6)
            c.forma(elipse(q[0], q[1], radios[-1] * 0.6, radios[-1] * 0.5), mezcla(tono, luz, 0.45))


def _envolvente(puntos):
    """Casco convexo (cadena monótona), en el sentido de las agujas."""
    p = sorted(set(puntos))
    if len(p) < 3:
        return p

    def giro(o, a, b):
        return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    abajo, arriba = [], []
    for q in p:
        while len(abajo) >= 2 and giro(abajo[-2], abajo[-1], q) <= 0:
            abajo.pop()
        abajo.append(q)
    for q in reversed(p):
        while len(arriba) >= 2 and giro(arriba[-2], arriba[-1], q) <= 0:
            arriba.pop()
        arriba.append(q)
    return abajo[:-1] + arriba[:-1]


# Poses de la mano construida: flexión de cada dedo (nudillo, medio, punta) y el pulgar.
SUELTA = dict(flexion=dict(indice=(18, 28, 14), medio=(24, 36, 18), anular=(30, 42, 20), menique=(36, 46, 22)),
              pulgar=((0.85, 0.1, -0.5), (0.9, -0.1, -0.42), (0.82, -0.28, -0.5)))  # descansa junto al índice
PUNO = dict(pulgar=((0.68, 0.12, -0.64), (0.76, -0.47, -0.47), (0.67, -0.74, 0.07)))  # cierra sobre el índice y el medio


def mano_suelta(pieza, lado, codo, mano, piel, sombra, luz, largo=92, giro=-25):
    """La mano que cuelga a medio cerrar, vista desde la palma (es la del lado lejano): la
    palma con el pulgar (pieza `mano-<lado>`, gira en la muñeca) y los cuatro dedos
    (pieza `dedos-<lado>`, giran en los nudillos, encima: al cerrarse vienen hacia quien
    mira). El antebrazo va del `codo` a la `mano`."""
    vista = Vista(mano, largo, (mano[0] - codo[0], mano[1] - codo[1]), giro, (1, 0))
    huesos = esqueleto(SUELTA["flexion"], SUELTA["pulgar"])
    c = pieza(f"mano {lado}", padre=f"antebrazo-{lado}", grosor=0.6, pivote=list(mano))
    dibujar_mano(c, vista, huesos, piel, sombra, luz, dedos=["pulgar"])
    nudillo = vista((PALMA, 0.0, 0.0))
    c = pieza(f"dedos {lado}", padre=f"mano-{lado}", grosor=0.6, pivote=[nudillo[0], nudillo[1]])
    dibujar_mano(c, vista, huesos, piel, sombra, luz, dedos=list(DEDO), palma=False)


@functools.lru_cache
def rodear(radio, grueso=1.3):
    """La flexión de cada dedo que rodea un asta de `radio` (en largos de mano) apoyada en
    la palma: sus articulaciones quedan a un radio de asta más uno de dedo del eje, con
    los ángulos que mejor lo cumplen (de 5 en 5 grados). Devuelve la flexión y el eje
    del asta (s, n)."""
    eje = (PALMA - 0.05, -(0.06 + radio))
    flexion = {}
    for nombre, (_, _, _, r, _) in DEDO.items():
        lejos = radio + r * grueso

        def error(f):
            puntos = esqueleto({**{d: (0, 0, 0) for d in DEDO}, nombre: f}, PUNO["pulgar"])[nombre][1:]
            return sum((math.hypot(p[0] - eje[0], p[2] - eje[1]) - lejos) ** 2 for p in puntos)
        flexion[nombre] = min(((a, b, c) for a in range(0, 115, 5) for b in range(20, 125, 5) for c in range(10, 85, 5)), key=error)
    return flexion, eje


def puno(c, muneca, antebrazo, asta, radio, piel, sombra, luz, largo=105, giro=55):
    """Puño cerrado sobre un asta, visto desde los dedos: el asta (`asta`: un punto y hacia
    dónde sigue; el índice va de ese lado) cruza la palma bajo los nudillos y los dedos la
    rodean por delante. La mano agarra el asta donde le queda más cerca la `muneca`, del
    lado del `antebrazo` (dx, dy), y la palma llega hasta la muñeca. `giro`: grados que el
    puño rueda sobre el asta (positivo: se ven más los nudillos). Lo que queda detrás del
    asta no se dibuja."""
    (ox, oy), d = asta
    ax, ay = _norma(d)
    t = (muneca[0] - ox) * ax + (muneca[1] - oy) * ay
    agarre = (ox + ax * t, oy + ay * t)
    bx, by = antebrazo
    px, py = (-ay, ax) if -ay * bx + ax * by > 0 else (ay, -ax)
    g = math.radians(giro)
    vista = Vista((0.0, 0.0), largo, (px, py), 0, (ax, ay))
    vista.es = (px * math.cos(g), py * math.cos(g), math.sin(g))
    vista.ew = (ax, ay, 0.0)
    vista.en = (px * math.sin(g), py * math.sin(g), -math.cos(g))
    flexion, (s0, n0) = rodear(radio / largo)
    centro = (s0, 0.0, n0)  # donde el asta cruza la palma
    q = vista(centro)
    vista.o = (agarre[0] - q[0], agarre[1] - q[1])
    huesos = esqueleto(flexion, PUNO["pulgar"])
    z = vista(centro)[2]

    def oculto(p):
        return p[2] < z and abs((p[0] - agarre[0]) * -ay + (p[1] - agarre[1]) * ax) < radio * 1.05
    r = 0.14 * largo
    dibujar_mano(c, vista, huesos, piel, sombra, luz, oculto=oculto,
                 muneca=[(muneca[0] + px * r * e - bx / math.hypot(bx, by) * r * 0.4, muneca[1] + py * r * e - by / math.hypot(bx, by) * r * 0.4) for e in (-1, 1)])
