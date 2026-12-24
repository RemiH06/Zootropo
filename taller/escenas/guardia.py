"""María Constantina, de pie, alza la guadaña a la guardia en alto con las dos manos.

Sola, una mano no puede: el centro de masa de la guadaña cae a 0.87 m del puño y, de
lado, la muñeca tendría que aguantar 26 N·m (da de 5 a 10). Así que, en orden:

1. La mano lejana sube y agarra la punta del asta, junto a la cercana.
2. Las dos empujan la punta hacia abajo y adelante: el asta gira sobre el trapecio y la
   cabeza sube. Casi vertical, el peso ya no hace palanca y el asta deja el hombro.
3. La cercana corre por el asta hacia la cabeza, a `ATRAS`, y las dos la suben hasta
   tenerla horizontal sobre la cabeza, con la hoja atrás: la guardia.

Las pistas de los dos brazos salen de `taller.asta` (el puño en el asta, el codo y cuánto
rueda el puño, buscados), las de la clavícula de `brazo3d.cintura` y la tensión de cada
músculo de la carga: el peso y lo que cuesta acelerar el asta (`asta.inercia`).
"""
import functools
import math

import numpy as np

from taller import asta as A
from taller import brazo3d
from taller.actuacion import pista
from taller.personajes import constantina as C

ASTA = A.Asta(C.PUNO, C.CABEZA_G, C.HOMBRO)
MASAS = [(1.0, C.PESO_HOJA), (0.5, C.PESO_ASTA)]
LEJANA, ATRAS = 0.0, 0.30  # dónde agarra la lejana y hasta dónde corre la cercana
# Constantina pesa 58 kg (estimado); de Winter, tabla 4.1: el brazo 0.028 y el antebrazo
# con la mano 0.022 del cuerpo.
BRAZO_KG = (0.028 * 58, 0.022 * 58)
# Lo más que dan, en N·m, en una contracción máxima (estimado, sin fuente; los de extender,
# los de la carga de `constantina.FUERZA`).
FUERZA = {("hombro", 1): ("deltoides-anterior", 40.0), ("hombro", -1): ("deltoides-posterior", 45.0),
          ("codo", 1): ("biceps", 40.0), ("codo", -1): ("triceps", 30.0),
          ("abduccion", 1): ("deltoides-medio", 0.29 * 58 * 9.81 * 0.9 * C.HUMERO / C.MEDIDAS.metro)}
# La abducción, de Westrick y otros, «Isometric Shoulder Strength Reference Values for
# Physically Active Collegiate Males and Females», Sports Health 2013, 5(1):17, tabla 3:
# 73 mujeres de 62.6 kg empujan 0.29 de su peso con el brazo a un lado y el dinamómetro
# justo arriba del codo (palanca estimada: 0.9 del húmero). Da 40 N·m. La aducción (el
# pectoral mayor y el dorsal ancho) no tiene músculo en el muñeco: no se tensa nada.
# El asta, una vara pareja de su largo para su propio giro; la hoja, un punto (estimado).
PROPIA = C.PESO_ASTA * (math.dist(C.PUNO, C.CABEZA_G) / C.MEDIDAS.metro) ** 2 / 12
PASO = 1 / 240  # el de las diferencias finitas de la aceleración, en segundos
# Los tiempos, en segundos: (de, a).
ALCANZA, PALANCA, DESPEGA, CORRE, SUBE = (0.4, 1.3), (1.3, 2.4), (2.2, 2.8), (2.6, 3.4), (2.9, 4.4)
DURACION = 6.5
PALANCA_GRADOS = 38.0  # lo que gira el asta en el trapecio
DESPEGA_XY = (18.0, -26.0)  # lo que la alzan para dejar el hombro
GUARDIA = (2.0, 50.0, -195.0)  # la pose del asta en alto (grados, x, y)
CUELGA = {("humero", "flexion"): -4.0, ("antebrazo", "flexion"): 12.0, ("radio", "torsion"): C.VUELTA}  # la lejana, de pie


def _rampa(t, de_a):
    a, b = de_a
    u = min(max((t - a) / (b - a), 0.0), 1.0)
    return u * u * (3 - 2 * u)


def pose_asta(t):
    """(grados, x, y) del asta en `t`, y qué tanto se apoya aún en el hombro (0 a 1)."""
    p = ASTA.sobre(C._apoyo(), PALANCA_GRADOS * _rampa(t, PALANCA))
    d = _rampa(t, DESPEGA)
    p = (p[0], p[1] + DESPEGA_XY[0] * d, p[2] + DESPEGA_XY[1] * d)
    u = _rampa(t, SUBE)
    p = tuple(a + (b - a) * u for a, b in zip(p, GUARDIA))
    respira = 2.0 * math.sin(2 * math.pi * (t - SUBE[1]) / 3.4) * _rampa(t, (SUBE[1], SUBE[1] + 0.6))
    return (p[0], p[1], p[2] + respira), 1.0 - d


