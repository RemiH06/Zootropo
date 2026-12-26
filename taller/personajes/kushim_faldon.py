"""El faldón de la parka de Kushim: dos paños abiertos adelante y atrás, que siguen a las piernas.

Cada paño lleva dos cadenas de huesos, una adelante y otra atrás; lo de en medio se reparte
entre las dos. `sigue` las mueve: cada cadena cuelga del cinturón como un péndulo de varios
eslabones, con su peso y el aire de ir corriendo, y la pierna de su lado la empuja. No es una
tela (nada choca de lado ni se estira): son cuatro tiras vistas de perfil, resueltas una vez y
guardadas como pistas, así que el núcleo solo gira huesos.
"""
import cmath
import math

import numpy as np

from taller import cabeza3d, cuerpo3d
from taller.actuacion import pista
from taller.cuerpo3d import entre, pared, pelaje, peluche
from taller.esqueleto import hueso
from taller.figura import DIBUJO
from taller.pincel import perfil_mechon

# (y, delante, atrás, medio ancho)
FALDA = [(914, 1046, 941, 75), (960, 1054, 933, 82), (1030, 1063, 922, 91), (1110, 1070, 912, 97), (1190, 1075, 903, 101), (1262, 1078, 896, 104)]
COLA = 74  # cuánto más larga es la parka atrás que adelante
GRUESO = 8
PIEZAS = ("faldon", "piel-faldon")
LADOS = {1: "cercana", -1: "lejana"}


def _pliegue(y, a):
    baja = np.clip((y - 930) / 330, 0, 1)
    return baja * (7.5 * np.cos(7 * a + 0.5) + 3.5 * np.cos(13 * a - 0.8)) + (1 - baja) * 2.6 * np.sin(12 * a)


def _pano(lado):
    """Un paño, del corte de enfrente al de atrás: (malla, orilla de abajo, hacia afuera)."""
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
        mas = _pliegue(y, a) - mete
        return np.stack([(delante + atras) / 2 + ((delante - atras) / 2 + mas) * c - 0.12 * baja, y + baja, (ancho + mas) * z], -1)
    fuera = rejilla(0.0)
    V, T = pared(fuera, rejilla(GRUESO))
    # Del lado izquierdo la rejilla corre al revés: sus caras también.
    return (V, T if lado > 0 else T[:, ::-1]), fuera[-1], np.stack([c, np.zeros_like(c), z], -1)[-1]


# --- Los huesos -------------------------------------------------------------------------

ESLABONES = 4


def _cadena(cual):
    """Las articulaciones en reposo, del cinturón a la orilla: (ESLABONES + 1, 2)."""
    largo = 0 if cual == "frente" else COLA
    y = np.linspace(924, 1262 + largo, ESLABONES + 1)
    nudos = np.array(FALDA, float)
    x = np.interp(y, nudos[:, 0], nudos[:, 1 if cual == "frente" else 2])
    return np.c_[x - 0.12 * largo * np.clip((y - 924) / 338, 0, 1) ** 1.5, y]


CADENAS = {cual: _cadena(cual) for cual in ("frente", "atras")}
nombre = lambda cual, lado, k: f"{cual}-{LADOS[lado]}-{k + 1}"


def _huesos(partes):
    """Los de las cuatro cadenas para [(vértices, lado)], en el orden de la malla."""
    V, lados = np.concatenate([v for v, _ in partes]), np.concatenate([np.full(len(v), l) for v, l in partes])
    nudos = np.array(FALDA, float)
    delante, atras = (np.interp(V[:, 1], nudos[:, 0], nudos[:, k]) for k in (1, 2))
    # Qué tanto va con la cadena de enfrente: todo en el frente, nada atrás, mitad y mitad de lado.
    f = np.clip((V[:, 0] - (delante + atras) / 2) / (delante - atras) + 0.5, 0, 1)
    f = f * f * (3 - 2 * f)
    salida = []
    for lado in LADOS:
        for cual, parte in (("frente", f), ("atras", 1 - f)):
            t = np.interp(V[:, 1], CADENAS[cual][:, 1], np.arange(ESLABONES + 1.0))
            for k in range(ESLABONES):
                # Cada eslabón manda a la mitad de su largo; entre dos se reparten, y arriba, con la cadera.
                w = np.clip(t * 2, 0, 1) if k == 0 else np.clip(t - k + 0.5, 0, 1)
                w = w - (np.clip(t - k - 0.5, 0, 1) if k < ESLABONES - 1 else 0)
                salida.append(hueso(nombre(cual, lado, k), nombre(cual, lado, k - 1) if k else None, (*CADENAS[cual][k], 0),
                                    enumerate(np.where(lados == lado, w * parte, 0)), flexion=((0, 0, 1), None)))
    return salida


