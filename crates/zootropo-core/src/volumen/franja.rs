//! Una franja de renglones de muestras: la superficie y el casco de cada pieza con
//! z-buffer, sombreados con bandas (vinilo) o guardados para el acabado pintado.

use super::lienzo::{Estilo, Puesta};
use super::pose::{normalizar, punto3};
use super::{MUESTREO, acabado};
use crate::color::saturacion;
use crate::hilos;
use crate::ruido::ruido;

/// Pendiente (tangente) hasta la que un bisel cuenta como su cara plana.
const CARA_LISA: f64 = 0.12;
/// Umbral del brillo especular sobre N·H (el de P1).
const BRILLO_UMBRAL: f64 = 0.985;
/// Luz de borde donde la normal se aleja de la vista: 1 − n_z por encima de esto.
const BORDE_UMBRAL: f64 = 0.72;

/// Una franja: sus renglones de muestras [desde, hasta) y sus búferes.
pub(super) struct Franja<'a> {
    desde: usize,
    hasta: usize,
    profundidad: &'a mut [f32],
    color: &'a mut [[u8; 4]],
    normal: &'a mut [[i16; 4]],
    id: &'a mut [u16],
    raya: &'a mut [[f32; 4]],
}

/// Las franjas de la caja, cada una con su parte de los búferes. Sin acabado pintado no
/// hay muestras que guardar: cada franja lleva vacías.
pub(super) fn franjas<'a>(
    profundidad: &'a mut [f32],
    color: &'a mut [[u8; 4]],
    muestras: &'a mut acabado::Muestras,
    zona: acabado::Zona,
) -> Vec<Franja<'a>> {
    let acabado::Zona { caja, ancho_m } = zona;
    let alto = hilos::franja(zona.alto()) * MUESTREO;
    let (arriba, abajo) = (caja[1] * MUESTREO, caja[3] * MUESTREO);
    let ancho_z = zona.ancho() * MUESTREO;
    let mut normales = muestras.normal.chunks_mut(alto * ancho_z);
    let mut ids = muestras.id.chunks_mut(alto * ancho_z);
    let mut rayas = muestras.raya.chunks_mut(alto * ancho_z);
    profundidad[arriba * ancho_m..abajo * ancho_m]
        .chunks_mut(alto * ancho_m)
        .zip(color[arriba * ancho_m..abajo * ancho_m].chunks_mut(alto * ancho_m))
        .enumerate()
        .map(|(i, (profundidad, color))| Franja {
            desde: arriba + i * alto,
            hasta: (arriba + (i + 1) * alto).min(abajo),
            profundidad,
            color,
            normal: normales.next().unwrap_or_default(),
            id: ids.next().unwrap_or_default(),
            raya: rayas.next().unwrap_or_default(),
        })
        .collect()
}

/// Lo que comparten todas las franjas de un cuadro.
pub(super) struct Pasada<'a> {
    pub(super) puestas: &'a [Puesta<'a>],
    pub(super) cascos: &'a [Vec<([f64; 3], bool)>],
    pub(super) estilo: &'a Estilo,
    pub(super) luz: [f64; 3],
    pub(super) medio: [f64; 3],
    pub(super) pintado: bool,
    pub(super) grano: f64,
    pub(super) caja: [usize; 4],
    pub(super) ancho_m: usize,
    /// Por id de puesta (0: vacía), su piel y su sesgo en muestras de pantalla.
    pub(super) pieles: Vec<(usize, f32)>,
}

/// La prueba de profundidad: quién ganó cada muestra y de qué piel es cada pieza.
/// Entre piezas de la misma piel se comparan las superficies sin sesgo, así se unen;
/// con las demás, con él, como dibujó el artista.
struct Prueba<'a> {
    dueno: Vec<u16>,
    pieles: &'a [(usize, f32)],
}

impl Prueba<'_> {
    fn gana(&self, i: usize, z: f32, guardada: f32, id: u16) -> bool {
        let d = self.dueno[i];
        if d == id || d == 0 || self.pieles[d as usize].0 != self.pieles[id as usize].0 {
            return z > guardada;
        }
        z - self.pieles[id as usize].1 > guardada - self.pieles[d as usize].1
    }
}

