//! Efectos por cuadro sobre RGBA8 (RF-K-01 a 03), con el significado del objeto `finish` del
//! contrato de Proun (`contrato/`). Ningún efecto toca el alfa. El orden en que se aplican es
//! el de [`ORDEN`], que sigue el `x-orden` del contrato.
//!
//! Todo es entero o coma flotante IEEE sin atajos, y el ruido sale de la semilla y el número de
//! cuadro: el mismo cuadro da los mismos pixeles en nativo, en WASM y con cualquier número de
//! hilos.

use crate::color::Rgba;
use crate::raster::Imagen;
use crate::{Result, error};
use serde_json::{Map, Value};
use std::sync::atomic::{AtomicBool, Ordering};

/// Los efectos que ya están, en el orden en que se aplican.
pub const ORDEN: &[&str] = &[
    "brightness",
    "contrast",
    "saturation",
    "vignette",
    "grain",
    "shift",
    "halftone",
    "dither",
];

/// Los del contrato que todavía no están (K.3 y después). Pedirlos es un error, no se ignoran.
pub const PENDIENTES: &[&str] = &[
    "blur",
    "tilt_shift",
    "median",
    "kuwahara",
    "kernel",
    "edges",
    "stain",
    "overlay",
    "ascii",
];

/// El schema del contrato, para que un agente sepa qué puede pedir (RF-K-04).
pub const SCHEMA: &str = include_str!("../../../contrato/efectos.schema.json");

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Efectos {
    brillo: Option<f64>,
    contraste: Option<f64>,
    saturacion: Option<f64>,
    vinieta: f64,
    grano: f64,
    desfase: Option<Desfase>,
    semitono: Option<Semitono>,
    tramado: Option<Tramado>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Desfase {
    cantidad: f64,
    angulo: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Semitono {
    celda: f64,
    angulo: Option<f64>,
    cmyk: bool,
    forma: Forma,
    tinta: [u8; 3],
    papel: [u8; 3],
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Forma {
    Circulo,
    Cuadro,
    Rombo,
    Linea,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Tramado {
    niveles: u32,
    color: bool,
    bayer: bool,
}

impl Efectos {
    pub fn desde_json(texto: &str) -> Result<Efectos> {
        let valor: Value = serde_json::from_str(texto).map_err(|e| error!("los efectos no son JSON: {e}"))?;
        Efectos::leer(&valor)
    }

    /// Acepta y rechaza lo mismo que `efectos.schema.json` (RF-K-02).
    pub fn leer(valor: &Value) -> Result<Efectos> {
        let mapa = valor.as_object().ok_or_else(|| error!("los efectos van en un objeto"))?;
        let mut e = Efectos::default();
        for (clave, v) in mapa {
            match clave.as_str() {
                "brightness" => e.brillo = Some(numero(v, "brightness", 0.0, 10.0)?),
                "contrast" => e.contraste = Some(numero(v, "contrast", 0.0, 10.0)?),
                "saturation" => e.saturacion = Some(numero(v, "saturation", 0.0, 10.0)?),
                "vignette" => e.vinieta = numero(v, "vignette", 0.0, 1.0)?,
                "grain" => e.grano = numero(v, "grain", 0.0, 1.0)?,
                "shift" => e.desfase = leer_desfase(v)?,
                "halftone" => e.semitono = leer_semitono(v)?,
                "dither" => e.tramado = leer_tramado(v)?,
                k if PENDIENTES.contains(&k) => return Err(error!("«{k}» todavía no está en Zootropo")),
                k => return Err(error!("efecto desconocido «{k}»")),
            }
        }
        Ok(e)
    }

    /// Aplica los efectos sobre `img`. `semilla` y `cuadro` solo importan al grano.
    pub fn aplicar(&self, img: &mut Imagen, semilla: u32, cuadro: u32) {
        for nombre in ORDEN {
            match *nombre {
                "brightness" => {
                    if let Some(f) = self.brillo {
                        mapear(img, &tabla(|c| c * f));
                    }
                }
                "contrast" => {
                    if let Some(f) = self.contraste {
                        let media = media_luma(img);
                        mapear(img, &tabla(|c| media + (c - media) * f));
                    }
                }
                "saturation" => {
                    if let Some(f) = self.saturacion {
                        saturar(img, f);
                    }
                }
                "vignette" if self.vinieta > 0.0 => vinieta(img, self.vinieta),
                "grain" if self.grano > 0.0 => grano(img, self.grano, semilla, cuadro),
                "shift" => {
                    if let Some(d) = self.desfase {
                        desfasar(img, d);
                    }
                }
                "halftone" => {
                    if let Some(s) = self.semitono {
                        semitono(img, s);
                    }
                }
                "dither" => {
                    if let Some(t) = self.tramado {
                        tramar(img, t);
                    }
                }
                _ => {}
            }
        }
    }
}

// Lectura -------------------------------------------------------------------

fn numero(v: &Value, nombre: &str, min: f64, max: f64) -> Result<f64> {
    v.as_f64()
        .filter(|x| (min..=max).contains(x))
        .ok_or_else(|| error!("{nombre} debe estar entre {min} y {max}, llegó {v}"))
}

fn entero(v: &Value, nombre: &str, min: u64, max: u64) -> Result<u32> {
    v.as_u64()
        .filter(|x| (min..=max).contains(x))
        .map(|x| x as u32)
        .ok_or_else(|| error!("{nombre} debe ser un entero entre {min} y {max}, llegó {v}"))
}

/// El objeto de un efecto, revisado contra sus claves; `None` si está vacío (no se aplica).
fn objeto<'a>(v: &'a Value, nombre: &str, claves: &[&str]) -> Result<Option<&'a Map<String, Value>>> {
    let mapa = v
        .as_object()
        .ok_or_else(|| error!("{nombre} debe ser un número o un objeto, llegó {v}"))?;
    if let Some(k) = mapa.keys().find(|k| !claves.contains(&k.as_str())) {
        return Err(error!("clave desconocida en {nombre}: «{k}»"));
    }
    Ok((!mapa.is_empty()).then_some(mapa))
}

fn color(v: &Value, nombre: &str) -> Result<[u8; 3]> {
    let mal = || error!("{nombre} debe ser un color #RGB, #RRGGBB o [r, g, b], llegó {v}");
    if let Some(texto) = v.as_str() {
        let h = texto.strip_prefix('#').unwrap_or(texto);
        let largo = match h.len() {
            3 => h.chars().flat_map(|c| [c, c]).collect::<String>(),
            6 => h.to_string(),
            _ => return Err(mal()),
        };
        let c = Rgba::desde_hex(&format!("#{largo}")).map_err(|_| mal())?;
        let [r, g, b, _] = c.0;
        return Ok([r, g, b]);
    }
    let lista = v.as_array().filter(|l| l.len() == 3).ok_or_else(mal)?;
    let mut c = [0u8; 3];
    for (salida, canal) in c.iter_mut().zip(lista) {
        *salida = entero(canal, nombre, 0, 255).map_err(|_| mal())? as u8;
    }
    Ok(c)
}

fn leer_desfase(v: &Value) -> Result<Option<Desfase>> {
    let mut d = Desfase { cantidad: 0.004, angulo: 0.0 };
    if v.is_number() {
        d.cantidad = numero(v, "shift", 0.0, 0.05)?;
        return Ok((d.cantidad > 0.0).then_some(d));
    }
    let Some(m) = objeto(v, "shift", &["amount", "angle"])? else {
        return Ok(None);
    };
    if let Some(x) = m.get("amount") {
        d.cantidad = numero(x, "shift.amount", 0.0, 0.05)?;
    }
    if let Some(x) = m.get("angle") {
        d.angulo = numero(x, "shift.angle", -360.0, 360.0)?;
    }
    Ok(Some(d))
}

fn leer_semitono(v: &Value) -> Result<Option<Semitono>> {
    let mut s = Semitono {
        celda: 0.008,
        angulo: None,
        cmyk: false,
        forma: Forma::Circulo,
        tinta: [0x14, 0x12, 0x10],
        papel: [0xf2, 0xef, 0xe8],
    };
    if v.is_number() {
        s.celda = numero(v, "halftone", 0.002, 0.1)?;
        return Ok(Some(s));
    }
    let claves = ["cell", "angle", "mode", "shape", "ink", "paper"];
    let Some(m) = objeto(v, "halftone", &claves)? else {
        return Ok(None);
    };
    if let Some(x) = m.get("cell") {
        s.celda = numero(x, "halftone.cell", 0.002, 0.1)?;
    }
    if let Some(x) = m.get("angle") {
        s.angulo = Some(numero(x, "halftone.angle", -360.0, 360.0)?);
    }
    if let Some(x) = m.get("mode") {
        s.cmyk = match x.as_str() {
            Some("gray") => false,
            Some("cmyk") => true,
            _ => return Err(error!("halftone.mode debe ser gray o cmyk, llegó {x}")),
        };
    }
    if let Some(x) = m.get("shape") {
        s.forma = match x.as_str() {
            Some("circle") => Forma::Circulo,
            Some("square") => Forma::Cuadro,
            Some("diamond") => Forma::Rombo,
            Some("line") => Forma::Linea,
            _ => return Err(error!("halftone.shape debe ser circle, square, diamond o line, llegó {x}")),
        };
    }
    if s.cmyk && (m.contains_key("ink") || m.contains_key("paper")) {
        return Err(error!("halftone en cmyk imprime con sus cuatro tintas: sin ink ni paper"));
    }
    if let Some(x) = m.get("ink") {
        s.tinta = color(x, "halftone.ink")?;
    }
    if let Some(x) = m.get("paper") {
        s.papel = color(x, "halftone.paper")?;
    }
    Ok(Some(s))
}

fn leer_tramado(v: &Value) -> Result<Option<Tramado>> {
    let mut t = Tramado { niveles: 2, color: false, bayer: false };
    if v.is_number() {
        t.niveles = entero(v, "dither", 2, 16)?;
        return Ok(Some(t));
    }
    let Some(m) = objeto(v, "dither", &["levels", "color", "mode"])? else {
        return Ok(None);
    };
    if let Some(x) = m.get("color") {
        t.color = x
            .as_bool()
            .ok_or_else(|| error!("dither.color debe ser true o false, llegó {x}"))?;
    }
    if let Some(x) = m.get("levels") {
        t.niveles = entero(x, "dither.levels", 2, if t.color { 6 } else { 16 })?;
    }
    if let Some(x) = m.get("mode") {
        t.bayer = match x.as_str() {
            Some("floyd") => false,
            Some("bayer") => true,
            _ => return Err(error!("dither.mode debe ser floyd o bayer, llegó {x}")),
        };
    }
    Ok(Some(t))
}

// Efectos -------------------------------------------------------------------

static UN_HILO: AtomicBool = AtomicBool::new(false);

/// Para quien ya reparte cuadros entre hilos (`zootropo filtrar` sobre un video): desde aquí,
/// cada efecto corre en el hilo que lo llama.
pub fn un_hilo_por_cuadro() {
    UN_HILO.store(true, Ordering::Relaxed);
}

/// Parte `datos` en bandas de filas completas y corre `f(primera_fila, banda)` con un hilo por
/// banda (RNF-K-02). En WASM no hay hilos y va de corrido; el resultado es el mismo, porque
/// ningún pixel depende de dónde quedó el corte.
fn por_filas<T: Send>(datos: &mut [T], ancho: usize, f: impl Fn(usize, &mut [T]) + Sync) {
    let hilos = if cfg!(target_family = "wasm") || UN_HILO.load(Ordering::Relaxed) {
        1
    } else {
        std::thread::available_parallelism().map_or(1, |n| n.get().min(8))
    };
    if hilos == 1 {
        return f(0, datos);
    }
    let filas = (datos.len() / ancho).div_ceil(hilos).max(1);
    std::thread::scope(|s| {
        for (i, banda) in datos.chunks_mut(filas * ancho).enumerate() {
            let f = &f;
            s.spawn(move || f(i * filas, banda));
        }
    });
}

fn a_byte(x: f64) -> u8 {
    x.round().clamp(0.0, 255.0) as u8
}

/// Luminancia ITU-R 601 en punto fijo (la misma de Pillow).
fn luma(p: [u8; 4]) -> u8 {
    ((p[0] as u32 * 19595 + p[1] as u32 * 38470 + p[2] as u32 * 7471 + 0x8000) >> 16) as u8
}

fn tabla(f: impl Fn(f64) -> f64) -> [u8; 256] {
    std::array::from_fn(|c| a_byte(f(c as f64)))
}

fn mapear(img: &mut Imagen, t: &[u8; 256]) {
    for p in &mut img.pixeles {
        for c in &mut p[..3] {
            *c = t[*c as usize];
        }
    }
}

fn media_luma(img: &Imagen) -> f64 {
    let suma: u64 = img.pixeles.iter().map(|&p| luma(p) as u64).sum();
    (suma as f64 / img.pixeles.len().max(1) as f64).round()
}

fn saturar(img: &mut Imagen, f: f64) {
    let f = (f * 4096.0).round() as i32;
    let ancho = img.ancho as usize;
    por_filas(&mut img.pixeles, ancho, |_, banda| {
        for p in banda {
            let l = luma(*p) as i32;
            for c in &mut p[..3] {
                *c = ((l * 4096 + (*c as i32 - l) * f + 2048) >> 12).clamp(0, 255) as u8;
            }
        }
    });
}

/// El degradado radial de Pillow (256 × 256, √2 por la distancia al centro) estirado al
/// cuadro: 0 en el centro, 255 en las esquinas.
fn vinieta(img: &mut Imagen, fuerza: f64) {
    let (ancho, alto) = (img.ancho as usize, img.alto as usize);
    let centrado = |i: usize, n: usize| (i as f64 + 0.5) / n as f64 * 256.0 - 128.0;
    let x2: Vec<f64> = (0..ancho).map(|x| centrado(x, ancho).powi(2)).collect();
    por_filas(&mut img.pixeles, ancho, |y0, banda| {
        for (y, fila) in (y0..).zip(banda.chunks_exact_mut(ancho)) {
            let y2 = centrado(y, alto).powi(2);
            for (p, x2) in fila.iter_mut().zip(&x2) {
                let mascara = (((x2 + y2) * 2.0).sqrt().min(255.0) * fuerza + 0.5) as u32;
                let queda = 255 - mascara;
                for c in &mut p[..3] {
                    *c = ((*c as u32 * queda + 127) / 255) as u8;
                }
            }
        }
    });
}

/// SplitMix64: 8 bytes de ruido por llamada, sin estado que repartir entre hilos.
fn revolver(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Ruido monocromo alrededor del gris medio, fundido en modo overlay con opacidad `fuerza`
/// (como el `grain` de Proun).
fn grano(img: &mut Imagen, fuerza: f64, semilla: u32, cuadro: u32) {
    let apertura = 0.15 + 0.85 * fuerza;
    let mut salida = vec![0u8; 256 * 256];
    for (ruido, fila) in salida.chunks_exact_mut(256).enumerate() {
        let arriba = a_byte(128.0 + (ruido as f64 - 128.0) * apertura) as f64;
        for (base, v) in fila.iter_mut().enumerate() {
            let base = base as f64;
            let mezcla = if base < 128.0 {
                2.0 * base * arriba / 255.0
            } else {
                255.0 - 2.0 * (255.0 - base) * (255.0 - arriba) / 255.0
            };
            *v = a_byte(base + (mezcla - base) * fuerza);
        }
    }
    let origen = revolver((semilla as u64) << 32 | cuadro as u64);
    for (i, bloque) in img.pixeles.chunks_mut(8).enumerate() {
        let ruido = revolver(origen.wrapping_add(i as u64)).to_le_bytes();
        for (p, n) in bloque.iter_mut().zip(ruido) {
            let fila = &salida[n as usize * 256..][..256];
            for c in &mut p[..3] {
                *c = fila[*c as usize];
            }
        }
    }
}

/// El rojo se mueve hacia el ángulo y el azul al revés. No da la vuelta: la franja que
/// queda sin cubrir conserva su canal.
fn desfasar(img: &mut Imagen, d: Desfase) {
    let paso = d.cantidad * img.ancho.max(img.alto) as f64;
    let radianes = d.angulo.to_radians();
    let dx = (libm::cos(radianes) * paso).round() as i64;
    let dy = (libm::sin(radianes) * paso).round() as i64;
    if dx == 0 && dy == 0 {
        return;
    }
    let original = img.pixeles.clone();
    let (ancho, alto) = (img.ancho as i64, img.alto as i64);
    por_filas(&mut img.pixeles, ancho as usize, |y0, banda| {
        for (y, fila) in (y0 as i64..).zip(banda.chunks_exact_mut(ancho as usize)) {
            for (canal, signo) in [(0, 1), (2, -1)] {
                let oy = y - dy * signo;
                if !(0..alto).contains(&oy) {
                    continue;
                }
                let origen = &original[(oy * ancho) as usize..][..ancho as usize];
                let corre = dx * signo;
                for x in corre.clamp(0, ancho)..(ancho + corre).clamp(0, ancho) {
                    fila[x as usize][canal] = origen[(x - corre) as usize][canal];
                }
            }
        }
    });
}

/// Promedio en una ventana de lado `2 r + 1`, repitiendo la orilla.
fn caja(plano: &[u8], ancho: usize, r: usize) -> Vec<u8> {
    let alto = plano.len() / ancho;
    let n = 2 * r + 1;
    // El promedio redondeado de cada suma posible: en tabla, para no dividir en cada pixel.
    let media: Vec<u8> = (0..=255 * n).map(|suma| ((suma + n / 2) / n) as u8).collect();
    let dentro = |i: isize, largo: usize| i.clamp(0, largo as isize - 1) as usize;
    let mut horizontal = vec![0u8; plano.len()];
    por_filas(&mut horizontal, ancho, |y0, banda| {
        for (fila, salida) in plano[y0 * ancho..].chunks_exact(ancho).zip(banda.chunks_exact_mut(ancho)) {
            let mut suma: usize = (-(r as isize)..=r as isize).map(|i| fila[dentro(i, ancho)] as usize).sum();
            for (x, v) in salida.iter_mut().enumerate() {
                *v = media[suma];
                suma += fila[dentro(x as isize + r as isize + 1, ancho)] as usize;
                suma -= fila[dentro(x as isize - r as isize, ancho)] as usize;
            }
        }
    });
    let mut salida = vec![0u8; plano.len()];
    por_filas(&mut salida, ancho, |y0, banda| {
        let mut sumas = vec![0u32; ancho];
        for i in -(r as isize)..=r as isize {
            let y = dentro(y0 as isize + i, alto);
            for (s, v) in sumas.iter_mut().zip(&horizontal[y * ancho..][..ancho]) {
                *s += *v as u32;
            }
        }
        for (y, fila) in (y0..).zip(banda.chunks_exact_mut(ancho)) {
            let entra = &horizontal[dentro(y as isize + r as isize + 1, alto) * ancho..][..ancho];
            let sale = &horizontal[dentro(y as isize - r as isize, alto) * ancho..][..ancho];
            for (((v, s), e), q) in fila.iter_mut().zip(&mut sumas).zip(entra).zip(sale) {
                *v = media[*s as usize];
                *s = *s + *e as u32 - *q as u32;
            }
        }
    });
    salida
}

/// Una celda de la trama: cada pixel lleva la tinta a partir de la cual se pinta, ordenados
/// por su distancia al centro, así el área tintada es proporcional a la tinta.
fn umbrales(celda: usize, forma: Forma) -> Vec<u8> {
    let distancia = |i: usize| {
        let dx = ((i % celda) as f64 + 0.5) / celda as f64 * 2.0 - 1.0;
        let dy = ((i / celda) as f64 + 0.5) / celda as f64 * 2.0 - 1.0;
        match forma {
            Forma::Circulo => (dx * dx + dy * dy).sqrt(),
            Forma::Cuadro => dx.abs().max(dy.abs()),
            Forma::Rombo => dx.abs() + dy.abs(),
            Forma::Linea => dy.abs(),
        }
    };
    let mut lugares: Vec<usize> = (0..celda * celda).collect();
    lugares.sort_by(|&a, &b| distancia(a).total_cmp(&distancia(b)).then(a.cmp(&b)));
    let mut valores = vec![0u8; celda * celda];
    for (puesto, &indice) in lugares.iter().enumerate() {
        valores[indice] = (puesto * 255 / lugares.len()) as u8;
    }
    valores
}

/// La plancha de una tinta: `true` donde cae punto. La trama gira alrededor del centro.
fn plancha(tinta: &[u8], ancho: usize, celda: usize, umbral: &[u8], grados: f64) -> Vec<bool> {
    let alto = tinta.len() / ancho;
    // Promediar la tinta alrededor (radio de media celda) da puntos redondos donde hay detalle fino.
    let suave = caja(tinta, ancho, (celda / 2).max(1));
    let radianes = grados.to_radians();
    let (seno, coseno) = (libm::sin(radianes), libm::cos(radianes));
    // El resto de cada coordenada girada, en tabla: dividir por pixel es lo caro.
    let lejos = (ancho + alto) as i64;
    let resto: Vec<usize> = (-lejos..=lejos).map(|u| u.rem_euclid(celda as i64) as usize).collect();
    let casilla = |a: f64| {
        let t = a as i64;
        resto[(t - i64::from(a < t as f64) + lejos) as usize]
    };
    let columnas: Vec<(f64, f64)> = (0..ancho)
        .map(|x| x as f64 + 0.5 - ancho as f64 / 2.0)
        .map(|x| (x * coseno, x * seno))
        .collect();
    let mut puntos = vec![false; tinta.len()];
    por_filas(&mut puntos, ancho, |y0, banda| {
        for (y, fila) in (y0..).zip(banda.chunks_exact_mut(ancho)) {
            let dy = y as f64 + 0.5 - alto as f64 / 2.0;
            let (ys, yc) = (dy * seno, dy * coseno);
            for ((punto, &(xc, xs)), &s) in fila.iter_mut().zip(&columnas).zip(&suave[y * ancho..][..ancho]) {
                *punto = s > umbral[casilla(xs + yc) * celda + casilla(xc - ys)];
            }
        }
    });
    puntos
}

/// Un valor por pixel, en paralelo.
fn plano(img: &Imagen, f: impl Fn([u8; 4]) -> u8 + Sync) -> Vec<u8> {
    let ancho = img.ancho as usize;
    let mut salida = vec![0u8; img.pixeles.len()];
    por_filas(&mut salida, ancho, |y0, banda| {
        for (v, &p) in banda.iter_mut().zip(&img.pixeles[y0 * ancho..]) {
            *v = f(p);
        }
    });
    salida
}

fn semitono(img: &mut Imagen, s: Semitono) {
    let ancho = img.ancho as usize;
    let celda = ((s.celda * img.ancho.max(img.alto) as f64).round() as usize).max(3);
    let umbral = umbrales(celda, s.forma);
    if !s.cmyk {
        let tinta = plano(img, |p| 255 - luma(p));
        let puntos = plancha(&tinta, ancho, celda, &umbral, s.angulo.unwrap_or(45.0));
        por_filas(&mut img.pixeles, ancho, |y0, banda| {
            for (p, &punto) in banda.iter_mut().zip(&puntos[y0 * ancho..]) {
                p[..3].copy_from_slice(if punto { &s.tinta } else { &s.papel });
            }
        });
        return;
    }
    let giro = s.angulo.unwrap_or(0.0);
    // Cuánto de `parte` hay en `total`, de 0 a 255, para cada par posible.
    let razon: Vec<u8> = (0..256u32 * 256)
        .map(|i| ((i % 256) * 255).checked_div(i / 256).unwrap_or(0).min(255) as u8)
        .collect();
    // c, m, y, k, cada una con su ángulo de trama y en su hilo.
    let mut planchas: [Vec<bool>; 4] = Default::default();
    por_filas(&mut planchas, 1, |n0, banda| {
        for (n, salida) in (n0..).zip(banda) {
            let tinta = plano(img, |p| {
                let brillo = p[0].max(p[1]).max(p[2]);
                match n {
                    3 => 255 - brillo,
                    _ => razon[brillo as usize * 256 + (brillo - p[n]) as usize],
                }
            });
            *salida = plancha(&tinta, ancho, celda, &umbral, [15.0, 75.0, 0.0, 45.0][n] + giro);
        }
    });
    let [cian, magenta, amarillo, negro] = &planchas;
    por_filas(&mut img.pixeles, ancho, |y0, banda| {
        let desde = y0 * ancho;
        let tintas = cian[desde..].iter().zip(&magenta[desde..]).zip(&amarillo[desde..]);
        for (p, (((&c, &m), &y), &k)) in banda.iter_mut().zip(tintas.zip(&negro[desde..])) {
            for (canal, punto) in p[..3].iter_mut().zip([c, m, y]) {
                *canal = if punto || k { 0 } else { 255 };
            }
        }
    });
}

/// El rango de la matriz de Bayer de 8 × 8 en (x, y), de 0 a 63.
fn bayer(x: usize, y: usize) -> u32 {
    let mut rango = 0;
    for bit in 0..3 {
        let (bx, by) = ((x >> bit) & 1, (y >> bit) & 1);
        // Cada nivel de la matriz de 2 × 2 [[0, 2], [3, 1]], del detalle fino al grueso.
        rango = rango * 4 + [0, 2, 3, 1][by * 2 + bx];
    }
    rango
}

fn tramar(img: &mut Imagen, t: Tramado) {
    let ancho = img.ancho as usize;
    let escala = 255.0 / (t.niveles - 1) as f64;
    let canales = if t.color { 3 } else { 1 };
    // Lo que se trama: cada canal o, en gris, la luminancia.
    let valor = |p: [u8; 4], c: usize| if t.color { p[c] } else { luma(p) };
    if t.bayer {
        // El nivel de cada (lugar en la matriz, valor), en tabla.
        let niveles: Vec<[u8; 256]> = (0..64)
            .map(|i| {
                let umbral = (bayer(i % 8, i / 8) as f64 + 0.5) / 64.0;
                tabla(|c| (c / escala + umbral).floor() * escala)
            })
            .collect();
        por_filas(&mut img.pixeles, ancho, |y0, banda| {
            for (y, fila) in (y0..).zip(banda.chunks_exact_mut(ancho)) {
                for (x, p) in fila.iter_mut().enumerate() {
                    let nivel = &niveles[y % 8 * 8 + x % 8];
                    let antes = *p;
                    for c in 0..canales {
                        p[c] = nivel[valor(antes, c) as usize];
                    }
                    if !t.color {
                        p[1] = p[0];
                        p[2] = p[0];
                    }
                }
            }
        });
        return;
    }
    // Floyd-Steinberg no se parte en filas, pero cada canal va por su lado.
    let nivel: Vec<u8> = (0..=255 * 16).map(|v| a_byte((v as f64 / 16.0 / escala).round() * escala)).collect();
    let mut planos = vec![Vec::new(); canales];
    por_filas(&mut planos, 1, |c0, banda| {
        for (c, salida) in (c0..).zip(banda) {
            *salida = plano(img, |p| valor(p, c));
            difundir(salida, ancho, &nivel);
        }
    });
    por_filas(&mut img.pixeles, ancho, |y0, banda| {
        for (p, i) in banda.iter_mut().zip(y0 * ancho..) {
            for c in 0..3 {
                p[c] = planos[c.min(canales - 1)][i];
            }
        }
    });
}

/// Difusión de error de Floyd-Steinberg sobre un canal, con el error en dieciseisavos.
fn difundir(plano: &mut [u8], ancho: usize, nivel: &[u8]) {
    // `actual` y `siguiente` empiezan una columna antes de la imagen. Lo que va al pixel de la
    // derecha y a los de abajo que aún reciben más viaja en variables, sin pasar por memoria.
    let (mut actual, mut siguiente) = (vec![0i32; ancho + 2], vec![0i32; ancho + 2]);
    for fila in plano.chunks_exact_mut(ancho) {
        let (mut derecha, mut aqui, mut despues) = (0, 0, 0);
        for ((p, llega), sale) in fila.iter_mut().zip(&actual[1..]).zip(&mut siguiente) {
            let v = (*p as i32 * 16 + llega + derecha).clamp(0, 255 * 16);
            *p = nivel[v as usize];
            let error = v - *p as i32 * 16;
            derecha = error * 7 / 16;
            *sale = aqui + error * 3 / 16;
            aqui = despues + error * 5 / 16;
            despues = error / 16;
        }
        siguiente[ancho] = aqui;
        siguiente[ancho + 1] = despues;
        std::mem::swap(&mut actual, &mut siguiente);
    }
}
