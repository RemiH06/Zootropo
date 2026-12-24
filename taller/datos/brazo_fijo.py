"""El brazo de referencia de A5: el asset de Constantina (huesos, auxiliar del codo y
músculos) y, por cada pose (con el omóplato que pone su parte, `brazo3d.ritmo`), los
vértices que posa `brazo3d.posada`. La prueba de
`volumen/rigida.rs` del núcleo lo posa por su cuenta y compara.

    python -m taller.datos.brazo_fijo   # reescribe la fija
"""
import json

from taller import brazo3d
from taller.personajes import constantina as c
from taller.proyecto import RAIZ

FIJA = RAIZ / "crates/zootropo-core/tests/fixtures/brazo.json"
LARGO = 190.0
POSES = {
    "reposo": {},
    "codo": {("antebrazo", "flexion"): 125.8},
    "extremo": {("antebrazo", "flexion"): 150.0, ("humero", "flexion"): 60.0, ("radio", "torsion"): -40.0},
    "carga": {("humero", "flexion"): 25.0, ("humero", "abduccion"): 26.5, ("antebrazo", "flexion"): 125.8, ("radio", "torsion"): 20.0},
    "alzado": {("humero", "flexion"): 150.0, ("humero", "abduccion"): 30.0, ("antebrazo", "flexion"): 40.0},
}


def fija():
    malla = brazo3d.asset(c.HUMERO, LARGO, c.MANOS["cercano"], (0.0, 0.0))
    poses = {}
    for nombre, total in POSES.items():
        angulos = brazo3d.ritmo(total)
        v = brazo3d.posada(malla, angulos)
        poses[nombre] = dict(angulos=[[h, g, a] for (h, g), a in angulos.items()], vertices=v.round(3).tolist())
    return json.dumps(dict(malla=malla, poses=poses), separators=(",", ":")) + "\n"


if __name__ == "__main__":
    FIJA.write_text(fija(), encoding="utf-8", newline="\n")
