"""Del dibujo al proyecto: capas de un `Motivo` a un `.ora` (como de Krita), capas del
`.zoo.json` y la cámara que el núcleo aplica, para poner cosas donde caen en pantalla.

Los `.ora` van en `muestras/` y los proyectos en `ejemplos/`; las rutas de los assets
son relativas al proyecto.
"""
import hashlib
import io
import json
import math
import os
import subprocess
import zipfile
from pathlib import Path

from PIL import Image

from taller.actuacion import pista, valor
from taller.lienzo import SS

RAIZ = Path(__file__).resolve().parent.parent
MUESTRAS = RAIZ / "muestras"
EJEMPLOS = RAIZ / "ejemplos"
ZOOTROPO = RAIZ / "target" / "release" / "zootropo.exe"


def recortar(m):
    """(nombre, [x, y], PNG) de cada capa, de abajo a arriba y al tamaño del lienzo."""
    salida = []
    for nombre, c in m.capas:
        im = c.im.resize((c.ancho, c.alto), Image.LANCZOS)
        caja = im.getbbox()
        if m.piezas.get(nombre.replace(" ", "-"), {}).get("completa"):
            im, caja = im.convert("RGB"), (0, 0, m.ancho, m.alto)
        buf = io.BytesIO()
        im.crop(caja).save(buf, "PNG", optimize=True)
        salida.append((nombre, [caja[0] + c.x0, caja[1] + c.y0], buf.getvalue()))
    return salida


def escribir_ora(ora, m, capas):
    """`capas`: las de `recortar`. En el archivo van de arriba a abajo, como en Krita."""
    xml = [f'<?xml version="1.0" encoding="UTF-8"?>\n<image version="0.0.3" w="{m.ancho}" h="{m.alto}">\n <stack>']
    archivos = []
    for i, (nombre, (x, y), png) in enumerate(reversed(capas)):
        archivos.append((f"data/{i:02}.png", png))
        xml.append(f'  <layer name="{nombre}" src="data/{i:02}.png" x="{x}" y="{y}" visibility="visible"/>')
    fecha = (2026, 12, 15, 0, 0, 0)  # fija: el mismo dibujo da el mismo archivo
    with zipfile.ZipFile(ora, "w") as z:
        z.writestr(zipfile.ZipInfo("mimetype", fecha), "image/openraster")
        for n, datos in [("stack.xml", "\n".join(xml + [" </stack>\n</image>\n"]).encode())] + archivos:
            z.writestr(zipfile.ZipInfo(n, fecha), datos, zipfile.ZIP_DEFLATED)