def _hombro(angulos, desde):
    """Dónde va el hombro con la clavícula que lo lleva (`brazo3d.cintura`), desde `desde`."""
    x, y = (a - b for a, b in zip(brazo3d.cintura(angulos, C.MEDIDAS.metro), desde))
    return (C.HOMBRO[0] + x, C.HOMBRO[1] + y, 0.0), (x, y)


def _malla(lado):
    largo = C.agarre()[1] if lado == "cercano" else math.dist(C.CODO_LEJANO, C.MANO_LEJANA)
    return brazo3d.asset(C.HUMERO, largo, C.MANO_L, C.HOMBRO, izquierdo=lado == "lejano")


class _Puno:
    """Un puño que sigue al asta cuadro a cuadro: guarda cuánto rodó y dónde iba el codo
    para que el cuadro que sigue se busque cerca. El primero se busca entero (`_mejor`),
    salvo que traiga de dónde empezar."""

    def __init__(self, lado, al_reves=False, antes=None):
        self.lado, self.al_reves, self.antes = lado, al_reves, antes
        self.limites = A.limites(_malla(lado))
        self.mano = "izquierda" if lado == "lejano" else "derecha"

    def __call__(self, pose, s, hombro, busca=True):
        if self.antes is None:
            self.antes = self._mejor(pose, s, hombro)
        a, e, w, g, f = A.alcanzar(ASTA, pose, s, hombro, C.HUMERO, C.ANTEBRAZO_L, C.MANO_L, self.antes, self.limites, self.mano, self.al_reves, busca)
        return a, e, w, (g, f, tuple(np.subtract(w[:2], e[:2])))

    def sigue(self, resultado):
        self.antes = resultado[3]

    def _mejor(self, pose, s, hombro):
        mejor = None
        for g in range(-180, 180, 30):
            for f in range(-180, 180, 30):
                for antebrazo in ((0.3, -1.0), (1.0, 0.0), (0.0, 1.0)):
                    try:
                        a, e, w, g2, f2 = A.alcanzar(ASTA, pose, s, hombro, C.HUMERO, C.ANTEBRAZO_L, C.MANO_L, (g, f, antebrazo), self.limites, self.mano, self.al_reves, False)
                    except ValueError:
                        continue
                    costo = 10 * A.exceso(a, self.limites) + A.tuerce(a)
                    if mejor is None or costo < mejor[0]:
                        mejor = (costo, (g2, f2, tuple(np.subtract(w[:2], e[:2]))))
        a, e, w, g, f = A.alcanzar(ASTA, pose, s, hombro, C.HUMERO, C.ANTEBRAZO_L, C.MANO_L, mejor[1], self.limites, self.mano, self.al_reves)
        return g, f, tuple(np.subtract(w[:2], e[:2]))


def _mezcla(a, b, u):
    # Las llaves en el orden de `a` y luego las nuevas de `b`: un `set` de textos cambia de orden
    # en cada corrida de Python, y con él el de las pistas en el JSON.
    return {q: a.get(q, 0.0) + (b.get(q, 0.0) - a.get(q, 0.0)) * u for q in {**a, **b}}


