"""El cuerpo de Kushim en malla: parka larga de piel con capucha forrada, faja con bolsas y
estuches de pergamino, botas atadas, manos descubiertas con los anillos azules tatuados en el
dorso y el Códice colgado en la espalda baja. La cabeza es de `kushim`.

La parka va clara con el pelo oscuro, cruzada y amarrada: con ribetes blancos, hebilla y esa
barba se leía Santa Claus.

Va en las medidas de `figura.DIBUJO` (600 px por metro, suelo en y = 1550). El dibujo solo
da el color de cada pieza, casi siempre uno: las líneas las ponen el contorno y el rayado.
"""
import functools
import math
import random

import numpy as np

from taller import brazo3d, cabeza3d, cuerpo3d
from taller.actuacion import pista
from taller.cuerpo3d import caja, cordon, cortes, entre, pared, pelaje, peluche, tubo
from taller.esqueleto import limitar
from taller.figura import CINTURA, DIBUJO, HOMBRO
from taller.lienzo import Motivo, Pluma, elipse
from taller.paleta import mezcla
from taller.personajes import kushim, kushim_capucha
from taller.personajes.kushim import PIEL, PIEL_LUZ
from taller.pincel import perfil_mechon

METRO = DIBUJO.metro
ESTATURA = 1.70
# De Drillis y Contini, como el de Constantina (V2-37): el húmero va de la articulación, 5 cm
# bajo lo alto del hombro. La mitad entre hombros es la de la articulación, no la del ancho.
HUMERO, ANTEBRAZO, MANO = (round(v * METRO) for v in (0.186 * ESTATURA - 0.05, 0.146 * ESTATURA, 0.108 * ESTATURA))
HOMBROS, CADERAS = 0.158 * METRO, 0.072 * METRO

# Lo claro queda en papel del lado de la luz y se raya en la sombra; lo oscuro es tinta.
PARKA, PELO_PARKA, PANTALON, BOTA, CORREA = "#c4bdb8", "#403a3e", "#4a464e", "#a0968f", "#2a2226"
BOLSA, PERGAMINO, HUESO, METAL, MADERA = "#85766d", "#e2dbcd", "#f0ebe0", "#dedad4", "#54433c"
# Los dos colores que sobreviven (RF-H-07): `estilo.MAR` conserva desde 0.6 de saturación.
AZUL, PURPURA = "#2a86ff", "#9d3dff"
TATUAJE = "#0a2350"  # la orilla de los anillos
MANOS = mezcla(PIEL, PIEL_LUZ, 0.35)  # como la cara

# --- Parka: (y, delante, atrás, medio ancho) -----------------------------------------
# La espalda de arriba va echada atrás y el cuello adelante: un poco encorvado.
TORSO = [(704, 1044, 972, 38), (714, 1050, 952, 62), (728, 1054, 932, 84), (746, 1057, 918, 97), (776, 1060, 911, 98), (816, 1060, 914, 91),
         (856, 1056, 924, 83), (892, 1049, 936, 77), (918, 1045, 942, 74), (940, 1047, 942, 77)]
FALDA = [(914, 1046, 941, 75), (960, 1054, 933, 82), (1030, 1063, 922, 91), (1110, 1070, 912, 97), (1190, 1075, 903, 101), (1262, 1078, 896, 104)]
COLA = 74  # cuánto más larga es la parka atrás que adelante
GRUESO = 8


def _pliegue_torso(y, a):
    """La tela que el cinturón junta: se arruga cerca de él y se alisa hacia el pecho."""
    cerca = np.clip((y - 800) / 120, 0, 1)
    return 3.0 * cerca * np.sin(9 * a + 0.03 * y) + 1.6 * np.sin(0.11 * y + 2 * a)


def _pliegue_falda(y, a):
    baja = np.clip((y - 930) / 330, 0, 1)
    return baja * (7.5 * np.cos(7 * a + 0.5) + 3.5 * np.cos(13 * a - 0.8)) + (1 - baja) * 2.6 * np.sin(12 * a)


