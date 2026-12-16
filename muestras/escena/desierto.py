"""María Constantina cruza el Páramo carmesí: tres tomas.

1. `lejos`: ella chica contra las dunas.
2. `paso`: de perfil, la cámara a su paso, contra el viento. Al final el viento se corta.
3. `cerca`: sin viento no «ve». El pelo le cae sobre la venda; el viento vuelve, del
   otro lado, y ella voltea hacia él.

La caminata sale de dónde pisa cada pie: el apoyo no se mueve en el mundo y las piernas
se resuelven hacia él, así que los pies no patinan.

    python muestras/escena/desierto.py
"""
import json
import math
import shutil

from actuar import bezier, pista
from azotea import SALIDA, caja_de, capa, capa_volumen, humo
from constantina import CADERA, METRO, RODILLA, SUELO, TOBILLO, busto, cuerpo

ANCHO, ALTO, FPS = 1920, 804, 24
CIELO = dict(arena="#d8674a", sombra="#3c1b2c", cielo="#7d9186", bruma="#e6c768", color_sol="#fff3b8", semilla=0)
LUZ = dict(sombra="#8a5f6c", color_luz="#ffefb4", tinta="#140b10", bandas=4, brillo=False, borde=False, contorno=1.6, acabado="pintado", pinceladas=0.5)
CINE = dict(resplandor=0.55, umbral=0.62, vineta=0.26, grano=0.028, contraste=0.2)

# --- Caminata ------------------------------------------------------------------------
PASO_S, VEL = 1.12, 0.78  # segundos por ciclo y metros por segundo: cansada, constante
ZANCADA = PASO_S * VEL * METRO
APOYO = 0.62
BOLA, TALON = (74, 44), (-28, 50)


def rotar(p, grados):
    s, c = math.sin(math.radians(grados)), math.cos(math.radians(grados))
    return p[0] * c - p[1] * s, p[0] * s + p[1] * c


def mezcla_suave(a, b, t):
    return a + (b - a) * bezier(0.42, 0.58, min(1, max(0, t)))


def pie(u):
    """Tobillo (respecto a la cadera en reposo) e inclinación del pie en la fase `u`."""
    plano = lambda u: (ZANCADA * (APOYO / 2 - u) - 14, TOBILLO[1])
    if u < APOYO:
        x, y = plano(u)
        if u < 0.09:  # entra con el talón
            g, eje = mezcla_suave(-17, 0, u / 0.09), TALON
        else:
            g, eje = mezcla_suave(0, 46, (u - 0.36) / (APOYO - 0.36)), BOLA
        r = rotar(eje, g)
        return x + eje[0] - r[0], y + eje[1] - r[1], g
    (x0, y0, g0), (x1, y1, g1) = pie(APOYO - 1e-6), pie(0)
    t = (u - APOYO) / (1 - APOYO)
    s = bezier(0.36, 0.6, t)
    alza = 62 * math.sin(math.pi * t ** 0.8)
    return x0 + (x1 - x0) * s, y0 + (y1 - y0) * s - alza, g0 + (g1 - g0) * bezier(0.2, 0.7, t)


def caminar(m, duracion, inicio=0.0):
    """Pistas de las dos piernas, la cadera, el torso y el brazo suelto, cuadro a cuadro."""
    l1, l2 = RODILLA[1] - CADERA[1], TOBILLO[1] - RODILLA[1]
    k = {}

    def pon(parametro, pieza, t, v):
        k.setdefault((parametro, pieza), []).append((t, round(v, 3)))
    for i in range(round(duracion * FPS) + 1):
        t = i / FPS
        fase = t / PASO_S + inicio
        # Más baja con los dos pies en el suelo; el peso cae un poco después del contacto.
        baja = 27 + 9 * math.cos(4 * math.pi * (fase - 0.07))
        pon("mueve_y", "cadera", t, baja)
        for lado, desfase, sube in (("cercana", 0.0, 0), ("lejana", 0.5, 13)):
            x, y, g = pie((fase + desfase) % 1)
            dx, dy = x, y - sube - CADERA[1] - baja
            d = min(math.hypot(dx, dy), l1 + l2 - 0.5)
            a = math.acos((l1 * l1 + d * d - l2 * l2) / (2 * l1 * d))
            b = math.acos((l1 * l1 + l2 * l2 - d * d) / (2 * l1 * l2))
            recto = math.atan2(dx, dy)  # de la vertical hacia el frente
            muslo = -math.degrees(recto + a)
            rodilla = 180 - math.degrees(b)
            pon("rotacion", f"muslo-{lado}", t, muslo)
            pon("rotacion", f"pantorrilla-{lado}", t, rodilla)
            pon("rotacion", f"pie-{lado}", t, g - muslo - rodilla)
        ida = math.sin(2 * math.pi * (fase - 0.02))
        doble = math.sin(4 * math.pi * fase + 0.6)
        pon("rotacion", "torso", t, 7.5 + 1.1 * doble)
        pon("rotacion", "cuello", t, -1.5 - 0.6 * doble)
        pon("rotacion", "cabeza", t, -2.5 - 0.9 * math.sin(4 * math.pi * fase + 0.1))
        pon("rotacion", "brazo-lejano", t, -8 + 19 * ida)
        pon("rotacion", "antebrazo-lejano", t, -20 - 9 * math.sin(2 * math.pi * (fase - 0.08)))
        pon("rotacion", "asta", t, 0.7 * math.sin(4 * math.pi * fase - 0.5))
        pon("rotacion", "cadena", t, 5 * math.sin(4 * math.pi * fase - 1.2) - 6)
    k[("rotacion", "hoja")] = k[("rotacion", "asta")]
    return [pista(p, *v, pieza=q, curva="lineal") for (p, q), v in k.items()]


