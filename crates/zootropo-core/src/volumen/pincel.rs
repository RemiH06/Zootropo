//! Pinceladas del acabado `pintado`. Cada trazo vive pegado a la superficie de su pieza
//! (Meier, «Painterly Rendering for Animation», 1996): se calcula una vez sobre el
//! dibujo y en cada cuadro solo se proyecta y toma el color ya iluminado, así que al
//! girar la pintura se mueve con la figura en vez de hervir.
//!
//! - Por dónde corre: a lo largo del detalle del dibujo (tensor de estructura) y, donde
//!   no hay detalle, paralelo a la silueta. Los trazos son curvos (Hertzmann, 1998).
//! - De qué tamaño: tres brochas, de gruesa a fina. Una brocha no entra donde el dibujo
//!   cambia más que ella de ancho: los ojos y las líneas se quedan como se dibujaron.
//! - Todo en orden fijo, sin funciones del sistema.

use super::acabado::{Pintura, Zona, difuminar, escalon};
use super::lienzo::Puesta;
use super::{MUESTREO, Pieza};
use crate::hilos;
use crate::ruido::ruido;
use std::sync::Arc;

/// Ancho de cada brocha, en fracción del lado del muñeco.
const BROCHAS: [f64; 3] = [0.020, 0.010, 0.005];
/// Separación entre semillas, en anchos de brocha.
const SEPARACION: f64 = 0.62;
/// Pasos a cada lado de la semilla, de `PASO` anchos cada uno.
const PASOS: usize = 4;
const PASO: f64 = 0.65;
/// Desviación de color (0 a 1) bajo la brocha con que ya no entra.
const DETALLE: f32 = 0.05;
/// Cuánto puede cambiar el color del dibujo a lo largo de un trazo.
const CAMBIO: f32 = 0.11;
/// Peso de un detalle suelto (una peca, un botón) contra el cambio general.
const PUNTO: f32 = 0.8;
/// Peso de la diagonal de la mano contra la silueta y el detalle del dibujo.
const MANO: f32 = 2e-4;
/// Cuánto se tuerce cada trazo (tangente).
const TEMBLOR: f64 = 0.28;
const OPACIDAD: f32 = 0.85;
/// Celdas del lado del muñeco al analizar el dibujo: de sobra para la brocha fina.
const CELDAS: f64 = 420.0;

/// Cerdas: variantes × a lo largo × a lo ancho.
const VARIANTES: usize = 16;
const LARGO_C: usize = 32;
const ANCHO_C: usize = 32;

/// Un punto pegado a la superficie: triángulo del frente y coordenadas baricéntricas.
#[derive(Clone, Copy)]
struct Punto {
    triangulo: u32,
    b: [f32; 3],
}

struct Trazo {
    /// Tramo de `Trazos::puntos`.
    desde: u32,
    cuantos: u32,
    /// Medio ancho, en pixeles del dibujo.
    radio: f32,
    azar: u32,
}

/// Los trazos de una pieza, en el orden en que se pintan.
pub struct Trazos {
    puntos: Vec<Punto>,
    trazos: Vec<Trazo>,
}

fn azar(a: u32, b: u32, c: u32) -> u32 {
    let mut h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77) ^ c.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}

/// Parte `n` (0 a 3) del azar, en [0, 1].
fn parte(h: u32, n: u32) -> f64 {
    ((h >> (8 * n)) & 0xFF) as f64 / 255.0
}

/// El dibujo de una pieza visto por la brocha, en celdas de `q` pixeles.
struct Analisis {
    w: usize,
    h: usize,
    q: f64,
    /// Pixel del dibujo en que empieza la primera celda.
    esquina: [f64; 2],
    /// Color medio (0 a 1) y desviación alrededor, por brocha.
    media: [Vec<[f32; 4]>; 3],
    /// Hacia dónde corre el trazo.
    direccion: Vec<[f32; 2]>,
}