def mallas(azar):
    """(paños, piel de la orilla), los dos assets, en el orden de `PIEZAS`."""
    panos = {lado: _pano(lado) for lado in LADOS}
    pelos = {}
    for lado, (_, orilla, sale) in panos.items():
        # El pelo de adentro asoma por la orilla: una fila, más larga atrás.
        densa, pelo = cuerpo3d.repartir(np.c_[orilla, sale], 84), []
        for i, q in enumerate(densa):
            pelo += peluche([q[:3] - [0, 5 + 5 * (i % 2), 0]], [q[3:]], 20 + 14 * i / len(densa), 9, azar, sale=0.32)
        pelos[lado] = pelaje(pelo, perfil_mechon)
    salida = []
    for formas in ({l: p[0] for l, p in panos.items()}, pelos):
        a = cabeza3d.asset(*cabeza3d.juntar(list(formas.values())))
        partes = [(V, l) for l, (V, _) in formas.items()]
        assert len(a["vertices"]) == sum(len(V) for V, _ in partes)
        salida.append(dict(a, huesos=_huesos(partes)))
    return salida


# --- El movimiento ----------------------------------------------------------------------
# De perfil, con cada punto como un complejo (x + iy): girar a favor de las manecillas es
# multiplicar por e^(iθ), porque y va hacia abajo.

PASO = 1 / 480  # segundos por paso
PESO = 9.81 * DIBUJO.metro
# El aire contra la tela: 0.5 · densidad del aire · arrastre / peso de la piel (1.5 kg/m²).
AIRE = 0.5 * 1.2 * 1.2 / 1.5 / DIBUJO.metro
TAPADO = {"frente": 1.0, "atras": 0.55}  # qué parte del viento le llega: atrás la tapa el cuerpo (estimado)
# Por segundo. Una piel pesada cae sin rebotar: el freno crítico de un péndulo de este largo es 8.
FRENA = 10.0
# Por segundo al cuadrado y por radián: cuánto vuelve cada eslabón a su reposo. De 300 a 600 da
# el mismo paso arranque donde arranque; con menos de 200 la orilla cae a un lado u otro de la rodilla.
TIESA = 400.0
# Del eje del muslo a la tela: (adelante, atrás) de `kushim_cuerpo.MUSLO` más el grueso y,
# atrás, 16 de holgura, porque ahí el paño se cierra hacia el corte. La pantorrilla no empuja:
# el paño acaba en la rodilla y, atrás, el talón sale por el corte.
MUSLO = (48.0, 68.0)

_c = lambda p: complex(p[0], p[1])
CADERA, RODILLA = _c(DIBUJO.cadera), _c(DIBUJO.rodilla)


def _muslos(v, tiempos):
    """En cada paso: (giro de la pelvis, cuánto se corre) y, por lado, los extremos del muslo."""
    e = lambda pieza: np.exp(1j * np.radians(v("rotacion", pieza, tiempos)))
    corre = lambda pieza: v("mueve_x", pieza, tiempos) + 1j * v("mueve_y", pieza, tiempos)
    g, va, salida = e("cadera"), corre("cadera"), {}
    for lado, n in LADOS.items():
        sale = corre(f"muslo-{n}")
        rodilla = sale + (RODILLA - CADERA) * e(f"muslo-{n}")
        salida[lado] = np.stack([CADERA + va + g * q for q in (sale, rodilla)], 1).tolist()
    return g.tolist(), va.tolist(), salida


