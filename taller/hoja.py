"""Hoja de modelo: la cabeza en 3D de un personaje desde varios lados, en una imagen.

Perfil, tres cuartos, frente, tres cuartos del otro lado y espalda, con la misma malla y
la misma luz. Sirve de referencia para dibujar y para revisar que nada quede plano.

    python -m taller.hoja            # escribe ejemplos/hoja-constantina.zoo.json
    scripts/hoja.sh constantina      # lo mismo, y trae el PNG renderizado en Pixilate
"""
import json
import sys

from taller.actuacion import pista
from taller.personajes import constantina
from taller.proyecto import EJEMPLOS, MUESTRAS, capa_volumen, poner

VISTAS = (("perfil", 0), ("tres-cuartos", -45), ("frente", -90), ("tres-cuartos-lejano", -135), ("espalda", 90))
PERSONAJES = {"constantina": constantina}
FPS, CUADRO, PASO = 24, (2600, 700), 520
LUZ = dict(luz_azimut=35, luz_altura=35, sombra="#8a5f6c", color_luz="#fff4dc", tinta="#140b10", bandas=4, brillo=False, borde=False,
           contorno=1.8, acabado="pintado")


def hoja(nombre):
    dura, assets, capas = 1 / FPS, [], []
    for i, (vista, giro) in enumerate(VISTAS):
        m = PERSONAJES[nombre].sola(dura)
        m.volumen = dict(LUZ)
        quieta = lambda parametro, pieza, v: pista(parametro, (0, v), (dura, v), pieza=pieza)
        m.pistas = [quieta("giro", "cabeza", giro)]
        for q, ajustes in m.piezas.items():  # sin viento: lo que ondea cuelga
            if "onda" in ajustes:
                m.pistas += [quieta("onda", q, 0.05), quieta("dobla", q, 0)]
        eje = m.piezas["cabeza"]["pivote"]
        p = poner(m, eje, 0.6, (PASO * (i + 0.5), 370), CUADRO)
        capas.append(capa_volumen(m, f"{nombre}-{vista}", MUESTRAS / "escena" / f"{nombre}-cabeza.ora", assets, **p))
    proyecto = dict(version=12, fps=FPS, resolucion=list(CUADRO), semilla=7, fondo="#b9a99a", assets=assets,
                    escenas=[dict(id="hoja", nombre=f"Hoja de modelo: {nombre}", tomas=[dict(id="vistas", duracion=dura, capas=capas)])])
    ruta = EJEMPLOS / f"hoja-{nombre}.zoo.json"
    ruta.write_text(json.dumps(proyecto, indent=1, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")
    print(ruta.name)


if __name__ == "__main__":
    hoja(sys.argv[1] if len(sys.argv) > 1 else "constantina")