def _falda(lado):
    """Un paño del faldón, del corte de enfrente al de atrás: (malla, orilla de abajo,
    orilla de enfrente), las orillas como (puntos, hacia afuera)."""
    nudos = entre(FALDA, 7)
    t = np.clip((nudos[:, 0] - 960) / 300, 0, 1)
    # Se abre adelante y atrás, para dar el paso.
    desde, hasta = np.radians(2 + 15 * t), math.pi - np.radians(1 + 9 * t)
    s = np.linspace(0, 1, 40)[None]
    a = lado * (desde[:, None] + (hasta - desde)[:, None] * s)
    c, z = cuerpo3d.vuelta(a, 2.3)
    y, delante, atras, ancho = nudos.T[:, :, None]

    # Atrás baja más, y la orilla de la piel sale dispareja.
    baja = t[:, None] ** 1.5 * (COLA * ((1 - np.cos(a)) / 2) ** 1.4 + 6 * np.sin(5 * a + lado) + 4 * np.sin(11 * a))

    def rejilla(mete):
        mas = _pliegue_falda(y, a) - mete
        return np.stack([(delante + atras) / 2 + ((delante - atras) / 2 + mas) * c - 0.12 * baja, y + baja, (ancho + mas) * z], -1)
    fuera = rejilla(0.0)
    dentro = rejilla(GRUESO)
    V, T = pared(fuera, dentro)
    sale = np.stack([c, np.zeros_like(c), z], -1)
    # Del lado izquierdo la rejilla corre al revés: sus caras también.
    return (V, T if lado > 0 else T[:, ::-1]), (fuera[-1], sale[-1]), (fuera[:, 0], sale[:, 0])


# --- Capucha caída sobre los hombros ----------------------------------------------------


def _capucha():
    """(malla, cresta, hacia afuera): el rollo alrededor del cuello, abierto adelante, y la
    bolsa de la capucha que cuelga en la espalda."""
    f = np.radians(np.linspace(-158, 158, 49))  # 0 es la nuca
    atras = (1 + np.cos(f)) / 2
    camino = np.c_[1006 - 60 * np.cos(f), 736 - 28 * atras ** 0.8, 60 * np.sin(f)]
    radio = 13 + 13 * atras ** 1.5
    rollo = cordon(camino, radio, 16, aplana=1.1)
    bolsa = tubo(cortes([(716, 950, 910, 50), (742, 950, 896, 66), (780, 946, 888, 62), (820, 942, 892, 42), (850, 938, 902, 20), (866, 934, 912, 7)], 32, 2.2))
    afuera = np.c_[-np.cos(f), np.full(len(f), -0.75), np.sin(f)]
    afuera /= np.linalg.norm(afuera, axis=1)[:, None]
    return cabeza3d.juntar([rollo, bolsa]), camino + afuera * radio[:, None] * 0.8, afuera


# --- Brazos: la malla de `brazo3d` con la manga puesta ----------------------------------

MANGA = [(-40, 34), (0, 37), (50, 35), (100, 32), (150, 29), (170, 29), (230, 28), (270, 29), (284, 31)]  # (y desde el hombro, radio)
PUNO = 284.0