impl Analisis {
    fn de(pieza: &Pieza, dentro: &[u32], lado: f64, anchos: [f64; 3]) -> Analisis {
        let tex = &pieza.textura;
        let (tw, th) = (tex.ancho as usize, tex.alto as usize);
        let paso = (lado / CELDAS).ceil().max(1.0) as usize;
        // Solo la caja de la pieza: su imagen suele ser el lienzo completo, casi vacío.
        let (mut x0, mut y0, mut x1, mut y1) = (tw, th, 0, 0);
        for (y, fila) in dentro.chunks(tw).enumerate() {
            if let Some(a) = fila.iter().position(|&t| t != u32::MAX) {
                let b = fila.iter().rposition(|&t| t != u32::MAX).unwrap_or(a);
                (x0, x1, y0, y1) = (x0.min(a), x1.max(b + 1), y0.min(y), y + 1);
            }
        }
        if x0 >= x1 {
            (x0, y0, x1, y1) = (0, 0, 1, 1);
        }
        let (w, h) = ((x1 - x0).div_ceil(paso), (y1 - y0).div_ceil(paso));
        // Suma de color, de color² y cobertura.
        let mut celdas = vec![[0.0f32; 5]; w * h];
        let total = (paso * paso) as f32;
        for y in y0..y1 {
            for x in x0..x1 {
                if dentro[y * tw + x] == u32::MAX {
                    continue;
                }
                let c = tex.pixeles[y * tw + x];
                let a = &mut celdas[(y - y0) / paso * w + (x - x0) / paso];
                for k in 0..3 {
                    let v = c[k] as f32 / 255.0;
                    a[k] += v / total;
                    a[3] += v * v / total;
                }
                a[4] += 1.0 / total;
            }
        }
        let a_celdas = |v: f64| (v / paso as f64).round().max(1.0) as usize;
        let mut media = anchos.map(|ancho| {
            let mut m = celdas.clone();
            difuminar(&mut m, w, h, a_celdas(ancho * 0.5), 1);
            m.iter()
                .map(|c| {
                    let t = c[4].max(1e-4);
                    let p = [c[0] / t, c[1] / t, c[2] / t];
                    let var = c[3] / t - p[0] * p[0] - p[1] * p[1] - p[2] * p[2];
                    [p[0], p[1], p[2], (var.max(0.0) / 3.0).sqrt()]
                })
                .collect::<Vec<_>>()
        });

        // Una peca casi no pesa en la desviación de la brocha gruesa, que la borraría:
        // a cada brocha le cuenta también lo más marcado que ve la fina bajo su huella.
        let fino: Vec<f32> = media[2].iter().map(|m| m[3] * PUNTO).collect();
        for (m, ancho) in media.iter_mut().zip(anchos) {
            let cerca = mayor(&fino, w, h, a_celdas(ancho * 0.5));
            for (m, v) in m.iter_mut().zip(cerca) {
                m[3] = m[3].max(v);
            }
        }

        // Tensor de estructura del dibujo: solo entre celdas cubiertas, para que el
        // fondo transparente no cuente como detalle.
        let gris = |i: usize| {
            let c = &celdas[i];
            (c[4] > 0.5).then(|| (0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]) / c[4])
        };
        let mut tensor = vec![[0.0f32; 3]; w * h];
        for y in 1..h.max(1) - 1 {
            for x in 1..w.max(1) - 1 {
                let i = y * w + x;
                if let (Some(a), Some(b), Some(c), Some(d)) = (gris(i - 1), gris(i + 1), gris(i - w), gris(i + w)) {
                    let (gx, gy) = ((b - a) / 2.0, (d - c) / 2.0);
                    tensor[i] = [gx * gx, gx * gy, gy * gy];
                }
            }
        }
        difuminar(&mut tensor, w, h, a_celdas(lado * 0.007), 2);
        let mut silueta: Vec<[f32; 1]> = celdas.iter().map(|c| [c[4]]).collect();
        difuminar(&mut silueta, w, h, a_celdas(lado * 0.03), 3);
        // Un cielo se pinta a lo ancho; lo demás, en diagonal.
        let mano = if pieza.fondo { [0.02, 0.2, 2.0] } else { [1.6, 0.8, 0.4] };
        let mut direccion = vec![[0.0f32, 1.0]; w * h];
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                let (x0, x1) = (x.saturating_sub(1), (x + 1).min(w - 1));
                let (y0, y1) = (y.saturating_sub(1), (y + 1).min(h - 1));
                let sx = silueta[y * w + x1][0] - silueta[y * w + x0][0];
                let sy = silueta[y1 * w + x][0] - silueta[y0 * w + x][0];
                let t = tensor[i];
                // Sin detalle ni orilla cerca queda la diagonal de la mano; si ahí
                // mandara la silueta, una forma lisa saldría en anillos de cebolla.
                let j = [
                    t[0] + sx * sx + mano[0] * MANO,
                    t[1] + sx * sy + mano[1] * MANO,
                    t[2] + sy * sy + mano[2] * MANO,
                ];
                let (a, b) = (j[0] - j[2], 2.0 * j[1]);
                let cos2 = a / (a * a + b * b).sqrt().max(1e-12);
                let c = ((1.0 + cos2).max(0.0) / 2.0).sqrt();
                let s = ((1.0 - cos2).max(0.0) / 2.0).sqrt();
                // Perpendicular a donde más cambia.
                direccion[i] = [if b < 0.0 { s } else { -s }, c];
            }
        }
        Analisis {
            w,
            h,
            q: paso as f64,
            esquina: [x0 as f64, y0 as f64],
            media,
            direccion,
        }
    }

    fn celda(&self, p: [f64; 2]) -> usize {
        let x = (((p[0] - self.esquina[0]) / self.q).max(0.0) as usize).min(self.w - 1);
        let y = (((p[1] - self.esquina[1]) / self.q).max(0.0) as usize).min(self.h - 1);
        y * self.w + x
    }
}

