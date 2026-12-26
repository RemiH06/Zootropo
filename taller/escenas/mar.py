"""El mar helado: Kushim corre por el hielo, se agrieta donde pisa y cae al agua (toma 1).

Blanco y negro de manga (`estilo.MAR`); la carrera es la de `kushim_carrera`.

    python -m taller.escenas.mar
"""
import json

from taller.actuacion import pista
from taller.estilo import MAR
from taller.personajes.kushim_busto import ESCALA, busto, del_cuerpo
from taller.personajes.kushim_carrera import correr
from taller.personajes.kushim_cuerpo import DIBUJO, cuerpo
from taller.personajes.kushim_gesto import gesto, jadeo
from taller.proyecto import EJEMPLOS, MUESTRAS, capa_volumen, poner

ANCHO, ALTO, FPS = 1920, 804, 24
CUERPO, BUSTO = MUESTRAS / "escena" / "kushim-corre.ora", MUESTRAS / "escena" / "kushim-busto.ora"


def corredor(ident, assets, duracion, px, pie, inicio=0.0, extra=()):
    """Kushim corriendo en el lugar: `pie`, el pixel del cuadro donde queda el suelo bajo su
    cadera; `px`, pixeles de pantalla por pixel del dibujo."""
    m = cuerpo(duracion, actua=correr(duracion, FPS, inicio) + list(extra), puesta=True, libro=False)
    m.volumen = dict(MAR.luz, luz_azimut=35, luz_altura=35, contorno=2.0)
    return capa_volumen(m, ident, CUERPO, assets, **poner(m, (DIBUJO.cadera[0], DIBUJO.suelo), px, pie, (ANCHO, ALTO)))


def carrera(assets):
    dura = 2.4  # cuatro ciclos
    return dict(id="carrera", duracion=dura, cine=MAR.cine, capas=[corredor("kushim", assets, dura, 0.60, (960, 760))])


def voltea(claves):
    """La cabeza hacia atrás, de 0 a 1 (80°): el cuello pone 30 y la cabeza 50."""
    return [pista("giro", *((t, round(-a * v, 3)) for t, v in claves), pieza=p) for p, a in (("cuello", 30), ("cabeza", 50))]


def mira_atras():
    """La segunda volteada, en 2.4 s: jadea, los ojos se van antes que la cabeza, parpadea a
    medio giro, ve lo que lo sigue y se le corta el aire; vuelve al frente con otra cara."""
    aire = [(t, v) for t, v in jadeo(0.9, FPS, entre=0.25, hasta=0.75)] + [(1.06, 1.1), (1.6, 0.95)]
    aire += [(t + 1.75, v) for t, v in jadeo(0.65, FPS, cada=0.4, entre=0.45, hasta=1.0)]
    return voltea([(0.68, 0), (1.0, 1), (1.7, 1), (2.05, 0)]) + gesto(
        boca=aire,
        mirada=[(0.5, 0), (0.6, -30), (0.8, -28), (1.02, -10), (1.6, -10), (1.72, 26), (1.95, 12), (2.15, 0)],
        ojos=[(0.5, -0.25), (0.6, 0.1), (0.72, 0.1), (0.8, -0.9), (0.9, 0.2), (1.04, 1), (1.7, 1), (1.82, -0.7), (1.96, 0.5)],
        cejas=[(0.9, 0), (1.06, 1), (1.7, 0.9), (2.1, 0.3)],
        pena=[(0, 0.35), (0.9, 0.35), (1.1, 1)])


def cerca(assets):
    """El corte cercano, con la misma carrera debajo que la toma de lejos."""
    dura = 2.4
    m = busto(dura, del_cuerpo(correr(dura, FPS), dura, FPS) + mira_atras())
    m.volumen = dict(MAR.luz, luz_azimut=35, luz_altura=35, contorno=2.0)
    return dict(id="cerca", duracion=dura, cine=MAR.cine, capas=[
        capa_volumen(m, "kushim-cerca", BUSTO, assets, **poner(m, (1000 * ESCALA, 650 * ESCALA), 0.66, (960, 402), (ANCHO, ALTO)))])


def main():
    assets = []
    tomas = [f(assets) for f in (carrera, cerca)]
    proyecto = dict(version=13, fps=FPS, resolucion=[ANCHO, ALTO], semilla=7, fondo="#f4f5f6", assets=assets,
                    escenas=[dict(id="mar", nombre="El mar helado", tomas=tomas)])
    (EJEMPLOS / "mar.zoo.json").write_text(json.dumps(proyecto, indent=1, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(assets)} piezas")


if __name__ == "__main__":
    main()