@functools.cache
def brazo(lado):
    """(asset, anillo del puño): el brazo en reposo con la carne del hombro a la muñeca
    vuelta manga, y su puño de piel pegado al radio."""
    a = brazo3d.asset(HUMERO, ANTEBRAZO, MANO, HOMBRO, izquierdo=lado < 0, carne=False, choque=None)
    V, T = np.array(a["vertices"]) - [*HOMBRO, 0.0], np.array(a["triangulos"])
    x, y, z = V.T
    r, angulo = np.maximum(np.hypot(x, z), 1e-6), np.arctan2(z, x)
    meta = np.interp(y, *zip(*MANGA)) + 2.2 * np.sin(0.16 * y + 1.5 * angulo) * np.clip(y / 60, 0, 1)
    # Arriba del hombro, media bola: se achica con lo que ya se achicaba el brazo.
    meta = np.where(y < 0, r * 37 / 35.2, np.maximum(meta, r + 4))
    k = np.where(y < PUNO, meta / r, 1.0)
    V = np.c_[x * k, y, z * k]
    # La manga se aplasta en el doblez, como la carne: sin esto sus dos mitades se atraviesan.
    a["contactos"] = [dict(brazo3d.contacto(V, HUMERO, **brazo3d.CONTACTO), punto=[HOMBRO[0], HOMBRO[1] + HUMERO, lado * HOMBROS])]
    azar = random.Random(41 if lado > 0 else 43)
    pelo = []
    for baja, n in ((-8, 26), (-2, 28), (4, 30)):
        f = np.linspace(0, 2 * math.pi, n, endpoint=False) + 0.1 * baja
        afuera = np.c_[np.cos(f), np.zeros(n), np.sin(f)]
        pelo += peluche(afuera * 28 + [0, PUNO + baja, 0], afuera, 22, 9, azar, sale=0.45)
    P, S = pelaje(pelo, perfil_mechon)
    if lado > 0:
        S = S[:, ::-1]  # las caras del brazo van hacia adentro (el espejo las voltea): el pelo, igual
    radio = next(h for h in a["huesos"] if h["id"] == "radio")
    radio["pesos"] = list(radio["pesos"]) + [(len(V) + i, 1.0) for i in range(len(P))]
    V, T = cabeza3d.juntar([(V, T), (P, S)])
    en_z = lado * HOMBROS
    a["vertices"] = (V + [*HOMBRO, en_z]).round(2).tolist()
    a["triangulos"] = T.tolist()
    for h in a["huesos"]:
        h["cabeza"] = [h["cabeza"][0], h["cabeza"][1], round(h["cabeza"][2] + en_z, 2)]
    return a


# El dorso: dónde caen los anillos, desde la muñeca; el radio del disco de piel y los suyos.
DORSO, RADIO, ANILLOS = (-4.0, 42.0), 21.0, (5.5, 11.5, 17.5)


def anillos(lado):
    """El asset del dorso: un disco de piel sobre la mano, que se mueve con su hueso. Aparte, porque el dibujo pinta igual el dorso que la palma."""
    a = brazo(lado)
    V, T = np.array(a["vertices"]), np.array(a["triangulos"])
    cx, cy = HOMBRO[0] + DORSO[0], HOMBRO[1] + HUMERO + ANTEBRAZO + DORSO[1]
    grueso, n = 1.6, 36
    f = np.linspace(0, 2 * math.pi, n, endpoint=False)

    def punto(r, t, sale):
        """En la mano, a `r` del centro; donde la mano se acaba antes, en su orilla."""
        while (z := cuerpo3d.encima(V, T, cx + r * math.cos(t), cy + r * math.sin(t), lado)) is None:
            r -= 1.0
        return cx + r * math.cos(t), cy + r * math.sin(t), z + lado * sale
    capas = [[punto(r, t, sale) for t in f] for r, sale in ((0.5, -3), (RADIO - 1, -3), (RADIO, grueso * 0.5), (RADIO - 1.5, grueso), (14, grueso), (7, grueso), (0.5, grueso))]
    P, S = tubo(capas)
    huesos = [dict(h, pesos=[(i, 1.0) for i in range(len(P))] if h["id"] == "mano" else []) for h in a["huesos"]]
    return dict(vertices=P.round(2).tolist(), triangulos=S.tolist(), huesos=huesos), (cx, cy)


# Parado, el torso va inclinado y el cuello alza la cara; al correr se endereza.
ENCORVA = 7.0


def pose(lado):
    """Parado: los brazos un poco abiertos por la parka, el codo suelto, la mano a medio cerrar."""
    return brazo3d.ritmo({("humero", "flexion"): ENCORVA + (1.0 if lado > 0 else 8.0), ("humero", "abduccion"): 9.0, ("antebrazo", "flexion"): 16.0,
                          ("radio", "torsion"): 12.0, **brazo3d.pose_de_la_mano("SUELTA")})