/// El mayor valor en un cuadro de radio `r`.
fn mayor(v: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let mut filas = vec![0.0f32; v.len()];
    for y in 0..h {
        for x in 0..w {
            let tramo = y * w + x.saturating_sub(r)..y * w + (x + r + 1).min(w);
            filas[y * w + x] = v[tramo].iter().copied().fold(0.0, f32::max);
        }
    }
    let mut salida = vec![0.0f32; v.len()];
    for y in 0..h {
        for yy in y.saturating_sub(r)..(y + r + 1).min(h) {
            for x in 0..w {
                salida[y * w + x] = salida[y * w + x].max(filas[yy * w + x]);
            }
        }
    }
    salida
}

impl Trazos {
    /// `lado`: del muñeco, en pixeles del dibujo. `tamano` multiplica las brochas.
    pub fn de(pieza: &Pieza, lado: f64, tamano: f64, semilla: u32) -> Trazos {
        if pieza.rigida {
            return Trazos {
                puntos: Vec::new(),
                trazos: Vec::new(),
            };
        }
        let (tw, th) = (pieza.textura.ancho as usize, pieza.textura.alto as usize);
        let uv = |t: &[u32; 3]| t.map(|i| pieza.vertices[i as usize].uv);
        let dentro = mapa(pieza, tw, th);
        let anchos = BROCHAS.map(|b| (b * lado * tamano).max(1.0));
        let an = Analisis::de(pieza, &dentro, lado, anchos);
        let mut salida = Trazos {
            puntos: Vec::new(),
            trazos: Vec::new(),
        };
        let punto = |p: [f64; 2]| -> Option<Punto> {
            if p[0] < 0.0 || p[1] < 0.0 || p[0] >= tw as f64 || p[1] >= th as f64 {
                return None;
            }
            let t = dentro[p[1] as usize * tw + p[0] as usize];
            let [a, b, c] = uv(pieza.triangulos.get(t as usize)?);
            let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            let u = ((b[0] - p[0]) * (c[1] - p[1]) - (b[1] - p[1]) * (c[0] - p[0])) / area;
            let v = ((c[0] - p[0]) * (a[1] - p[1]) - (c[1] - p[1]) * (a[0] - p[0])) / area;
            Some(Punto {
                triangulo: t,
                b: [u as f32, v as f32, (1.0 - u - v) as f32],
            })
        };
        for (nivel, ancho) in anchos.into_iter().enumerate() {
            let paso = ancho * SEPARACION;
            let media = &an.media[nivel];
            let antes = salida.trazos.len();
            let (nx, ny) = ((tw as f64 / paso).ceil() as u32, (th as f64 / paso).ceil() as u32);
            for j in 0..ny {
                for i in 0..nx {
                    let h = azar(i, j, semilla * 3 + nivel as u32);
                    let p = [(i as f64 + parte(h, 0)) * paso, (j as f64 + parte(h, 1)) * paso];
                    let Some(centro) = punto(p) else { continue };
                    let c = an.celda(p);
                    let color = media[c];
                    if color[3] > DETALLE {
                        continue;
                    }
                    // Las finas van donde la anterior no entró; en lo liso, solo algunas.
                    if nivel > 0 && an.media[nivel - 1][c][3] < DETALLE * 0.6 && parte(h, 2) > 0.22 / nivel as f64 {
                        continue;
                    }
                    let mut lados = [Vec::new(), Vec::new()];
                    for (lado, signo) in lados.iter_mut().zip([1.0f64, -1.0]) {
                        let mut q = p;
                        let torcer = (parte(azar(h, 7, 0), 0) * 2.0 - 1.0) * TEMBLOR;
                        let gira = |[x, y]: [f64; 2]| {
                            let l = (1.0 + torcer * torcer).sqrt();
                            [(x - y * torcer) / l, (y + x * torcer) / l]
                        };
                        let mut va = gira(an.direccion[c].map(|v| v as f64 * signo));
                        for _ in 0..PASOS {
                            q = [q[0] + va[0] * ancho * PASO, q[1] + va[1] * ancho * PASO];
                            let Some(donde) = punto(q) else { break };
                            let cq = an.celda(q);
                            let m = media[cq];
                            let cambio = (0..3).map(|k| (m[k] - color[k]).abs()).fold(0.0, f32::max);
                            if m[3] > DETALLE || cambio > CAMBIO {
                                break;
                            }
                            lado.push(donde);
                            let d = gira(an.direccion[cq].map(|v| v as f64));
                            let s = if d[0] * va[0] + d[1] * va[1] < 0.0 { -1.0 } else { 1.0 };
                            va = [d[0] * s, d[1] * s];
                        }
                    }
                    let [adelante, atras] = lados;
                    if adelante.len() + atras.len() < 2 {
                        continue;
                    }
                    let desde = salida.puntos.len() as u32;
                    salida.puntos.extend(atras.into_iter().rev());
                    salida.puntos.push(centro);
                    salida.puntos.extend(adelante);
                    salida.trazos.push(Trazo {
                        desde,
                        cuantos: salida.puntos.len() as u32 - desde,
                        radio: (ancho * (0.38 + 0.24 * parte(h, 3))) as f32,
                        azar: azar(h, i, j),
                    });
                }
            }
            // Dentro de una brocha, revueltos: en filas se verían como tejas.
            salida.trazos[antes..].sort_by_key(|t| (t.azar, t.desde));
        }
        salida
    }
}

