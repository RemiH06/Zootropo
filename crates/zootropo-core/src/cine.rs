//! Acabado de cámara de una toma: lo que la lente y la película le hacen a la luz, sobre
//! el cuadro ya compuesto, y luego lo de imprenta (`efectos`). Sin él los pixeles no cambian.

use crate::capas::es_cero;
use crate::color::saturacion;
use crate::efectos::Efectos;
use crate::hilos;
use crate::raster::Imagen;
use crate::ruido::ruido;
use crate::volumen::acabado::{difuminar, escalon};
use crate::{Result, error};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ParametrosCine {
    /// Cuánta luz de lo muy claro se derrama, y desde qué claridad (0 a 1).
    pub resplandor: f64,
    pub umbral: f64,
    /// Con más de 0, solo brilla lo que tiene al menos esta saturación (0 a 1), y `umbral`
    /// mide su canal más claro. El halo tiñe en vez de sumar luz: en una página en blanco y
    /// negro se ve también sobre el papel, y el papel no brilla.
    #[serde(skip_serializing_if = "es_cero")]
    pub color: f64,
    /// Cuánto se oscurecen las esquinas.
    pub vineta: f64,
    pub grano: f64,
    pub contraste: f64,
    /// Después de la cámara, el objeto `finish` del contrato de Proun, el mismo de
    /// `zootropo filtrar`: `halftone` (semitono), `dither` (tramado), `shift` y los demás de
    /// `efectos::ORDEN`. Para una página de manga, la cámara en cero y un semitono gris.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub efectos: Option<serde_json::Value>,
}

impl Default for ParametrosCine {
    fn default() -> Self {
        ParametrosCine {
            resplandor: 0.5,
            umbral: 0.7,
            color: 0.0,
            vineta: 0.35,
            grano: 0.03,
            contraste: 0.2,
            efectos: None,
        }
    }
}

impl ParametrosCine {
    pub fn validar(&self) -> Result<()> {
        for (nombre, v, tope) in [
            ("resplandor", self.resplandor, 4.0),
            ("umbral", self.umbral, 0.99),
            ("color", self.color, 1.0),
            ("vineta", self.vineta, 1.0),
            ("grano", self.grano, 1.0),
            ("contraste", self.contraste, 1.0),
        ] {
            if !(0.0..=tope).contains(&v) {
                return Err(error!("cine: {nombre} = {v} fuera de 0 a {tope}"));
            }
        }
        if let Some(v) = &self.efectos {
            Efectos::leer(v).map_err(|e| error!("cine.efectos: {}", e.0))?;
        }
        Ok(())
    }
}

/// Cuántas veces más chico se calcula el resplandor.
const REDUCE: usize = 4;

