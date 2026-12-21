"""Pruebas del taller: lo que no ve el control por bytes.

    python -m taller.pruebas
"""
import math
import unittest
from unittest import mock
from collections import defaultdict

from taller.figura import DIBUJO, Figura, Medidas
from taller.lienzo import Motivo, suave
from taller import manos
from taller.calco import MUYBRIDGE, Calco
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
        x += claves.get(("mueve_x", pieza), [(0, 0)] * (i + 1))[i][1]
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
            nombre, eje = ("talon", med.talon) if caminata.pie(u)[2] < 0 else ("bola", med.bola)  # gira en el talón al entrar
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

    def test_el_calco_camina_sin_patinar(self):
        for medidas in (DIBUJO, ALTA):
            with self.subTest(medidas=medidas):
                self.assertLess(resbalon(piernas(medidas), Calco(medidas, MUYBRIDGE, velocidad=0.78, balanceo=2.5)), TOLERANCIA)

    def test_la_pelvis_aplana_el_paso_sin_patinar(self):
        """Con la pelvis que gira y cae, cada pierna cuelga de su propia cadera: los pies
        siguen sin patinar con dos figuras y la cadera sube y baja menos que sin ella."""
        con = Calco(DIBUJO, MUYBRIDGE, velocidad=0.78, balanceo=2.5, pelvis=(4.0, 5.0))
        for medidas in (DIBUJO, ALTA):
            with self.subTest(alta=medidas is ALTA):
                caminata = Calco(medidas, MUYBRIDGE, velocidad=0.78, balanceo=2.5, pelvis=(4.0, 5.0))
                self.assertLess(resbalon(piernas(medidas), caminata), TOLERANCIA)
        sin = Calco(DIBUJO, MUYBRIDGE, velocidad=0.78, balanceo=2.5)
        vaiven = lambda c: max(c._cadera) - min(c._cadera)
        self.assertLess(vaiven(con), vaiven(sin) - 4)

    def test_los_dedos_no_se_meten_en_el_piso(self):
        """Pisando con el talón arriba, la punta de los dedos del pie cercano no baja del
        piso más de 1 px; con el pie de una pieza (contraprueba) se mete más de 20."""
        m = Motivo(8, 8)
        fig = Figura(m, DIBUJO)
        fig.cadera("#000000")
        for lado in ("lejana", "cercana"):
            fig.dedos(lado, "#000000")
            fig.pie(lado, "#000000", dedos=True)
            fig.pantorrilla(lado, "#000000")
            fig.muslo(lado, "#000000")
        punta = (1110, 1548)
        for dedos, pieza in ((True, "dedos-pie-cercana"), (False, "pie-cercana")):
            caminata = Calco(DIBUJO, MUYBRIDGE, velocidad=0.78, balanceo=2.5, pelvis=(4.0, 5.0), dedos=dedos)
            claves = caminata.claves(caminata.ciclo, FPS)
            hondo = 0.0
            for i in range(len(claves[("rotacion", "pie-cercana")])):
                u = i / FPS / caminata.ciclo % 1
                if u < caminata.apoyo and caminata.pie(u)[2] > 0:
                    hondo = max(hondo, en_el_mundo(m.piezas, claves, i, pieza, punta)[1] - DIBUJO.suelo)
            if dedos:
                self.assertLess(hondo, 1)
            else:
                self.assertGreater(hondo, 20)

    def test_el_calco_camina_erguido(self):
        """Como en la lámina: la rodilla de apoyo casi se estira y el muslo pasa detrás de
        la cadera al despegar. La caminata a mano de antes no hacía ninguna de las dos."""
        def postura(caminata):
            k = caminata.claves(caminata.ciclo, FPS)
            rodilla = min(v for _, v in k[("rotacion", "pantorrilla-cercana")])
            giro = k.get(("rotacion", "cadera"), [(0, 0)] * len(k[("rotacion", "muslo-cercana")]))
            atras = max(m + g for (_, m), (_, g) in zip(k[("rotacion", "muslo-cercana")], giro))  # positivo: hacia atrás
            return rodilla, atras
        rodilla, atras = postura(Calco(DIBUJO, MUYBRIDGE, velocidad=0.78, balanceo=2.5))
        self.assertLess(rodilla, 15)
        self.assertGreater(atras, 10)
        rodilla, atras = postura(Caminata(DIBUJO, ciclo=1.12, velocidad=0.78, apoyo=0.62, peso=(27, 9), pie=(-10, 34, 44), balanceo=2.5))
        self.assertGreater(rodilla, 20)
        self.assertLess(atras, 0)

    def test_el_brazo_y_el_torso_siguen_la_lamina(self):
        """Con las pistas de Constantina rearmadas en el mundo: el torso no se mece con la
        pelvis, y el brazo suelto da los ángulos de la lámina, con el codo doblado de 25° a
        50° y de 20° a 35° de mecido del hombro al codo (la caminata a mano mecía 38° con el
        codo casi estirado)."""
        from taller.figura import HOMBRO
        from taller.personajes import constantina as c
        caminata = c.CAMINATA
        pistas = {p["pieza"]: [k["valor"] for k in p["keyframes"]] for p in c.caminar(caminata.ciclo, FPS) if p["parametro"] == "rotacion"}
        h0, a0 = c._grados(HOMBRO, c.CODO_LEJANO), c._grados(c.CODO_LEJANO, c.MANO_LEJANA)
        hombros = []
        for i, (cadera, torso, brazo, antebrazo) in enumerate(zip(*(pistas[q] for q in ("cadera", "torso", "brazo-lejano", "antebrazo-lejano")))):
            self.assertAlmostEqual(cadera + torso, c.INCLINA, delta=0.002)
            hombro, mano = caminata.brazo(i / FPS / caminata.ciclo)
            # Los grados hacia adelante de un miembro que cuelga bajan con cada rotación horaria.
            self.assertAlmostEqual(h0 - (cadera + torso + brazo), hombro, delta=0.01)
            self.assertAlmostEqual(a0 - (cadera + torso + brazo + antebrazo), mano, delta=0.01)
            self.assertTrue(25 < mano - hombro < 50)
            hombros.append(hombro)
        self.assertTrue(20 < max(hombros) - min(hombros) < 35)

    def test_la_carne_no_es_un_tubo(self):
        """A media pantorrilla hay más del doble de carne atrás que adelante (lámina 13);
        con un radio solo (contraprueba) sale igual de los dos lados."""
        from taller.figura import PANTORRILLA, carne, miembro

        def lados(nudos):
            c = mock.Mock()
            miembro(c, nudos, "#000000")
            contorno = c.forma.call_args_list[0][0][0]
            y = 1274 + 0.35 * 228
            cerca = lambda xs: min(xs, key=lambda p: abs(p[1] - y))[0]
            mitad = len(contorno) // 2
            return 1000 - cerca(contorno[:mitad]), cerca(contorno[mitad:]) - 1000
        atras, adelante = lados(carne((1000, 1274), (1000, 1502), PANTORRILLA))
        self.assertGreater(atras, 2 * adelante)
        atras, adelante = lados([(1000, 1274, 30), (1000, 1502, 30)])
        self.assertAlmostEqual(atras, adelante, delta=0.5)

    def test_las_articulaciones_son_piel(self):
        """Hombro, codo, muñeca, rodilla, tobillo, dedos del pie y cuello se unen con su
        padre sin costura; la cabeza, los dedos de la mano y la ropa siguen encima."""
        from taller.personajes import constantina as c
        piezas = c.cuerpo(0.1).piezas
        piel = {n for n, a in piezas.items() if a.get("piel")}
        self.assertIn("mano-lejano", piel)  # la muñeca; el puño cercano va pintado en el antebrazo
        self.assertNotIn("dedos-lejano", piel)
        for lado, l2 in (("lejano", "lejana"), ("cercano", "cercana")):
            self.assertLessEqual({f"brazo-{lado}", f"antebrazo-{lado}", f"pantorrilla-{l2}", f"pie-{l2}", f"dedos-pie-{l2}"}, piel)
        self.assertIn("cuello", piel)
        self.assertTrue(piel.isdisjoint({"cabeza", "asta", "embozo", "muslo-cercana"}))
        self.assertTrue(all(piezas[n].get("padre") for n in piel))

    def test_el_hombro_se_mece_con_el_brazo(self):
        """El brazo cuelga de la clavícula, que lleva el hombro adelante cuando el brazo
        suelto va adelante, y el cercano, que carga la guadaña, al revés."""
        from taller.personajes import constantina as c
        caminata = c.CAMINATA
        pistas = {(p["parametro"], p["pieza"]): [k["valor"] for k in p["keyframes"]] for p in c.caminar(caminata.ciclo, FPS)}
        lejano, cercano = pistas[("mueve_x", "clavicula-lejano")], pistas[("mueve_x", "clavicula-cercano")]
        adelante = [i for i in range(len(lejano)) if caminata.vaiven(i / FPS / caminata.ciclo) < -0.9]
        self.assertTrue(adelante)
        for i in adelante:
            self.assertGreater(lejano[i], 4)
            self.assertLess(cercano[i], -2)
        piezas = c.cuerpo(0.1).piezas
        self.assertEqual(piezas["brazo-lejano"]["padre"], "clavicula-lejano")
        self.assertEqual(piezas["asta"]["padre"], "clavicula-cercano")

    def test_la_cadera_sube_y_baja_como_en_la_lamina(self):
        """Lo más bajo, justo después de que entra un talón; lo más alto, a media pisada; y
        menos vaivén que la cadera que solo seguía a las piernas (45 px, 7.5 cm)."""
        caminata = Calco(DIBUJO, MUYBRIDGE, velocidad=0.78, balanceo=2.5)
        n = 600
        tabla = [caminata.cadera(j / n, None) for j in range(n)]
        abajo = max(range(n), key=tabla.__getitem__) / n  # y crece hacia abajo
        arriba = min(range(n), key=tabla.__getitem__) / n
        self.assertLess(min(abajo % 0.5, 0.5 - abajo % 0.5), 0.1)
        self.assertLess(abs(arriba % 0.5 - 0.3), 0.1)
        self.assertLess(max(tabla) - min(tabla), 36)

    def test_la_prueba_ve_un_resbalon(self):
        """Con las medidas de otra figura, el pie de apoyo se mueve: si esto pasara, la
        prueba de arriba no estaría midiendo nada."""
        caminata = Caminata(DIBUJO, ciclo=1.12, velocidad=0.78, apoyo=0.62, peso=(27, 9))
        self.assertGreater(resbalon(piernas(ALTA), caminata), 10 * TOLERANCIA)

    def test_el_puno_cierra(self):
        """En el agarre, la punta de cada dedo vuelve hacia la muñeca (más de 0.08 largos de
        mano antes de su nudillo) por el lado de la palma; en la mano suelta (contraprueba)
        las puntas siguen más allá de los nudillos."""
        def puntas(pose):
            _, _, H, P, _ = manos._malla()
            X = manos.posar(**pose)
            for i in manos.DEDOS_MH:
                idx, w = P[f"finger{i}-3.R"]
                yield H[f"finger{i}-1.R"]["cabeza"], X[idx[w > 0.5]].mean(0)
        for nudillo, punta in puntas(manos.AGARRE):
            self.assertLess(punta[0], nudillo[0] - 0.08)
            self.assertLess(punta[2], -0.1)
        for nudillo, punta in puntas(manos.SUELTA):
            self.assertGreater(punta[0], nudillo[0])

    def test_cada_brazo_tiene_su_mano(self):
        """Ella camina a la derecha: el brazo cercano es el derecho (el puño) y el lejano
        el izquierdo (la mano suelta). Un puño que salía izquierdo pasó por bueno a ojo."""
        from taller.personajes import constantina as C
        vistas = []
        with mock.patch("taller.manos.pintar", lambda c, vista, *a, **k: vistas.append(vista)), mock.patch("taller.manos.pegar"):
            manos.puno(None, (1150, 852), (120, -28), (C.en_asta(0), (-706, -386)), 12.5, 0, 0, 0)
            manos.mano_suelta(lambda *a, **k: None, "lejano", C.CODO_LEJANO, C.MANO_LEJANA, 0, 0, 0)
        self.assertEqual([v.lado() for v in vistas], ["derecha", "izquierda"])

    def test_la_cabeza_sigue_al_perfil_dibujado(self):
        """RF-A-03: del perfil dibujado al contorno de la malla ajustada hay menos del 2 %
        del alto de la cabeza (de la frente al mentón, lo que no tapa el pelo)."""
        import numpy as np
        from taller.personajes import constantina as C
        V, T = C.cabeza_3d()
        lados = np.r_[T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]
        a, b = V[lados[:, 0], :2], V[lados[:, 1], :2]
        dy = np.where(a[:, 1] == b[:, 1], 1e-9, b[:, 1] - a[:, 1])
        ys = np.arange(300, 960, 0.5)
        borde = []
        for y in ys:
            t = (y - a[:, 1]) / dy
            m = (t >= 0) & (t <= 1)
            borde.append((a[m, 0] + t[m] * (b[m, 0] - a[m, 0])).max())
        # Entre renglones el borde puede ser casi horizontal (bajo la nariz): se rellena.
        fino = np.linspace(0, len(ys) - 1, 8 * len(ys))
        borde = np.c_[np.interp(fino, np.arange(len(ys)), borde), np.interp(fino, np.arange(len(ys)), ys)]
        perfil = [q for q in suave(C.PERFIL[:24], 6, cerrada=False) if 310 < q[1] < 940]
        error = max(np.hypot(*(borde - q).T).min() for q in perfil) / np.ptp(V[np.unique(T), 1])
        self.assertLess(error, 0.02)

    def test_la_boca_mide_lo_de_una_boca(self):
        """La comisura dibujada cae sobre la de la malla: de frente la boca mide entre un
        cuarto y la mitad de la cara a su altura. Sin ese hito pasaba de seis décimos."""
        import numpy as np
        from taller.personajes import constantina as C
        V, T = C.cabeza_3d()
        U = V[np.unique(T)]
        x, y = C.OTROS_HITOS["comisura"]
        boca = np.abs(U[np.hypot(U[:, 0] - x, U[:, 1] - y) < 12, 2]).max()
        cara = U[np.abs(U[:, 1] - y) < 12, 2].max()
        self.assertGreater(boca / cara, 0.25)
        self.assertLess(boca / cara, 0.5)


if __name__ == "__main__":
    unittest.main()
