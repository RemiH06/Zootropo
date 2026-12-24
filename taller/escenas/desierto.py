"""María Constantina cruza el Páramo carmesí: tres tomas.

1. `lejos`: ella chica contra las dunas.
2. `paso`: de perfil, la cámara a su paso, contra el viento. Al final el viento se corta.
3. `cerca`: sin viento no «ve». El pelo le cae sobre la venda; el viento vuelve, del
   otro lado, y ella voltea hacia él: la cabeza gira de verdad (en 3D, `cabeza_3d`).
4. `guardia`: de pie, alza la guadaña con las dos manos a la guardia en alto
   (`taller.escenas.guardia`).

La cabeza es la de malla en las tres tomas, para que sea la misma de lejos y de cerca.

La caminata es `CAMINATA` de Constantina, calcada de Muybridge (`taller.calco`): los pies no patinan.

    python -m taller.escenas.desierto
"""
import json
import math

from taller.actuacion import pista
from taller.escenas import guardia as alzar
from taller.personajes.constantina import CAMINATA, MEDIDAS, busto, caminar, cuerpo
from taller.proyecto import EJEMPLOS, MUESTRAS, capa, capa_volumen, humo, poner

ANCHO, ALTO, FPS = 1920, 804, 24
CUERPO, BUSTO = MUESTRAS / "escena" / "constantina-cuerpo.ora", MUESTRAS / "escena" / "constantina-busto.ora"
CIELO = dict(arena="#d8674a", sombra="#3c1b2c", cielo="#7d9186", bruma="#e6c768", color_sol="#fff3b8", semilla=0)
VEL, METRO = CAMINATA.velocidad, MEDIDAS.metro
LUZ = dict(sombra="#8a5f6c", color_luz="#ffefb4", tinta="#140b10", bandas=4, brillo=False, borde=False, contorno=1.6, acabado="pintado", pinceladas=0.5)
CINE = dict(resplandor=0.55, umbral=0.62, vineta=0.26, grano=0.028, contraste=0.2)

# --- Tomas ---------------------------------------------------------------------------

def dunas(ident, pistas, x, y, foco, **d):
    return capa(ident, "dunas", pistas, dict(x=x, y=y, escala=foco), dunas={**CIELO, **d})


def andante(ident, assets, duracion, distancia, foco, camara_y, horizonte, x, inicio=0.0, luz=(80, 26), extra=(), viento=None):
    m = cuerpo(duracion, malla=True)
    m.volumen = dict(LUZ, luz_azimut=luz[0], luz_altura=luz[1])
    m.pistas = caminar(duracion, FPS, inicio) + list(extra)
    px = foco * ALTO / distancia / METRO
    suelo = (horizonte + camara_y / distancia * foco) * ALTO
    p = poner(m, (MEDIDAS.cadera[0], MEDIDAS.suelo), px, (x, suelo), (ANCHO, ALTO))
    return capa_volumen(m, ident, CUERPO, assets, **p), p, px


def toma(ident, duracion, capas):
    return dict(id=ident, duracion=duracion, capas=capas, cine=CINE)


def lejos(assets):
    dura, d, foco, y, hor = 5.0, 18.0, 1.7, 2.1, 0.42
    xp = 700
    figura, p, px = andante("caminante", assets, dura, d, foco, y, hor, xp, 0.2)
    metro = px * METRO
    # La cámara apenas la acompaña: ella avanza en el cuadro.
    va = 0.30
    figura["pistas"].append(pista("x", (0, p["x"]), (dura, p["x"] + (VEL - va) * dura * metro / ANCHO), curva="lineal"))
    x0 = 6.0
    ella = x0 + (xp - ANCHO / 2) / metro
    comun = dict(horizonte=hor, sol_azimut=50, sol_altura=21, alto=15.0, largo=85.0, llano=30, polvo=0.5, viento=-4.0, niebla=240, ondas=0.6, reflejo=0.35)
    cam = [pista("x", (0, x0), (dura, x0 + va * dura), curva="lineal"), pista("y", (0, y), (dura, y))]
    return toma("lejos", dura, [
        dunas("desierto", cam, x0, y, foco, **comun, figura="caminante", distancia=d, desde=d, huellas=CAMINATA.pisadas(ella, d, dura, 0.2, antes=60)),
        figura,
        dunas("arena-cerca", cam, x0, y, foco, **{**comun, "polvo": 0.6}, terreno=False, hasta=d),
    ])