pub fn aplicar(p: &ParametrosCine, cuadro: u64, [ancho, alto]: [usize; 2], pixeles: &mut [u8]) {
    // Resplandor: lo muy claro se derrama, cerca y lejos.
    let (w, h) = (ancho.div_ceil(REDUCE), alto.div_ceil(REDUCE));
    // r, g, b y cuánto brilla, que solo cuenta con `color`.
    let mut brillo = vec![[0.0f32; 4]; w * h];
    if p.resplandor > 0.0 {
        for (i, c) in pixeles.chunks_exact(4).enumerate() {
            let q = &mut brillo[i / ancho / REDUCE * w + i % ancho / REDUCE];
            let l = if p.color <= 0.0 {
                (0.3 * c[0] as f32 + 0.59 * c[1] as f32 + 0.11 * c[2] as f32) / 255.0
            } else if saturacion([c[0], c[1], c[2], c[3]]) >= p.color as f32 {
                c[0].max(c[1]).max(c[2]) as f32 / 255.0
            } else {
                0.0
            };
            let pasa = escalon(p.umbral as f32, 1.0, l) / (REDUCE * REDUCE) as f32;
            for k in 0..3 {
                q[k] += c[k] as f32 * pasa;
            }
            q[3] += pasa;
        }
        let mut lejos = brillo.clone();
        difuminar(&mut brillo, w, h, (h / 60).max(1), 3);
        difuminar(&mut lejos, w, h, (h / 12).max(1), 3);
        for (a, b) in brillo.iter_mut().zip(&lejos) {
            if p.color > 0.0 {
                *a = [0, 1, 2, 3].map(|k| 0.5 * (a[k] + b[k]));
                continue;
            }
            // Lo lejano se entibia, como la luz que rebota dentro de la película.
            *a = [
                0.45 * a[0] + 0.62 * b[0],
                0.45 * a[1] + 0.50 * b[1],
                0.45 * a[2] + 0.36 * b[2],
                0.0,
            ];
        }
    }
    let diagonal = ((ancho * ancho + alto * alto) as f64).sqrt() / 2.0;
    // El grano mide lo mismo en la película, no en el pixel.
    let fino = (alto as f64 / 1080.0).max(0.25) * 1.35;
    let filas = pixeles.chunks_mut(ancho * 4).enumerate().collect();
    hilos::repartir(filas, |(y, fila): (usize, &mut [u8])| {
        for (x, c) in fila.chunks_exact_mut(4).enumerate() {
            let mut q = [c[0] as f32, c[1] as f32, c[2] as f32];
            if p.resplandor > 0.0 {
                // Entre celdas, para que no se vea la reducción.
                let en = |v: usize, n: usize| {
                    let f = ((v as f32 + 0.5) / REDUCE as f32 - 0.5).max(0.0);
                    (f as usize, (f as usize + 1).min(n - 1), f.fract())
                };
                let ((x0, x1, tx), (y0, y1, ty)) = (en(x, w), en(y, h));
                let halo = |k: usize| {
                    let a = brillo[y0 * w + x0][k] * (1.0 - tx) + brillo[y0 * w + x1][k] * tx;
                    let b = brillo[y1 * w + x0][k] * (1.0 - tx) + brillo[y1 * w + x1][k] * tx;
                    a * (1.0 - ty) + b * ty
                };
                if p.color > 0.0 {
                    let cuanto = halo(3);
                    let tine = (cuanto * p.resplandor as f32).min(1.0);
                    for (k, q) in q.iter_mut().enumerate() {
                        *q += (halo(k) / cuanto.max(1e-6) - *q) * tine;
                    }
                } else {
                    for (k, q) in q.iter_mut().enumerate() {
                        let s = (halo(k) * p.resplandor as f32).min(255.0);
                        *q = 255.0 - (255.0 - *q) * (255.0 - s) / 255.0;
                    }
                }
            }
            let (dx, dy) = (x as f64 + 0.5 - ancho as f64 / 2.0, y as f64 + 0.5 - alto as f64 / 2.0);
            let r = ((dx * dx + dy * dy).sqrt() / diagonal) as f32;
            let sombra = 1.0 - p.vineta as f32 * escalon(0.35, 1.1, r);
            let l = (0.3 * q[0] + 0.59 * q[1] + 0.11 * q[2]) / 255.0;
            // Más en los medios que en lo negro o lo blanco.
            let g = ruido(
                x as f64 / fino,
                y as f64 / fino,
                (cuadro as u32).wrapping_mul(0x9E37_79B1) ^ 0x67a1,
            ) as f32;
            let grano = g * p.grano as f32 * 255.0 * (0.25 + 3.0 * l * (1.0 - l).max(0.0));
            for k in 0..3 {
                // Curva suave: más contraste en medios sin cortar las puntas.
                let v = (q[k] * sombra / 255.0).clamp(0.0, 1.0);
                let s = v * v * (3.0 - 2.0 * v);
                let v = v + (s - v) * p.contraste as f32;
                c[k] = (v * 255.0 + grano + 0.5).clamp(0.0, 255.0) as u8;
            }
        }
    });
    // Ya validados al leer el proyecto. La semilla del grano de Proun es la del cuadro, como
    // el grano de arriba.
    if let Some(e) = p.efectos.as_ref().and_then(|v| Efectos::leer(v).ok()) {
        let mut img = Imagen {
            ancho: ancho as u32,
            alto: alto as u32,
            pixeles: pixeles.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect(),
        };
        e.aplicar(&mut img, 0, cuadro as u32);
        for (destino, origen) in pixeles.chunks_exact_mut(4).zip(&img.pixeles) {
            destino.copy_from_slice(origen);
        }
    }
}