# --- Piernas ----------------------------------------------------------------------------

MUSLO = [(1000, 1034, 960, 32), (1060, 1036, 956, 34), (1160, 1036, 958, 34), (1240, 1034, 962, 33), (1290, 1034, 964, 32)]
CANA = [(1262, 1034, 966, 32), (1300, 1034, 960, 33), (1340, 1032, 952, 34), (1390, 1029, 952, 32), (1440, 1026, 960, 28), (1480, 1026, 966, 27), (1512, 1030, 966, 28)]
# El pie, del talón a la punta: (x, arriba, medio ancho).
PIE = [(958, 1520, 12), (966, 1500, 23), (990, 1484, 28), (1020, 1488, 29), (1050, 1506, 31), (1078, 1517, 34), (1100, 1522, 32), (1120, 1530, 24), (1130, 1542, 11)]
SUELO, BOLA = 1553, 1074


def _pie(z, desde=0, hasta=9999, suela=False):
    """El pie de la bota entre dos x: plano abajo, redondo arriba. Con `suela`, solo ella."""
    nudos = entre(PIE, 5)
    nudos = nudos[(nudos[:, 0] >= desde) & (nudos[:, 0] <= hasta)]
    if suela:
        nudos[:, 1], nudos[:, 2] = SUELO - 9, nudos[:, 2] + 2.5
    a = np.linspace(0, 2 * math.pi, 28, endpoint=False)[None]
    x, arriba, ancho = nudos.T[:, :, None]
    c, s = cuerpo3d.vuelta(a, 3.2)
    medio = (arriba + SUELO) / 2
    V, T = tubo(np.stack([np.broadcast_to(x, (len(x), 28)), medio - (SUELO - arriba) / 2 * s, z + ancho * c], -1))
    return V, T


def pierna(pon, nombre, lado, azar):
    z = lado * CADERAS
    con = lambda p, q: [(y, d, a, w) for y, d, a, w in p]
    muslo, rodilla, tobillo = f"muslo-{nombre}", DIBUJO.rodilla, DIBUJO.tobillo
    pon(f"muslo {nombre}", tubo(cortes(con(MUSLO, 0), 32, 2.1, z)), PANTALON, padre="cadera", pivote=list(DIBUJO.cadera))
    cana = cortes(con(CANA, 0), 32, 2.1, z, pliegue=lambda y, a: 1.8 * np.sin(0.13 * y + a))
    pon(f"pantorrilla {nombre}", tubo(cana), BOTA, padre=muslo, piel=True, pivote=list(rodilla))
    # Las correas suben cruzadas del tobillo a la caña.
    nudos = entre(CANA, 6)
    tiras = []
    for sentido in (1, -1):
        y = np.linspace(1496, 1326, 90)
        f = sentido * np.linspace(0, 5 * math.pi, 90)
        d, atras, ancho = (np.interp(y, nudos[:, 0], nudos[:, k]) for k in (1, 2, 3))
        c, s = cuerpo3d.vuelta(f, 2.1)
        tiras.append(cordon(np.c_[(d + atras) / 2 + ((d - atras) / 2 + 2) * c, y, z + (ancho + 2) * s], 3.6, 8))
    pon(f"correas {nombre}", cabeza3d.juntar(tiras), CORREA, padre=f"pantorrilla-{nombre}", pivote=list(rodilla))
    # La boca de la caña, con el pelo de adentro asomado.
    f = np.linspace(0, 2 * math.pi, 34, endpoint=False)
    afuera = np.c_[np.cos(f), np.zeros(34), np.sin(f)]
    orilla = np.c_[998 + 34 * np.cos(f), np.full(34, 1306.0), z + 32 * np.sin(f)]
    pon(f"piel bota {nombre}", pelaje(peluche(orilla, afuera, 21, 9, azar, sale=0.4), perfil_mechon), PELO_PARKA, padre=f"pantorrilla-{nombre}", pivote=list(rodilla))
    pon(f"pie {nombre}", _pie(z, 0, BOLA + 6), BOTA, padre=f"pantorrilla-{nombre}", piel=True, pivote=list(tobillo))
    b = DIBUJO.bola
    pon(f"dedos pie {nombre}", _pie(z, BOLA - 6), BOTA, padre=f"pie-{nombre}", piel=True, pivote=[tobillo[0] + b[0], tobillo[1] + b[1]])
    pon(f"suela {nombre}", _pie(z, 0, BOLA + 6, suela=True), CORREA, padre=f"pie-{nombre}", pivote=list(tobillo))
    pon(f"suela dedos {nombre}", _pie(z, BOLA - 6, suela=True), CORREA, padre=f"dedos-pie-{nombre}", pivote=[tobillo[0] + b[0], tobillo[1] + b[1]])