def pisadas(x0, distancia, duracion, inicio=0.0, antes=40, foco_y=0.07):
    """Huellas en el mundo: las de la caminata y las que ya venía dejando."""
    salida = []
    for lado, desfase in ((-foco_y, 0.0), (foco_y, 0.5)):
        n0 = math.floor(inicio + desfase)
        for n in range(n0 - antes, n0 + math.ceil(duracion / PASO_S) + 2):
            t = (n - desfase - inicio) * PASO_S  # cuando ese pie toca
            if t > duracion:
                continue
            x = x0 + VEL * t + (ZANCADA * APOYO / 2 + 10) / METRO
            salida.append([round(x, 3), round(distancia + lado, 3), round(t + 0.14, 3)])
    return salida


# --- Tomas ---------------------------------------------------------------------------

def dunas(ident, pistas, x, y, foco, **d):
    return capa(ident, "dunas", pistas, dict(x=x, y=y, escala=foco), dunas={**CIELO, **d})


def poner(m, punto, px, en):
    """escala, x, y para que `punto` del dibujo caiga en el pixel `en` a `px` pixeles de
    pantalla por pixel del lienzo."""
    x0, y0, x1, y1 = caja_de(m)
    lado = max(x1 - x0, y1 - y0)
    return dict(escala=px * lado / min(ANCHO, ALTO),
                x=(en[0] - ANCHO / 2 - (punto[0] - (x0 + x1) / 2) * px) / ANCHO,
                y=(en[1] - ALTO / 2 - (punto[1] - (y0 + y1) / 2) * px) / ALTO)


def andante(ident, carpeta, assets, duracion, distancia, foco, camara_y, horizonte, x, inicio=0.0, luz=(80, 26), extra=(), viento=None):
    m = cuerpo(duracion)
    m.volumen = dict(LUZ, luz_azimut=luz[0], luz_altura=luz[1])
    m.pistas = caminar(m, duracion, inicio) + list(extra)
    px = foco * ALTO / distancia / METRO
    suelo = (horizonte + camara_y / distancia * foco) * ALTO
    p = poner(m, (CADERA[0], SUELO), px, (x, suelo))
    return capa_volumen(m, ident, carpeta, assets, **p), p, px


def toma(ident, duracion, capas):
    return dict(id=ident, duracion=duracion, capas=capas, cine=CINE)


def lejos(carpeta, assets):
    dura, d, foco, y, hor = 5.0, 18.0, 1.7, 2.1, 0.42
    xp = 700
    figura, p, px = andante("caminante", carpeta, assets, dura, d, foco, y, hor, xp, 0.2)
    metro = px * METRO
    # La cámara apenas la acompaña: ella avanza en el cuadro.
    va = 0.30
    figura["pistas"].append(pista("x", (0, p["x"]), (dura, p["x"] + (VEL - va) * dura * metro / ANCHO), curva="lineal"))
    x0 = 6.0
    ella = x0 + (xp - ANCHO / 2) / metro
    comun = dict(horizonte=hor, sol_azimut=50, sol_altura=21, alto=15.0, largo=85.0, llano=30, polvo=0.5, viento=-4.0, niebla=240, ondas=0.6, reflejo=0.35)
    cam = [pista("x", (0, x0), (dura, x0 + va * dura), curva="lineal"), pista("y", (0, y), (dura, y))]
    return toma("lejos", dura, [
        dunas("desierto", cam, x0, y, foco, **comun, figura="caminante", distancia=d, desde=d, huellas=pisadas(ella, d, dura, 0.2, antes=60)),
        figura,
        dunas("arena-cerca", cam, x0, y, foco, **{**comun, "polvo": 0.6}, terreno=False, hasta=d),
    ])