def cortar(pistas_, nombres, cuando):
    """El viento se corta en `cuando`: la tela pierde la onda y cuelga."""
    for nombre, cae, tarda in nombres:
        pistas_.append(pista("onda", (0, 1.0), (cuando, 1.0), (cuando + 0.5 * tarda, 0.25), (cuando + tarda, 0.1), pieza=nombre))
        pistas_.append(pista("dobla", (0, 0), (cuando + 0.08, 0), (cuando + tarda, cae), pieza=nombre))


def paso(assets):
    dura, d, foco, y, hor = 7.0, 4.9, 1.6, 0.95, 0.50
    corte = 5.4
    extra = []
    cortar(extra, [("cola-venda-1", -95, 1.0), ("cola-venda-2", -85, 0.9), ("manto", -50, 1.1), ("manto-2", -42, 1.2), ("faldon-atras", -26, 0.9),
                   ("faldon-frente", 0, 0.8), ("pluma-1", -40, 0.8), ("pluma-2", -36, 0.8)], corte)
    figura, p, px = andante("constantina", assets, dura, d, foco, y, hor, 860, 0.55, extra=extra)
    comun = dict(horizonte=hor, sol_azimut=50, sol_altura=23, alto=15.0, largo=85.0, llano=26, viento=-3.2, niebla=230, ondas=0.7, reflejo=0.35)
    x0 = 40.0
    ella = x0 + (860 - ANCHO / 2) / (px * METRO)
    cam = [pista("x", (0, x0), (dura, x0 + VEL * dura), curva="lineal")]
    return toma("paso", dura, [
        dunas("desierto", cam, x0, y, foco, **comun, polvo=0.55, figura="constantina", distancia=d, desde=d, huellas=CAMINATA.pisadas(ella, d, dura, 0.55)),
        figura,
        dunas("arena-cerca", cam, x0, y, foco, **comun, polvo=0.5, terreno=False, hasta=d),
    ])


def cerca(assets):
    dura = 7.0
    vuelve = 3.6
    m = busto(dura, malla=True)
    m.volumen = dict(LUZ, luz_azimut=74, luz_altura=24, contorno=2.2)
    pistas = [
        # Respira; al volver el viento, la cabeza va hacia él, tarde y despacio.
        pista("mueve_y", *[(t / 2, round(3.5 * math.sin(2 * math.pi * t / 2 / 3.4), 2)) for t in range(round(dura * 2) + 1)], pieza="embozo"),
        pista("rotacion", (0, 3), (1.3, 5), (vuelve, 5.5), (vuelve + 0.35, 4), (vuelve + 1.2, -7), (dura, -8), pieza="cabeza"),
        # Y se vuelve hacia el viento, que llega de atrás: la cara pasa por la cámara.
        pista("giro", (0, 0), (vuelve + 0.25, 0), (vuelve + 1.0, -22), (vuelve + 1.8, -44), (dura, -50), pieza="cabeza"),
        pista("giro", (0, 0), (vuelve + 0.4, 0), (vuelve + 1.8, -8), (dura, -10), pieza="cuello"),
        pista("rotacion", (0, 1), (vuelve + 0.2, 1.5), (vuelve + 1.3, -2), (dura, -2), pieza="cuello"),
        pista("rotacion", (0, 0), (0.5, 9), (1.1, -6), (1.8, 3), (2.6, 0), (vuelve, 0), (vuelve + 0.4, -20), (vuelve + 0.9, -8), (vuelve + 1.5, -16), (dura, -12), pieza="arete"),
    ]
    for i in range(4):
        e = 0.07 * i
        pistas += [pista("dobla", (0, 62 - 6 * i), (0.35 + e, 58 - 6 * i), (1.2 + e, -10), (1.5 + e, 5), (1.9 + e, 0), (vuelve + e, 0), (vuelve + 0.3 + e, -34), (vuelve + 0.8 + e, -18), (vuelve + 1.6 + e, -30), (dura, -24), pieza=f"mechon-{i + 1}"),
                   pista("onda", (0, 1.2), (0.5, 0.9), (1.5, 0.05), (vuelve, 0.05), (vuelve + 0.4, 1.3), (dura, 1), pieza=f"mechon-{i + 1}")]
    for i, e in ((1, 0.0), (2, 0.14)):
        pistas += [pista("dobla", (0, -8), (0.4 + e, -16), (1.5 + e, -104), (1.9 + e, -92), (2.4 + e, -97), (vuelve + e, -97), (vuelve + 0.7 + e, -150), (vuelve + 1.5 + e, -126), (dura, -138), pieza=f"cola-venda-{i}"),
                   pista("onda", (0, 1), (0.4, 0.9), (1.7, 0.08), (vuelve, 0.05), (vuelve + 0.7, 0.8), (dura, 0.9), pieza=f"cola-venda-{i}")]
    m.pistas = pistas
    px = 0.60
    p = poner(m, (1700, 700), px, (1010, 392), (ANCHO, ALTO))
    p1 = poner(m, (1700, 700), px * 1.07, (1000, 396), (ANCHO, ALTO))  # un empujón de cámara apenas visible
    m.pistas += [pista(q, (0, p[q]), (dura, p1[q])) for q in ("escala", "x", "y")]
    figura = capa_volumen(m, "constantina-cerca", BUSTO, assets, **p)
    comun = dict(horizonte=0.66, sol_azimut=48, sol_altura=23, alto=15.0, largo=85.0, llano=26, niebla=230, ondas=0.6, reflejo=0.35)
    x0 = 52.0
    cam = [pista("x", (0, x0), (dura, x0 + 0.06))]
    return toma("cerca", dura, [
        dunas("desierto", cam, x0, 1.5, 2.4, **comun, polvo=0.35, viento=0.6, desde=3.0, desenfoque=11),
        figura,
        # El viento que vuelve, ya de izquierda a derecha, entra como velo de arena.
        humo("arena-que-vuelve", [pista("color", (0, "#f0b98400"), (vuelve - 0.1, "#f0b98400"), (vuelve + 0.6, "#f0b98458"), (dura, "#f0b98440"))], 0.5, "#f0b98440", "#a85a44",
             vida=3.0, ritmo=26.0, radio=0.10, crecimiento=3.0, ancho=3.4, viento=2.6, turbulencia=0.3, suavidad=1.0, opacidad=0.55, luz_azimut=60, semilla=4),
    ])