@functools.cache
def cuadros(fps=24, duracion=DURACION):
    """Por cuadro: dict con t, la pose del asta, los ángulos de cada brazo, el corrimiento
    de cada clavícula y la tensión de cada músculo.

    La cercana cierra primero con el índice hacia la cabeza, como carga; para correr por el
    asta la suelta y vuelve a cerrar al revés, con el índice hacia la punta: con el brazo
    arriba, del otro modo el antebrazo tendría que girar 20° más de lo que gira. Mientras
    corre, el brazo va de una pose a la otra."""
    dibujado = brazo3d.cintura(C.agarre()[0], C.MEDIDAS.metro)
    colgado = brazo3d.ritmo(CUELGA)
    vista, w, e = C._cercano()
    carga = _Puno("cercano", antes=(C.GIRO_PUNO, A.fi_de((*C.HOMBRO, 0.0), w, C.HUMERO, C.ANTEBRAZO_L, e), tuple(np.subtract(w[:2], e[:2]))))
    alto, lejana = _Puno("cercano", al_reves=True), _Puno("lejano")
    ang_c, ang_l = C.agarre()[0], colgado
    salida = []
    for i in range(round(duracion * fps) + 1):
        t = i / fps
        pose, apoyo = pose_asta(t)
        u, agarra = _rampa(t, CORRE), _rampa(t, (ALCANZA[1] - 0.15, ALCANZA[1]))
        for _ in range(2):  # el hombro depende de la pose que lleva
            hc, mc = _hombro(ang_c, dibujado)
            hl, ml = _hombro(ang_l, (0.0, 0.0))
            uno = carga(pose, C.AGARRE, hc, busca=i > 0) if t < CORRE[1] else None
            otro = alto(pose, ATRAS, hc) if t >= CORRE[0] else None
            ang_c = _mezcla(uno[0], otro[0], u) if uno and otro else (uno or otro)[0]
            codo_c, mu_c = ((np.asarray(uno[k]) * (1 - u) + np.asarray(otro[k]) * u) if uno and otro else (uno or otro)[k] for k in (1, 2))
            # La lejana: la pose con que cierra en la punta, y antes, de colgada a esa.
            al = lejana(pose, LEJANA, hl)
            ang_l = _mezcla(colgado, al[0], _rampa(t, ALCANZA))
        for p, r in ((carga, uno), (alto, otro), (lejana, al)):
            if r:
                p.sigue(r)
        normal = np.array([-1.0, 1.0]) * ASTA.hacia(pose)[::-1]
        normal = normal / np.linalg.norm(normal) * (1 if normal[1] < 0 else -1)
        sc = C.AGARRE + (ATRAS - C.AGARRE) * u
        acelera = A.inercia(ASTA, lambda q: pose_asta(q)[0], t, MASAS, PASO, C.MEDIDAS.metro, PROPIA)
        fuerzas, _ = A.cargas(ASTA, pose, MASAS, [(sc, 1 - 0.7 * math.sin(math.pi * u)), (LEJANA, agarra)], (C._apoyo(), normal, apoyo), C.MEDIDAS.metro, acelera)
        tension = {}
        for lado, (h, codo_, mu, fz) in (("cercano", (hc, codo_c, mu_c, fuerzas[0])), ("lejano", (hl, *al[1:3], fuerzas[1] if agarra > 0 else (0.0, 0.0)))):
            tension[lado] = _tension(*A.momentos(h, codo_, mu, fz, BRAZO_KG, C.MEDIDAS.metro, lado == "lejano"))
        if t <= ALCANZA[1]:  # la lejana colgada no hace más que sostenerse
            tension["lejano"] = {m: v * _rampa(t, ALCANZA) for m, v in tension["lejano"].items()}
        salida.append(dict(t=t, asta=pose, corre=u, cercano=ang_c, lejano=ang_l, clavicula=dict(cercano=mc, lejano=ml), tension=tension,
                           exceso={"cercano": A.exceso(ang_c, carga.limites), "lejano": A.exceso(ang_l, lejana.limites)}))
    return salida


def _tension(hombro, abduccion, codo_):
    """{músculo: de 0 a 1} con lo que hace cada articulación (a favor de la flexión y de
    la abducción); la aducción no tensa ninguno de los que hay."""
    salida = {m: 0.0 for m, _ in FUERZA.values()}
    for donde, momento in (("hombro", hombro), ("abduccion", abduccion), ("codo", codo_)):
        if (donde, 1 if momento > 0 else -1) in FUERZA:
            m, maximo = FUERZA[donde, 1 if momento > 0 else -1]
            salida[m] = min(1.0, abs(momento) / maximo)
    return salida


def pistas(duracion=DURACION, fps=24):
    """Las pistas de la guardia para `constantina.cuerpo(alzada=True)`."""
    cs = cuadros(fps, duracion)
    claves = {}

    def pon(parametro, pieza, t, v, **extra):
        claves.setdefault((parametro, pieza, tuple(extra.items())), []).append((t, round(v, 4 if parametro == "activacion" else 3)))
    mano = brazo3d.pose_de_la_mano("AGARRE")
    suelta = brazo3d.pose_de_la_mano("SUELTA")
    for c in cs:
        t, (r, x, y) = c["t"], c["asta"]
        for q in ("asta", "hoja"):
            pon("rotacion", q, t, r)
            pon("mueve_x", q, t, x)
            pon("mueve_y", q, t, y)
        pon("rotacion", "cadena", t, -r - 6 + 4 * math.sin(2 * math.pi * t / 1.7))  # cuelga
        for lado in ("cercano", "lejano"):
            for (h, g), v in c[lado].items():
                if (h, g) in mano:
                    continue
                pon(g, f"brazo-{lado}", t, v, hueso=h)
            mx, my = c["clavicula"][lado]
            pon("mueve_x", f"clavicula-{lado}", t, mx)
            pon("mueve_y", f"clavicula-{lado}", t, my)
            for m, v in c["tension"][lado].items():
                pon("activacion", f"brazo-{lado}", t, v, musculo=m)
        # La lejana cierra el puño al llegar; la cabeza se va un poco atrás con el peso arriba.
        u = _rampa(t, (ALCANZA[1] - 0.3, ALCANZA[1]))
        for q, v in mano.items():
            pon(q[1], "brazo-lejano", t, suelta.get(q, 0.0) + (v - suelta.get(q, 0.0)) * u, hueso=q[0])
        abre = math.sin(math.pi * c["corre"])  # la cercana se abre para correr
        for q, v in mano.items():
            pon(q[1], "brazo-cercano", t, v + (suelta.get(q, 0.0) - v) * abre, hueso=q[0])
        arriba = _rampa(t, SUBE)
        pon("rotacion", "cuello", t, -1.5 - 3.0 * arriba)
        pon("rotacion", "cabeza", t, -2.5 - 4.0 * arriba)
    salida = [dict(pista(p, *v, pieza=q, curva="lineal"), **dict(extra)) for (p, q, extra), v in claves.items()]
    return salida
