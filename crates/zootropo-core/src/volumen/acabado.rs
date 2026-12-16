//! Acabado `pintado`: ilumina el muñeco ya rasterizado, con la figura completa a la
//! vista, en vez de cada muestra por su lado. Con eso las piezas comparten la luz de la
//! forma grande (la normal de cada una se mezcla con el promedio de su alrededor), se
//! hacen sombra entre sí y se oscurecen donde se juntan. Es lo que quita el aspecto de
//! globos sueltos.
//!
//! - Sombra proyectada: se camina hacia la luz por el búfer de profundidad.
//! - Oclusión: la profundidad contra su promedio alrededor (Luft, Colditz y Deussen,
//!   «Image Enhancement by Unsharp Masking the Depth Buffer», 2006).
//! - Todo en un orden fijo y sin funciones del sistema, como el resto del núcleo.

use super::{Estilo, MUESTREO};
use crate::hilos;

/// Muestra que no es superficie sino línea: no se ilumina.
pub const TINTA: u16 = u16::MAX;
/// Peso de la forma grande en la normal con que se ilumina.
const CONJUNTO: f32 = 0.6;
/// Radio del promedio de la forma grande, en fracción del lado del muñeco.
const RADIO_FORMA: f64 = 0.035;
/// Largo de las sombras proyectadas, en fracción del lado.
const LARGO_SOMBRA: f64 = 0.085;
const PASOS_SOMBRA: usize = 40;
/// Cuánto sube el rayo de la sombra por lo que avanza, contra la altura real de la luz:
/// más bajo alarga la sombra, que de frente es lo que separa dos planos.
const SUBIDA_SOMBRA: f64 = 0.3;
/// Medio ancho del cambio entre bandas (sobre N·L).
const SUAVIDAD: f32 = 0.05;
const RUIDO_LUZ: f32 = 0.05;
const RUIDO_COLOR: f32 = 0.045;
/// Ancho de la luz de borde, en fracción del lado.
const ANCHO_BORDE: f64 = 0.0045;

/// Lo que se guarda de cada muestra de la caja del muñeco.
#[derive(Default)]
pub struct Muestras {
    /// Normal (×32767) y ruido de la superficie (×32767).
    pub normal: Vec<[i16; 4]>,
    /// 0: vacía; pieza + 1; `TINTA`.
    pub id: Vec<u16>,
}

/// Caja en pixeles [x0, y0, x1, y1] y ancho del búfer en muestras.
#[derive(Clone, Copy)]
pub struct Zona {
    pub caja: [usize; 4],
    pub ancho_m: usize,
}

impl Zona {
    pub fn ancho(&self) -> usize {
        self.caja[2] - self.caja[0]
    }
    pub fn alto(&self) -> usize {
        self.caja[3] - self.caja[1]
    }
    /// Índice en el búfer completo de la muestra (x, y) de la caja.
    pub fn global(&self, x: usize, y: usize) -> usize {
        (y + self.caja[1] * MUESTREO) * self.ancho_m + x + self.caja[0] * MUESTREO
    }
    /// Índice en `Muestras` de la muestra `i` del búfer completo.
    pub fn local(&self, i: usize) -> usize {
        let (x, y) = (i % self.ancho_m, i / self.ancho_m);
        (y - self.caja[1] * MUESTREO) * self.ancho() * MUESTREO + x - self.caja[0] * MUESTREO
    }
}

/// La figura ya iluminada, por pixel de la caja.
#[derive(Default)]
pub struct Pintura {
    pub color: Vec<[f32; 3]>,
    /// 0: vacío; pieza + 1 si todo el pixel es de ella; `MIXTO`: orilla o línea, y su
    /// color queda en las muestras.
    pub id: Vec<u16>,
    /// Contraluz: su color y cuánto pesa. Va encima de las pinceladas, que lo cortarían
    /// en tramos.
    borde: Vec<[f32; 4]>,
}

impl Pintura {
    pub const MIXTO: u16 = u16::MAX;

