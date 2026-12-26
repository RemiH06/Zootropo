"""Pruebas del taller: lo que no ve el control por bytes.

    python -m taller.pruebas
"""
import functools
import math
import random
import unittest
from unittest import mock
from collections import defaultdict

from taller.figura import DIBUJO, Figura, Medidas
from taller.lienzo import Motivo, suave
from taller import manos
from taller.calco import MUYBRIDGE, Calco
from taller.movimiento import Caminata, rotar
from taller.pruebas_bestia import Bestia  # noqa: F401 (para que corra con las demás)
from taller.pruebas_carrera import Correr  # noqa: F401 (igual)
from taller.pruebas_kushim import Kushim  # noqa: F401 (igual)

# Otra figura: más alta, de piernas largas, con el pie más grande y en otro lugar.
ALTA = Medidas(metro=660, suelo=1640, cadera=(1040, 980), rodilla=(1040, 1300), tobillo=(1040, 1588), talon=(-31, 52), bola=(82, 46))
FPS, DURACION, INICIO = 24, 3.0, 0.55
TOLERANCIA = 0.1  # pixeles del dibujo


@functools.cache
def cuerpo():
    """El cuerpo de Constantina, dibujado una vez para todas las pruebas que lo leen."""
    from taller.personajes import constantina
    return constantina.cuerpo(0.1)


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

    def test_la_rodilla_dobla_de_corrido_hasta_el_vuelo(self):
        """Desde que la pierna de apoyo queda más estirada hasta lo más alto del vuelo, la
        rodilla solo dobla: despega a `despega` grados y en el aire llega a los 54° de la
        lámina. Antes doblaba a 39° a media pisada, se estiraba a 19° al despegar y en el
        aire llegaba a 45°. Los dedos no pasan de los 70° que doblan en la bola."""
        from taller.personajes.constantina import CAMINATA as cam

        def rodilla(cam, lado):
            k = cam.claves(cam.ciclo, 200 / cam.ciclo)
            r = [v for _, v in k[("rotacion", f"pantorrilla-{lado}")]][:200]
            r = r[100:] + r[:100] if lado == "lejana" else r
            return r, min(v for _, v in k[("rotacion", f"dedos-pie-{lado}")])

        def estira(r):  # lo más que se estira entre la media pisada y lo más alto del vuelo
            i, j = r.index(min(r[40:100])), r.index(max(r))
            return max(r[a] - r[b] for a in range(i, j) for b in range(a, j + 1))
        for lado in ("cercana", "lejana"):
            r, dedos = rodilla(cam, lado)
            self.assertLess(estira(r), 0.3, lado)
            self.assertAlmostEqual(r[round(200 * cam.apoyo)], 24, delta=1)
            self.assertTrue(50 < max(r) < 60, max(r))
            self.assertGreater(dedos, -70)
        with mock.patch.object(cam, "_talon", None):
            self.assertGreater(estira(rodilla(cam, "cercana")[0]), 15)

    def test_el_brazo_y_el_torso_siguen_la_lamina(self):
        """Con las pistas de Constantina rearmadas en el mundo: el torso no se mece con la
        pelvis, y el brazo suelto da los ángulos de la lámina, con el codo doblado de 25° a
        50° y de 20° a 35° de mecido del hombro al codo (la caminata a mano mecía 38° con el
        codo casi estirado)."""
        from taller import brazo3d
        from taller.personajes import constantina as c
        caminata = c.CAMINATA
        todas = c.caminar(caminata.ciclo, FPS)
        pistas = {p["pieza"]: [k["valor"] for k in p["keyframes"]] for p in todas if p["parametro"] == "rotacion"}
        huesos = {(p["hueso"], p["parametro"]): [k["valor"] for k in p["keyframes"]] for p in todas if p["pieza"] == "brazo-lejano"}
        l2 = math.dist(c.CODO_LEJANO, c.MANO_LEJANA)
        malla = brazo3d.asset(c.HUMERO, l2, c.MANOS["lejano"], (0, 0), izquierdo=True)
        # Dos puntos sin piel, uno en cada hueso, para leer hacia dónde apuntan ya posados.
        malla = dict(malla, vertices=[[0, 100, 0], [0, c.HUMERO, 0], [0, c.HUMERO + 50, 0]], musculos=[], contactos=[],
                     huesos=[dict(h, pesos={"humero": [[0, 1], [1, 1]], "antebrazo": [[2, 1]]}.get(h["id"], [])) for h in malla["huesos"]])
        hombros = []
        for i, (cadera, torso) in enumerate(zip(pistas["cadera"], pistas["torso"])):
            self.assertAlmostEqual(cadera + torso, c.INCLINA, delta=0.002)
            hombro, mano = caminata.brazo(i / FPS / caminata.ciclo)
            p = brazo3d.posada(malla, {q: v[min(i, len(v) - 1)] for q, v in huesos.items()})
            for (a, b), grados in (((p[0], p[1]), hombro), ((p[1], p[2]), mano)):
                # Los grados hacia adelante de un miembro que cuelga bajan con cada rotación horaria.
                adelante = math.degrees(math.atan2(b[0] - a[0], b[1] - a[1])) - (cadera + torso)
                self.assertAlmostEqual(adelante, grados, delta=0.01)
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
        """Hombro, rodilla, tobillo, dedos del pie y cuello se unen con su padre sin
        costura, y el asta con el hombro, para que entre ella y la mano decida la geometría;
        la cabeza y la ropa siguen encima. Codo, muñeca y dedos son huesos de una malla."""
        piezas = cuerpo().piezas
        piel = {n for n, a in piezas.items() if a.get("piel")}
        for lado, l2 in (("lejano", "lejana"), ("cercano", "cercana")):
            self.assertLessEqual({f"brazo-{lado}", f"pantorrilla-{l2}", f"pie-{l2}", f"dedos-pie-{l2}"}, piel)
            self.assertIn("mano", {h["id"] for h in piezas[f"brazo-{lado}"]["malla"]["huesos"]})
        self.assertLessEqual({"cuello", "asta"}, piel)
        self.assertTrue(piel.isdisjoint({"cabeza", "embozo", "muslo-cercana"}))
        self.assertTrue(all(piezas[n].get("padre") for n in piel))

    def test_el_hombro_se_mece_con_el_brazo(self):
        """El brazo cuelga de la clavícula, que lleva el hombro adelante cuando el brazo
        suelto va adelante (menos lo que el omóplato lo retrae al subir el brazo, ~2.6 px), y
        el cercano, que carga la guadaña, al revés."""
        from taller.personajes import constantina as c
        caminata = c.CAMINATA
        pistas = {(p["parametro"], p["pieza"]): [k["valor"] for k in p["keyframes"]] for p in c.caminar(caminata.ciclo, FPS)}
        lejano, cercano = pistas[("mueve_x", "clavicula-lejano")], pistas[("mueve_x", "clavicula-cercano")]
        adelante = [i for i in range(len(lejano)) if caminata.vaiven(i / FPS / caminata.ciclo) < -0.9]
        self.assertTrue(adelante)
        for i in adelante:
            self.assertGreater(lejano[i], 2)
            self.assertLess(cercano[i], -2)
        piezas = cuerpo().piezas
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
        from taller import brazo3d
        for izquierdo in (False, True):
            malla = brazo3d.asset(180, 130, 100, (0, 0), izquierdo)
            c = {h["id"]: h["cabeza"] for h in malla["huesos"]}
            s, w = ([b - a for a, b in zip(c[p], c[q])] for p, q in (("mano", "medio-1"), ("menique-1", "indice-1")))
            # La palma mira al cuerpo: el dorso, en z, sale hacia quien mira solo en la derecha.
            vista = manos.Vista((0, 0), 1, (0, 1), 0, (1, 0))
            vista.es, vista.ew, vista.en = s, w, (0, 0, -1 if izquierdo else 1)
            self.assertEqual(vista.lado(), "izquierda" if izquierdo else "derecha")
        piezas = cuerpo().piezas
        eje = lambda lado: next(h for h in piezas[f"brazo-{lado}"]["malla"]["huesos"] if h["id"] == "humero")["torsion"]["eje"][1]
        self.assertLess(eje("cercano"), 0)
        self.assertGreater(eje("lejano"), 0)

    def test_la_silueta_del_brazo_es_la_dibujada(self):
        """RF-A-03 para el brazo: de perfil, la malla mide lo que `figura.BRAZO` y
        `ANTEBRAZO` a cada altura, con menos del 2 % de su largo de diferencia."""
        import numpy as np
        from taller import brazo3d
        l1, l2 = 188, 132
        V, T, _ = brazo3d.malla(l1, l2, 92)
        ys = np.linspace(5, l1 + 0.9 * l2, 80)
        atras, adelante = brazo3d._anchos(V, T, ys)
        f, a = brazo3d._perfil(ys, l1, l2)
        self.assertLess(max(abs(adelante - f).max(), abs(-atras - a).max()) / (l1 + l2), 0.02)

    def test_el_codo_no_se_pellizca(self):
        """A5: con el codo a 125.8° la sección del codo conserva casi todo su grueso medido a
        lo largo de la bisectriz (con dos huesos solos queda en cos(θ/2), 0.46: contraprueba).
        Con la piel del olécranon en el cúbito queda en 0.88: la de atrás ya no está en la
        bisectriz sino girada con el antebrazo (con el auxiliar solo, 1.01)."""
        import numpy as np
        from taller import brazo3d
        from taller.personajes import constantina as c

        def grueso(malla, grados):
            V = np.array(malla["vertices"])
            P = brazo3d.posada(malla, {("antebrazo", "flexion"): grados})
            cerca = np.abs(V[:, 1] - c.HUMERO) < 0.03 * c.HUMERO
            u = np.array([math.cos(math.radians(grados / 2)), -math.sin(math.radians(grados / 2))])
            return np.ptp(P[cerca][:, :2] @ u) / np.ptp(V[cerca][:, 0])
        con = brazo3d.asset(c.HUMERO, 190.0, c.MANOS["cercano"], (0, 0))
        sin = brazo3d.asset(c.HUMERO, 190.0, c.MANOS["cercano"], (0, 0), auxiliar=0, choque=None)
        self.assertGreater(grueso(con, 125.8), 0.85)
        self.assertLess(grueso(sin, 125.8), 0.55)
        self.assertAlmostEqual(grueso(sin, 125.8), math.cos(math.radians(125.8 / 2)), delta=0.05)

    def test_los_musculos_cambian_con_la_pose_y_no_en_reposo(self):
        """A5: en reposo la malla es la dibujada, con músculos o sin ellos; con el codo a
        125.8° el bíceps (que se acorta) engorda por delante y el tríceps (que se estira)
        adelgaza por detrás; sin músculos (contraprueba) la carne no cambia."""
        import numpy as np
        from taller import brazo3d
        from taller.personajes import constantina as c
        con = brazo3d.asset(c.HUMERO, 190.0, c.MANOS["cercano"], (0, 0))
        sin = brazo3d.asset(c.HUMERO, 190.0, c.MANOS["cercano"], (0, 0), carne=False)
        V = np.array(con["vertices"])
        self.assertLess(np.abs(brazo3d.posada(con, {}) - V).max(), 1e-9)
        self.assertLess(np.abs(brazo3d.posada(sin, {}) - V).max(), 1e-9)
        pose = {("antebrazo", "flexion"): 125.8}
        P, S = brazo3d.posada(con, pose), brazo3d.posada(sin, pose)
        medio = np.abs(V[:, 1] - 0.5 * c.HUMERO) < 0.04 * c.HUMERO  # el húmero no se mueve: x es adelante
        self.assertGreater(P[medio][:, 0].max() - S[medio][:, 0].max(), 3.0)
        self.assertGreater(P[medio][:, 0].min() - S[medio][:, 0].min(), 0.3)  # atrás se adelgaza (x crece)
        self.assertLess(P[medio][:, 0].min() - S[medio][:, 0].min(), 3.0)
        # La contraprueba: la carne sin músculos no se mueve más que lo que arrastran los huesos.
        self.assertLess(np.abs(brazo3d.posada(dict(con, musculos=[]), pose) - S).max(), 1e-9)
        largos = brazo3d.largos(con, pose)
        self.assertLess(largos["biceps"], 0.8)
        self.assertGreater(largos["triceps"], 1.0)

    def test_la_carne_se_aplasta_a_los_lados_y_no_se_desinfla(self):
        """A5, Remi 2026-12-22: el tríceps estirado se aplasta (menos grueso adelante y atrás,
        más ancho de lado) en vez de encogerse parejo; sin él (contraprueba), nada de eso."""
        import numpy as np
        from taller import brazo3d
        from taller.personajes import constantina as c
        a = brazo3d.asset(c.HUMERO, 190.0, c.MANOS["cercano"], (0, 0))
        pose = {("antebrazo", "flexion"): 150.0}
        P = brazo3d.posada(a, pose)
        tri = next(m for m in a["musculos"] if m["id"] == "triceps")
        i = [i for i, w, r in tri["huella"] if w > 0.5]
        V, Q = np.array(a["vertices"]), brazo3d.posada(dict(a, musculos=[m for m in a["musculos"] if m["id"] != "triceps"]), pose)
        self.assertGreater(np.ptp(P[i, 2]) - np.ptp(Q[i, 2]), 0.2)
        self.assertGreater(P[i, 0].mean() - Q[i, 0].mean(), 0.2)  # el lado de atrás se acerca al hueso
        self.assertTrue(all(r[1] == 0 for _, _, r in tri["huella"]))
        self.assertLess(np.abs(V - brazo3d.posada(a, {})).max(), 1e-9)

    def test_la_carne_del_codo_choca_y_se_sale_de_lado(self):
        """A5, Remi 2026-12-22 («nos falta esa parte de la colisión»): al doblar el codo, la
        carne del brazo y la del antebrazo no se atraviesan: se tocan en la bisectriz, el
        pliegue se llena y lo apretado se sale de lado. Sin el contacto (contraprueba) se
        cruzan más de 5 px y el codo no se ensancha. Derecho y en reposo no hace nada."""
        import numpy as np
        from taller import brazo3d
        from taller.personajes import constantina as c
        a = brazo3d.asset(c.HUMERO, 190.0, c.MANOS["cercano"], (0, 0))
        sin = dict(a, contactos=[])
        ct = a["contactos"][0]
        ids = np.array([i for i, _ in ct["lados"]])
        lado = np.array([s for _, s in ct["lados"]], float)
        V = np.array(a["vertices"])
        for grados in (125.8, 150.0):
            pose = {("antebrazo", "flexion"): grados}
            mundo = brazo3d._mundo(a, pose)
            (Rp, tp), (Rd, _) = mundo["humero"], mundo["antebrazo"]
            centro = Rp @ np.array(ct["punto"]) + tp
            u, v = Rp @ [0, -1, 0], Rd @ [0, 1, 0]
            normal, adentro = (u - v) / np.linalg.norm(u - v), (u + v) / np.linalg.norm(u + v)

            def cruce(P):
                r = P[ids] - centro
                return np.where(r @ adentro > 0, -(r @ normal) * lado, 0.0).max()
            P, S = brazo3d.posada(a, pose), brazo3d.posada(sin, pose)
            self.assertLess(cruce(P), 1e-9)
            self.assertGreater(cruce(S), 5.0)
            cerca = np.abs(V[:, 1] - c.HUMERO) < 0.3 * c.HUMERO
            self.assertGreater(np.ptp(P[cerca, 2]) - np.ptp(S[cerca, 2]), 2.0)
        self.assertLess(np.abs(brazo3d.posada(a, {}) - V).max(), 1e-9)
        recto = {("humero", "flexion"): 40.0}
        self.assertLess(np.abs(brazo3d.posada(a, recto) - brazo3d.posada(sin, recto)).max(), 1e-9)

    def test_ningun_musculo_pasa_de_lo_creible(self):
        """A5, lo incómodo: en todo el rango de hombro y codo ningún músculo del brazo se
        acorta más de 40 % ni se estira más de 25 %, con el omóplato que gira lo suyo
        (`ritmo`); el deltoides llega a 0.46 con el brazo abierto 180° (122° del hombro): se
        acorta de más, así que su cota es 0.45 y manda el tope. Envolver la cabeza del húmero
        no lo cambia (V2-39): al subir, la recta se aleja de ella. El brazo
        lejano al caminar no tiene saltos por la carne (menos de 0.2 px entre cuadros)."""
        import numpy as np
        from taller import brazo3d
        from taller.personajes import constantina as c
        a = brazo3d.asset(c.HUMERO, 190.0, c.MANOS["cercano"], (0, 0))
        rho = [(k, v) for codo in np.linspace(0, 150, 7) for flex in np.linspace(-60, 180, 9) for abd in (-40, 0, 90, 180)
               for k, v in brazo3d.largos(a, brazo3d.ritmo({("antebrazo", "flexion"): codo, ("humero", "flexion"): flex, ("humero", "abduccion"): abd})).items()]
        brazo = [v for k, v in rho if not k.startswith("deltoides")]
        hombro = [v for k, v in rho if k.startswith("deltoides")]
        self.assertGreater(min(brazo), 0.6)
        self.assertGreater(min(hombro), 0.45)
        self.assertLess(max(v for _, v in rho), 1.25)
        l2 = math.dist(c.CODO_LEJANO, c.MANO_LEJANA)
        lejano = brazo3d.asset(c.HUMERO, l2, c.MANOS["lejano"], (0, 0), izquierdo=True)
        sin = dict(lejano, musculos=[])
        huesos = {(p["hueso"], p["parametro"]): [k["valor"] for k in p["keyframes"]] for p in c.caminar(c.CAMINATA.ciclo, FPS) if p["pieza"] == "brazo-lejano"}
        antes = None
        for i in range(len(next(iter(huesos.values())))):
            pose = {q: v[min(i, len(v) - 1)] for q, v in huesos.items()}
            carne = brazo3d.posada(lejano, pose) - brazo3d.posada(sin, pose)
            if antes is not None:
                self.assertLess(np.abs(carne - antes).max(), 0.2)
            antes = carne

    def test_el_omoplato_pone_su_parte_de_lo_que_sube_el_brazo(self):
        """El omóplato (Ludewig y otros, 2009): el brazo apunta igual con el reparto que con
        todo en el hombro, el omóplato gira 1/3.4 de la flexión y 1/3.1 de la abducción, nada
        hacia atrás, y el hombro no pasa de sus límites en su rango. Los músculos del
        hombro ven solo su parte: a 90° de flexión el deltoides de adelante se acorta menos que
        sin el omóplato (la contraprueba). La clavícula lleva el hombro arriba y atrás: con los
        39° del omóplato, lo que dan sus 6° de subir y 16° de retraerse con 14 cm."""
        import numpy as np
        from taller import brazo3d
        from taller.personajes import constantina as c
        a = brazo3d.asset(c.HUMERO, 190.0, c.MANOS["cercano"], (0, 0))
        solo = dict(a, musculos=[], contactos=[], huesos=[dict(h, padre=None) if h["id"] == "humero" else h for h in a["huesos"]])
        omoplato, hombro = brazo3d.limites_del_hombro()
        # Cada plano entero y, entre los dos, hasta 90° de cada uno (más allá, flexión y
        # abducción juntas son otra forma de decir otra pose).
        poses = [(f, 0) for f in np.linspace(-60, 180, 13)] + [(0, b) for b in np.linspace(-40, 180, 12)] + [(f, b) for f in (30, 60, 90) for b in (-40, 30, 60, 90)]
        for flex, abd in poses:
            total = {("humero", "flexion"): flex, ("humero", "abduccion"): abd, ("humero", "torsion"): 20.0}
            r = brazo3d.ritmo(total)
            self.assertLess(np.abs(brazo3d.posada(dict(a, musculos=[], contactos=[]), r) - brazo3d.posada(solo, total)).max(), 1e-6)
            for (h, g), v in r.items():
                l = (omoplato if h == "omoplato" else hombro)[g]
                self.assertTrue(l[0] - 1e-6 <= v <= l[1] + 1e-6, (flex, abd, h, g, v))
        self.assertAlmostEqual(brazo3d.ritmo({("humero", "flexion"): 68.0})["omoplato", "flexion"], 20.0)
        self.assertAlmostEqual(brazo3d.ritmo({("humero", "abduccion"): 62.0})["omoplato", "abduccion"], 20.0)
        self.assertEqual(brazo3d.ritmo({("humero", "flexion"): -40.0})["omoplato", "flexion"], 0.0)
        noventa = {("humero", "flexion"): 90.0}
        self.assertGreater(brazo3d.largos(a, brazo3d.ritmo(noventa))["deltoides-anterior"] - brazo3d.largos(a, noventa)["deltoides-anterior"], 0.08)
        x, y = brazo3d.cintura({("omoplato", "flexion"): 39.0}, 600)
        s = lambda g: math.sin(math.radians(g))
        self.assertAlmostEqual(y, -0.14 * (s(17) - s(11)) * 600, places=6)
        self.assertAlmostEqual(x, -0.14 * math.cos(math.radians(14)) * (s(39) - s(23)) * 600, places=6)
        self.assertEqual(brazo3d.cintura({}, 600), (0.0, 0.0))

    def test_la_guardia_cabe_y_los_punos_no_sueltan_el_asta(self):
        """La guardia (`escenas.guardia`): empieza con el brazo que carga como en la
        caminata, ningún cuadro se pasa de los límites y, mientras agarra, cada muñeca va a
        la misma distancia del asta (en 3D) que al cerrar (el puño no se sale de ella). Contraprueba:
        con el índice hacia la cabeza, a media subida el brazo se pasaría."""
        import numpy as np
        from taller import asta as A, brazo3d
        from taller.escenas import guardia as G
        from taller.personajes import constantina as c
        cs = G.cuadros()
        primero = cs[0]["cercano"]
        for q, v in c.agarre()[0].items():
            if q[0] in ("omoplato", "humero", "antebrazo", "radio", "mano"):
                self.assertAlmostEqual(primero[q], v, places=6)
        self.assertEqual(max(x["exceso"][l] for x in cs for l in x["exceso"]), 0.0)
        # V2-39: el brazo cercano, abierto de lado, sostiene con el deltoides de en medio.
        self.assertGreater(cs[-1]["tension"]["cercano"]["deltoides-medio"], 0.03)
        self.assertGreater(max(x["tension"]["cercano"]["deltoides-medio"] for x in cs if G.CORRE[0] <= x["t"] < G.CORRE[1]), 0.08)

        def distancia(cuadro, lado):
            mundo = brazo3d._mundo(G._malla(lado), cuadro[lado])
            R, t = mundo["mano"]
            cabeza = next(h for h in G._malla(lado)["huesos"] if h["id"] == "mano")["cabeza"]
            w = R @ np.array(cabeza, float) + t + np.r_[cuadro["clavicula"][lado], 0.0]
            p, d = np.r_[G.ASTA.en(0, cuadro["asta"]), 0.0], np.r_[G.ASTA.hacia(cuadro["asta"]), 0.0]
            return np.linalg.norm(np.cross(d, w - p)) / np.linalg.norm(d)  # en 3D: el asta va en z = 0
        # La cercana, antes y después de correr (con cada agarre, su distancia); la lejana, ya cerrada.
        for lado, agarrada in (("cercano", lambda x: x["corre"] == 0.0), ("cercano", lambda x: x["corre"] == 1.0), ("lejano", lambda x: x["t"] >= G.ALCANZA[1])):
            d = [distancia(x, lado) for x in cs if agarrada(x)]
            self.assertGreater(len(d), 20)
            self.assertLess(np.ptp(d), 0.5, lado)
        puno = G._Puno("cercano")
        x = cs[80]  # a media subida, mientras corre
        h = (c.HOMBRO[0] + x["clavicula"]["cercano"][0], c.HOMBRO[1] + x["clavicula"]["cercano"][1], 0.0)
        a = puno(x["asta"], c.AGARRE + (G.ATRAS - c.AGARRE) * x["corre"], h)[0]
        self.assertGreater(A.exceso(a, puno.limites), 5.0)

    def test_la_mezcla_de_poses_guarda_el_orden(self):
        """El orden de las pistas de la guardia en el JSON no depende de la semilla de hash
        de Python: las llaves salen en el orden de la primera pose y luego las nuevas."""
        from taller.escenas import guardia as G
        m = G._mezcla({"b": 0.0, "a": 2.0}, {"c": 4.0, "a": 0.0}, 0.5)
        self.assertEqual(list(m), ["b", "a", "c"])
        self.assertEqual(m, {"b": 0.0, "a": 1.0, "c": 2.0})

    def test_la_carga_se_equilibra(self):
        """`asta.cargas`: las manos y el hombro equilibran el peso y su momento; el hombro
        solo empuja, y apoyada en él la mano jala menos que sin él (la contraprueba). Una
        sola mano en el puño, con el asta de lado, no podría: su momento pasa de 25 N·m."""
        import numpy as np
        from taller import asta as A
        from taller.escenas import guardia as G
        from taller.personajes import constantina as c
        normal = (0.485, -0.875)
        (f1, f2), n = A.cargas(G.ASTA, (0, 0, 0), G.MASAS, [(c.AGARRE, 1.0), (0.0, 1e-6)], (c._apoyo(), normal, 1.0))
        self.assertGreater(n[0], 0)
        r = np.array(c._apoyo()) / 600
        apoyo = n[0] * np.array(normal) + n[1] * np.array((-normal[1], normal[0]))
        cruz = lambda a, b: a[0] * b[1] - a[1] * b[0]
        peso = sum(m for _, m in G.MASAS) * A.G
        suma = np.array(f1) + f2 + apoyo + (0, peso)
        momento = (cruz(G.ASTA.en(c.AGARRE) / 600, f1) + cruz(G.ASTA.en(0.0) / 600, f2) + cruz(r, apoyo)
                   + sum(cruz(G.ASTA.en(s) / 600, (0, m * A.G)) for s, m in G.MASAS))
        self.assertLess(np.abs(suma).max() + abs(momento), 1e-6)
        (s1, _), _ = A.cargas(G.ASTA, (0, 0, 0), G.MASAS, [(c.AGARRE, 1.0), (0.0, 1.0)])
        self.assertGreater(np.hypot(*s1), np.hypot(*f1))
        centro = sum(s * m for s, m in G.MASAS) / sum(m for _, m in G.MASAS)
        self.assertGreater(peso * (centro - c.AGARRE) * np.linalg.norm(np.subtract(c.CABEZA_G, c.PUNO)) / 600, 25.0)
        # Con la aceleración (V2-39): lo de afuera más el peso da m·a y dH/dt, exactos. A
        # media subida, las manos hacen otra cosa que quietas (la contraprueba).
        t = 3.0
        pose = G.pose_asta(t)[0]
        (ma, dh) = A.inercia(G.ASTA, lambda q: G.pose_asta(q)[0], t, G.MASAS, G.PASO, 600, G.PROPIA)
        manos = [(0.2, 1.0), (0.0, 1.0)]
        (f1, f2), _ = A.cargas(G.ASTA, pose, G.MASAS, manos, None, 600, (ma, dh))
        self.assertLess(np.abs(np.array(f1) + f2 + (0, peso) - ma).max(), 1e-6)
        momento = (cruz(G.ASTA.en(0.2, pose) / 600, f1) + cruz(G.ASTA.en(0.0, pose) / 600, f2)
                   + sum(cruz(G.ASTA.en(s, pose) / 600, (0, m * A.G)) for s, m in G.MASAS))
        self.assertLess(abs(momento - dh), 1e-6)
        (q1, _), _ = A.cargas(G.ASTA, pose, G.MASAS, manos)
        self.assertGreater(np.hypot(*np.subtract(f1, q1)), 0.5)
        # Las diferencias finitas, exactas en un movimiento de aceleración pareja: el asta
        # que baja a 2 m/s² sin girar pide 2 m/s² por su masa, y nada de giro propio.
        (fx, fy), giro = A.inercia(G.ASTA, lambda q: (0.0, 0.0, 600 * q * q), 1.0, G.MASAS, G.PASO, 600, G.PROPIA)
        self.assertAlmostEqual(fy, 2 * sum(m for _, m in G.MASAS), places=6)
        self.assertAlmostEqual(fx, 0.0, places=9)
        quieta = A.inercia(G.ASTA, lambda q: (5.0, 1.0, 2.0), 1.0, G.MASAS, G.PASO, 600, G.PROPIA)
        self.assertEqual(quieta, ((0.0, 0.0), 0.0))
        # El brazo abierto de lado, derecho, con 10 N que jalan la mano hacia abajo: lo
        # sostiene la abducción (10 N por 0.5 m más su peso), no la flexión; el izquierdo, igual.
        for izq in (False, True):
            z = -300.0 if izq else 300.0
            fl, ab, co = A.momentos((0, 0, 0), (0, 0, z / 2), (0, 0, z), (0.0, -10.0), (1.0, 1.0), 600, izq)
            self.assertAlmostEqual(fl, 0.0, places=9)
            self.assertAlmostEqual(ab, 10 * 0.5 + A.G * (0.436 * 0.25 + (0.25 + 0.682 * 0.25)), places=9)

    def test_el_deltoides_se_acorta_con_su_movimiento(self):
        """A5: cada parte del deltoides es la que más se acorta con su movimiento (la de
        adelante al flexionar, la de en medio al abducir, la de atrás al extender), la tapa
        del hombro se abomba al abducir (más de 2 px que sin el deltoides, la contraprueba)
        y en reposo no cambia nada."""
        import numpy as np
        from taller import brazo3d
        from taller.personajes import constantina as c
        a = brazo3d.asset(c.HUMERO, 190.0, c.MANOS["cercano"], (0, 0))
        sin = dict(a, musculos=[m for m in a["musculos"] if not m["id"].startswith("deltoides")])
        for parte, pose in (("anterior", {("humero", "flexion"): 90}), ("medio", {("humero", "abduccion"): 90}),
                            ("posterior", {("humero", "flexion"): -45})):
            largos = {k: v for k, v in brazo3d.largos(a, pose).items() if k.startswith("deltoides")}
            self.assertEqual(min(largos, key=largos.get), f"deltoides-{parte}")
            self.assertLess(largos[f"deltoides-{parte}"], 0.9)
        V = np.array(a["vertices"])
        self.assertLess(np.abs(brazo3d.posada(a, {}) - V).max(), 1e-9)
        abd = {("humero", "abduccion"): 90}
        P, S = brazo3d.posada(a, abd), brazo3d.posada(sin, abd)
        cerca = np.linalg.norm(V, axis=1) < 0.3 * c.HUMERO  # la tapa del hombro
        self.assertGreater(np.linalg.norm(P[cerca], axis=1).max() - np.linalg.norm(S[cerca], axis=1).max(), 2.0)

    def test_la_piel_del_olecranon_va_con_el_cubito(self):
        """A5: la piel de atrás del codo, sobre el olécranon, gira con el antebrazo entero
        (es hueso bajo la piel), así que el codo doblado hace punta. Sin eso (contraprueba)
        la lleva el auxiliar a la mitad del giro y se aparta más de 5 px. El reposo no cambia."""
        import numpy as np
        from taller import brazo3d
        from taller.personajes import constantina as c
        l1 = c.HUMERO
        con = brazo3d.asset(l1, 190.0, c.MANOS["cercano"], (0, 0), carne=False, choque=None)
        sin = brazo3d.asset(l1, 190.0, c.MANOS["cercano"], (0, 0), carne=False, choque=None, olecranon=False)
        V = np.array(con["vertices"])
        atras = brazo3d._perfil(V[:, 1], l1, 190.0)[1]
        punta = (-V[:, 0] > 0.85 * atras) & (V[:, 1] > l1 - 0.02 * l1) & (V[:, 1] < l1 + 0.1 * l1)
        self.assertGreater(punta.sum(), 3)
        pose = {("antebrazo", "flexion"): 125.8}
        R, t = brazo3d._mundo(con, pose)["antebrazo"]
        cubito = V[punta] @ R.T + t
        self.assertLess(np.abs(brazo3d.posada(con, pose)[punta] - cubito).max(), 0.5)
        self.assertGreater(np.abs(brazo3d.posada(sin, pose)[punta] - cubito).max(), 5.0)
        self.assertLess(np.abs(brazo3d.posada(con, {}) - V).max(), 1e-9)

    def test_el_puno_llega_a_donde_se_dibujo(self):
        """Los ángulos del brazo que carga dejan el codo y el agarre en su lugar del dibujo."""
        import numpy as np
        from taller import brazo3d
        from taller.personajes import constantina as c
        angulos, l2 = c.agarre()
        malla = brazo3d.asset(c.HUMERO, l2, c.MANOS["cercano"], c.HOMBRO)
        cabeza = {h["id"]: h["cabeza"] for h in malla["huesos"]}
        s, w, n = np.array([0, 1, 0]), np.array([1, 0, 0]), np.array([0, 0, 1])
        agarre = cabeza["mano"] + c.MANOS["cercano"] * (manos.ASTA[0] * s + manos.ASTA[1] * n)
        marcas = dict(malla, vertices=[cabeza["antebrazo"], agarre], musculos=[], contactos=[],
                      huesos=[dict(h, pesos={"humero": [[0, 1]], "mano": [[1, 1]]}.get(h["id"], [])) for h in malla["huesos"]])
        codo, puno = brazo3d.posada(marcas, angulos)
        self.assertLess(math.dist(codo[:2], c.codo_cercano()), 0.5)
        self.assertLess(math.dist(puno, (*c.en_asta(c.AGARRE), 0.0)), 0.5)

    def test_el_puno_sigue_al_asta_al_caminar(self):
        """El asta se mece en el hombro con el paso y el puño la sigue: en cada cuadro de la
        caminata el agarre queda en el asta girada, a menos de 0.1 px (el brazo quieto, la
        contraprueba, se sale más de 1 px). El meneo va dos veces por ciclo y con la fase
        del sube y baja: en lo más bajo de la cadera el hombro acelera hacia arriba y la
        cabeza de la guadaña se queda abajo (giro negativo)."""
        import numpy as np
        from taller import brazo3d
        from taller.personajes import constantina as c
        angulos, l2 = c.agarre()
        malla = brazo3d.asset(c.HUMERO, l2, c.MANOS["cercano"], c.HOMBRO)
        cabeza = {h["id"]: h["cabeza"] for h in malla["huesos"]}
        s, n = np.array([0, 1, 0]), np.array([0, 0, 1])
        punto = cabeza["mano"] + c.MANOS["cercano"] * (manos.ASTA[0] * s + manos.ASTA[1] * n)
        marca = dict(malla, vertices=[punto], musculos=[], contactos=[],
                     huesos=[dict(h, pesos=[[0, 1]] if h["id"] == "mano" else []) for h in malla["huesos"]])
        pistas = c.caminar(c.CAMINATA.ciclo, FPS)
        asta = next(p for p in pistas if p["pieza"] == "asta" and p["parametro"] == "rotacion")["keyframes"]
        carga = {(p["hueso"], p["parametro"]): p["keyframes"] for p in pistas if p["pieza"] == "brazo-cercano" and "hueso" in p}
        fijo = {**angulos}
        peor, quieto = 0.0, 0.0
        for i, k in enumerate(asta):
            g = math.radians(k["valor"])
            R = np.array([[math.cos(g), -math.sin(g)], [math.sin(g), math.cos(g)]])
            donde = np.array(c.HOMBRO) + R @ (np.array(c.en_asta(c.AGARRE)) - c.HOMBRO)
            pose = {**fijo, **{q: v[min(i, len(v) - 1)]["valor"] for q, v in carga.items()}}
            peor = max(peor, math.dist(brazo3d.posada(marca, pose)[0][:2], donde))
            quieto = max(quieto, math.dist(brazo3d.posada(marca, fijo)[0][:2], donde))
        self.assertLess(peor, 0.1)
        self.assertGreater(quieto, 1.0)
        valores = [k["valor"] for k in asta]
        self.assertLess(c.mece_asta(0.0), -0.5)  # la cadera, en lo más bajo en la fase 0
        self.assertAlmostEqual(c.mece_asta(0.1), c.mece_asta(0.6), places=6)  # dos por ciclo
        self.assertLessEqual(max(map(abs, valores)), c.MECE_ASTA + 1e-9)

    def test_la_mano_suelta_cuelga_como_pendulo(self):
        """La mano suelta va atrás del antebrazo en todo el ciclo (de 8° a 16° con el
        resorte de la lámina 13) y casi en fase con él: el máximo de su mecido en el mundo
        cae a menos de 0.06 ciclo del máximo del antebrazo (antes, con la mano «tarde»,
        caía 0.30 antes). Las pistas posadas dan esos grados en la imagen, a 0.3°. Con una
        muñeca rígida (la contraprueba) la mano no se aparta ni 2°."""
        import numpy as np
        from unittest import mock
        from taller import brazo3d
        from taller.personajes import constantina as c
        cam = c.CAMINATA
        l2 = math.dist(c.CODO_LEJANO, c.MANO_LEJANA)
        malla = brazo3d.asset(c.HUMERO, l2, c.MANOS["lejano"], (0, 0), izquierdo=True)
        largo = c.HUMERO + l2
        # Dos puntos en el radio y uno en la mano, sin piel, para leer hacia dónde apuntan.
        marca = dict(malla, vertices=[[0, largo - 40, 0], [0, largo, 0], [0, largo + 40, 0]], musculos=[], contactos=[],
                     huesos=[dict(h, pesos={"radio": [[0, 1], [1, 1]], "mano": [[2, 1]]}.get(h["id"], [])) for h in malla["huesos"]])
        huesos = {(p["hueso"], p["parametro"]): [k["valor"] for k in p["keyframes"]] for p in c.caminar(cam.ciclo, FPS) if p["pieza"] == "brazo-lejano"}

        def doblez(pose):
            a, b, m = brazo3d.posada(marca, pose)[:, :2]
            ang = lambda p, q: math.degrees(math.atan2(q[0] - p[0], q[1] - p[1]))
            return ang(b, m) - ang(a, b)
        n = round(cam.ciclo * FPS)
        for i in range(0, n, 3):
            pose = {q: v[min(i, len(v) - 1)] for q, v in huesos.items()}
            recta = doblez({**pose, ("mano", "abduccion"): 0.0})
            self.assertAlmostEqual(doblez(pose) - recta, c.muneca(i / n), delta=0.3)
        m = c._muneca()
        self.assertLess(m.max(), -5)
        self.assertTrue(-20 < m.mean() < -8)
        u = np.arange(len(m)) / len(m)
        antebrazo = np.array([cam.brazo(f)[1] for f in u])
        cumbre = lambda s: (-np.angle(np.fft.rfft(s)[1]) / (2 * math.pi)) % 1
        desfase = (cumbre(antebrazo + m) - cumbre(antebrazo) + 0.5) % 1 - 0.5
        self.assertLess(abs(desfase), 0.06)
        with mock.patch.object(c, "RESORTE", 200.0):
            c._muneca.cache_clear()
            try:
                self.assertLess(np.abs(c._muneca()).max(), 2)
            finally:
                c._muneca.cache_clear()

    def test_cargar_la_guadana_tensa_el_triceps_y_no_el_biceps(self):
        """A5, la activación: la cabeza de la guadaña pesa atrás del apoyo, la mano jala hacia
        abajo y eso lo aguantan el tríceps y el deltoides de atrás, más cuando el paso
        acelera el hombro hacia arriba. Tenso, el tríceps engorda sin mover el hueso; suelto,
        el brazo es el de antes. Sin la hoja de hierro, la tensión baja a menos de la mitad."""
        import numpy as np
        from taller import brazo3d
        from taller.personajes import constantina as c
        fases = [j / 48 for j in range(48)]
        t = {m: [c.tension(f)[m] for f in fases] for m in c.FUERZA}
        self.assertEqual(set(t), {"triceps", "deltoides-posterior"})
        for m, v in t.items():
            self.assertTrue(0.3 < min(v) and max(v) < 0.8, (m, min(v), max(v)))
            self.assertGreater(max(v) - min(v), 0.05, m)
        pistas = c.caminar(c.CAMINATA.ciclo, FPS)
        tensos = {p["musculo"] for p in pistas if p["parametro"] == "activacion"}
        self.assertEqual(tensos, set(c.FUERZA))
        angulos, l2 = c.agarre()
        malla = brazo3d.asset(c.HUMERO, l2, c.MANOS["cercano"], (0, 0))
        suelto, tenso = brazo3d.posada(malla, angulos), brazo3d.posada(malla, angulos, {"triceps": 1.0})
        self.assertEqual(np.abs(brazo3d.posada(malla, angulos, {"triceps": 0.0}) - suelto).max(), 0.0)
        self.assertGreater(np.abs(tenso - suelto).max(), 1.0)
        with mock.patch.object(c, "PESO_HOJA", 0.0):
            self.assertLess(c.tension(0.0)["triceps"], 0.5 * t["triceps"][0])

    def test_ninguna_pista_pasa_de_su_limite(self):
        """RF-A-05: la caminata entera cabe en la tabla de límites, y cada límite dice de
        dónde sale. El núcleo recorta y avisa; aquí se ve que no tenga que hacerlo."""
        from taller.esqueleto import LIMITES
        from taller.personajes import constantina as c
        for (articulacion, giro), (a, b, fuente) in LIMITES.items():
            self.assertTrue(a <= 0 <= b and a < b and fuente, (articulacion, giro))
        piezas, vistas = cuerpo().piezas, 0
        for p in c.caminar(c.CAMINATA.ciclo, FPS):
            pieza, giro = piezas[p["pieza"]], p["parametro"]
            if "hueso" in p:
                limite = next(h for h in pieza["malla"]["huesos"] if h["id"] == p["hueso"])[giro]["limite"]
            else:
                limite = pieza.get("limites", {}).get(giro)
            if limite:
                vistas += 1
                for k in p["keyframes"]:
                    self.assertTrue(limite[0] <= k["valor"] <= limite[1], (p["pieza"], p.get("hueso"), giro, k["valor"], limite))
        self.assertGreater(vistas, 50)

    def test_la_mano_fija_esta_al_dia(self):
        """RF-A-06: lo que compara el núcleo (`tests/mano.rs`) es la mano de hoy."""
        from taller.datos import mano_fija
        self.assertEqual(mano_fija.FIJA.read_text(encoding="utf-8"), mano_fija.fija())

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

    def test_los_ojos_llenan_su_cuenca(self):
        """El globo queda detrás de los párpados y delante del fondo de la cuenca: visto de
        frente, entre los párpados hay ojo y no hueco, y encima del párpado hay piel. Sin
        globo (contraprueba) ahí se ve el fondo, medio globo más atrás."""
        import numpy as np
        from taller import cabeza3d
        from taller.personajes import kushim
        V, T = kushim.cabeza_3d()
        (E, S), (cx, cy), r = cabeza3d.ojos(V)
        izquierdo = E[E[:, 2] > 0]
        z = (izquierdo[:, 2].min() + izquierdo[:, 2].max()) / 2
        piel, ojo = (cabeza3d.adelante(*malla, 3) for malla in ((V, T), (E, S)))
        self.assertGreater(ojo(cy, z), piel(cy, z) + r / 2)
        for y in (cy - 0.6 * r, cy + 0.6 * r):
            self.assertGreater(piel(y, z), ojo(y, z))

    def test_los_volumenes_del_cuerpo_son_cerrados(self):
        """Cada lado de triángulo tiene su pareja en sentido contrario (no hay huecos) y el
        volumen es positivo en todos: el núcleo no pinta la cara de atrás, y una pieza que
        junta dos volúmenes al revés se vería por dentro."""
        import math
        import numpy as np
        from taller import cuerpo3d as C
        A = C.cortes([(0, 50, -50, 40), (100, 60, -60, 50), (200, 40, -40, 30)])
        pelo = C.pelaje(C.peluche([(0, 0, 0), (30, 0, 0)], [(1, 0, 0), (0, 0, 1)], 20, 8, random.Random(1)), lambda t: 1 - t)
        for nombre, (V, T) in dict(tubo=C.tubo(A), pared=C.pared(A[:, :20], A[:, :20] * [0.9, 1, 0.9]), pelaje=pelo,
                                   cordon=C.cordon([(0, 0, 0), (50, 0, 10), (100, 0, 40)], 8), caja=C.caja((5, 0, 0), np.eye(3), (10, 20, 30))).items():
            _, junto = np.unique(np.round(V, 6), axis=0, return_inverse=True)  # la caja repite vértices en sus filos
            T_ = junto.reshape(-1)[T]
            lados = [(int(t[i]), int(t[i - 2])) for t in T_ for i in range(3)]
            self.assertEqual(len(lados), len(set(lados)), nombre)
            self.assertEqual({(b, c) for c, b in lados}, set(lados), nombre)
            a, b, c = (V - V.mean(0))[T].transpose(1, 0, 2)
            self.assertGreater(np.einsum("ij,ij->i", a, np.cross(b, c)).sum(), 0, nombre)
        self.assertTrue(math.isclose(C.encima(*C.caja((0, 0, 0), np.eye(3), (10, 20, 30)), 1, 2, -1), -30))
        self.assertIsNone(C.encima(*C.caja((0, 0, 0), np.eye(3), (10, 20, 30)), 50, 2))

    def test_la_caja_justa_da_la_misma_imagen(self):
        """Una pieza de malla con la imagen de su caja sale igual, y en el mismo lugar, que
        con la del lienzo entero."""
        from taller.lienzo import Motivo
        from taller.proyecto import caja_de, recortar
        malla = dict(vertices=[[40.0, 30.0, 0], [90.5, 30.0, 0], [60.0, 80.2, 5]], triangulos=[[0, 1, 2]])
        salidas = []
        for justa in (False, True):
            m = Motivo(200, 150)
            c = m.pieza("a", malla=malla, justa=justa)
            c.forma([(38, 28), (93, 28), (60, 84)], "#c08040").velo([(50, 30), (70, 30), (60, 60)], "#203040", 0.5, 3).linea([(50, 40), (70, 50)], 3, "#ffffff")
            salidas.append((recortar(m), caja_de(m), c.im.size))
        self.assertEqual(salidas[0][:2], salidas[1][:2])
        self.assertLess(salidas[1][2][0], salidas[0][2][0])

    def test_solo_la_magia_de_kushim_sobrevive_en_color(self):
        """`rayado.color` conserva por saturación: la magia pasa el corte de `estilo.MAR` y
        ningún otro color de Kushim, que se quedaría sin rayar."""
        from taller.estilo import MAR
        from taller.paleta import rgb
        from taller.personajes import kushim, kushim_cuerpo as B
        saturacion = lambda c: (max(rgb(c)) - min(rgb(c))) / max(max(rgb(c)), 1)
        corte = MAR.luz["rayado"]["color"]
        self.assertEqual(corte, MAR.cine["color"])
        for c in (B.AZUL, B.PURPURA, B.TATUAJE):
            self.assertGreater(saturacion(c), corte)
        colores = {n: v for q in (kushim, B) for n, v in vars(q).items() if isinstance(v, str) and v.startswith("#") and n not in ("AZUL", "PURPURA", "TATUAJE")}
        self.assertGreater(len(colores), 12)
        for n, v in colores.items():
            self.assertLess(saturacion(v), corte - 0.1, n)


if __name__ == "__main__":
    unittest.main()
