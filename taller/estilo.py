"""El lenguaje visual de cada escena como datos (V2-19). De dónde sale cada rasgo y qué
falta para los que aún no se pueden hacer: `docs/estilo.md`.

`luz` son los parámetros de la capa `volumen` sin la dirección de la luz, que va por toma;
`cine`, los de la toma; `cielo`, los de la capa `dunas`. El orden de las llaves es el del
JSON que se escribe: cambiarlo mueve los bytes de los proyectos, aunque no sus renders.
"""
from dataclasses import dataclass


@dataclass(frozen=True)
class Estilo:
    tinta: str
    luz: dict
    cine: dict | None = None
    cielo: dict | None = None


_TINTA_DESIERTO = "#140b10"
DESIERTO = Estilo(
    tinta=_TINTA_DESIERTO,
    luz=dict(sombra="#8a5f6c", color_luz="#ffefb4", tinta=_TINTA_DESIERTO, bandas=4, brillo=False, borde=False, contorno=1.6, acabado="pintado",
             pinceladas=0.5),
    cine=dict(resplandor=0.55, umbral=0.62, vineta=0.26, grano=0.028, contraste=0.2),
    cielo=dict(arena="#d8674a", sombra="#3c1b2c", cielo="#7d9186", bruma="#e6c768", color_sol="#fff3b8", semilla=0),
)

# Manga: el blanco y negro va en el rayado (`papel` 1) y no en `cine`, que no desatura. Con
# `color` sobreviven la magia de Kushim y la bestia (RF-H-07).
_TINTA_MAR = "#101014"
MAR = Estilo(
    tinta=_TINTA_MAR,
    luz=dict(sombra="#a19eaa", color_luz="#ffffff", tinta=_TINTA_MAR, bandas=4, brillo=False, borde=False, contorno=2.6, acabado="pintado",
             temblor=0.8, hervor=12, linea_tinta=True,
             rayado=dict(espacio=8, angulo=35, umbral=0.3, cruzado=True, curva=45, papel=1, negro=0.85, color=0.45)),
    # Solo brilla la magia: lo que conserva su color y es claro.
    cine=dict(resplandor=2.5, umbral=0.75, color=0.45, vineta=0, grano=0, contraste=0),
)

_TINTA_AZOTEA = "#20121c"
AZOTEA = Estilo(
    tinta=_TINTA_AZOTEA,
    luz=dict(bandas=3, sombra="#6a5490", tinta=_TINTA_AZOTEA, contorno=2.0, acabado="pintado", pinceladas=0.6, color_luz="#ffd9a6"),
)