def cortar(pistas_, nombres, cuando):
    """El viento se corta en `cuando`: la tela pierde la onda y cuelga."""
    for nombre, cae, tarda in nombres:
        pistas_.append(pista("onda", (0, 1.0), (cuando, 1.0), (cuando + 0.5 * tarda, 0.25), (cuando + tarda, 0.1), pieza=nombre))
        pistas_.append(pista("dobla", (0, 0), (cuando + 0.08, 0), (cuando + tarda, cae), pieza=nombre))


def paso(carpeta, assets):
    dura, d, foco, y, hor = 7.0, 4.9, 1.6, 0.95, 0.50
    corte = 5.4
    extra = []
    cortar(extra, [("cola-venda-1", -95, 1.0), ("cola-venda-2", -85, 0.9), ("manto", -50, 1.1), ("manto-2", -42, 1.2), ("faldon-atras", -26, 0.9),
                   ("faldon-frente", 0, 0.8), ("pluma-1", -40, 0.8), ("pluma-2", -36, 0.8)], corte)
    figura, p, px = andante("constantina", carpeta, assets, dura, d, foco, y, hor, 860, 0.55, extra=extra)
    comun = dict(horizonte=hor, sol_azimut=50, sol_altura=23, alto=15.0, largo=85.0, llano=26, viento=-3.2, niebla=230, ondas=0.7, reflejo=0.35)
    x0 = 40.0
    ella = x0 + (860 - ANCHO / 2) / (px * METRO)
    cam = [pista("x", (0, x0), (dura, x0 + VEL * dura), curva="lineal")]
    return toma("paso", dura, [
        dunas("desierto", cam, x0, y, foco, **comun, polvo=0.55, figura="constantina", distancia=d, desde=d, huellas=pisadas(ella, d, dura, 0.55)),
        figura,
        dunas("arena-cerca", cam, x0, y, foco, **comun, polvo=0.5, terreno=False, hasta=d),
    ])


def cerca(carpeta, assets):
    dura = 7.0
    vuelve = 3.6
    m = busto(dura)
    m.volumen = dict(LUZ, luz_azimut=74, luz_altura=24, contorno=2.2)
    pistas = [
        # Respira; al volver el viento, la cabeza va hacia él, tarde y despacio.
        pista("mueve_y", *[(t / 2, round(3.5 * math.sin(2 * math.pi * t / 2 / 3.4), 2)) for t in range(round(dura * 2) + 1)], pieza="embozo"),
        pista("rotacion", (0, 3), (1.3, 5), (vuelve, 5.5), (vuelve + 0.35, 4), (vuelve + 1.2, -7), (dura, -8), pieza="cabeza"),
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
    p = poner(m, (1700, 700), px, (1010, 392))
    p1 = poner(m, (1700, 700), px * 1.07, (1000, 396))  # un empujón de cámara apenas visible
    m.pistas += [pista(q, (0, p[q]), (dura, p1[q])) for q in ("escala", "x", "y")]
    figura = capa_volumen(m, "constantina-cerca", carpeta, assets, **p)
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


def main():
    carpeta = SALIDA / "desierto.piezas"
    shutil.rmtree(carpeta, ignore_errors=True)
    carpeta.mkdir(parents=True)
    assets, tomas = [], []
    for f in (lejos, paso, cerca):
        tomas.append(f(carpeta, assets))
    # `lejos` y `paso` usan los mismos dibujos: se guardan una vez.
    unicos, cambia = {}, {}
    for a in assets:
        if a["hash"] in unicos:
            cambia[a["id"]] = unicos[a["hash"]]["id"]
            (SALIDA / a["ruta"]).unlink()
        else:
            unicos[a["hash"]] = a
    for t in tomas:
        for c in t["capas"]:
            for q in c.get("volumen", {}).get("piezas", []):
                q["fuente"] = cambia.get(q["fuente"], q["fuente"])
    # El humo sale de abajo del cuadro.
    tomas[2]["capas"][2]["parametros"].update(x=-0.3, y=0.5)
    proyecto = dict(version=8, fps=FPS, resolucion=[ANCHO, ALTO], semilla=7, fondo="#3c1b2c", assets=list(unicos.values()),
                    escenas=[dict(id="desierto", nombre="Páramo carmesí", tomas=tomas)])
    (SALIDA / "desierto.zoo.json").write_text(json.dumps(proyecto, indent=1, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(unicos)} piezas, {sum(q.stat().st_size for q in carpeta.iterdir()) / 1e6:.1f} MB")


if __name__ == "__main__":
    main()
