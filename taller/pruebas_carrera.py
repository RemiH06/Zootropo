"""Pruebas de la carrera (`taller.carrera`) y de Kushim corriendo. Corren con las demás:

    python -m taller.pruebas
"""
import math
import unittest
from collections import defaultdict

import numpy as np

from taller.actuacion import pista
from taller.carrera import G, MUYBRIDGE_60, Carrera
from taller.esqueleto import LIMITES
from taller.figura import DIBUJO, Medidas

ALTA = Medidas(metro=660, suelo=1640, cadera=(1040, 980), rodilla=(1040, 1300), tobillo=(1040, 1588), talon=(-31, 52), bola=(82, 46))
FPS = 200


def carrera(medidas=DIBUJO, velocidad=5.0, ciclo=0.60):
    return Carrera(medidas, MUYBRIDGE_60, velocidad, ciclo, pelvis=(4.0, 5.0), dedos=True, echa=6.0)


def bola_en_el_mundo(claves, c, lado, i):
    """Dónde queda la bola del pie de `lado` en el cuadro `i`, rearmando la pierna desde las
    pistas: así se revisa lo que recibe el núcleo y no lo que `Carrera` dice que hizo."""
    med, v = c.medidas, lambda p, q: claves[p, f"{q}-{lado}"][i][1]
    g = math.radians(claves["rotacion", "cadera"][i][1])
    dx, dy = v("mueve_x", "muslo"), v("mueve_y", "muslo")
    x, y = dx * math.cos(g) - dy * math.sin(g), med.cadera[1] + claves["mueve_y", "cadera"][i][1] + dx * math.sin(g) + dy * math.cos(g)
    for hueso, (dx, dy) in (("muslo", (0, c.muslo)), ("pantorrilla", (0, c.tibia)), ("pie", med.bola)):
        g += math.radians(v("rotacion", hueso))
        x, y = x + dx * math.cos(g) - dy * math.sin(g), y + dx * math.sin(g) + dy * math.cos(g)
    return x + c.velocidad * med.metro * claves["mueve_y", "cadera"][i][0], y