/// Triángulo del frente que cubre el centro de cada pixel del dibujo.
fn mapa(pieza: &Pieza, tw: usize, th: usize) -> Vec<u32> {
    let mut dentro = vec![u32::MAX; tw * th];
    for (t, idx) in pieza.triangulos[..pieza.frente].iter().enumerate() {
        let v = idx.map(|i| pieza.vertices[i as usize].uv);
        let rango = |k: usize, tope: usize| {
            let a = v.iter().map(|p| p[k]).fold(f64::MAX, f64::min);
            let b = v.iter().map(|p| p[k]).fold(f64::MIN, f64::max);
            ((a - 0.5).ceil().max(0.0) as usize)..(((b - 0.5).floor() + 1.0).max(0.0) as usize).min(tope)
        };
        for y in rango(1, th) {
            for x in rango(0, tw) {
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                let lado = |a: [f64; 2], b: [f64; 2]| (b[0] - a[0]) * (py - a[1]) - (b[1] - a[1]) * (px - a[0]);
                let e = [lado(v[0], v[1]), lado(v[1], v[2]), lado(v[2], v[0])];
                if e.iter().all(|&e| e >= 0.0) || e.iter().all(|&e| e <= 0.0) {
                    dentro[y * tw + x] = t as u32;
                }
            }
        }
    }
    dentro
}