    /// Pasa a las muestras los pixeles de una sola pieza.
    pub fn volcar(&self, zona: Zona, color: &mut [[u8; 4]]) {
        let w = zona.ancho();
        for (i, ((c, b), &id)) in self.color.iter().zip(&self.borde).zip(&self.id).enumerate() {
            if id == 0 || id == Pintura::MIXTO {
                continue;
            }
            let c = a_bytes(con_borde(*c, *b));
            for sy in 0..MUESTREO {
                let g = zona.global(i % w * MUESTREO, i / w * MUESTREO + sy);
                color[g..g + MUESTREO].fill(c);
            }
        }
    }
}

fn con_borde(c: [f32; 3], b: [f32; 4]) -> [f32; 3] {
    [0, 1, 2].map(|k| c[k] + (b[k] - c[k]) * b[3])
}

fn a_bytes(c: [f32; 3]) -> [u8; 4] {
    let [r, g, b] = c.map(|v| (v.clamp(0.0, 255.0) + 0.5) as u8);
    [r, g, b, 255]
}

pub fn a_i16(v: f64) -> i16 {
    (v * 32767.0) as i16
}

/// Ruido de valor en [-1, 1], pegado a la superficie por sus coordenadas de textura.
pub fn ruido(u: f64, v: f64, semilla: u32) -> f64 {
    let (iu, iv) = (u.floor(), v.floor());
    let suave = |t: f64| t * t * (3.0 - 2.0 * t);
    let (fu, fv) = (suave(u - iu), suave(v - iv));
    let nodo = |a: i32, b: i32| {
        let mut h = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77) ^ semilla;
        h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
        h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
        (h ^ (h >> 15)) as f64 / u32::MAX as f64 * 2.0 - 1.0
    };
    let (a, b) = (iu as i32, iv as i32);
    let arriba = nodo(a, b) * (1.0 - fu) + nodo(a + 1, b) * fu;
    let abajo = nodo(a, b + 1) * (1.0 - fu) + nodo(a + 1, b + 1) * fu;
    arriba * (1.0 - fv) + abajo * fv
}