# --- El cierre, la faja y lo que cuelga de ella -----------------------------------------------------------

CINTO = (912, 936)  # de dónde a dónde va la faja, en y


def _en_cinto(grados, y=924, sale=0.0):
    """(punto, hacia afuera, a lo largo) en la faja: 0 al frente, 90 a la derecha."""
    f = math.radians(grados)
    c, s = cuerpo3d.vuelta(np.array(f), 2.4)
    n = np.array([math.cos(f) * 78, 0.0, math.sin(f) * 54])
    n /= np.linalg.norm(n)
    return np.array([993.5 + (54 + sale) * c, y, (78 + sale) * s]), n, np.array([-n[2], 0.0, n[0]])


def _en_torso(y, a, sale=0.0):
    """(puntos, hacia afuera) sobre la parka a las alturas `y` y los ángulos `a` (radianes)."""
    nudos = entre(TORSO, 6)
    delante, atras, ancho = (np.interp(y, nudos[:, 0], nudos[:, k]) for k in (1, 2, 3))
    c, s = cuerpo3d.vuelta(a, 2.4)
    rx = (delante - atras) / 2
    n = np.c_[np.cos(a) * ancho, np.zeros(len(y)), np.sin(a) * rx]
    n /= np.linalg.norm(n, axis=1)[:, None]
    mas = _pliegue_torso(y, a) + sale
    return np.c_[(delante + atras) / 2 + (rx + mas) * c, y, (ancho + mas) * s], n


def cierre(pon):
    """La parka cruza al frente: la orilla va del cuello a la cadera derecha, con botones de
    hueso en sus presillas. Encima, la bandolera del hombro izquierdo a la cadera derecha."""
    t = np.linspace(0, 1, 40)
    y, a = 738 + 176 * t, np.radians(-6 + 34 * t ** 0.8)
    p, n = _en_torso(y, a, 2.5)
    pon("orilla parka", cordon(p, 5.0, 8, arriba=n, aplana=0.5), mezcla(PARKA, PELO_PARKA, 0.45), padre="torso")
    botones, presillas = [], []
    for q in (9, 18, 27):
        c, s = cuerpo3d.vuelta(a[q] + np.radians(np.linspace(-13, 13, 7)), 2.4)
        camino, m = _en_torso(np.full(7, y[q]), a[q] + np.radians(np.linspace(-13, 13, 7)), 3.5)
        presillas.append(cordon(camino, 2.6, 6, arriba=m))
        botones.append(cordon(camino[2:5] + m[2:5] * 5 + [[0, -11, 0], [0, 0, 0], [0, 11, 0]], [4.0, 6.0, 4.0], 10, arriba=m[2:5]))
    pon("presillas", cabeza3d.juntar(presillas), CORREA, padre="torso")
    pon("botones", cabeza3d.juntar(botones), HUESO, padre="torso")
    t = np.linspace(0, 2 * math.pi, 121)
    p, n = _en_torso(820 - 88 * np.cos(t), np.radians(-72) + t, 3.0)
    pon("bandolera", cordon(p, 8.0, 8, arriba=n, aplana=0.35), CORREA, padre="torso")