impl Pasada<'_> {
    /// Dibuja una franja: primero la superficie y luego el casco, que casi todo queda
    /// detrás y no escribe.
    pub(super) fn franja(&self, f: Franja) {
        let Franja {
            desde,
            hasta,
            profundidad,
            color,
            normal,
            id: ids,
            raya,
        } = f;
        let tam = (self.ancho_m, desde, hasta);
        // Dentro de la franja los renglones empiezan en cero.
        let propia = acabado::Zona {
            caja: [self.caja[0], 0, self.caja[2], 0],
            ancho_m: self.ancho_m,
        };
        let mut prueba = Prueba {
            dueno: vec![0; profundidad.len()],
            pieles: &self.pieles,
        };
        self.superficie(profundidad, color, (normal, &mut *ids, raya), tam, propia, &mut prueba);
        self.casco(profundidad, color, ids, tam, propia, &mut prueba);
    }

    /// De la pieza de arriba a la de abajo: lo que queda tapado falla la prueba de
    /// profundidad antes de sombrearse.
    fn superficie(
        &self,
        profundidad: &mut [f32],
        color: &mut [[u8; 4]],
        (normal, ids, raya): (&mut [[i16; 4]], &mut [u16], &mut [[f32; 4]]),
        tam: (usize, usize, usize),
        propia: acabado::Zona,
        prueba: &mut Prueba,
    ) {
        let Pasada {
            puestas,
            estilo,
            luz,
            medio,
            pintado,
            grano,
            ..
        } = *self;
        let (_, desde, hasta) = tam;
        // Desde qué saturación un color no se raya; en 0, ninguno.
        let conserva = estilo.rayado.map_or(0.0, |r| r.color as f32);
        for p in puestas.iter().rev() {
            let (pieza, id) = (p.pieza, p.id);
            let tex = &pieza.textura;
            for (j, t) in pieza.triangulos.iter().enumerate() {
                let idx = [t[0] as usize, t[1] as usize, t[2] as usize];
                let v = idx.map(|i| p.pantalla[i]);
                if !toca(v, desde, hasta) {
                    continue;
                }
                let z = if j < pieza.frente { p.eje_z } else { p.eje_z.map(|c| -c) };
                let n = idx.map(|i| p.horizontal[i]);
                let cb = idx.map(|i| p.comba[i]);
                let u = idx.map(|i| pieza.vertices[i].u);
                let uv = idx.map(|i| pieza.vertices[i].uv);
                let alto = idx.map(|i| pieza.vertices[i].p[2]);
                rasterizar(profundidad, tam, v, true, (&mut *prueba, id), |i, b| {
                    let base = match estilo.color {
                        Some(c) => c.0,
                        None => {
                            let u = b[0] * uv[0][0] + b[1] * uv[1][0] + b[2] * uv[2][0];
                            let w = b[0] * uv[0][1] + b[1] * uv[1][1] + b[2] * uv[2][1];
                            let x = (u.max(0.0) as usize).min(tex.ancho as usize - 1);
                            let y = (w.max(0.0) as usize).min(tex.alto as usize - 1);
                            tex.pixeles[y * tex.ancho as usize + x]
                        }
                    };
                    let h = (2.0 * (b[0] * u[0] + b[1] * u[1] + b[2] * u[2]).max(0.0)).sqrt();
                    let nn = [
                        b[0] * n[0][0] + b[1] * n[1][0] + b[2] * n[2][0] + h * z[0],
                        b[0] * n[0][1] + b[1] * n[1][1] + b[2] * n[2][1] + h * z[1],
                        b[0] * n[0][2] + b[1] * n[1][2] + b[2] * n[2][2] + h * z[2],
                    ];
                    // En la cara plana de un bisel la normal es una sola: con brillo o luz
                    // de borde se encendería entera de golpe al girar.
                    let lisa = pieza.con_cara && {
                        let a = [nn[0] - h * z[0], nn[1] - h * z[1], nn[2] - h * z[2]];
                        punto3(a, a) < CARA_LISA * CARA_LISA * h * h
                    };
                    let nn = [0, 1, 2].map(|k| nn[k] + b[0] * cb[0][k] + b[1] * cb[1][k] + b[2] * cb[2][k]);
                    if !raya.is_empty() {
                        // Dónde cae en el dibujo, a qué altura y cuán claro es su color sin luz.
                        let u = b[0] * uv[0][0] + b[1] * uv[1][0] + b[2] * uv[2][0];
                        let w = b[0] * uv[0][1] + b[1] * uv[1][1] + b[2] * uv[2][1];
                        let z = b[0] * alto[0] + b[1] * alto[1] + b[2] * alto[2];
                        let claro = if pieza.luz_propia || conserva > 0.0 && saturacion(base) >= conserva {
                            0.0
                        } else {
                            (0.3 * base[0] as f32 + 0.59 * base[1] as f32 + 0.11 * base[2] as f32) / 255.0
                        };
                        raya[propia.local(i)] = [u as f32, w as f32, z as f32, claro];
                    }
                    if pintado {
                        let u = (b[0] * uv[0][0] + b[1] * uv[1][0] + b[2] * uv[2][0]) / grano;
                        let w = (b[0] * uv[0][1] + b[1] * uv[1][1] + b[2] * uv[2][1]) / grano;
                        // Manchas alargadas, como pasadas de pincel, más un grano fino.
                        let r = 0.65 * ruido(u * 1.6 + w * 0.5, w * 0.6, id as u32)
                            + 0.35 * ruido(u * 5.0, w * 3.0, id as u32 + 77);
                        let n = normalizar(nn);
                        let l = propia.local(i);
                        normal[l] = [n[0], n[1], n[2], r].map(acabado::a_i16);
                        ids[l] = id;
                        color[i] = base;
                    } else {
                        color[i] = if pieza.luz_propia { base } else { sombrear(base, nn, luz, medio, estilo, !lisa) };
                    }
                });
            }
        }
    }

    /// El casco de cada pieza, en tinta o, pintado y sin `linea_tinta`, del color de su
    /// pieza oscurecido.
    fn casco(
        &self,
        profundidad: &mut [f32],
        color: &mut [[u8; 4]],
        ids: &mut [u16],
        tam: (usize, usize, usize),
        propia: acabado::Zona,
        prueba: &mut Prueba,
    ) {
        let (_, desde, hasta) = tam;
        let (estilo, pintado) = (self.estilo, self.pintado);
        let tinta = estilo.tinta.0;
        for (p, casco) in self.puestas.iter().zip(self.cascos) {
            let (pieza, tex) = (p.pieza, &p.pieza.textura);
            for t in &pieza.triangulos {
                let c = t.map(|i| casco[i as usize]);
                let v = c.map(|c| c.0);
                // Lo que mira muy hacia atrás queda detrás del frente de su pieza.
                if c.iter().all(|c| c.1) || !toca(v, desde, hasta) {
                    continue;
                }
                if !pintado {
                    rasterizar(profundidad, tam, v, false, (&mut *prueba, p.id), |i, _| color[i] = tinta);
                    continue;
                }
                // La línea es el color de su pieza, oscurecido hacia la tinta; o la tinta.
                let linea = if estilo.linea_tinta {
                    [tinta[0], tinta[1], tinta[2]]
                } else {
                    let [x, y] = pieza.vertices[t[0] as usize].uv;
                    let x = (x.max(0.0) as usize).min(tex.ancho as usize - 1);
                    let y = (y.max(0.0) as usize).min(tex.alto as usize - 1);
                    let c = estilo.color.map_or(tex.pixeles[y * tex.ancho as usize + x], |c| c.0);
                    [0, 1, 2].map(|k| ((c[k] as u32 * 30 + tinta[k] as u32 * 70) / 100) as u8)
                };
                rasterizar(profundidad, tam, v, false, (&mut *prueba, p.id), |i, _| {
                    color[i] = [linea[0], linea[1], linea[2], 255];
                    ids[propia.local(i)] = acabado::TINTA;
                });
            }
        }
    }
}

