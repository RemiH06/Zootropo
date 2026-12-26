"""Pruebas de lo que Kushim mueve además de las piernas: el faldón, el gesto y el busto del
corte cercano. Corren con las demás:

    python -m taller.pruebas
"""
import math
import random
import unittest

import numpy as np

from taller.actuacion import pista
from taller.figura import CINTURA, DIBUJO, HOMBRO
from taller.personajes import kushim, kushim_faldon as F, kushim_gesto as G

FPS, CICLO = 40, 0.6  # un ciclo da un número entero de cuadros


def lee(pistas, parametro, pieza, hueso=None):
    """La función del tiempo que recibe el núcleo para un giro (0 si nadie lo mueve)."""
    for p in pistas:
        if (p["parametro"], p.get("pieza"), p.get("hueso")) == (parametro, pieza, hueso):
            ts, vs = zip(*((k["t"], k["valor"]) for k in p["keyframes"]))
            return lambda t: float(np.interp(t, ts, vs))
    return lambda t: 0.0


def giro(grados):
    return complex(math.cos(math.radians(grados)), math.sin(math.radians(grados)))


class Kushim(unittest.TestCase):
    def test_el_faldon_no_atraviesa_el_muslo_y_se_repite(self):
        """Rearma las tiras desde las pistas, en la pelvis: ninguna articulación queda dentro
        del muslo de su lado, ningún eslabón se voltea sobre el anterior y cada ciclo repite al
        de antes. En la segunda fase la orilla de enfrente arrancaba doblada y ya no volvía."""
        from taller.personajes.kushim_carrera import correr
        cuadros, vuelta = round(2 * CICLO * FPS) + 1, round(CICLO * FPS)
        for inicio in (0.0, 0.875):
            pistas = correr(2 * CICLO, FPS, inicio)
            for lado, n in F.LADOS.items():
                pierna = {q: lee(pistas, q, f"muslo-{n}") for q in ("rotacion", "mueve_x", "mueve_y")}
                for cual, reposo in F.CADENAS.items():
                    eslabones = [lee(pistas, "flexion", "faldon", F.nombre(cual, lado, k)) for k in range(F.ESLABONES)]
                    tiras = []
                    for i in range(cuadros):
                        t, g, p, tira = i / FPS, 0.0, complex(*reposo[0]), []
                        a = F.CADERA + complex(pierna["mueve_x"](t), pierna["mueve_y"](t))
                        d = (F.RODILLA - F.CADERA) * giro(pierna["rotacion"](t))
                        for k, gira in enumerate(eslabones):
                            self.assertLess(abs(gira(t)), 90, (inicio, cual, n, k, i))
                            g += gira(t)
                            p += complex(*(reposo[k + 1] - reposo[k])) * giro(g)
                            tira.append(p)
                            q = (p - a) * d.conjugate() / abs(d)
                            if 0 < q.real < abs(d):
                                self.assertGreater(abs(q.imag), F.MUSLO[cual == "atras"] - 6, (inicio, cual, n, k, i))
                        tiras.append(tira)
                    tiras = np.array(tiras)
                    self.assertLess(np.abs(tiras[:vuelta] - tiras[vuelta:2 * vuelta]).max(), 3, (inicio, cual, n))

    def test_el_faldon_cuelga_del_cinturon(self):
        """Arriba va con la cadera y de ahí para abajo todo con sus huesos, sin huecos."""
        for a in F.mallas(random.Random(1)):
            suma = np.zeros(len(a["vertices"]))
            for h in a["huesos"]:
                for i, w in h["pesos"]:
                    suma[i] += w
            y = np.array(a["vertices"])[:, 1]
            np.testing.assert_allclose(suma[y < 924], 0, atol=1e-3)
            np.testing.assert_allclose(suma[y > 924 + 0.5 * (F.CADENAS["atras"][1, 1] - 924)], 1, atol=1e-2)

    def test_la_boca_cerrada_no_ensena_nada(self):
        """Con la quijada en reposo, el hueco y los dientes quedan detrás de la piel vistos de
        frente; solo la rendija entre los labios deja ver lo oscuro."""
        V, T = kushim.cabeza_3d()
        A = V[T]

        def piel(y, z):
            P = A[:, :, 1:]
            d = lambda i, j: (P[:, j, 0] - P[:, i, 0]) * (z - P[:, i, 1]) - (P[:, j, 1] - P[:, i, 1]) * (y - P[:, i, 0])
            a, b, c = d(0, 1), d(1, 2), d(2, 0)
            s = (((a >= 0) & (b >= 0) & (c >= 0)) | ((a <= 0) & (b <= 0) & (c <= 0))) & (np.abs(a + b + c) > 1e-9)
            return ((A[s, 2, 0] * a[s] + A[s, 0, 0] * b[s] + A[s, 1, 0] * c[s]) / (a + b + c)[s]).max()
        for nombre, (P, _) in zip(("boca", "dientes"), G.boca()):
            for x, y, z in P:
                if abs(y - G.LABIOS[1]) > 6:
                    self.assertLess(x, piel(y, z + 1e-3), (nombre, round(y), round(z)))

    def test_la_boca_abre_en_ovalo(self):
        """Al centro el labio de arriba se queda y el de abajo baja entero; en la comisura los
        dos bajan la mitad, así que ahí no se separan."""
        _, alto, ancho = G.LABIOS
        separa = lambda z: float(np.diff(G._quijada(np.array([[800.0, alto - 2, z], [800.0, alto + 2, z]])))[0])
        self.assertGreater(separa(0), 0.95)
        self.assertLess(separa(ancho), 0.05)
        medios = [separa(z) for z in np.linspace(0, ancho, 9)]
        self.assertEqual(medios, sorted(medios, reverse=True))
        self.assertAlmostEqual(float(G._quijada(np.array([[800.0, alto, ancho]]))[0]), 0.5, delta=0.02)

    def test_los_gestos_de_la_toma_caben_en_sus_limites(self):
        """Cada pista del gesto mueve un hueso que existe y no necesita que el núcleo la recorte."""
        from taller.escenas.mar import mira_atras
        from taller.personajes.kushim_busto import busto
        m = busto(0.1)
        movidos = set()
        for p in mira_atras():
            if "hueso" in p:
                h = next(h for h in m.piezas[p["pieza"]]["malla"]["huesos"] if h["id"] == p["hueso"])
                valores = [k["valor"] for k in p["keyframes"]]
                self.assertGreaterEqual(min(valores), h[p["parametro"]]["limite"][0], (p["pieza"], p["hueso"]))
                self.assertLessEqual(max(valores), h[p["parametro"]]["limite"][1], (p["pieza"], p["hueso"]))
                movidos.add((p["pieza"], p["hueso"]))
        self.assertEqual(movidos, {(q, h) for q, hs in G.HUESOS.items() for h in hs})

    def test_el_busto_va_donde_el_cuerpo(self):
        """El hombro del busto cae donde el del cuerpo entero, a su escala, y el torso no pierde
        ningún giro de la cadera: un corte de lejos a cerca no brinca."""
        from taller.personajes.kushim_busto import ESCALA, del_cuerpo
        from taller.personajes.kushim_carrera import correr
        pistas = correr(CICLO, FPS) + [pista("mueve_x", (0, 0), (CICLO, 40), pieza="cadera", curva="lineal")]
        de_lejos = {(p["parametro"], p["pieza"]) for p in pistas if p["pieza"] in ("cadera", "torso")}
        self.assertLessEqual(de_lejos, {("rotacion", "cadera"), ("mueve_x", "cadera"), ("mueve_y", "cadera"), ("rotacion", "torso")})
        cerca = del_cuerpo(pistas, CICLO, FPS)
        self.assertFalse([p for p in cerca if p.get("pieza") == "cadera"])
        c, cintura, hombro = F.CADERA, complex(*CINTURA), complex(*HOMBRO[:2])
        for i in range(round(CICLO * FPS) + 1):
            v = lambda ps, q, n: lee(ps, q, n)(i / FPS)
            torso = cintura + (hombro - cintura) * giro(v(pistas, "rotacion", "torso"))
            lejos = c + (torso - c) * giro(v(pistas, "rotacion", "cadera")) + complex(v(pistas, "mueve_x", "cadera"), v(pistas, "mueve_y", "cadera"))
            de_cerca = ESCALA * cintura + ESCALA * (hombro - cintura) * giro(v(cerca, "rotacion", "torso")) + complex(v(cerca, "mueve_x", "torso"), v(cerca, "mueve_y", "torso"))
            self.assertLess(abs(de_cerca / ESCALA - lejos), 0.05, i)


if __name__ == "__main__":
    unittest.main()