def faja(pon):
    (y0, y1), abajo = CINTO, np.array([0.0, 1.0, 0.0])
    vueltas = [tubo(cortes([(a, 1046, 941, 75), (a + 2, 1050 + k, 937 - k, 79 + k), (b - 2, 1050 + k, 937 - k, 79 + k), (b, 1046, 941, 75)], 48, 2.4, pasos=2))
               for k, (a, b) in enumerate(((y0, y0 + 13), (y0 + 11, y1 + 2)))]
    # El nudo, a la izquierda del frente, y sus dos puntas colgando sobre el faldón.
    p, n, l = _en_cinto(-24, 925, 5)
    nudo = [cordon([p - 11 * l + 3 * n, p + 5 * n, p + 11 * l + 3 * n], [6, 9, 6], 10, arriba=n)]
    for d, largo in ((-7, 96), (6, 74)):
        s = np.linspace(0, 1, 9)[:, None]
        camino = p + d * l + s * np.array([0.0, largo, 0.0]) + s * d * 0.9 * l + n * (5 + 14 * s ** 0.6)
        nudo.append(cordon(camino, np.linspace(6.5, 10, 9), 8, arriba=n, aplana=0.3))
    pon("faja", cabeza3d.juntar(vueltas), CORREA, padre="cadera")
    pon("nudo faja", cabeza3d.juntar(nudo), CORREA, padre="cadera")
    bolsas, tapas, broches = [], [], []
    for g, mide in ((58, 0.95), (120, 0.8), (-62, 0.85)):
        p, n, l = _en_cinto(g, 962, 17 * mide)
        # El cuerpo se abomba hacia abajo; la tapa le cae encima.
        filas = []
        for dy, ancho, hondo in ((-24, 19, 9), (-20, 21, 12), (6, 24, 16), (20, 23, 16), (27, 17, 10)):
            f = np.linspace(0, 2 * math.pi, 24, endpoint=False)
            c, s = cuerpo3d.vuelta(f, 4)
            filas.append(p + mide * (dy * abajo + ancho * c[:, None] * l + hondo * s[:, None] * n))
        bolsas.append(tubo(filas))
        tapas.append(caja(p + mide * (12 * n - 9 * abajo), (n, abajo, l), mide * np.array([5, 14, 23])))
        broches.append(caja(p + mide * (18 * n + 2 * abajo), (n, abajo, l), mide * np.array([3, 6, 4])))
    volteadas = [(V, T[:, ::-1]) if _volumen(V, T) < 0 else (V, T) for V, T in bolsas]
    pon("bolsas", cabeza3d.juntar(volteadas), BOLSA, padre="cadera")
    pon("tapas", cabeza3d.juntar(tapas), mezcla(BOLSA, CORREA, 0.5), padre="cadera")
    pon("broches", cabeza3d.juntar(broches), METAL, padre="cadera")
    estuches, topes = [], []
    for g, dy, chueco in ((-88, 0, 0.30), (-112, 10, 0.16)):
        p, n, l = _en_cinto(g, 978 + dy, 20)
        eje = np.array([-chueco, 1.0, 0.0]) / math.hypot(chueco, 1.0)
        tramo = lambda a, b, r: cordon([p + eje * v for v in np.linspace(a, b, 5)], r, 16, arriba=n)
        estuches.append(tramo(-58, 58, 11.5))
        topes += [tramo(-66, -50, 13.5), tramo(50, 66, 13.5), tramo(-6, 4, 12.8)]
    pon("estuches", cabeza3d.juntar(estuches), PERGAMINO, padre="cadera")
    pon("topes", cabeza3d.juntar(topes), CORREA, padre="cadera")


def _volumen(V, T):
    a, b, c = V[T].transpose(1, 0, 2)
    return float(np.einsum("ij,ij->i", a, np.cross(b, c)).sum())


