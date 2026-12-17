"""Pruebas del taller: lo que no ve el control por bytes.

    python -m taller.pruebas
"""
import math
import unittest
from collections import defaultdict

from taller.figura import DIBUJO, Figura, Medidas
from taller.lienzo import Motivo
from taller.movimiento import Caminata, rotar

# Otra figura: más alta, de piernas largas, con el pie más grande y en otro lugar.
ALTA = Medidas(metro=660, suelo=1640, cadera=(1040, 980), rodilla=(1040, 1300), tobillo=(1040, 1588), talon=(-31, 52), bola=(82, 46))
FPS, DURACION, INICIO = 24, 3.0, 0.55
TOLERANCIA = 0.1  # pixeles del dibujo


def piernas(medidas):
    """Las piezas de la cadera y las dos piernas de una `Figura` (sus padres y pivotes)."""
    m = Motivo(8, 8)
    fig = Figura(m, medidas)
    fig.cadera("#000000")
    for lado in ("lejana", "cercana"):
        fig.pie(lado, "#000000")
        fig.pantorrilla(lado, "#000000")
        fig.muslo(lado, "#000000")
    return m.piezas


def en_el_mundo(piezas, claves, i, pieza, punto):
    """Dónde queda `punto` (del dibujo, en `pieza`) en el cuadro `i`: cada pieza gira en
    su pivote y se lleva a sus hijas, de la punta hacia la cadera."""
    x, y = punto
    while pieza:
        ajustes = piezas[pieza]
        if "pivote" in ajustes:
            px, py = ajustes["pivote"]
            g = claves.get(("rotacion", pieza), [(0, 0)] * (i + 1))[i][1]
            rx, ry = rotar((x - px, y - py), g)
            x, y = px + rx, py + ry
        y += claves.get(("mueve_y", pieza), [(0, 0)] * (i + 1))[i][1]
        pieza = ajustes.get("padre")
    return x, y


def resbalon(piezas, caminata):
    """Lo más que se mueve en el mundo el punto de apoyo de un pie (talón al entrar, luego
    la bola) mientras está en el suelo. El mundo avanza con la figura."""
    claves = caminata.claves(DURACION, FPS, INICIO)
    med = caminata.medidas
    apoyos = defaultdict(list)
    for i in range(round(DURACION * FPS) + 1):
        t = i / FPS
        for lado, desfase in (("cercana", 0.0), ("lejana", 0.5)):
            fase = t / caminata.ciclo + INICIO + desfase
            u = fase % 1
            if u >= caminata.apoyo:
                continue
            nombre, eje = ("talon", med.talon) if u < 0.09 else ("bola", med.bola)
            tx, ty = piezas[f"pie-{lado}"]["pivote"]
            x, y = en_el_mundo(piezas, claves, i, f"pie-{lado}", (tx + eje[0], ty + eje[1]))
            apoyos[(lado, math.floor(fase), nombre)].append((x + caminata.velocidad * med.metro * t, y))
    assert len(apoyos) >= 8, "la prueba no vio suficientes pasos"
    return max(max(max(q[k] for q in ps) - min(q[k] for q in ps) for k in (0, 1)) for ps in apoyos.values())


class Caminar(unittest.TestCase):
    def test_dos_figuras_distintas_caminan_sin_patinar(self):
        for medidas in (DIBUJO, ALTA):
            with self.subTest(medidas=medidas):
                caminata = Caminata(medidas, ciclo=1.12, velocidad=0.78, apoyo=0.62, peso=(27, 9), pie=(-10, 34, 44), balanceo=2.5)
                self.assertLess(resbalon(piernas(medidas), caminata), TOLERANCIA)

    def test_zancada_larga_no_resbala(self):
        """Rápida y ligera: la pierna no alcanza la zancada con la cadera a su altura."""
        caminata = Caminata(ALTA, ciclo=0.9, velocidad=1.3, apoyo=0.62, peso=(10, 4))
        self.assertLess(resbalon(piernas(ALTA), caminata), TOLERANCIA)

    def test_cadera_solo_baja_si_hace_falta(self):
        """Si la pierna alcanza, la cadera sigue `peso` tal cual; si no, baja más."""
        def cadera(caminata):
            return [v for _, v in caminata.claves(DURACION, FPS, INICIO)[("mueve_y", "cadera")]]

        def formula(caminata):
            return [round(caminata.peso[0] + caminata.peso[1] * math.cos(4 * math.pi * (i / FPS / caminata.ciclo + INICIO - 0.07)), 3) for i in range(round(DURACION * FPS) + 1)]
        alcanza = Caminata(DIBUJO, ciclo=1.12, velocidad=0.78, apoyo=0.62, peso=(27, 9))
        self.assertEqual(cadera(alcanza), formula(alcanza))
        corta = Caminata(ALTA, ciclo=0.9, velocidad=1.3, apoyo=0.62, peso=(10, 4))
        self.assertGreater(max(a - b for a, b in zip(cadera(corta), formula(corta))), 5)

    def test_la_prueba_ve_un_resbalon(self):
        """Con las medidas de otra figura, el pie de apoyo se mueve: si esto pasara, la
        prueba de arriba no estaría midiendo nada."""
        caminata = Caminata(DIBUJO, ciclo=1.12, velocidad=0.78, apoyo=0.62, peso=(27, 9))
        self.assertGreater(resbalon(piernas(ALTA), caminata), 10 * TOLERANCIA)


if __name__ == "__main__":
    unittest.main()
