"""Un jarrito tomado con las dos manos: dorso, cuatro dedos y manga por lado.

Cada dedo es una pieza, así que su volumen y sus sombras los pone el motor. Todo va
cosido al jarrito: al moverlo se mueve el grupo.
"""
import math

from taller.lienzo import elipse, espejo, suave
from taller.paleta import mezcla
from taller.personajes.retrato import EJE
from taller.pincel import trazo

PIEL, SOMBRA, TINTA = "#e9b894", "#a8624f", "#2a1520"
BARRO, CREMA, AZUL = "#b9583a", "#f3dcae", "#34606a"
#        nudillo      punta        ancho, qué tanto se arquea
DEDOS = [((566, 1186), (684, 1166), 46, 10),
         ((560, 1232), (697, 1212), 48, 9),
         ((562, 1279), (691, 1262), 46, 7),
         ((570, 1323), (672, 1310), 40, 5)]
NOMBRES = ("indice", "medio", "anular", "menique")


def jarrito(m, profundidad):
    x, y = EJE, 1400
    c = m.pieza("jarrito", profundidad=profundidad, grosor=0.8, padre="torso", pivote=[EJE, 1300])
    lado = [(x, y), (x + 92, y - 14), (x + 128, y - 110), (x + 108, y - 206), (x + 100, y - 240), (x + 110, y - 270)]
    perfil = suave(lado, 10, cerrada=False)
    c.forma(perfil + espejo(perfil, EJE), BARRO)
    c.velo([(x - 60, y - 250), (x - 20, y - 250), (x - 34, y - 20), (x - 80, y - 20)], "#e58a5a", 0.6, 16)
    c.velo([(x + 60, y - 250), (x + 130, y - 250), (x + 130, y), (x + 50, y)], "#7c3328", 0.55, 20)
    c.forma(elipse(x, y - 268, 109, 24), "#d9794e").forma(elipse(x, y - 265, 94, 17), "#4a2119").forma(elipse(x, y - 260, 84, 12), "#6e3420")
    c.velo(elipse(x - 28, y - 262, 34, 5), "#c98a5a", 0.7, 4)
    def rayas():
        for dy in (-226, -42):
            c.linea(suave([(x - 125, y + dy - 8), (x, y + dy + 12), (x + 125, y + dy - 8)], cerrada=False), 6, CREMA)
    c.dentro(rayas)
    for k in range(11):
        a = math.pi * k / 10
        px, py = x - 118 * math.cos(a), y - 130 + 10 * math.sin(a)
        c.forma(elipse(px, py, 4 + 10 * math.sin(a), 17), CREMA).forma(elipse(px, py, 1.5 + 5 * math.sin(a), 8), AZUL)


def mano(m, lado):
    """`lado`: -1 la de la izquierda de quien mira. La otra es su espejo, un poco más
    abajo, para que los dedos se entrelacen en vez de toparse."""
    nombre = "izquierda" if lado < 0 else "derecha"
    baja = 0 if lado < 0 else 23

    def e(puntos):
        puntos = [(x, y + baja) for x, y in puntos]
        return puntos if lado < 0 else espejo(puntos, EJE)[::-1]

    # Dorso: de la muñeca a los nudillos, con los tendones apenas marcados.
    c = m.pieza(f"mano {nombre}", grosor=0.55, padre="jarrito", pivote=e([(510, 1440)])[0])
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
        # Uña, en perspectiva: la punta ya rodea el jarrito.
        n = [(0.90, 0.52), (1.02, 0.56), (1.12, 0.38), (1.145, 0.05), (1.11, -0.28), (1.0, -0.42), (0.9, -0.36), (0.87, 0.08)]
        c.forma(e(suave([q(t, v * r) for t, v in n], 8)), mezcla("#7a2f45", TINTA, 0.25))
        n = [(0.915, 0.44), (1.02, 0.48), (1.10, 0.32), (1.12, 0.05), (1.09, -0.22), (1.0, -0.34), (0.915, -0.28), (0.89, 0.08)]
        c.forma(e(suave([q(t, v * r) for t, v in n], 8)), "#9c3f55")
        trazo(c, e([q(0.95, 0.28 * r), q(1.02, 0.31 * r), q(1.08, 0.2 * r)]), 4, "#f0b3b4")
        if i == 2 and lado < 0:  # anillo
            for g, color in ((11, "#8a5a26"), (7, "#e6b862")):
                trazo(c, e([q(0.2, r * 1.0), q(0.225, 0), q(0.2, -r * 1.0)]), g, color, lambda t: 1)

    # Manga con puño doblado y ribete.
    abrigo, claro, oscuro, oro = "#26444c", "#3f6a6c", "#152a33", "#d9a95a"
    c = m.pieza(f"manga {nombre}", grosor=0.6, padre="jarrito", pivote=e([(510, 1480)])[0])
    c.forma(e(suave([(424, 1462), (510, 1448), (598, 1476), (600, 1600), (570, 1790), (400, 1796), (330, 1780), (372, 1620)])), abrigo)
    for k in range(6):
        x = 420 + 30 * k
        trazo(c, e([(x, 1520), (x - 14, 1620), (x - 40, 1780)]), 6 + 3 * (k % 3), oscuro if k % 2 else claro)
    c = m.pieza(f"puno {nombre}", perfil="bisel", radio=14, padre=f"manga-{nombre}")
    c.forma(e(suave([(420, 1438), (512, 1420), (604, 1450), (610, 1520), (512, 1500), (412, 1512)], 12)), mezcla(abrigo, claro, 0.4))

    def ribetes():
        trazo(c, e([(390, 1462), (512, 1434), (640, 1474)]), 7, oro, lambda t: 1)
        trazo(c, e([(380, 1510), (512, 1488), (640, 1514)]), 4, oro, lambda t: 1)
    c.dentro(ribetes)


def manos_con_jarrito(m, profundidad):
    jarrito(m, profundidad)
    for lado in (-1, 1):
        mano(m, lado)


if __name__ == "__main__":
    import sys

    from PIL import Image
    from taller.lienzo import Motivo
    m = Motivo(1400, 1800)
    manos_con_jarrito(m, 0)
    im = Image.new("RGBA", (2800, 3600), "#16303a")
    for _, c in m.capas:
        im.alpha_composite(c.im)
    im.crop((560, 2160, 2240, 3600)).save(sys.argv[1])