/// Si el triángulo puede tener muestras en esos renglones.
fn toca(v: [[f64; 3]; 3], desde: usize, hasta: usize) -> bool {
    let (a, b) = (v[0][1].min(v[1][1]).min(v[2][1]), v[0][1].max(v[1][1]).max(v[2][1]));
    b >= desde as f64 && a <= hasta as f64
}

/// Rellena las muestras cuyo centro cae dentro del triángulo y pasa el z-buffer.
/// Solo los renglones [desde, hasta); `profundidad` empieza en `desde`.
/// `escribir` recibe la muestra (contada igual) y sus coordenadas baricéntricas.
/// Con `frente`, solo si se ve de frente (área positiva); si no, solo de espaldas.
/// La regla arriba-izquierda evita pintar dos veces una arista compartida.
fn rasterizar(
    profundidad: &mut [f32],
    (ancho_m, desde, hasta): (usize, usize, usize),
    v: [[f64; 3]; 3],
    frente: bool,
    (prueba, id): (&mut Prueba, u16),
    mut escribir: impl FnMut(usize, [f64; 3]),
) {
    let area = (v[1][0] - v[0][0]) * (v[2][1] - v[0][1]) - (v[1][1] - v[0][1]) * (v[2][0] - v[0][0]);
    if area == 0.0 || (area > 0.0) != frente {
        return;
    }
    // Siempre en el sentido positivo para las funciones de arista.
    let v = if area > 0.0 { v } else { [v[0], v[2], v[1]] };
    let area = area.abs();
    let w = ancho_m as f64;
    let x0 = v.iter().map(|p| p[0]).fold(f64::MAX, f64::min).max(0.0);
    let x1 = v.iter().map(|p| p[0]).fold(f64::MIN, f64::max).min(w);
    let y0 = v.iter().map(|p| p[1]).fold(f64::MAX, f64::min).max(desde as f64);
    let y1 = v.iter().map(|p| p[1]).fold(f64::MIN, f64::max).min(hasta as f64);
    if x0 > x1 || y0 > y1 {
        return;
    }
    // Arista de a a b; con y hacia abajo y área positiva, adentro es positivo.
    let arista = |a: [f64; 3], b: [f64; 3], px: f64, py: f64| (b[0] - a[0]) * (py - a[1]) - (b[1] - a[1]) * (px - a[0]);
    // Una arista compartida va en sentidos opuestos en sus dos triángulos: solo uno
    // de los dos sentidos la incluye.
    let incluye = |a: [f64; 3], b: [f64; 3]| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        (dy == 0.0 && dx > 0.0) || dy < 0.0
    };
    let aristas = [(v[1], v[2]), (v[2], v[0]), (v[0], v[1])];
    let incl = aristas.map(|(a, b)| incluye(a, b));
    // Muestras con centro (i + 0.5) dentro de la caja.
    let (xa, xb) = ((x0 - 0.5).ceil().max(0.0), (x1 - 0.5).floor());
    let (ya, yb) = ((y0 - 0.5).ceil().max(0.0), (y1 - 0.5).floor());
    if xb < xa || yb < ya {
        return;
    }
    for y in ya as usize..=(yb as usize).min(hasta - 1) {
        let py = y as f64 + 0.5;
        for x in xa as usize..=xb as usize {
            let px = x as f64 + 0.5;
            let e = [0, 1, 2].map(|k| arista(aristas[k].0, aristas[k].1, px, py));
            if (0..3).any(|k| e[k] < 0.0 || (e[k] == 0.0 && !incl[k])) {
                continue;
            }
            let b = [e[0] / area, e[1] / area, e[2] / area];
            let z = (b[0] * v[0][2] + b[1] * v[1][2] + b[2] * v[2][2]) as f32;
            let i = (y - desde) * ancho_m + x;
            if prueba.gana(i, z, profundidad[i], id) {
                profundidad[i] = z;
                prueba.dueno[i] = id;
                escribir(i, b);
            }
        }
    }
}