class Correr(unittest.TestCase):
    def test_corre_sin_patinar_y_con_vuelo(self):
        """Con dos figuras: la bola del pie de apoyo no se mueve en el mundo, y entre pisada y
        pisada los dos pies van en el aire."""
        for medidas in (DIBUJO, ALTA):
            c = carrera(medidas)
            claves, pasos, vuelo = c.claves(1.8, FPS), defaultdict(list), 0
            for i in range(round(1.8 * FPS) + 1):
                fases = {lado: i / FPS / c.ciclo + d for lado, d in (("cercana", 0.0), ("lejana", 0.5))}
                pisan = [lado for lado, f in fases.items() if f % 1 < c.apoyo - 1e-6]
                self.assertLessEqual(len(pisan), 1)
                vuelo += not pisan
                for lado in pisan:
                    pasos[lado, math.floor(fases[lado])].append(bola_en_el_mundo(claves, c, lado, i))
            self.assertGreaterEqual(len(pasos), 5)
            for ps in pasos.values():
                for eje in zip(*ps):
                    self.assertLess(max(eje) - min(eje), 0.1)
            self.assertAlmostEqual(vuelo / (1.8 * FPS), 1 - 2 * c.apoyo, delta=0.03)

    def test_en_el_aire_cae_con_la_gravedad(self):
        """La cadera en el vuelo acelera 9.81 m/s² hacia abajo, y ni al despegar ni al entrar
        cambia de golpe su velocidad."""
        c, h = carrera(), 1e-3
        y = lambda f: c.cadera(f) / c.medidas.metro
        v = lambda f: (y(f + h) - y(f - h)) / (2 * h * c.ciclo)
        medio = (c.apoyo + 0.5) / 2
        self.assertAlmostEqual((y(medio + h) - 2 * y(medio) + y(medio - h)) / (h * c.ciclo) ** 2, G, delta=0.01)
        for f in (c.apoyo, 0.5, 1.0):
            self.assertAlmostEqual(v(f - 2 * h), v(f + 2 * h), delta=0.05)

    def test_la_rodilla_es_la_de_la_lamina(self):
        """En el apoyo dobla y se estira al empujar, como en la lámina, y en el aire se pliega
        casi hasta el límite del esqueleto sin pasarlo; ninguna articulación brinca."""
        c = carrera()
        claves = c.claves(0.6, FPS)
        r = [v for _, v in claves["rotacion", "pantorrilla-cercana"]][:-1]
        apoyo = r[:round(c.apoyo * len(r))]
        medio, despega = max(apoyo), apoyo[-1]
        self.assertTrue(50 < medio < 62, medio)
        self.assertTrue(15 < despega < 32, despega)
        self.assertTrue(130 < max(r) < LIMITES["rodilla", "flexion"][1], max(r))
        for pieza in ("muslo-cercana", "pantorrilla-cercana", "pie-cercana"):
            v = [q for _, q in claves["rotacion", pieza]][:-1]
            self.assertLess(max(abs(a - b) for a, b in zip(v, v[1:] + v[:1])), 15, pieza)

    def test_las_dos_piernas_corren_igual(self):
        """La lejana hace lo de la cercana medio ciclo después."""
        claves, medio = carrera().claves(0.6, FPS), 60
        for pieza in ("muslo", "pantorrilla", "pie"):
            a, b = ([v for _, v in claves["rotacion", f"{pieza}-{lado}"]][:-1] for lado in ("cercana", "lejana"))
            self.assertLess(max(abs(p - q) for p, q in zip(a, b[medio:] + b[:medio])), 0.05, pieza)

    def test_despacio_no_es_correr(self):
        with self.assertRaises(ValueError):
            carrera(velocidad=1.2, ciclo=1.0)

    def test_kushim_no_pasa_sus_limites(self):
        """Ninguna pista de la carrera necesita que el núcleo la recorte."""
        from taller.personajes.kushim_carrera import correr
        from taller.personajes.kushim_cuerpo import brazo, cuerpo
        piezas = cuerpo(0.6).piezas
        for p in correr(0.6, 24):
            valores = [k["valor"] for k in p["keyframes"]]
            if "hueso" in p:
                lado = 1 if p["pieza"].endswith("cercano") else -1
                h = next(h for h in brazo(lado)["huesos"] if h["id"] == p["hueso"])
                limite = h[p["parametro"]]["limite"]
            else:
                limite = piezas[p["pieza"]].get("limites", {}).get(p["parametro"])
            if limite:
                self.assertGreaterEqual(min(valores), limite[0], (p["pieza"], p.get("hueso"), p["parametro"]))
                self.assertLessEqual(max(valores), limite[1], (p["pieza"], p.get("hueso"), p["parametro"]))


    def test_la_capucha_puesta_voltea_con_la_cabeza(self):
        """La cabeza y el pelo caben en la tela, y su orilla queda frente a la cara al voltear:
        los huesos de la capucha llegan a donde llegan las piezas del cuello y la cabeza."""
        import random
        from taller import brazo3d
        from taller.esqueleto import rotacion
        from taller.personajes import kushim, kushim_capucha as C
        from taller.personajes.kushim_cuerpo import CABEZA, CUELLO, cuerpo
        k, ox, oy = CABEZA
        for V, T in (kushim.cabeza_3d(), kushim.vestido()[0]):
            P = V[np.unique(T)] * k + [ox, oy, 0]
            self.assertLess(np.nanmax(C.holgura(P)), 1)
        gira = {"cuello": (-30, 5), "cabeza": (-50, -8)}  # (giro, rotacion)
        pistas = [pista(q, (0, v), pieza=n) for n, g in gira.items() for q, v in zip(("giro", "rotacion"), g)]
        m = cuerpo(1.0, actua=pistas, puesta=True, libro=False)
        self.assertFalse([n for n in m.piezas if "codice" in n or n in ("cola", "atadura")])
        copiadas = {(p["hueso"], p["parametro"]): p["keyframes"][0]["valor"] for p in m.pistas if p["pieza"] == "capucha"}
        self.assertEqual(copiadas, {("cuello", "abduccion"): -30, ("cuello", "flexion"): 5, ("cabeza", "abduccion"): -50, ("cabeza", "flexion"): -8})
        a = C.mallas(CUELLO, random.Random(1))[0]
        R, t = brazo3d._mundo(a, copiadas)["cabeza"]
        # Como el núcleo mueve las piezas: cada una primero `rotacion` y luego `giro`, y después su padre.
        de = lambda n: rotacion((0, 1, 0), gira[n][0]) @ rotacion((0, 0, 1), gira[n][1])
        c, frente = np.array([*CUELLO, 0.0]), np.array([1064.0, 514.0, 0.0])
        np.testing.assert_allclose(R @ frente + t, c + de("cuello") @ de("cabeza") @ (frente - c), atol=1e-6)
        pesos = dict(a["huesos"][1]["pesos"])
        arriba = [i for i, v in enumerate(a["vertices"]) if v[1] < C.CON_CABEZA[1]]
        self.assertTrue(arriba and all(pesos[i] == 1 for i in arriba))  # la orilla sobre la frente, toda con la cabeza


if __name__ == "__main__":
    unittest.main()
