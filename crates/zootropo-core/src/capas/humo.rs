//! Capas `humo`: bocanadas que nacen a ritmo fijo, suben, las lleva el viento y las
//! enrosca un campo sin divergencia (Bridson, Hourihan y Nordenstam, «Curl-Noise for
//! Procedural Fluid Flow», 2007). Cada una es una bola con bultos; juntas forman una
//! sola superficie que se ilumina por tonos, como el humo pintado a mano. Con muchas
//! bocanadas chicas sale una hebra (el vapor de una taza).
//!
//! - Cada cuadro sale solo de su número: la historia de una bocanada se integra desde
//!   que nace, siempre con los mismos pasos. No hay simulación que arrastrar (RNF-10).
//! - Se dibuja a `cadencia` dibujos por segundo aunque el video lleve más cuadros: a 12
//!   se mueve «a doses», como la animación a mano.

use super::{Capa, Comun, Contexto, Cuadro, Preparada, TipoCapa};
use crate::color::Rgba;
use crate::hilos;
use crate::pistas::Parametro;
use crate::ruido::ruido;
use crate::volumen::acabado::escalon;
use crate::{Result, error};
use serde::{Deserialize, Serialize};
use tiny_skia::Pixmap;

/// Una columna de humo. Las medidas van en alturas de la columna (lo que sube una
/// bocanada en su vida), así que cambiar `escala` no cambia su forma.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParametrosHumo {
    /// Bocanadas por segundo: pocas y grandes hacen una columna; muchas y chicas, una hebra.
    pub ritmo: f64,
    /// Segundos que vive una bocanada.
    pub vida: f64,
    /// Radio al salir.
    pub radio: f64,
    /// Cuántas veces ese radio mide al final.
    pub crecimiento: f64,
    /// Ancho de la boca de donde sale.
    pub ancho: f64,
    /// Cuánto la corre el viento a la derecha (negativo: a la izquierda).
    pub viento: f64,
    /// Cuánto se enrosca.
    pub turbulencia: f64,
    /// Ancho de la orilla difusa de cada bocanada, en sus radios.
    pub suavidad: f64,
    pub opacidad: f64,
    /// Dibujos por segundo: 12 es «a doses» en un video de 24.
    pub cadencia: u32,
    /// Hacia dónde está la luz, en grados, como en `volumen`.
    pub luz_azimut: f64,
    pub luz_altura: f64,
    /// Color del lado sin luz.
    pub sombra: String,
    /// Dos columnas con distinta semilla no se mueven igual.
    pub semilla: u32,
}

impl Default for ParametrosHumo {
    fn default() -> Self {
        ParametrosHumo {
            ritmo: 7.0,
            vida: 5.0,
            radio: 0.04,
            crecimiento: 4.0,
            ancho: 0.02,
            viento: 0.2,
            turbulencia: 0.12,
            suavidad: 0.35,
            opacidad: 0.9,
            cadencia: 12,
            luz_azimut: -40.0,
            luz_altura: 35.0,
            sombra: "#6f6484".into(),
            semilla: 0,
        }
    }
}

/// Más bocanadas vivas que esto tardan sin verse distinto.
const MAX_BOCANADAS: f64 = 2000.0;

impl ParametrosHumo {
    pub fn validar(&self) -> Result<()> {
        for (nombre, v, a, b) in [
            ("ritmo", self.ritmo, 0.1, 240.0),
            ("vida", self.vida, 0.1, 120.0),
            ("radio", self.radio, 0.001, 1.0),
            ("crecimiento", self.crecimiento, 0.1, 50.0),
            ("ancho", self.ancho, 0.0, 10.0),
            ("viento", self.viento, -10.0, 10.0),
            ("turbulencia", self.turbulencia, 0.0, 10.0),
            ("suavidad", self.suavidad, 0.0, 1.0),
            ("opacidad", self.opacidad, 0.0, 1.0),
        ] {
            if !(a..=b).contains(&v) {
                return Err(error!("humo: {nombre} = {v} fuera de {a} a {b}"));
            }
        }
        if self.ritmo * self.vida > MAX_BOCANADAS {
            return Err(error!(
                "humo: ritmo × vida = {} bocanadas a la vez; el máximo es {MAX_BOCANADAS}",
                self.ritmo * self.vida
            ));
        }
        if !(1..=240).contains(&self.cadencia) {
            return Err(error!("humo: cadencia = {} fuera de 1 a 240", self.cadencia));
        }
        if !(self.luz_azimut.is_finite() && self.luz_altura.is_finite()) {
            return Err(error!("humo: los ángulos deben ser números finitos"));
        }
        Rgba::desde_hex(&self.sombra).map_err(|e| error!("humo: sombra: {e}"))?;
        Ok(())
    }
}