/// Bandas entre el color por el tinte de sombra y el color, más brillo y luz de borde.
/// `n` es la normal interpolada, sin normalizar; sin `reflejos`, solo las bandas.
fn sombrear(base: [u8; 4], n: [f64; 3], luz: [f64; 3], medio: [f64; 3], e: &Estilo, reflejos: bool) -> [u8; 4] {
    let largo = punto3(n, n).sqrt();
    let inv = if largo > 0.0 { 1.0 / largo } else { 0.0 };
    let d = (punto3(n, luz) * inv).max(0.0);
    let t = if e.bandas >= 2 {
        let b = e.bandas.min(8) as f64;
        // d ≥ 0: truncar es el piso.
        ((d * b) as u32).min(e.bandas.min(8) - 1) as f64 / (b - 1.0)
    } else {
        1.0
    };
    let mut c = [0.0f64; 3];
    for k in 0..3 {
        let f = e.sombra.0[k] as f64 / 255.0;
        c[k] = base[k] as f64 * (f + (1.0 - f) * t);
    }
    if reflejos && e.borde && d > 0.0 && 1.0 - n[2] * inv > BORDE_UMBRAL {
        let borde = [255.0, 206.0, 160.0];
        for k in 0..3 {
            c[k] += (borde[k] - c[k]) * 0.6;
        }
    }
    if reflejos && e.brillo && punto3(n, medio) * inv > BRILLO_UMBRAL {
        c = [255.0; 3];
    }
    // Todos en [0, 255]: sumar 0.5 y truncar redondea.
    [(c[0] + 0.5) as u8, (c[1] + 0.5) as u8, (c[2] + 0.5) as u8, 255]
}