/// Huellas de brocha ya hechas: carga de pintura en [-1, 1].
pub struct Brocha {
    cerdas: Vec<f32>,
}

impl Default for Brocha {
    fn default() -> Self {
        let mut cerdas = Vec::with_capacity(VARIANTES * LARGO_C * ANCHO_C);
        for v in 0..VARIANTES {
            for l in 0..LARGO_C {
                for a in 0..ANCHO_C {
                    let (x, y) = (a as f64 / ANCHO_C as f64, l as f64 / LARGO_C as f64);
                    let s = v as u32 * 2 + 901;
                    cerdas.push((0.6 * ruido(x * 9.0, y * 1.3, s) + 0.4 * ruido(x * 19.0, y * 2.2, s + 1)) as f32);
                }
            }
        }
        Brocha { cerdas }
    }
}

/// Una franja de renglones de pixeles: el primero, lo suyo de la pintura y de las
/// muestras, y la mesa donde se arma cada trazo (por pixel de su caja: distancia²,
/// avance de 0 a 1 y lado con signo).
struct Franja<'a> {
    desde: usize,
    hasta: usize,
    pintura: &'a mut [[f32; 3]],
    color: &'a mut [[u8; 4]],
    mesa: Vec<[f32; 3]>,
}

/// Un trazo ya puesto en el cuadro.
struct Puesto {
    /// Tramo de los puntos en pantalla.
    desde: usize,
    hasta: usize,
    radio: f32,
    opacidad: f32,
    color: [f32; 3],
    variante: usize,
    id: u16,
}

impl Brocha {
    /// Pinta los trazos de cada pieza sobre lo ya iluminado. `color`: las muestras, para
    /// los pixeles de orilla, donde hay más de una cosa. `k`: muestras por pixel del
    /// dibujo.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn pintar(
        &self,
        trazos: &[Arc<Trazos>],
        piezas: &[Puesta],
        k: f64,
        zona: Zona,
        ids: &[u16],
        pintura: &mut Pintura,
        color: &mut [[u8; 4]],
    ) {
        let (w, h) = (zona.ancho(), zona.alto());
        let mut puntos = Vec::new();
        let mut puestos = Vec::new();
        for (t, p) in trazos.iter().zip(piezas) {
            poner(t, p, k, zona, pintura, &mut puntos, &mut puestos);
        }
        let alto = hilos::franja(h);
        let renglon = zona.ancho_m * MUESTREO;
        let franjas = pintura
            .color
            .chunks_mut(alto * w)
            .zip(color[zona.caja[1] * renglon..].chunks_mut(alto * renglon))
            .enumerate()
            .map(|(i, (pintura, color))| Franja {
                desde: i * alto,
                hasta: ((i + 1) * alto).min(h),
                pintura,
                color,
                mesa: Vec::new(),
            })
            .collect();
        let de_pieza = &pintura.id;
        let wm = w * MUESTREO;
        hilos::repartir(franjas, |mut f: Franja| {
            for t in &puestos {
                f.trazo(&puntos[t.desde..t.hasta], t.radio, w, |f, x, y, avance, lado, filo| {
                    let l = ((avance * LARGO_C as f32) as usize).min(LARGO_C - 1);
                    let a = (((lado * 0.5 + 0.5) * ANCHO_C as f32).max(0.0) as usize).min(ANCHO_C - 1);
                    let carga = self.cerdas[(t.variante * LARGO_C + l) * ANCHO_C + a];
                    // Al final la brocha se seca y deja ver entre las cerdas.
                    let seca = escalon(0.55, 1.0, avance);
                    let alfa = t.opacidad * filo * (1.0 - seca * escalon(-0.35, 0.35, carga + seca - 0.6));
                    let relieve = 1.0 + 0.07 * carga;
                    let c = t.color.map(|v| v * relieve);
                    let de = de_pieza[y * w + x];
                    if de == t.id {
                        for (a, b) in f.pintura[(y - f.desde) * w + x].iter_mut().zip(c) {
                            *a += (b - *a) * alfa;
                        }
                    } else if de == Pintura::MIXTO {
                        for sy in 0..MUESTREO {
                            for sx in 0..MUESTREO {
                                let (mx, my) = (x * MUESTREO + sx, y * MUESTREO + sy);
                                if ids[my * wm + mx] != t.id {
                                    continue;
                                }
                                let g = (my - f.desde * MUESTREO) * zona.ancho_m + mx + zona.caja[0] * MUESTREO;
                                for (a, c) in f.color[g].iter_mut().zip(c) {
                                    let v = *a as f32;
                                    *a = ((v + (c - v) * alfa).clamp(0.0, 255.0) + 0.5) as u8;
                                }
                            }
                        }
                    }
                });
            }
        });
    }
}