/// Una capa `humo` preparada: sus parámetros, con la semilla del proyecto ya mezclada.
pub(super) struct Humo {
    comun: Comun,
    humo: ParametrosHumo,
}

impl Humo {
    pub fn preparar(capa: &Capa, c: &Contexto) -> Result<Humo> {
        let h = capa
            .humo
            .clone()
            .ok_or_else(|| error!("capa {}: falta el bloque humo", capa.id))?;
        Ok(Humo {
            comun: Comun::de(capa)?,
            humo: ParametrosHumo {
                semilla: h.semilla ^ c.semilla as u32,
                ..h
            },
        })
    }
}

impl Preparada for Humo {
    fn revisar(&mut self, capa: &Capa) -> Result<bool> {
        Ok(capa.tipo == TipoCapa::Humo)
    }

    fn retocar(&mut self, capa: &Capa, c: &Contexto) -> Result<()> {
        *self = Humo::preparar(capa, c)?;
        Ok(())
    }

    fn dibujar(&mut self, cuadro: &Cuadro, lienzo: &mut Pixmap) {
        let (capa, t) = (&self.comun, cuadro.t);
        let [ancho, alto] = cuadro.lados();
        let p = &capa.parametros;
        let vista = Vista {
            origen: [
                ancho / 2.0 + capa.valor(Parametro::X, p.x, t) * ancho,
                alto / 2.0 + capa.valor(Parametro::Y, p.y, t) * alto,
            ],
            altura: capa.valor(Parametro::Escala, p.escala, t).max(1e-3) * ancho.min(alto),
            color: capa.color(t),
            sombra: Rgba::desde_hex(&self.humo.sombra).expect("color validado"),
        };
        let tam = cuadro.resolucion.map(|v| v as usize);
        dibujar(&self.humo, &vista, t, tam, lienzo.data_mut());
    }
}

/// Pasos con que se integra la vida de una bocanada.
const PASOS: usize = 48;
/// Remolinos a lo largo de la columna.
const REMOLINOS: f64 = 3.0;
/// Alturas de la columna que avanza el campo de remolinos en la vida de una bocanada.
const DERIVA: f64 = 0.45;
/// Cuánto abultan los bultos grandes y los chicos, en radios.
const BULTOS: [f64; 2] = [0.34, 0.13];
/// Medio ancho del cambio entre tonos (sobre N·L).
const SUAVIDAD: f32 = 0.09;

/// Dónde y de qué color se ve el humo en un cuadro.
struct Vista {
    /// De dónde sale, en pixeles.
    pub origen: [f64; 2],
    /// Lo que sube una bocanada en su vida, en pixeles.
    pub altura: f64,
    pub color: Rgba,
    pub sombra: Rgba,
}

struct Bocanada {
    centro: [f64; 2],
    radio: f64,
    /// Fracción de su vida, de 0 a 1.
    edad: f64,
    semilla: u32,
    giro: (f64, f64),
}

/// Azar en [0, 1] de la bocanada `i`.
fn azar(i: i64, n: u32, semilla: u32) -> f64 {
    ruido(i as f64, n as f64 * 7.0, semilla) * 0.5 + 0.5
}

/// Corriente del campo: su rotacional no junta ni separa el humo, solo lo enrosca.
fn corriente(x: f64, y: f64, t: f64, semilla: u32) -> f64 {
    ruido(x + 0.35 * t, y, semilla) + 0.45 * ruido(2.1 * x - 0.5 * t, 2.1 * y + 0.3 * t, semilla ^ 0x5bd1)
}

/// Lugar de una bocanada en alturas de columna, con y hacia arriba.
fn lugar(p: &ParametrosHumo, nace: f64, edad: f64, x0: f64, empuje: f64) -> [f64; 2] {
    let (mut x, mut y) = (x0, 0.0);
    let paso = 1.0 / PASOS as f64;
    let mut u = 0.0;
    while u < edad {
        let du = paso.min(edad - u);
        // Sale con fuerza y se va frenando; el viento la toma ya arriba.
        let sube = (1.5 - u) * empuje;
        let lleva = p.viento * 2.0 * u;
        // El campo también sube: si estuviera quieto, todas harían la misma curva.
        let (fx, fy) = (x * REMOLINOS, (y - DERIVA * (nace / p.vida + u)) * REMOLINOS);
        let t = (nace / p.vida + u) * 0.8;
        let e = 0.05;
        let dy = (corriente(fx, fy + e, t, p.semilla) - corriente(fx, fy - e, t, p.semilla)) / (2.0 * e);
        let dx = (corriente(fx + e, fy, t, p.semilla) - corriente(fx - e, fy, t, p.semilla)) / (2.0 * e);
        let fuerza = p.turbulencia * (u * 4.0).min(1.0);
        x += (lleva + fuerza * dy) * du;
        y += (sube - fuerza * dx * 0.6) * du;
        u += du;
    }
    [x, y]
}

