"""Manos: sostener algo con las dos manos, puño cerrado sobre un asta y mano suelta.

Al sostener, cada dedo es una pieza, así que su volumen y sus sombras los pone el motor.
"""
import math

from taller.figura import miembro
from taller.lienzo import espejo, suave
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


def puno(c, nudillos, tonos, pliegue):
    """Cuatro dedos que cierran sobre algo: `nudillos`, dónde toca cada uno, y `tonos`,
    la piel de cada uno (del primero al último)."""
    for (x, y), piel in zip(nudillos, tonos):
        miembro(c, [(x + 6, y - 17, 10), (x + 2, y + 2, 11), (x - 4, y + 18, 9)], piel)
        trazo(c, [(x - 5, y - 14), (x - 8, y + 3), (x - 13, y + 16)], 3, pliegue)


def mano_suelta(c, mano, piel, pliegue):
    """Mano que cuelga a medio cerrar, con la muñeca en `mano`."""
    x, y = mano
    c.forma(suave([(x - 17, y - 4), (x + 16, y - 6), (x + 24, y + 24), (x + 18, y + 56), (x + 2, y + 64), (x - 12, y + 44)]), piel)
    for k in range(3):
        trazo(c, [(x - 2 + 8 * k, y + 24), (x + 1 + 8 * k, y + 42), (x - 2 + 7 * k, y + 58)], 3, pliegue)