/// Proyecta los trazos de una pieza y les da el color que la luz dejó bajo ellos.
fn poner(
    trazos: &Trazos,
    p: &Puesta,
    k: f64,
    zona: Zona,
    pintura: &Pintura,
    puntos: &mut Vec<[f32; 2]>,
    puestos: &mut Vec<Puesto>,
) {
    let s = MUESTREO as f64;
    let (w, h) = (zona.ancho(), zona.alto());
    let esquina = [zona.caja[0] as f64, zona.caja[1] as f64];
    // Qué tanto mira hacia acá: su área en pantalla contra la del dibujo.
    let razon = |t: [u32; 3], signo: f64| {
        let [a, b, c] = t.map(|i| p.pantalla[i as usize]);
        let [d, e, f] = t.map(|i| p.pieza.vertices[i as usize].uv);
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        let plana = (e[0] - d[0]) * (f[1] - d[1]) - (e[1] - d[1]) * (f[0] - d[0]);
        area / (plana * signo * k * k)
    };
    for t in &trazos.trazos {
        let propios = &trazos.puntos[t.desde as usize..(t.desde + t.cuantos) as usize];
        // Si el frente está de espaldas, el trazo se pinta en la espalda.
        let medio = propios[propios.len() / 2].triangulo as usize;
        let mut cara = razon(p.pieza.triangulos[medio], 1.0);
        let mut vuelta = 0;
        if cara <= 0.0 {
            vuelta = p.pieza.frente;
            cara = razon(p.pieza.triangulos[medio + vuelta], -1.0);
        }
        // Menos de medio pixel no es una pincelada, es ruido.
        let cara = cara.min(1.0) as f32;
        let radio = t.radio * (k / s) as f32 * cara.max(0.0).sqrt();
        let presencia = escalon(0.05, 0.3, cara) * escalon(0.4, 1.0, radio);
        if presencia <= 0.0 {
            continue;
        }
        let desde = puntos.len();
        let (mut suma, mut vistos) = ([0.0f32; 3], 0.0f32);
        for q in propios {
            let tri = p.pieza.triangulos[q.triangulo as usize + vuelta];
            // La espalda lleva el segundo y el tercer vértice al revés.
            let b = if vuelta == 0 { q.b } else { [q.b[0], q.b[2], q.b[1]] };
            let mut xy = [0.0f64; 2];
            for (i, b) in tri.iter().zip(b) {
                let v = p.pantalla[*i as usize];
                xy[0] += v[0] * b as f64;
                xy[1] += v[1] * b as f64;
            }
            let xy = [xy[0] / s - esquina[0], xy[1] / s - esquina[1]];
            puntos.push([xy[0] as f32, xy[1] as f32]);
            if xy[0] >= 0.0 && xy[1] >= 0.0 && xy[0] < w as f64 && xy[1] < h as f64 {
                let i = xy[1] as usize * w + xy[0] as usize;
                if pintura.id[i] == p.id {
                    for (a, b) in suma.iter_mut().zip(pintura.color[i]) {
                        *a += b;
                    }
                    vistos += 1.0;
                }
            }
        }
        let opacidad = OPACIDAD * presencia * (vistos / t.cuantos as f32);
        if opacidad < 0.01 {
            puntos.truncate(desde);
            continue;
        }
        let tono = 1.0 + 0.07 * (parte(t.azar, 0) as f32 - 0.5);
        let tibio = 0.035 * (parte(t.azar, 1) as f32 - 0.5);
        puestos.push(Puesto {
            desde,
            hasta: puntos.len(),
            radio,
            opacidad,
            color: [suma[0] * (tono + tibio), suma[1] * tono, suma[2] * (tono - tibio)].map(|v| v / vistos),
            variante: (t.azar >> 16) as usize % VARIANTES,
            id: p.id,
        });
    }
}

