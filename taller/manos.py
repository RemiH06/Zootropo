"""Manos: sostener algo con las dos manos, puño cerrado sobre un asta y mano suelta, y
sus poses con nombre (`POSES`) con la mezcla entre ellas.

Al sostener, cada dedo es una pieza, así que su volumen y sus sombras los pone el motor.
"""
import math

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


# --- Dibujo --------------------------------------------------------------------------

def puno(c, nudillos, tonos, pliegue, muneca, luz):
    """Cuatro dedos que cierran sobre algo: `nudillos`, dónde cruza cada uno, y `tonos`, la
    piel de cada uno (del primero al último). Debajo, el dorso desde la `muneca`; encima,
    el pulgar que abraza al primero."""
    (x0, y0), (x1, y1) = nudillos[0], nudillos[-1]
    mx, my = muneca
    # Dorso: de la muñeca a la fila de nudillos, que monta sobre lo que agarra.
    c.forma(suave([(mx - 16, my + 6), (x1 - 4, y1 - 10), (x1 + 4, y1 - 26), (x0 + 12, y0 - 26), (x0 + 20, y0 - 8), (mx + 18, my + 10), (mx, my + 18)]), tonos[1])
    c.velo([(mx - 18, my + 10), (x1, y1 - 6), (x1 + 20, y1 + 10), (mx + 4, my + 22)], pliegue, 0.6, 9)
    for k, ((x, y), piel) in enumerate(zip(nudillos, tonos)):
        # Falange de arriba, nudillo, y la punta que se mete debajo.
        miembro(c, [(x + 7, y - 19, 10.5), (x + 3, y - 2, 10), (x - 2, y + 11, 9), (x - 9, y + 19, 7.5)], piel)
        c.forma(elipse(x + 7, y - 21, 7, 5), mezcla(piel, luz, 0.45))  # nudillo
        trazo(c, [(x - 6, y - 15), (x - 9, y + 2), (x - 14, y + 15)], 3.5, pliegue)  # entre dedo y dedo
        trazo(c, [(x - 5, y - 3), (x + 3, y - 1), (x + 10, y - 4)], 2.5, mezcla(piel, pliegue, 0.6))  # articulación
        c.velo([(x - 12, y + 14), (x + 2, y + 16), (x - 2, y + 26), (x - 14, y + 24)], pliegue, 0.5, 5)
    # Pulgar: sale de la base, cruza por delante y apoya la yema en el primer dedo.
    miembro(c, [(mx + 12, my + 6, 11), (x0 + 6, y0 + 16, 9.5), (x0 - 6, y0 + 9, 8)], tonos[-1])
    trazo(c, [(mx + 10, my + 2), (x0 + 8, y0 + 10), (x0 - 2, y0 + 5)], 3, mezcla(tonos[-1], luz, 0.5))
    c.forma(elipse(x0 - 5, y0 + 6, 5, 4), mezcla(tonos[-1], luz, 0.3))  # uña


def mano_suelta(pieza, lado, codo, mano, piel, sombra, luz):
    """Mano que cuelga a medio cerrar: la palma con el pulgar (pieza `mano-<lado>`, gira
    en la `mano`, la muñeca) y los cuatro dedos juntos (pieza `dedos-<lado>`, giran en los
    nudillos). `pieza` es la de la figura; el antebrazo va del `codo` a la `mano`."""
    l = math.hypot(mano[0] - codo[0], mano[1] - codo[1])
    ux, uy = (mano[0] - codo[0]) / l, (mano[1] - codo[1]) / l
    P = lambda s, d: (mano[0] + ux * s + uy * d, mano[1] + uy * s - ux * d)  # a lo largo y hacia el frente

    # Primero los dedos: la palma tapa su raíz y el pulgar queda delante.
    c = pieza(f"dedos {lado}", padre=f"mano-{lado}", grosor=0.6, pivote=list(P(46, 0)))
    for i, largo in enumerate((27, 33, 37, 34)):  # del meñique (atrás) al índice
        b = -13 + 7 * i
        tono = mezcla(piel, sombra, 0.4 * (3 - i) / 3)
        eje = [P(40, b), P(46 + 0.55 * largo, b + 1), P(46 + 0.86 * largo, b + 6), P(46 + largo, b + 14)]
        miembro(c, [(*eje[0], 8), (*eje[1], 7.5), (*eje[2], 6.8), (*eje[3], 5.8)], tono)
        trazo(c, [P(48, b - 7), P(46 + 0.6 * largo, b - 6), P(46 + 0.92 * largo, b)], 2.5, mezcla(tono, sombra, 0.7), lambda t: 1 - 0.6 * t)  # separa del de atrás
        trazo(c, [P(46 + 0.5 * largo, b - 5), P(46 + 0.57 * largo, b + 1), P(46 + 0.53 * largo, b + 7)], 2, mezcla(tono, sombra, 0.5))  # articulación
        trazo(c, [P(46 + 0.3 * largo, b - 2), P(46 + 0.7 * largo, b - 1)], 2.5, mezcla(tono, luz, 0.35))

    c = pieza(f"mano {lado}", padre=f"antebrazo-{lado}", grosor=0.6, pivote=list(mano))
    c.forma(suave([P(-6, -14), P(10, -17), P(30, -18), P(46, -15), P(52, -6), P(51, 8), P(43, 16), P(24, 17), P(6, 15), P(-6, 12)]), piel)
    c.velo([P(0, -20), P(50, -20), P(52, -9), P(0, -9)], sombra, 0.55, 8)
    for d in (-9, -2, 5):  # tendones hacia los nudillos
        trazo(c, [P(8, d * 0.6), P(26, d * 0.85), P(44, d)], 2.5, mezcla(piel, sombra, 0.35))
    trazo(c, [P(44, -15), P(50, -8), P(51, 4)], 3, mezcla(piel, luz, 0.3))  # nudillos
    # Pulgar, del lado de enfrente: baja pegado a la palma y apunta a los dedos.
    miembro(c, [(*P(6, 12), 9.5), (*P(24, 20), 8.5), (*P(40, 21), 7), (*P(50, 18), 6)], mezcla(piel, luz, 0.15))
    trazo(c, [P(10, 17), P(28, 24), P(44, 23)], 3, mezcla(piel, luz, 0.55))
    trazo(c, [P(22, 13), P(28, 16), P(34, 15)], 2.5, mezcla(piel, sombra, 0.6))
    c.forma(suave([P(44, 20), P(51, 22), P(54, 17), P(47, 14)], 4), mezcla(piel, luz, 0.45))  # uña