def _empuja(p, a, b, radio, hacia):
    """`p` fuera del muslo de `a` a `b`, por el lado en que está (con `hacia`, 1 adelante y -1
    atrás, el de la tela es el positivo), y fuera de la bola de la rodilla. La punta que cuelga
    de la rodilla puede mecerse bajo el muslo: mandarla al otro lado doblaría la tira en dos."""
    d = b - a
    largo = abs(d)
    q = (p - a) * d.conjugate() / largo
    s, w = q.real, -q.imag * hacia  # el frente de un muslo que cuelga es +x
    if 0 < s < largo:
        return p if abs(w) >= radio else p - 1j * hacia * d / largo * (math.copysign(radio, w) - w)
    r = abs(p - b)
    return b + (p - b) * radio / r if s >= largo and 1e-6 < r < radio else p


def _colgar(pelvis, corre, muslo, cual, viento):
    """Los ángulos de los eslabones contra el reposo, en grados y en la pelvis, en cada paso."""
    reposo = [_c(p) for p in CADENAS[cual]]
    tramos = [b - a for a, b in zip(reposo, reposo[1:])]
    largos, n, k = [abs(d) for d in tramos], len(reposo), 0 if cual == "frente" else 1
    hacia, aire, salida = 1 - 2 * k, -viento * TAPADO[cual], []
    # Arranca girada con el muslo, para empezar del lado de la pierna que le toca.
    con = (muslo[0][1] - muslo[0][0]) / (RODILLA - CADERA)
    P = [CADERA + corre[0] + (con if i else pelvis[0]) * (q - CADERA) for i, q in enumerate(reposo)]
    antes = list(P)
    for g, va, (cadera, rodilla) in zip(pelvis, corre, muslo):
        nuevos = [CADERA + va + g * (reposo[0] - CADERA)]
        for i in range(1, n):
            vel = (P[i] - antes[i]) / PASO
            d = (P[i] - P[i - 1]) / largos[i - 1]
            de_frente = -1j * d
            w = ((aire - vel) * de_frente.conjugate()).real
            chueco = cmath.phase(d * (tramos[i - 1] * g).conjugate())  # el ángulo y no su seno, que volteada la dejaría así
            acel = 1j * PESO - FRENA * vel + de_frente * (AIRE * abs(w) * w + TIESA * largos[i - 1] * chueco)
            nuevos.append(P[i] + vel * PASO + acel * PASO * PASO)
        antes, P = P, nuevos
        for _ in range(10):
            for i in range(1, n):
                d = P[i] - P[i - 1]
                falta = d * (1 - largos[i - 1] / abs(d))
                if i > 1:
                    falta /= 2
                    P[i - 1] += falta
                P[i] = _empuja(P[i] - falta, cadera, rodilla, MUSLO[k], hacia)
        salida.append([(b - a) / (t * g) for a, b, t in zip(P, P[1:], tramos)])
    return np.degrees(np.angle(np.array(salida)))


def sigue(pistas, duracion, fps, viento=0.0, vuelta=None):
    """Las pistas de los huesos del faldón para lo que hacen la cadera y las piernas en
    `pistas`. `viento`: a cuánto corre, en m/s. `vuelta`: lo que dura un ciclo; antes de
    empezar da tres, para llegar ya en movimiento (sin ella, se asienta en la primera pose)."""
    de = {(p["parametro"], p["pieza"]): ([k["t"] for k in p["keyframes"]], [k["valor"] for k in p["keyframes"]])
          for p in pistas if p.get("pieza", "").startswith(("cadera", "muslo")) and "hueso" not in p}
    v = lambda parametro, pieza, t: np.interp(t, *de[parametro, pieza]) if (parametro, pieza) in de else np.zeros(len(t))
    cada = round(1 / fps / PASO)
    antes = np.arange(round((3 * vuelta if vuelta else 1.0) / PASO)) * PASO
    antes = antes % vuelta if vuelta else antes * 0
    pelvis, corre, muslos = _muslos(v, np.r_[antes, np.arange(round(duracion * fps) * cada + 1) * PASO])
    salida = []
    for lado in LADOS:
        for cual in CADENAS:
            g = _colgar(pelvis, corre, muslos[lado], cual, viento * DIBUJO.metro)[len(antes)::cada]
            g = np.diff(g, axis=1, prepend=0.0)
            for k in range(ESLABONES):
                claves = [(i / fps, round(float(x), 2)) for i, x in enumerate(g[:, k])]
                salida += [dict(pista("flexion", *claves, pieza=q, curva="lineal"), hueso=nombre(cual, lado, k)) for q in PIEZAS]
    return salida
