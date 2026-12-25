"""Hoja de modelo: un personaje desde varios lados, en una imagen: su cabeza en 3D o, con
`entero`, el muñeco entero en reposo.

Perfil, tres cuartos, frente, tres cuartos del otro lado y espalda, con la misma malla y
la misma luz. Sirve de referencia para dibujar y para revisar que nada quede plano.

    python -m taller.hoja kushim     # escribe ejemplos/hoja-kushim.zoo.json
    python -m taller.hoja kushim entero  # ejemplos/hoja-kushim-entero.zoo.json
    scripts/hoja.sh kushim [entero]  # lo mismo, y trae el PNG renderizado en Pixilate
"""
import json
import sys
from collections.abc import Callable
from dataclasses import dataclass, field
from functools import partial

from taller.actuacion import pista
from taller.estilo import MAR
from taller.personajes import bestia_osamenta, bestia_pelaje, constantina, kushim, kushim_cuerpo
from taller.proyecto import EJEMPLOS, MUESTRAS, caja_de, capa_volumen, poner

VISTAS = (("perfil", 0), ("tres-cuartos", -45), ("frente", -90), ("tres-cuartos-lejano", -135), ("espalda", 90))
FPS = 24
CABEZA = ((2600, 700), 520, 0.6, 370)  # el cuadro, el ancho de cada vista, los pixeles por pixel del dibujo y la altura del pivote
LUZ = dict(luz_azimut=35, luz_altura=35, sombra="#8a5f6c", color_luz="#fff4dc", tinta="#140b10", bandas=4, brillo=False, borde=False,
           contorno=1.8, acabado="pintado")
DE_FRENTE = dict(luz_azimut=35, luz_altura=35)


@dataclass(frozen=True)
class Personaje:
    cabeza: Callable | None  # la duración → el motivo de la cabeza sola, y el del muñeco entero
    cuerpo: Callable
    luz: dict
    fondo: str
    entero: tuple  # como `CABEZA`
    lejos: dict = field(default_factory=dict)  # lo que cambia de la luz en el muñeco entero
    cine: dict | None = None


PERSONAJES = {
    "constantina": Personaje(constantina.sola, partial(constantina.cuerpo, malla=True), LUZ, "#b9a99a", ((3600, 760), 720, 0.6, 430)),
    "kushim": Personaje(kushim.sola, kushim_cuerpo.cuerpo, {**DE_FRENTE, **MAR.luz}, "#b4bac2", ((2700, 1080), 540, 0.92, 545),
                        dict(contorno=1.5, rayado={**MAR.luz["rayado"], "espacio": 6.5, "curva": 20}), MAR.cine),
    # En sus dos posturas, y su osamenta sola, que es la guía para animarla. Con el halo al
    # tope: sus ojos son chicos en el cuadro.
    **{nombre: Personaje(None, partial(cuerpo, postura=postura), {**DE_FRENTE, **MAR.luz}, "#b4bac2", (cuadro, paso, 0.5, cuadro[1] - 320),
                         dict(contorno=1.5, rayado={**MAR.luz["rayado"], "espacio": 7, "curva": 20}), {**MAR.cine, "resplandor": 4})
       for viste, cuerpo in (("bestia", bestia_pelaje.cuerpo), ("osamenta", bestia_osamenta.cuerpo))
       for nombre, postura, cuadro, paso in ((viste, "erguida", (2500, 900), 500), (f"{viste}-carrera", "carrera", (3800, 640), 760))},
}


def hoja(nombre, entero=False):
    """La cabeza gira sobre su pivote; el muñeco entero, con la vista de la capa."""
    q = PERSONAJES[nombre]
    if not entero and not q.cabeza:
        raise SystemExit(f"{nombre} no tiene hoja de la cabeza sola: agrega «entero»")
    (cuadro, paso, px, y), sale = (q.entero, f"{nombre}-entero") if entero else (CABEZA, nombre)
    dura, assets, capas = 1 / FPS, [], []
    m = (q.cuerpo if entero else q.cabeza)(dura)
    m.volumen = {**q.luz, **(q.lejos if entero else {})}
    quieta = lambda parametro, pieza, v: pista(parametro, (0, v), (dura, v), pieza=pieza)
    sin_viento = [quieta(p, pieza, v) for pieza, ajustes in m.piezas.items() if "onda" in ajustes for p, v in (("onda", 0.05), ("dobla", 0))]  # lo que ondea cuelga
    centro = m.piezas["cadera" if entero else "cabeza"]["pivote"]
    if entero:  # la vista gira sobre el centro de su caja: ahí no se corre de lado
        x0, _, x1, _ = caja_de(m)
        centro = [(x0 + x1) / 2, centro[1]]
    for i, (vista, giro) in enumerate(VISTAS):
        lugar = poner(m, centro, px, (paso * (i + 0.5), y), cuadro)
        if not capas:  # el dibujo es el mismo en todas: se guarda una vez
            capas.append(capa_volumen(m, f"{sale}-{vista}", MUESTRAS / "escena" / f"{nombre}-{'entero' if entero else 'cabeza'}.ora", assets, **lugar))
        else:
            capas.append(dict(capas[0], id=f"{sale}-{vista}", parametros={**capas[0]["parametros"], **lugar}))
        capas[-1]["pistas"] = [quieta("giro", None if entero else "cabeza", giro)] + sin_viento + m.pistas
    proyecto = dict(version=13, fps=FPS, resolucion=list(cuadro), semilla=7, fondo=q.fondo, assets=assets,
                    escenas=[dict(id="hoja", nombre=f"Hoja de modelo: {nombre}", tomas=[dict(id="vistas", duracion=dura, **(dict(cine=q.cine) if entero and q.cine else {}), capas=capas)])])
    ruta = EJEMPLOS / f"hoja-{sale}.zoo.json"
    ruta.write_text(json.dumps(proyecto, indent=1, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")
    print(ruta.name)


if __name__ == "__main__":
    hoja(sys.argv[1] if len(sys.argv) > 1 else "constantina", "entero" in sys.argv[2:])