def codice(pon, centro=(911.0, 986.0, 0.0), padre="cadera"):
    """El Códice: tapas de madera con herrajes; las hojas y el anillo de la tapa brillan.
    Acostado en la espalda baja, con la tapa hacia atrás."""
    c, (ancho, alto, hondo) = np.array(centro), (74, 50, 21)  # mitades: a lo largo de z, de y y de x
    E = np.eye(3)[[0, 1, 2]]
    pieza = lambda dx, dy, dz, mx, my, mz: caja(c + [dx, dy, dz], E, (mx, my, mz))
    hojas = [pieza(0, 0, 1, hondo - 6, alto - 5, ancho - 6)]
    pon("hojas codice", cabeza3d.juntar(hojas), PURPURA, padre=padre)
    tapas = [pieza(s * (hondo - 3), 0, 0, 4, alto, ancho) for s in (1, -1)] + [pieza(0, 0, -ancho + 2, hondo - 2, alto, 4)]
    pon("tapas codice", cabeza3d.juntar(tapas), MADERA, padre=padre)
    x = -(hondo - 3) - 4
    herrajes = [pieza(x, sy * (alto - 9), sz * (ancho - 9), 2.5, 11, 11) for sy in (1, -1) for sz in (1, -1)]
    herrajes += [pieza(0, dy, ancho - 1, hondo + 1, 5, 3.5) for dy in (-22, 22)]
    pon("herrajes codice", cabeza3d.juntar(herrajes), METAL, padre=padre)
    aro = lambda r, g: cordon(c + np.array([[x - 1.5, r * math.cos(t), r * math.sin(t)] for t in np.linspace(0, 2 * math.pi, 41)]), g, 8, arriba=(1.0, 0.0, 0.0))
    pon("sello codice", cabeza3d.juntar([aro(27, 3.0), aro(15, 2.4), pieza(x - 1, 0, 0, 2, 5, 5)]), PURPURA, padre=padre)
    correas = []
    for dz in (-40, 40):
        correas += [pieza(-hondo - 3, -4, dz, 2, alto + 6, 6), pieza(6, alto + 3, dz, hondo + 4, 2, 6), pieza(6, -alto - 7, dz, hondo + 4, 2, 6)]
    pon("arnes codice", cabeza3d.juntar(correas), CORREA, padre=padre)


# --- Todo junto -----------------------------------------------------------------------------



def franja(c, asset, color, desde=-1e9, hasta=1e9):
    """Pinta de un color la caja de la malla entre dos alturas, con 4 px de más: la orilla de
    la imagen queda vacía, que el núcleo la toma por el fondo."""
    xs, ys, _ = zip(*asset["vertices"])
    x0, x1, y0, y1 = min(xs) - 4, max(xs) + 4, max(desde, min(ys) - 4), min(hasta, max(ys) + 4)
    return c.forma([(x0, y0), (x1, y0), (x1, y1), (x0, y1)], color)


CABEZA = (0.176, 940, 516)  # escala y lugar de la cabeza: la escala, la de Constantina
CUELLO = (1006, 706)


def parado():
    """Las pistas de Kushim de pie, quieto."""
    quieto = {"torso": ENCORVA, "cuello": 2.0, "cabeza": -5.0, "muslo-lejana": -5.0, "pantorrilla-lejana": 5.0}
    brazos = [p for nombre, lado in (("lejano", -1), ("cercano", 1)) for q in ("brazo", "anillos") for p in brazo3d.pose(f"{q}-{nombre}", pose(lado))]
    return brazos + [pista("rotacion", (0, v), pieza=q, curva="lineal") for q, v in quieto.items()]