/// Las bocanadas vivas en el segundo `t`, de la más vieja a la más nueva. En t = 0 la
/// columna ya está formada.
fn bocanadas(p: &ParametrosHumo, v: &Vista, t: f64) -> Vec<Bocanada> {
    let ultima = (t * p.ritmo).floor() as i64;
    let primera = ((t - p.vida) * p.ritmo).floor() as i64;
    (primera..=ultima)
        .filter_map(|i| {
            let nace = i as f64 / p.ritmo;
            let edad = (t - nace) / p.vida;
            if !(0.0..1.0).contains(&edad) {
                return None;
            }
            let a = |n| azar(i, n, p.semilla);
            // Cuanto más densa la columna, menos se distingue una bocanada de otra: en
            // una hebra el azar por bocanada la volvería un collar de cuentas.
            let suelta = (1.0 / (p.ritmo * p.vida * p.radio)).min(1.0);
            let empuje = 1.0 + 0.25 * suelta * (a(1) * 2.0 - 1.0);
            let x0 = p.ancho * (a(2) - 0.5);
            let q = lugar(p, nace, edad, x0, empuje);
            let crece = 1.0 + (p.crecimiento - 1.0) * edad.sqrt();
            let radio = p.radio * crece * (1.0 + 0.35 * suelta * (a(3) * 2.0 - 1.0));
            Some(Bocanada {
                centro: [v.origen[0] + q[0] * v.altura, v.origen[1] - q[1] * v.altura],
                radio: radio * v.altura,
                edad,
                // Las vecinas de una hebra comparten bultos.
                semilla: if suelta < 0.5 {
                    p.semilla
                } else {
                    p.semilla ^ (i as u32).wrapping_mul(0x9E37_79B1)
                },
                giro: libm::sincos(suelta * (a(4) * 6.0 + (a(5) - 0.5) * 2.5 * edad)),
            })
        })
        .collect()
}

