"""El mar helado: Kushim corre por el hielo, se agrieta donde pisa y cae al agua (toma 1).

Blanco y negro de manga (`estilo.MAR`); la carrera es la de `kushim_carrera`.

    python -m taller.escenas.mar
"""
import json

from taller.estilo import MAR
from taller.personajes.kushim_carrera import correr
from taller.personajes.kushim_cuerpo import DIBUJO, cuerpo
from taller.proyecto import EJEMPLOS, MUESTRAS, capa_volumen, poner

ANCHO, ALTO, FPS = 1920, 804, 24
CUERPO = MUESTRAS / "escena" / "kushim-corre.ora"


def corredor(ident, assets, duracion, px, pie, inicio=0.0, extra=()):
    """Kushim corriendo en el lugar: `pie`, el pixel del cuadro donde queda el suelo bajo su
    cadera; `px`, pixeles de pantalla por pixel del dibujo."""
    m = cuerpo(duracion, actua=correr(duracion, FPS, inicio) + list(extra), puesta=True, libro=False)
    m.volumen = dict(MAR.luz, luz_azimut=35, luz_altura=35, contorno=2.0)
    return capa_volumen(m, ident, CUERPO, assets, **poner(m, (DIBUJO.cadera[0], DIBUJO.suelo), px, pie, (ANCHO, ALTO)))


def carrera(assets):
    dura = 2.4  # cuatro ciclos
    return dict(id="carrera", duracion=dura, cine=MAR.cine, capas=[corredor("kushim", assets, dura, 0.60, (960, 760))])


def main():
    assets = []
    tomas = [f(assets) for f in (carrera,)]
    proyecto = dict(version=13, fps=FPS, resolucion=[ANCHO, ALTO], semilla=7, fondo="#f4f5f6", assets=assets,
                    escenas=[dict(id="mar", nombre="El mar helado", tomas=tomas)])
    (EJEMPLOS / "mar.zoo.json").write_text(json.dumps(proyecto, indent=1, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(assets)} piezas")


if __name__ == "__main__":
    main()