def escribir(nombre, m):
    """`muestras/<nombre>.ora` y `ejemplos/<nombre>.zoo.json`, armado con `zootropo importar`."""
    ora = MUESTRAS / f"{nombre}.ora"
    escribir_ora(ora, m, recortar(m))
    ruta = EJEMPLOS / f"{nombre}.zoo.json"
    EJEMPLOS.mkdir(parents=True, exist_ok=True)
    ruta.unlink(missing_ok=True)
    subprocess.run([str(ZOOTROPO), "importar", str(ora), "-o", str(ruta), "--duracion", str(m.duracion)], check=True, stdout=subprocess.DEVNULL)
    p = json.loads(ruta.read_text(encoding="utf-8"))
    p["fondo"] = m.fondo
    capa = p["escenas"][0]["tomas"][0]["capas"][0]
    capa["parametros"]["escala"] = m.escala
    capa["volumen"].update(m.volumen)
    if m.pistas:
        capa["pistas"] = m.pistas
    usadas = set()
    for q in capa["volumen"]["piezas"]:
        if not q.get("detalle"):
            ajustes = m.piezas[q["id"]]
            assert "malla" not in ajustes, "una malla va por `capa_volumen`"
            usadas.add(q["id"])
            # El padre es el que se dijo, o ninguno: la profundidad a mano manda.
            q.pop("padre", None)
            q.update(ajustes)
    assert usadas == set(m.piezas), set(m.piezas) - usadas
    ruta.write_text(json.dumps(p, indent=2, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")
    print(f"{nombre}: {len(m.capas)} capas")


def malla_asset(ident, corto, malla, ora, assets):
    """Escribe la `malla` de una pieza (el dict de `cabeza3d.asset`) junto al `.ora`, como
    `<ora>-<pieza>.malla.json`, y devuelve el id de su asset."""
    datos = json.dumps(malla, separators=(",", ":")).encode()
    archivo = ora.with_name(f"{ora.stem}-{corto}.malla.json")
    ruta = Path(os.path.relpath(archivo, EJEMPLOS)).as_posix()
    suma = "sha256:" + hashlib.sha256(datos).hexdigest()
    ya = next((a for a in assets if a["ruta"] == ruta), None)
    if ya:
        assert ya["hash"] == suma, f"{ident}: la malla de «{corto}» no es la que ya está en {ruta}"
        return ya["id"]
    archivo.write_bytes(datos)
    assets.append(dict(id=f"{ident}-{corto}-malla", ruta=ruta, hash=suma))
    return assets[-1]["id"]


def capa_volumen(m, ident, ora, assets, **parametros):
    """Guarda el dibujo de un motivo en `ora` y devuelve su capa `volumen`. Si otra toma ya
    lo guardó, usa sus assets: tiene que ser el mismo dibujo. Una pieza con `malla` (ver
    `malla_asset`) la guarda también."""
    piezas, solida = [], None
    m.caja = caja_de(m)
    ruta = Path(os.path.relpath(ora, EJEMPLOS)).as_posix()
    ya = {a["capa"]: a for a in assets if a["ruta"] == ruta}
    capas = recortar(m)
    if not ya:
        escribir_ora(ora, m, capas)
    for nombre, origen, png in capas:
        detalle = nombre.startswith("detalle ")
        en_ora = nombre.replace(" ", "-")  # el id que le da `ora::ids`
        corto = en_ora.removeprefix("detalle-") if detalle else en_ora
        suma = "sha256:" + hashlib.sha256(png).hexdigest()
        if ya:
            asset = ya[en_ora]
            assert asset["hash"] == suma, f"{ident}: «{nombre}» no es el dibujo que ya está en {ruta}"
        else:
            asset = dict(id=f"{ident}-{corto}", ruta=ruta, capa=en_ora, hash=suma)
            assets.append(asset)
        q = dict(id=corto, fuente=asset["id"], origen=origen, **m.piezas.get(corto, {}))
        if "malla" in q:
            q["malla"] = malla_asset(ident, corto, q["malla"], ora, assets)
        if detalle:
            q.update(detalle=True, padre=solida)
        else:
            solida = corto
        piezas.append(q)
    return capa(ident, "volumen", m.pistas, {"escala": m.escala, "colores_originales": True, **parametros}, volumen={**dict(grosor=1.0, brillo=True, borde=True), **m.volumen, "piezas": piezas})


def capa(ident, tipo, pistas, parametros, **bloque_):
    base = dict(muestras=1024, terminos=1024, avance=1.0, grosor=4.0, color="#f2ead8", epiciclos=False, color_epiciclos="#8f88b880")
    return dict(id=ident, tipo=tipo, parametros={**base, **parametros}, **bloque_, pistas=pistas)


def caja_de(m, y_tope=None):
    """Caja de las piezas de un motivo en su lienzo."""
    cajas = [[v + SS * o for v, o in zip(c.im.getbbox(), (c.x0, c.y0) * 2)] for n, c in m.capas if not n.startswith("detalle ")]
    x0, y0, x1, y1 = (f(q[k] for q in cajas) / SS for k, f in enumerate((min, min, max, max)))
    return x0, y0, x1, min(y1, y_tope or y1)


def seguir(m, punto, z, centro_z, duracion, x=0.0, y=None, grupo=None, cada=0.5):
    """Pistas x, y de algo pegado al `punto` de un motivo que gira y crece (la misma
    cuenta que la cámara del núcleo). `grupo`: la pieza que lo lleva, si se mueve."""
    x0, y0, x1, y1 = m.caja
    lado = max(x1 - x0, y1 - y0)
    xs, ys = [], []
    for k in range(round(duracion / cada) + 1):
        t = k * cada
        v = lambda p, pieza=None: valor(m.pistas, p, t, pieza)
        px, py, pz = punto[0], punto[1], z
        if grupo:
            cx, cy = m.piezas[grupo]["pivote"]
            i = math.radians(v("inclinacion", grupo))
            py, pz = cy + (py - cy) * math.cos(i), z + (py - cy) * math.sin(i)
            px, py = px + v("mueve_x", grupo), py + v("mueve_y", grupo)
        g, e = math.radians(v("giro")), v("escala") * 1080 / lado
        sx = ((px - (x0 + x1) / 2) * math.cos(g) + (pz - centro_z) * math.sin(g)) * e
        xs.append((t, round(x + sx / 1920, 5)))
        ys.append((t, round((v("y") if y is None else y) + (py - (y0 + y1) / 2) * e / 1080, 5)))
    return [pista("x", *xs, curva="lineal"), pista("y", *ys, curva="lineal")]


def poner(m, punto, px, en, cuadro):
    """escala, x, y para que `punto` del dibujo caiga en el pixel `en` de un `cuadro`
    (ancho, alto) a `px` pixeles de pantalla por pixel del lienzo."""
    ancho, alto = cuadro
    x0, y0, x1, y1 = caja_de(m)
    lado = max(x1 - x0, y1 - y0)
    return dict(escala=px * lado / min(ancho, alto),
                x=(en[0] - ancho / 2 - (punto[0] - (x0 + x1) / 2) * px) / ancho,
                y=(en[1] - alto / 2 - (punto[1] - (y0 + y1) / 2) * px) / alto)


def humo(ident, pistas, escala, color, sombra, **h):
    base = dict(ritmo=7.0, vida=6.0, radio=0.04, crecimiento=4.0, ancho=0.02, viento=0.2, turbulencia=0.12, suavidad=0.35, opacidad=0.9, cadencia=12,
                luz_azimut=-60, luz_altura=-10, sombra=sombra, semilla=0)
    return capa(ident, "humo", pistas, dict(escala=escala, color=color), humo={**base, **h})