def cuerpo(duracion, malla=True, actua=None, puesta=False, libro=True):
    """Kushim entero: de pie o con las pistas de `actua`. Siempre es de malla: `malla` está
    para que `taller.hoja` lo llame igual que a los demás. `puesta`: con la capucha en la
    cabeza; `libro`: con el Códice en la espalda (lo desentierra en la toma 2)."""
    m = Motivo(2100, 1700, duracion)
    azar = random.Random(17)

    def pon(nombre, forma, color, **ajustes):
        a = cabeza3d.asset(*forma)
        return franja(Pluma(m.pieza(nombre, malla=a, justa=True, **ajustes)), a, color)

    pon("cadera", tubo(cortes([(930, 1030, 958, 58), (980, 1032, 954, 62), (1040, 1034, 952, 66), (1084, 1026, 962, 54)], 32, 2.3)), PANTALON, pivote=list(DIBUJO.cadera))
    pierna(pon, "lejana", -1, azar)
    pierna(pon, "cercana", 1, azar)
    pon("torso", tubo(cortes(TORSO, 56, 2.4, pliegue=_pliegue_torso)), PARKA, padre="cadera", pivote=list(CINTURA))
    panos = [_falda(lado) for lado in (1, -1)]
    pon("faldon", cabeza3d.juntar([p[0] for p in panos]), PARKA, padre="cadera", pivote=[997, 920])
    pelo = []
    for _, (orilla, sale), (frente, hacia) in panos:
        # El pelo de adentro asoma por la orilla: una fila, más larga atrás.
        densa = cuerpo3d.repartir(np.c_[orilla, sale], 84)
        for i, q in enumerate(densa):
            pelo += peluche([q[:3] - [0, 5 + 5 * (i % 2), 0]], [q[3:]], 20 + 14 * i / len(densa), 9, azar, sale=0.32)
    pon("piel faldon", pelaje(pelo, perfil_mechon), PELO_PARKA, padre="faldon", pivote=[997, 920])

    pon("cuello", tubo(cortes([(650, 1034, 962, 27), (700, 1034, 958, 30), (738, 1040, 950, 42)], 28, 2.0)), PIEL, padre="torso", piel=True, pivote=list(CUELLO))
    k, ox, oy = CABEZA
    kushim.cabeza(m, k, ox, oy, "cuello", list(CUELLO), lejos=True, cola=not puesta)
    if puesta:
        for nombre, a, color in zip(kushim_capucha.PIEZAS, kushim_capucha.mallas(CUELLO, azar), (PARKA, PELO_PARKA, PELO_PARKA)):
            franja(Pluma(m.pieza(nombre.replace("-", " "), malla=a, justa=True, padre="torso")), a, color)
    else:
        malla_capucha, cresta, afuera = _capucha()
        pon("capucha", malla_capucha, PARKA, padre="torso")
        densa = cuerpo3d.repartir(np.c_[cresta, afuera], 92)
        pelo = [q for baja in (0, 5, 10) for q in peluche(densa[:, :3] + [0, baja, 0], densa[:, 3:] + [0, 0.03 * baja - 0.3, 0], 30, 10, azar, cae=0.6)]
        pon("piel capucha", pelaje(pelo, perfil_mechon), PELO_PARKA, padre="torso")
    cierre(pon)
    faja(pon)
    if libro:
        codice(pon)

    for nombre, lado in (("lejano", -1), ("cercano", 1)):
        a = brazo(lado)
        c = Pluma(m.pieza(f"brazo {nombre}", malla=a, justa=True, padre="torso", pivote=list(HOMBRO)))
        x, y = HOMBRO
        franja(c, a, PARKA, hasta=y + PUNO - 8)
        franja(c, a, PELO_PARKA, y + PUNO - 8, y + PUNO + 20)
        franja(c, a, MANOS, y + PUNO + 20)
        a, (cx, cy) = anillos(lado)
        c = Pluma(m.pieza(f"anillos {nombre}", malla=a, justa=True, padre="torso", pivote=list(HOMBRO)))
        # La raya de tinta a cada lado: mezclado con la piel clara, el azul pierde saturación en
        # la orilla y el anillo sale roto (`rayado.color`).
        c.forma(elipse(cx, cy, RADIO + 5, RADIO + 5), MANOS)
        for r in ANILLOS[::-1]:
            for radio, color in ((r + 2.6, TATUAJE), (r + 1.8, AZUL), (r - 1.8, TATUAJE), (r - 2.6, MANOS)):
                c.forma(elipse(cx, cy, radio, radio), color)
    m.pistas += parado() if actua is None else actua
    if puesta:
        m.pistas += kushim_capucha.sigue(m.pistas)
    return limitar(m)
