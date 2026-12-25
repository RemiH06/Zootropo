"""Pruebas de la bestia: que su esqueleto llegue a las posturas del dibujo que Remi aprobó,
sin pasarse de sus límites, y que la carne y el pelo vayan pegados a él. Corren con las demás
(`python -m taller.pruebas`)."""
import math
import unittest

import numpy as np

from taller import brazo3d, cuerpo3d as C
from taller.estilo import MAR
from taller.personajes import bestia_carne, bestia_esqueleto as E, bestia_osamenta as O, bestia_pelaje as Pelo
from taller.personajes.bestia import HUESO, HUESOS, largos


def malla(asset):
    return np.array(asset["vertices"], float), np.array(asset["triangulos"])


class Bestia(unittest.TestCase):
    def test_ningun_hueso_del_dibujo_mide_de_mas(self):
        for nombre, p in E.POSTURAS.items():
            for parte, hueso, ve, largo in largos(p):
                self.assertLessEqual(ve, largo + 1.5, (nombre, parte, hueso))

    def test_llega_a_las_posturas_del_dibujo(self):
        """En cm, de perfil. La rodilla lejana al correr es la excepción: donde se dibujó
        pide más cadera de la que un perro tiene, y queda más abajo, detrás del vientre."""
        cerca = dict(codo=6, muneca=2, palma=2, rodilla=12, corva=16, planta=8)
        for nombre, p in E.POSTURAS.items():
            L = E.lugares(nombre)
            self.assertLess(math.dist(L["cabeza"][:2], p["nuca"]), 12)
            for lado, s in (("cercano", ""), ("lejano", "_lejos")):
                for miembro, viejo, partes in (("brazo", "brazo", ("codo", "muneca", "palma")), ("pata", "pierna", ("rodilla", "corva", "planta"))):
                    for a, q in zip(partes, p[viejo + s][1:]):
                        tope = 40 if (nombre, lado, a) == ("carrera", "lejano", "rodilla") else cerca[a]
                        self.assertLess(math.dist(L[f"{miembro}-{lado}:{a}"][:2], q), tope, (nombre, miembro, lado, a))

    def test_pisa_el_suelo_y_no_cruza_las_piernas(self):
        for nombre in E.POSTURAS:
            for k, (_, alto, z) in E.lugares(nombre).items():
                if k.startswith("pata") or nombre == "carrera" and k.startswith("brazo"):
                    self.assertGreater(alto, -2.0, (nombre, k))
                    self.assertGreater(z * (1 if "cercano" in k else -1), 0, (nombre, k))
                    if k.endswith("punta"):
                        self.assertLess(alto, 2.0, (nombre, k))

    def test_nada_se_pasa_de_sus_limites(self):
        """El núcleo recortaría la pose y el pie se despegaría del suelo."""
        L = E.limites_del_tronco()
        for nombre in E.POSTURAS:
            giros, miembros, _ = E.postura(nombre)
            for q, v in giros.items():
                if q in L:
                    self.assertTrue(L[q][0] <= v <= L[q][1], (nombre, q, v))
            for miembro, angulos in miembros.items():
                huesos = {h["id"]: h for h in (E.brazo if miembro.startswith("brazo") else E.pata)()[0]}
                for (h, g), v in angulos.items():
                    a, b = huesos[h][g]["limite"]
                    self.assertTrue(a - 0.01 <= v <= b + 0.01, (nombre, miembro, h, g, v))

    def test_en_reposo_cada_hueso_mide_lo_suyo(self):
        P, Q = E.brazo()[1], E.pata()[1]
        for puntos, tramos in ((P, ("humero", "antebrazo", "palma")), (Q, ("muslo", "cana", "metatarso"))):
            lista = list(puntos.values())
            for a, b, t in zip(lista, lista[1:], tramos):
                self.assertAlmostEqual(float(np.linalg.norm(b - a)) / E.K, HUESOS[t], 3)

    def test_el_posador_rapido_da_lo_mismo_que_el_del_brazo(self):
        for huesos, miembro in ((E.brazo()[0], "brazo-cercano"), (E.pata()[0], "pata-lejano")):
            angulos = E.postura("carrera")[1][miembro]
            a, b = E._posador(huesos)(angulos), brazo3d._mundo(dict(huesos=huesos), angulos)
            for h in a:
                np.testing.assert_allclose(a[h][0], b[h][0], atol=1e-9)
                np.testing.assert_allclose(a[h][1], b[h][1], atol=1e-7)

    def test_los_huesos_son_solidos_cerrados(self):
        formas = dict(bola=C.bola((1, 2, 3), (4, 5, 6)), hueso=C.hueso_largo((0, 0, 0), (10, 90, 5), 3, 6, 5),
                      placa=C.placa([(0, 0, 0), (20, 5, 0), (18, 30, 2), (4, 22, 1)], 3), craneo=O.craneo(), quijada=O.quijada(), asta=O.asta(), torax=O.torax(), pelvis=O.pelvis())
        for nombre, (V, T) in formas.items():
            self.solidos(nombre, V, T)

    def solidos(self, nombre, V, T):
        lados = T[:, [0, 1, 1, 2, 2, 0]].reshape(-1, 2)
        ida, vuelta = lados[:, 0] * len(V) + lados[:, 1], lados[:, 1] * len(V) + lados[:, 0]
        self.assertEqual(len(np.unique(ida)), len(ida), nombre)
        np.testing.assert_array_equal(np.sort(ida), np.sort(vuelta), nombre)
        # Cada volumen suelto, con las caras hacia afuera: el núcleo no pinta la de atrás.
        de = np.arange(len(V))
        while True:
            nuevo = de.copy()
            np.minimum.at(nuevo, T.ravel(), np.repeat(de[T].min(1), 3))
            if (nuevo == de).all():
                break
            de = nuevo
        a, b, c = V[T].transpose(1, 0, 2)
        volumen = np.bincount(de[T[:, 0]], np.einsum("ij,ij->i", a, np.cross(b, c)), len(V))
        self.assertTrue((volumen[np.unique(de[T[:, 0]])] > 0).all(), nombre)

    # --- La carne y el pelo ---
    def test_la_carne_son_solidos_y_sus_pesos_no_pasan_de_uno(self):
        """En los dos lados: el lejano es el espejo y sus caras se voltean."""
        assets = {q: Pelo.viste(q)[0] for q in ("piel", *Pelo.PIEZAS, "brazo-cercano", "brazo-lejano", "pata-cercano", "pata-lejano")}
        for q, a in assets.items():
            V, T = malla(a)
            self.solidos(q, V, T)
            suma = np.zeros(len(V))
            for h in a.get("huesos", []):
                for i, w in h["pesos"]:
                    suma[i] += w
            self.assertLessEqual(suma.max(), 1.0005, q)
            if q.startswith("brazo"):  # cuelga entero de sus huesos, menos de nada de la pieza
                self.assertGreater(suma.min(), 0.999, q)

    def test_el_pelo_del_brazo_sale_de_donde_dice(self):
        """Las alturas que recibe el pelaje son las de la piel (un ciclo de los dedos las
        pisaba y todo el pelo caía en otro lugar) y el del antebrazo va repartido."""
        d = bestia_carne.brazo()[1]
        alto = (d["piel"].mean(1)[:, 1] - d["puntos"]["hombro"][1]) / E.K
        np.testing.assert_allclose(alto, d["s"][:, 0], atol=2.0)
        l1 = E.HUESOS["humero"]
        raices = np.array([(m.puntos[0, 1] - d["puntos"]["hombro"][1]) / E.K - l1 for m in Pelo._brazo()[2]])
        cuenta, _ = np.histogram(raices, [24, 46, 68, 90, 112])
        self.assertTrue((cuenta >= 3).all(), cuenta)

    def test_el_pelo_sale_de_la_piel_y_no_se_mete_en_ella(self):
        """Cada mechón del tronco nace junto a la piel y su punta queda afuera, también donde
        la garganta baja al pecho o el lomo a las costillas (se metían hasta 16 cm)."""
        _, P, N, _ = bestia_carne.piel_tronco()
        piel, normales = P.reshape(-1, 3), N.reshape(-1, 3)
        for q, lista in Pelo.melena().items():
            for m in lista:
                self.assertLess(np.linalg.norm(piel - m.puntos[0], axis=1).min() / E.K, 6, q)
                k = np.argmin(np.linalg.norm(piel - m.puntos[-1], axis=1))
                self.assertGreater((m.puntos[-1] - piel[k]) @ normales[k] / E.K, 0, q)

    def test_la_piel_del_tronco_gira_con_sus_piezas(self):
        for nombre in E.POSTURAS:
            giros = {q: v for q, v in E.postura(nombre)[0].items() if q not in ("cadera", "quijada")}
            pistas = Pelo.cuerpo(1.0, postura=nombre).pistas
            valor = lambda pieza, prop, hueso=None: [round(k["valor"], 3) for p in pistas for k in p["keyframes"] if (p.get("pieza"), p["parametro"], p.get("hueso")) == (pieza, prop, hueso)]
            if giros:  # erguida es el reposo: no gira nada
                self.assertEqual(set(giros), {q for q, *_ in bestia_carne.DOBLA})
            for q, v in giros.items():
                self.assertEqual(valor(q, "rotacion"), [round(v, 3)])
                self.assertEqual(valor("piel", "flexion", q), [round(v, 3)], (nombre, q))

    def test_el_color_se_conserva_y_el_hueso_se_vuelve_papel(self):
        """`rayado.color` separa por saturación: el pelo y la piel, arriba; el hueso, abajo."""
        def saturacion(hexa):
            c = [int(hexa[i:i + 2], 16) for i in (1, 3, 5)]
            return (max(c) - min(c)) / max(c)
        corte = MAR.luz["rayado"]["color"]
        for tonos in (Pelo.PATA, Pelo.LOMO, Pelo.FLANCO):
            for t in tonos:
                self.assertGreaterEqual(saturacion(t), corte + 0.1, t)  # la sombra, fría, le quita algo
        self.assertLess(saturacion(HUESO), corte / 2)
        self.assertTrue(Pelo.cuerpo(1.0).piezas["ojos"]["luz_propia"])
