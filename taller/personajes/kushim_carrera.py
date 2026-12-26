"""Kushim corriendo: la carrera de la lámina 60 de Muybridge (`taller.carrera`) en su cuerpo.

A 5 m/s con un ciclo de 0.60 s (Remi, 2026-12-25): la lámina va a 7.6, demasiado para un
anciano con parka. De pie va encorvado; al correr se endereza.
"""
from taller import brazo3d
from taller.actuacion import pista
from taller.carrera import MUYBRIDGE_60, Carrera
from taller.esqueleto import angulos_de_la_mano
from taller.figura import DIBUJO
from taller.personajes import kushim_faldon

CARRERA = Carrera(DIBUJO, MUYBRIDGE_60, velocidad=5.0, ciclo=0.60, pelvis=(4.0, 5.0), dedos=True, echa=6.0)
# Lo que gira el torso para que la base del cuello vaya adelante de la cadera como en la
# lámina: el dibujo ya la trae 1° adelante.
INCLINA = round(MUYBRIDGE_60.tronco - 1.1, 1)
CABEZA = -INCLINA * 0.45  # el cuello y la cabeza lo devuelven a medias cada uno: mira al frente
# El puño a medio cerrar del corredor de la lámina.
PUNO = angulos_de_la_mano(dedos={2: (48, 62, 32), 3: (54, 68, 36), 4: (58, 72, 38), 5: (62, 74, 40)}, pulgar=(-35, 18, 20, 30), junta=0.8)
ABRE = 14.0  # grados que los brazos se separan del cuerpo: los codos libran la parka


def correr(duracion, fps, inicio=0.0):
    """Las pistas, cuadro a cuadro: piernas y cadera, el torso echado adelante, la cabeza
    al frente, los dos brazos y el faldón que las sigue."""
    k = CARRERA.claves(duracion, fps, inicio)
    for pieza, v in (("torso", INCLINA - CARRERA.balanceo), ("cuello", CABEZA), ("cabeza", CABEZA)):
        k["rotacion", pieza] = [(0, v)]
    salida = [pista(p, *v, pieza=q, curva="lineal") for (p, q), v in k.items()]
    fijos = {("radio", "torsion"): 12.0, **PUNO}
    for lado in ("lejano", "cercano"):
        huesos = {}
        for i in range(round(duracion * fps) + 1):
            hombro, antebrazo = CARRERA.brazo(i / fps / CARRERA.ciclo + inicio, lado)
            angulos = brazo3d.ritmo({("humero", "flexion"): hombro + INCLINA, ("humero", "abduccion"): ABRE, ("antebrazo", "flexion"): antebrazo - hombro})
            for q, v in angulos.items():
                huesos.setdefault(q, []).append((i / fps, round(float(v), 3)))
        for pieza in (f"brazo-{lado}", f"anillos-{lado}"):
            salida += [dict(pista(g, *v, pieza=pieza, curva="lineal"), hueso=h) for (h, g), v in huesos.items()] + brazo3d.pose(pieza, fijos)
    return salida + kushim_faldon.sigue(salida, duracion, fps, CARRERA.velocidad, CARRERA.ciclo)