def guardia(assets):
    dura, d, foco, y, hor, x = alzar.DURACION, 5.6, 1.6, 0.95, 0.50, 900
    m = cuerpo(dura, malla=True, alzada=True)
    m.volumen = dict(LUZ, luz_azimut=80, luz_altura=26)
    m.pistas = alzar.pistas(dura, FPS)
    px = foco * ALTO / d / METRO
    p = poner(m, (MEDIDAS.cadera[0], MEDIDAS.suelo), px, (x, (hor + y / d * foco) * ALTO), (ANCHO, ALTO))
    figura = capa_volumen(m, "constantina-guardia", MUESTRAS / "escena" / "constantina-guardia.ora", assets, **p)
    comun = dict(horizonte=hor, sol_azimut=50, sol_altura=23, alto=15.0, largo=85.0, llano=26, viento=-3.2, niebla=230, ondas=0.7, reflejo=0.35)
    x0 = 46.0
    ella = x0 + (x - ANCHO / 2) / (px * METRO)
    cam = [pista("x", (0, x0), (dura, x0))]
    return toma("guardia", dura, [
        dunas("desierto", cam, x0, y, foco, **comun, polvo=0.55, figura="constantina-guardia", distancia=d, desde=d, huellas=CAMINATA.pisadas(ella, d, 0.0, 0.0)),
        figura,
        dunas("arena-cerca", cam, x0, y, foco, **comun, polvo=0.5, terreno=False, hasta=d),
    ])


def main():
    assets, tomas = [], []
    for f in (lejos, paso, cerca, guardia):
        tomas.append(f(assets))
    # El humo sale de abajo del cuadro.
    tomas[2]["capas"][2]["parametros"].update(x=-0.3, y=0.5)
    proyecto = dict(version=13, fps=FPS, resolucion=[ANCHO, ALTO], semilla=7, fondo="#3c1b2c", assets=assets,
                    escenas=[dict(id="desierto", nombre="Páramo carmesí", tomas=tomas)])
    (EJEMPLOS / "desierto.zoo.json").write_text(json.dumps(proyecto, indent=1, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(assets)} piezas")


if __name__ == "__main__":
    main()