pub fn escalon(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Promedio en cuadro de radio `r`, `pasadas` veces (tres se parecen a un gaussiano).
pub fn difuminar<const N: usize>(datos: &mut Vec<[f32; N]>, w: usize, h: usize, r: usize, pasadas: usize) {
    if r == 0 {
        return;
    }
    let mut otro = vec![[0.0f32; N]; datos.len()];
    for _ in 0..pasadas {
        // Filas y luego columnas, con suma corrida; lo de afuera cuenta como vacío.
        for (largo, cuantas, paso, salto) in [(w, h, 1, w), (h, w, w, 1)] {
            for j in 0..cuantas {
                let en = |i: usize| j * salto + i * paso;
                let mut suma = [0.0f64; N];
                for i in 0..r.min(largo) {
                    for k in 0..N {
                        suma[k] += datos[en(i)][k] as f64;
                    }
                }
                for i in 0..largo {
                    for k in 0..N {
                        if i + r < largo {
                            suma[k] += datos[en(i + r)][k] as f64;
                        }
                        if i > r {
                            suma[k] -= datos[en(i - r - 1)][k] as f64;
                        }
                        otro[en(i)][k] = (suma[k] / (2 * r + 1) as f64) as f32;
                    }
                }
            }
            std::mem::swap(datos, &mut otro);
        }
    }
}

/// Ilumina la figura (`color` trae el color del dibujo). Donde todo el pixel es de una
/// pieza se ilumina una vez, en `pintura`; en las orillas, cada muestra, en `color`.
/// `lado`: del muñeco, en muestras. `fondos`: qué piezas no reciben sombra de otras.
#[allow(clippy::too_many_arguments)]
pub fn iluminar(
    m: &Muestras,
    zona: Zona,
    profundidad: &[f32],
    color: &mut [[u8; 4]],
    luz: [f64; 3],
    lado: f64,
    e: &Estilo,
    pintura: &mut Pintura,
    fondos: &[bool],
) {
    let (w, h) = (zona.ancho(), zona.alto());
    let s = MUESTREO;
    let wm = w * s;
    let lado_px = lado / s as f64;

    // Por pixel: normal media, profundidad media y cobertura; y la más cercana con su pieza.
    let mut forma = vec![[0.0f32; 5]; w * h];
    let mut cerca = vec![(f32::NEG_INFINITY, 0u16); w * h];
    pintura.id.clear();
    pintura.id.resize(w * h, 0);
    pintura.color.clear();
    pintura.color.resize(w * h, [0.0; 3]);
    pintura.borde.clear();
    pintura.borde.resize(w * h, [0.0; 4]);
    type Junta<'a> = ((&'a mut [[f32; 5]], &'a mut [(f32, u16)]), &'a mut [u16]);
    let filas = forma
        .chunks_mut(w)
        .zip(cerca.chunks_mut(w))
        .zip(pintura.id.chunks_mut(w))
        .enumerate()
        .collect();
    hilos::repartir(filas, |(y, ((forma, cerca), ids)): (usize, Junta)| {
        for x in 0..w {
            let mut a = [0.0f32; 5];
            let mut c = (f32::NEG_INFINITY, 0u16);
            let primera = m.id[y * s * wm + x * s];
            let mut pareja = primera != TINTA;
            for sy in 0..s {
                for sx in 0..s {
                    let (mx, my) = (x * s + sx, y * s + sy);
                    let i = my * wm + mx;
                    let id = m.id[i];
                    pareja &= id == primera;
                    if id == 0 || id == TINTA {
                        continue;
                    }
                    let z = profundidad[zona.global(mx, my)];
                    let n = m.normal[i];
                    for k in 0..3 {
                        a[k] += n[k] as f32 / 32767.0;
                    }
                    a[3] += z;
                    a[4] += 1.0;
                    if z > c.0 {
                        c = (z, id);
                    }
                }
            }
            forma[x] = a;
            cerca[x] = c;
            ids[x] = if pareja { primera } else { Pintura::MIXTO };
        }
    });
    let propia = forma.clone();
    // Sin bandas el color es plano: ni la forma grande ni las sombras se usan.
    let con_luz = e.bandas >= 2;
    let radio_forma = if con_luz { lado_px * RADIO_FORMA } else { 0.0 };
    difuminar(
        &mut forma,
        w,
        h,
        radio_forma.round().max(if con_luz { 1.0 } else { 0.0 }) as usize,
        3,
    );

    // Sombra proyectada por pixel, caminando hacia la luz; luego se redondea.
    let largo = lado_px * LARGO_SOMBRA;
    let plano = (luz[0] * luz[0] + luz[1] * luz[1]).sqrt().max(1e-6);
    let dir = [luz[0] / plano, luz[1] / plano];
    let subida = luz[2].max(0.0) / plano * SUBIDA_SOMBRA;
    let margen = 1.5 * s as f64;
    let mut sombra = vec![[0.0f32; 1]; w * h];
    let filas = sombra.chunks_mut(w).enumerate().filter(|_| con_luz).collect();
    hilos::repartir(filas, |(y, fila): (usize, &mut [[f32; 1]])| {
        for (x, tapado) in fila.iter_mut().enumerate() {
            let i = y * w + x;
            if propia[i][4] == 0.0 || fondos[cerca[i].1 as usize - 1] {
                continue;
            }
            let z0 = (propia[i][3] / propia[i][4]) as f64;
            let id = cerca[i].1;
            for p in 1..=PASOS_SOMBRA {
                let t = largo * p as f64 / PASOS_SOMBRA as f64;
                let (qx, qy) = (x as f64 + 0.5 + dir[0] * t, y as f64 + 0.5 + dir[1] * t);
                if qx < 0.0 || qy < 0.0 || qx >= w as f64 || qy >= h as f64 {
                    break;
                }
                let (z, otro) = cerca[qy as usize * w + qx as usize];
                if otro != 0 && otro != id && z as f64 > z0 + margen + t * s as f64 * subida {
                    tapado[0] = 1.0;
                    break;
                }
            }
        }
    });
    if con_luz {
        difuminar(&mut sombra, w, h, (lado_px * 0.0025).round().max(1.0) as usize, 2);
    }

    let bandas = e.bandas.min(8);
    let tinte = [0, 1, 2].map(|k| e.sombra.0[k] as f32 / 255.0);
    let luz_f = luz.map(|v| v as f32);
    let calido = e.color_luz.map_or([1.03f32, 1.0, 0.955], |c| {
        [0, 1, 2].map(|k| c.0[k] as f32 / 255.0 * 1.06)
    });
    let medio = {
        let v = [luz[0], luz[1], luz[2] + 1.0];
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        v.map(|c| (c / l) as f32)
    };
    let ancho_borde = lado * ANCHO_BORDE;
    let contra = [
        (-dir[0] * ancho_borde).round() as i64,
        (-dir[1] * ancho_borde * 0.4).round() as i64,
    ];
    let salto = (lado * 0.06) as f32;
    let escala_oclusion = (lado * 0.05) as f32;
    // Con pinceladas, el corte de la luz lo rompen ellas: sin ruido queda limpio.
    let con_ruido = if e.pinceladas > 0.0 { 0.0 } else { 1.0 };
    // Donde el cuadro corta la figura no hay orilla: sigue fuera de él.
    let cortada = [
        zona.caja[0] == 0,
        zona.caja[1] == 0,
        zona.caja[2] * s == zona.ancho_m,
        zona.caja[3] * s * zona.ancho_m == profundidad.len(),
    ];
    // Si del lado opuesto a la luz, a un ancho de borde, la figura se acaba o cae.
    let a_contraluz = |mx: usize, my: usize, z: f32| -> bool {
        let sigue = |veces: i64| {
            let (qx, qy) = (mx as i64 + contra[0] * veces, my as i64 + contra[1] * veces);
            let fuera = [qx < 0, qy < 0, qx >= wm as i64, qy >= (h * s) as i64];
            fuera.iter().zip(&cortada).any(|(f, c)| *f && *c)
        };
        let mira = |veces: i64| -> Option<(u16, f32)> {
            let (qx, qy) = (mx as i64 + contra[0] * veces, my as i64 + contra[1] * veces);
            if qx < 0 || qy < 0 || qx >= wm as i64 || qy >= (h * s) as i64 {
                return None;
            }
            let (qx, qy) = (qx as usize, qy as usize);
            Some((m.id[qy * wm + qx], profundidad[zona.global(qx, qy)]))
        };
        // Si ahí cae la línea, se mira del otro lado de ella.
        let (q, veces) = match mira(1) {
            Some((TINTA, _)) => (mira(2), 2),
            q => (q, 1),
        };
        !sigue(veces) && q.is_none_or(|(j, zq)| j == 0 || j != TINTA && zq < z - salto)
    };
    // `x`, `y`: el lugar en pixeles de la caja, con fracción.
    let pintar = |x: f32, y: f32, base: [f32; 3], n: [f32; 4], z: f32| -> [f32; 3] {
        let ruido = n[3] * con_ruido;
        let f = forma[y as usize * w + x as usize];
        let lf = (f[0] * f[0] + f[1] * f[1] + f[2] * f[2]).sqrt().max(1e-6);
        let mut nn = [0, 1, 2].map(|k| n[k] * (1.0 - CONJUNTO) + f[k] / lf * CONJUNTO);
        let l = (nn[0] * nn[0] + nn[1] * nn[1] + nn[2] * nn[2]).sqrt().max(1e-6);
        nn = nn.map(|c| c / l);
        let d = nn[0] * luz_f[0] + nn[1] * luz_f[1] + nn[2] * luz_f[2] + RUIDO_LUZ * ruido;
        let mut t = if bandas >= 2 {
            let b = bandas as f32;
            (1..bandas)
                .map(|j| escalon(j as f32 / b - SUAVIDAD, j as f32 / b + SUAVIDAD, d))
                .sum::<f32>()
                / (b - 1.0)
        } else {
            1.0
        };
        // Entre centros de pixel, para que el corte siga la muestra y no el pixel.
        let sombreado = {
            let (fx, fy) = ((x - 0.5).max(0.0), (y - 0.5).max(0.0));
            let (ax, ay) = (fx as usize, fy as usize);
            let (bx, by) = ((ax + 1).min(w - 1), (ay + 1).min(h - 1));
            let (tx, ty) = (fx - ax as f32, fy - ay as f32);
            let en = |x: usize, y: usize| sombra[y * w + x][0];
            let a = en(ax, ay) * (1.0 - tx) + en(bx, ay) * tx;
            let b = en(ax, by) * (1.0 - tx) + en(bx, by) * tx;
            escalon(0.3, 0.7, a * (1.0 - ty) + b * ty)
        };
        if bandas >= 2 {
            t *= 1.0 - 0.9 * sombreado;
        }
        let id = cerca[y as usize * w + x as usize].1;
        let oclusion = if bandas >= 2 && f[4] > 0.0 && !fondos[id as usize - 1] {
            escalon(0.0, 1.0, (f[3] / f[4] - z) / escala_oclusion)
        } else {
            0.0
        };
        let mut c = [0.0f32; 3];
        for k in 0..3 {
            let luz = tinte[k] + (1.0 - tinte[k]) * t;
            let oc = 1.0 - oclusion * 0.55 * (1.0 - tinte[k]);
            c[k] = base[k] * luz * oc * (1.0 + (calido[k] - 1.0) * t) * (1.0 + RUIDO_COLOR * ruido);
        }
        // El paso de luz a sombra se satura, como en la piel o al pintar húmedo.
        let gris = 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
        let saturar = 1.0 + 0.45 * 4.0 * t * (1.0 - t);
        for v in &mut c {
            *v = gris + (*v - gris) * saturar;
        }
        if e.brillo {
            let b = n[0] * medio[0] + n[1] * medio[1] + n[2] * medio[2];
            let b = escalon(0.975, 0.995, b + 0.01 * ruido) * 0.12 * t;
            for v in &mut c {
                *v += (255.0 - *v) * b;
            }
        }
        c
    };
    let borde = |base: [f32; 3], contraluz: f32| -> [f32; 4] {
        let frio = [176.0f32, 206.0, 255.0];
        let c = [0, 1, 2].map(|k| 0.45 * base[k] + 0.55 * frio[k]);
        [c[0], c[1], c[2], 0.6 * contraluz]
    };
    let ids = &pintura.id;
    let renglon = s * zona.ancho_m;
    let filas = pintura
        .color
        .chunks_mut(w)
        .zip(pintura.borde.chunks_mut(w))
        .zip(color[zona.caja[1] * renglon..].chunks_mut(renglon))
        .enumerate()
        .collect();
    type Fila<'a> = ((&'a mut [[f32; 3]], &'a mut [[f32; 4]]), &'a mut [[u8; 4]]);
    hilos::repartir(filas, |(y, ((colores, bordes), muestras)): (usize, Fila)| {
        for x in 0..w {
            let pid = ids[y * w + x];
            if pid == 0 {
                continue;
            }
            let entero = pid != Pintura::MIXTO;
            let total = (s * s) as f32;
            let (mut base, mut n, mut z, mut contraluz) = ([0.0f32; 3], [0.0f32; 4], 0.0f32, 0.0f32);
            for sy in 0..s {
                for sx in 0..s {
                    let (mx, my) = (x * s + sx, y * s + sy);
                    let i = my * wm + mx;
                    if !entero && (m.id[i] == 0 || m.id[i] == TINTA) {
                        continue;
                    }
                    let g = zona.global(mx, my);
                    let propia = g - (y + zona.caja[1]) * s * zona.ancho_m;
                    let b = [0, 1, 2].map(|k| muestras[propia][k] as f32);
                    let nm = m.normal[i].map(|c| c as f32 / 32767.0);
                    let zm = profundidad[g];
                    let cm = (e.borde && a_contraluz(mx, my, zm)) as u8 as f32;
                    if entero {
                        for k in 0..3 {
                            base[k] += b[k] / total;
                        }
                        for k in 0..4 {
                            n[k] += nm[k] / total;
                        }
                        z += zm / total;
                        contraluz += cm / total;
                    } else {
                        let (fx, fy) = ((mx as f32 + 0.5) / s as f32, (my as f32 + 0.5) / s as f32);
                        muestras[propia] = a_bytes(con_borde(pintar(fx, fy, b, nm, zm), borde(b, cm)));
                    }
                }
            }
            if entero {
                colores[x] = pintar(x as f32 + 0.5, y as f32 + 0.5, base, n, z);
                bordes[x] = borde(base, contraluz);
            }
        }
    });
}