/// Dibuja el humo del segundo `t` sobre `salida` (RGBA premultiplicado).
fn dibujar(p: &ParametrosHumo, v: &Vista, t: f64, [ancho, alto]: [usize; 2], salida: &mut [u8]) {
    let t = (t * p.cadencia as f64 + 1e-9).floor() / p.cadencia as f64;
    let todas = bocanadas(p, v, t);
    let luz = {
        let (sa, ca) = libm::sincos(p.luz_azimut.to_radians());
        let (se, ce) = libm::sincos(p.luz_altura.to_radians());
        [sa * ce, -se, ca * ce].map(|c| c as f32)
    };
    let colores = [v.sombra, v.color].map(|c| [0, 1, 2].map(|k| c.0[k] as f32));
    let alfa = p.opacidad as f32 * v.color.0[3] as f32 / 255.0;
    let renglones = hilos::franja(alto);
    let franjas = salida.chunks_mut(renglones * ancho * 4).enumerate().collect();
    hilos::repartir(franjas, |(f, pixeles): (usize, &mut [u8])| {
        let desde = f * renglones;
        let filas = pixeles.len() / (ancho * 4);
        // Por pixel: normal sumada, peso, y lo que deja pasar.
        let mut suma = vec![[0.0f32, 0.0, 0.0, 0.0, 1.0]; filas * ancho];
        for b in &todas {
            let tope = b.radio * (1.0 + BULTOS[0] + BULTOS[1]);
            let a_rango = |c: f64, n: usize| {
                let lim = |v: f64| (v.max(0.0) as usize).min(n);
                (lim((c - tope).floor()), lim((c + tope).ceil()))
            };
            let (x0, x1) = a_rango(b.centro[0], ancho);
            let (y0, y1) = a_rango(b.centro[1] - desde as f64, filas);
            // Aparece al salir y al final se deshace: los bultos se comen la orilla.
            let nace = (b.edad * 12.0).min(1.0) as f32;
            let vejez = ((b.edad - 0.35) / 0.65).max(0.0);
            let queda = (1.0 - vejez * vejez) as f32;
            // Grande y cerca pesa más: las bolas se cortan entre sí en vez de promediarse.
            let peso = (b.radio / (v.altura * p.radio)) as f32;
            for y in y0..y1 {
                let dy = ((y + desde) as f64 + 0.5 - b.centro[1]) / b.radio;
                for x in x0..x1 {
                    let dx = (x as f64 + 0.5 - b.centro[0]) / b.radio;
                    let r2 = dx * dx + dy * dy;
                    if r2 > (1.0 + BULTOS[0] + BULTOS[1]) * (1.0 + BULTOS[0] + BULTOS[1]) {
                        continue;
                    }
                    let (s, c) = b.giro;
                    let (gx, gy) = (dx * c - dy * s, dx * s + dy * c);
                    let grande = ruido(gx * 1.7 + 11.0, gy * 1.7, b.semilla);
                    let chico = ruido(gx * 4.6, gy * 4.6 + 5.0, b.semilla ^ 0x77);
                    let bulto = 1.0 + BULTOS[0] * grande + BULTOS[1] * chico;
                    let r = r2.sqrt() / bulto;
                    if r >= 1.0 {
                        continue;
                    }
                    let h2 = (1.0 - r * r) as f32;
                    let comido = (vejez * (0.55 + 0.45 * chico)) as f32;
                    let cubre = escalon(0.0, p.suavidad.max(0.02) as f32, 1.0 - r as f32 - comido) * nace * queda;
                    if cubre <= 0.0 {
                        continue;
                    }
                    let a = &mut suma[y * ancho + x];
                    let w = {
                        let q = h2 * peso;
                        (q * q * q) * (q * q * q) * cubre + 1e-12
                    };
                    a[0] += (dx / bulto) as f32 * w;
                    a[1] += (dy / bulto) as f32 * w;
                    a[2] += h2.sqrt() * w;
                    a[3] += w;
                    a[4] *= 1.0 - cubre;
                }
            }
        }
        for (a, pixel) in suma.iter().zip(pixeles.chunks_exact_mut(4)) {
            let opaco = (1.0 - a[4]) * alfa;
            if opaco <= 0.002 || a[3] <= 0.0 {
                continue;
            }
            let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-20);
            let d = (a[0] * luz[0] + a[1] * luz[1] + a[2] * luz[2]) / l;
            // Cuatro tonos: de la sombra a la luz en tres cortes.
            let tono = [0.0f32, 0.35, 0.72]
                .map(|c| escalon(c - SUAVIDAD, c + SUAVIDAD, d))
                .iter()
                .sum::<f32>()
                / 3.0;
            for k in 0..3 {
                let c = colores[0][k] + (colores[1][k] - colores[0][k]) * tono;
                pixel[k] = (c * opaco + pixel[k] as f32 * (1.0 - opaco) + 0.5).clamp(0.0, 255.0) as u8;
            }
            pixel[3] = (255.0 * opaco + pixel[3] as f32 * (1.0 - opaco) + 0.5).clamp(0.0, 255.0) as u8;
        }
        // Premultiplicado: el redondeo no puede dejar un color por encima de su alfa.
        for q in pixeles.chunks_exact_mut(4) {
            for k in 0..3 {
                q[k] = q[k].min(q[3]);
            }
        }
    });
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn vista() -> Vista {
        Vista {
            origen: [80.0, 150.0],
            altura: 130.0,
            color: Rgba([240, 220, 200, 255]),
            sombra: Rgba([90, 70, 120, 255]),
        }
    }

    fn cuadro(p: &ParametrosHumo, t: f64) -> Vec<u8> {
        let mut s = vec![0; 160 * 160 * 4];
        dibujar(p, &vista(), t, [160, 160], &mut s);
        s
    }

    #[test]
    fn a_doce_dibujos_por_segundo_se_mueve_cada_dos_cuadros() {
        let p = ParametrosHumo::default();
        assert_eq!(cuadro(&p, 10.0 / 24.0), cuadro(&p, 11.0 / 24.0));
        assert_ne!(cuadro(&p, 10.0 / 24.0), cuadro(&p, 12.0 / 24.0));
    }

    #[test]
    fn la_columna_ya_existe_al_empezar_y_queda_arriba_del_origen() {
        let s = cuadro(&ParametrosHumo::default(), 0.0);
        let opacos = |filas: std::ops::Range<usize>| {
            filas
                .flat_map(|y| (0..160).map(move |x| y * 160 + x))
                .filter(|i| s[i * 4 + 3] > 40)
                .count()
        };
        assert!(opacos(20..150) > 400, "no hay columna");
        assert!(opacos(20..150) > 20 * opacos(156..160).max(1), "el humo cae");
    }

    #[test]
    fn el_lado_de_la_luz_es_mas_claro() {
        let p = ParametrosHumo {
            luz_azimut: -80.0,
            luz_altura: 0.0,
            turbulencia: 0.0,
            viento: 0.0,
            ..Default::default()
        };
        let s = cuadro(&p, 1.0);
        let medio = |xs: std::ops::Range<usize>| {
            let (mut suma, mut n) = (0.0, 0.0);
            for y in 40..140 {
                for x in xs.clone() {
                    let q = &s[(y * 160 + x) * 4..][..4];
                    if q[3] > 100 {
                        suma += q[0] as f64 / q[3] as f64;
                        n += 1.0;
                    }
                }
            }
            suma / n
        };
        assert!(medio(40..76) > medio(84..120) + 0.1);
    }
}