impl Franja<'_> {
    /// Recorre los pixeles de un trazo en esta franja, una vez cada uno: lugar, avance
    /// (0 a 1), lado (−1 a 1) y cobertura del filo.
    fn trazo(
        &mut self,
        puntos: &[[f32; 2]],
        radio: f32,
        w: usize,
        mut pinta: impl FnMut(&mut Self, usize, usize, f32, f32, f32),
    ) {
        let m = radio + 1.0;
        let caja = |ps: &[[f32; 2]]| {
            let r = |k: usize, piso: usize, tope: usize| {
                let a = ps.iter().map(|p| p[k]).fold(f32::MAX, f32::min) - m;
                let b = ps.iter().map(|p| p[k]).fold(f32::MIN, f32::max) + m;
                let a = (a.max(0.0) as usize).max(piso);
                (a, ((b.max(0.0) + 1.0) as usize).min(tope))
            };
            (r(0, 0, w), r(1, self.desde, self.hasta))
        };
        let ((x0, x1), (y0, y1)) = caja(puntos);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let ancho = x1 - x0;
        self.mesa.clear();
        self.mesa.resize(ancho * (y1 - y0), [f32::MAX, 0.0, 0.0]);
        let tramos = (puntos.len() - 1) as f32;
        for (j, par) in puntos.windows(2).enumerate() {
            let (a, b) = (par[0], par[1]);
            let d = [b[0] - a[0], b[1] - a[1]];
            let l2 = (d[0] * d[0] + d[1] * d[1]).max(1e-6);
            let inv = 1.0 / l2.sqrt();
            let ((sx0, sx1), (sy0, sy1)) = caja(par);
            for y in sy0..sy1 {
                for x in sx0..sx1 {
                    let q = [x as f32 + 0.5 - a[0], y as f32 + 0.5 - a[1]];
                    let t = ((q[0] * d[0] + q[1] * d[1]) / l2).clamp(0.0, 1.0);
                    let e = [q[0] - d[0] * t, q[1] - d[1] * t];
                    let d2 = e[0] * e[0] + e[1] * e[1];
                    let celda = &mut self.mesa[(y - y0) * ancho + x - x0];
                    if d2 < celda[0] {
                        *celda = [d2, (j as f32 + t) / tramos, (q[0] * d[1] - q[1] * d[0]) * inv];
                    }
                }
            }
        }
        for y in y0..y1 {
            for x in x0..x1 {
                let [d2, avance, lado] = self.mesa[(y - y0) * ancho + x - x0];
                if d2 >= m * m {
                    continue;
                }
                // Entra de golpe y se va adelgazando.
                let r = radio * (1.0 - 0.45 * escalon(0.5, 1.0, avance));
                let filo = (r + 0.5 - d2.sqrt()).clamp(0.0, 1.0);
                if filo > 0.0 {
                    pinta(self, x, y, avance, (lado / r).clamp(-1.0, 1.0), filo);
                }
            }
        }
    }
}
