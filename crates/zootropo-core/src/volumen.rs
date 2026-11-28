//! Piezas con profundidad (v2): una silueta se infla por Poisson sobre una malla que
//! sigue su contorno y se dibuja con un rasterizador propio en CPU, con z-buffer,
//! bandas de luz, brillo, luz de borde y contorno de casco invertido.
//!
//! Todo en `f64` con sumas en orden fijo y senos de `libm`: el mismo cuadro da los
//! mismos bytes en nativo y en WASM (RNF-V2-01). La cámara es ortográfica.

pub mod malla;

use crate::Result;
use crate::color::Rgba;
use crate::raster::Imagen;
use malla::Malla;

/// Muestras por lado de cada pixel: 3 × 3 da 10 niveles de cobertura en la orilla.
pub const MUESTREO: usize = 3;
/// Umbral del brillo especular sobre N·H (el de P1).
const BRILLO_UMBRAL: f64 = 0.985;
/// Luz de borde donde la normal se aleja de la vista: 1 − n_z por encima de esto.
const BORDE_UMBRAL: f64 = 0.72;
/// El contorno se empuja hacia el fondo esta fracción del lado de la pieza, para que
/// no asome donde la superficie se ve de canto (P1).
const EMPUJE_CONTORNO: f64 = 0.004;

/// Vértice del muñeco: posición y normal con el origen en el centro de la caja de la
/// silueta, x a la derecha, y hacia abajo y z hacia quien mira (con giro 0).
#[derive(Debug, Clone, Copy)]
struct Vertice {
    p: [f64; 3],
    n: [f64; 3],
    /// Pixel de la imagen del que sale su color.
    uv: [f64; 2],
    /// u de Poisson y su gradiente: la normal de cada muestra se arma con ellos
    /// interpolados, (−∇u, ±sqrt(2u)). En un disco ∇u es lineal y sale exacta; con la
    /// normal interpolada, el corte de las bandas quedaba en facetas.
    u: f64,
    g: [f64; 2],
}

/// Una pieza inflada: frente, espalda en espejo y la costura compartida en z = 0.
pub struct Pieza {
    vertices: Vec<Vertice>,
    /// Frente y espalda, con el área proyectada positiva cuando se ven de frente.
    triangulos: Vec<[u32; 3]>,
    /// Los primeros `frente` triángulos son del frente; los demás, de la espalda.
    frente: usize,
    /// Lado mayor de la caja de la silueta, en pixeles de la imagen.
    pub lado: f64,
    textura: Imagen,
}

/// Cómo se ve la pieza en un cuadro.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vista {
    /// Grados alrededor del eje vertical; positivo, la cara gira hacia la derecha de
    /// quien mira.
    pub giro: f64,
    /// Grados alrededor del eje horizontal; positivo, la cara mira hacia arriba.
    pub inclinacion: f64,
    /// Pixeles de pantalla por pixel de la imagen.
    pub escala: f64,
    /// Centro de la pieza en pantalla, en pixeles.
    pub centro: [f64; 2],
    /// Multiplica la altura de Poisson: 1 infla un disco como semiesfera.
    pub grosor: f64,
}

/// Luz y acabado (RF-V2-08). Los colores van sin premultiplicar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Estilo {
    /// Hacia dónde está la luz, en grados: azimut desde el frente (positivo a la
    /// derecha) y altura sobre el horizonte.
    pub luz: [f64; 2],
    /// 0 apaga las bandas (sombreado plano con el color base); si no, de 2 a 8.
    pub bandas: u32,
    pub brillo: bool,
    pub borde: bool,
    /// Grosor del contorno en pixeles de pantalla; 0 lo apaga.
    pub contorno: f64,
    /// `None`: el color de la imagen en cada punto.
    pub color: Option<Rgba>,
    /// Tinte que multiplica al color en la banda más oscura.
    pub sombra: Rgba,
    pub tinta: Rgba,
}

impl Default for Estilo {
    fn default() -> Self {
        Estilo {
            luz: [-40.0, 35.0],
            bandas: 3,
            brillo: true,
            borde: true,
            contorno: 3.0,
            color: Some(Rgba([242, 234, 216, 255])),
            sombra: Rgba([88, 80, 128, 255]),
            tinta: Rgba([16, 14, 20, 255]),
        }
    }
}

impl Pieza {
    /// Infla la silueta de la imagen (por alfa, o lo que no es del color de la esquina).
    pub fn de_imagen(img: &Imagen) -> Result<Pieza> {
        let malla = Malla::de_imagen(img)?;
        Ok(Pieza::de_malla(&malla, textura_extendida(img)))
    }

    pub fn de_malla(m: &Malla, textura: Imagen) -> Pieza {
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for p in &m.puntos {
            x0 = x0.min(p[0]);
            y0 = y0.min(p[1]);
            x1 = x1.max(p[0]);
            y1 = y1.max(p[1]);
        }
        let c = [(x0 + x1) / 2.0, (y0 + y1) / 2.0];
        let n = m.puntos.len();
        // Frente: índices 0..n. Espalda: n..2n, salvo el borde, que es el mismo vértice.
        let mut vertices = Vec::with_capacity(2 * n);
        let mut espalda = vec![0u32; n];
        for i in 0..n {
            let h = (2.0 * m.u[i]).sqrt();
            let [gx, gy] = m.gradiente[i];
            // Normal de z = sqrt(2u): proporcional a (−∇u, sqrt(2u)). En el borde
            // queda horizontal y sin dividir entre cero.
            let nn = normalizar([-gx, -gy, h]);
            let [x, y] = m.puntos[i];
            vertices.push(Vertice {
                p: [x - c[0], y - c[1], h],
                n: nn,
                uv: [x, y],
                u: m.u[i],
                g: m.gradiente[i],
            });
        }
        for i in 0..n {
            if m.en_borde[i] {
                espalda[i] = i as u32;
                vertices[i].p[2] = 0.0;
                vertices[i].n[2] = 0.0;
                vertices[i].n = normalizar(vertices[i].n);
            } else {
                espalda[i] = vertices.len() as u32;
                let v = vertices[i];
                vertices.push(Vertice {
                    p: [v.p[0], v.p[1], -v.p[2]],
                    n: [v.n[0], v.n[1], -v.n[2]],
                    uv: v.uv,
                    ..v
                });
            }
        }
        let mut triangulos = m.triangulos.clone();
        let frente = triangulos.len();
        // La espalda, al revés: vista de frente queda de espaldas.
        triangulos.extend(
            m.triangulos
                .iter()
                .map(|t| [espalda[t[0] as usize], espalda[t[2] as usize], espalda[t[1] as usize]]),
        );
        Pieza {
            vertices,
            triangulos,
            frente,
            lado: (x1 - x0).max(y1 - y0),
            textura,
        }
    }

    pub fn triangulos(&self) -> usize {
        self.triangulos.len()
    }
}

/// La imagen con el color de la silueta corrido unos pixeles hacia afuera: el
/// contorno suavizado puede caer medio pixel fuera y no debe tomar el fondo.
fn textura_extendida(img: &Imagen) -> Imagen {
    let (w, h) = (img.ancho as usize, img.alto as usize);
    let mut dentro = malla::silueta(img);
    let mut t = img.clone();
    for _ in 0..3 {
        let antes = dentro.clone();
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                if antes[i] {
                    continue;
                }
                // Primer vecino de adentro en orden fijo.
                for (dx, dy) in [(1isize, 0isize), (-1, 0), (0, 1), (0, -1)] {
                    let (nx, ny) = (x as isize + dx, y as isize + dy);
                    if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h {
                        let j = ny as usize * w + nx as usize;
                        if antes[j] {
                            t.pixeles[i] = t.pixeles[j];
                            dentro[i] = true;
                            break;
                        }
                    }
                }
            }
        }
    }
    t
}

fn normalizar([x, y, z]: [f64; 3]) -> [f64; 3] {
    let l = (x * x + y * y + z * z).sqrt();
    if l > 0.0 {
        [x / l, y / l, z / l]
    } else {
        [0.0, 0.0, 1.0]
    }
}

fn punto3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Giro (eje vertical) y luego inclinación (eje horizontal). Con los dos en 0 es la
/// identidad exacta.
#[derive(Clone, Copy)]
struct Rotacion {
    giro: (f64, f64),
    incl: (f64, f64),
}

impl Rotacion {
    fn de(v: &Vista) -> Self {
        Rotacion {
            giro: libm::sincos(v.giro.to_radians()),
            incl: libm::sincos(v.inclinacion.to_radians()),
        }
    }

    fn aplicar(&self, [x, y, z]: [f64; 3]) -> [f64; 3] {
        let ((sg, cg), (si, ci)) = (self.giro, self.incl);
        let (x1, z1) = (x * cg + z * sg, -x * sg + z * cg);
        // y hacia abajo: inclinar hacia arriba sube lo que está al frente.
        let (y2, z2) = (y * ci - z1 * si, y * si + z1 * ci);
        [x1, y2, z2]
    }
}

/// Búferes del rasterizador, reusados entre cuadros.
pub struct Lienzo {
    ancho: usize,
    alto: usize,
    profundidad: Vec<f32>,
    color: Vec<[u8; 4]>,
}

impl Lienzo {
    pub fn new(ancho: u32, alto: u32) -> Lienzo {
        let (a, h) = (ancho as usize * MUESTREO, alto as usize * MUESTREO);
        Lienzo {
            ancho: ancho as usize,
            alto: alto as usize,
            profundidad: vec![f32::NEG_INFINITY; a * h],
            color: vec![[0; 4]; a * h],
        }
    }

    /// Dibuja la pieza y deja el resultado en `salida` (RGBA premultiplicado, ancho ×
    /// alto, lo que no es pieza transparente).
    pub fn dibujar(&mut self, pieza: &Pieza, vista: &Vista, estilo: &Estilo, salida: &mut [u8]) {
        let s = MUESTREO as f64;
        let rot = Rotacion::de(vista);
        let (cx, cy) = (vista.centro[0] * s, vista.centro[1] * s);
        let k = vista.escala * s;
        let grosor = vista.grosor.max(0.0);
        let a_pantalla = |p: [f64; 3]| -> [f64; 3] {
            let q = rot.aplicar([p[0], p[1], p[2] * grosor]);
            [cx + q[0] * k, cy + q[1] * k, q[2] * k]
        };
        // La normal de z·g: (n_x·g, n_y·g, n_z) normalizada.
        let normal = |n: [f64; 3]| rot.aplicar(normalizar([n[0] * grosor, n[1] * grosor, n[2]]));
        let pantalla: Vec<[f64; 3]> = pieza.vertices.iter().map(|v| a_pantalla(v.p)).collect();
        let normales: Vec<[f64; 3]> = pieza.vertices.iter().map(|v| normal(v.n)).collect();

        // Solo se limpia y se promedia la caja de pixeles que la pieza (con su
        // contorno) puede tocar; lo de afuera de la caja no se lee en este cuadro.
        let margen = estilo.contorno.max(0.0) * s + 2.0;
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for p in &pantalla {
            x0 = x0.min(p[0]);
            y0 = y0.min(p[1]);
            x1 = x1.max(p[0]);
            y1 = y1.max(p[1]);
        }
        salida.fill(0);
        let a_pixel = |v: f64, tope: usize| ((v / s).floor().max(0.0) as usize).min(tope);
        let caja = [
            a_pixel(x0 - margen, self.ancho),
            a_pixel(y0 - margen, self.alto),
            a_pixel(x1 + margen + s, self.ancho),
            a_pixel(y1 + margen + s, self.alto),
        ];
        if caja[0] >= caja[2] || caja[1] >= caja[3] {
            return;
        }
        let ancho_m = self.ancho * MUESTREO;
        for y in caja[1] * MUESTREO..caja[3] * MUESTREO {
            let fila = y * ancho_m;
            self.profundidad[fila + caja[0] * MUESTREO..fila + caja[2] * MUESTREO].fill(f32::NEG_INFINITY);
            self.color[fila + caja[0] * MUESTREO..fila + caja[2] * MUESTREO].fill([0; 4]);
        }

        let luz = {
            let (sa, ca) = libm::sincos(estilo.luz[0].to_radians());
            let (se, ce) = libm::sincos(estilo.luz[1].to_radians());
            [sa * ce, -se, ca * ce]
        };
        let medio = normalizar([luz[0], luz[1], luz[2] + 1.0]);
        let tex = &pieza.textura;
        // Parte horizontal de la normal (−g·∇u) y el eje z, ya girados.
        let horizontal: Vec<[f64; 3]> = pieza
            .vertices
            .iter()
            .map(|v| rot.aplicar([-grosor * v.g[0], -grosor * v.g[1], 0.0]))
            .collect();
        let eje_z = rot.aplicar([0.0, 0.0, 1.0]);
        for (j, t) in pieza.triangulos.iter().enumerate() {
            let z = if j < pieza.frente { eje_z } else { eje_z.map(|c| -c) };
            let idx = [t[0] as usize, t[1] as usize, t[2] as usize];
            let v = idx.map(|i| pantalla[i]);
            let n = idx.map(|i| horizontal[i]);
            let u = idx.map(|i| pieza.vertices[i].u);
            let uv = idx.map(|i| pieza.vertices[i].uv);
            self.rasterizar(v, true, |b| {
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
                sombrear(base, nn, luz, medio, estilo)
            });
        }

        // Casco invertido: la superficie inflada por sus normales, solo las caras de
        // atrás, en tinta y empujada hacia el fondo. Va después de la superficie: casi
        // todas sus muestras quedan detrás y no escriben.
        if estilo.contorno > 0.0 {
            let ancho = estilo.contorno * s;
            let empuje = EMPUJE_CONTORNO * pieza.lado * k;
            let casco: Vec<[f64; 3]> = pantalla
                .iter()
                .zip(&normales)
                .map(|(p, n)| [p[0] + n[0] * ancho, p[1] + n[1] * ancho, p[2] + n[2] * ancho - empuje])
                .collect();
            let tinta = estilo.tinta.0;
            for t in &pieza.triangulos {
                let v = [casco[t[0] as usize], casco[t[1] as usize], casco[t[2] as usize]];
                self.rasterizar(v, false, |_| tinta);
            }
        }

        // Promedio de cada bloque de muestras: cobertura y color premultiplicado.
        let total = (MUESTREO * MUESTREO) as u32;
        for y in caja[1]..caja[3] {
            for x in caja[0]..caja[2] {
                let mut suma = [0u32; 4];
                for sy in 0..MUESTREO {
                    let fila = (y * MUESTREO + sy) * ancho_m + x * MUESTREO;
                    // Cada muestra es opaca o vacía (ceros): ya está premultiplicada.
                    for c in &self.color[fila..fila + MUESTREO] {
                        for k in 0..4 {
                            suma[k] += c[k] as u32;
                        }
                    }
                }
                let o = (y * self.ancho + x) * 4;
                for k in 0..4 {
                    salida[o + k] = ((suma[k] + total / 2) / total) as u8;
                }
            }
        }
    }

    /// Rellena las muestras cuyo centro cae dentro del triángulo y pasa el z-buffer.
    /// Con `frente`, solo si se ve de frente (área positiva); si no, solo de espaldas.
    /// La regla arriba-izquierda evita pintar dos veces una arista compartida.
    fn rasterizar(&mut self, v: [[f64; 3]; 3], frente: bool, mut color: impl FnMut([f64; 3]) -> [u8; 4]) {
        let area = (v[1][0] - v[0][0]) * (v[2][1] - v[0][1]) - (v[1][1] - v[0][1]) * (v[2][0] - v[0][0]);
        if area == 0.0 || (area > 0.0) != frente {
            return;
        }
        // Siempre en el sentido positivo para las funciones de arista.
        let v = if area > 0.0 { v } else { [v[0], v[2], v[1]] };
        let area = area.abs();
        let (w, h) = ((self.ancho * MUESTREO) as f64, (self.alto * MUESTREO) as f64);
        let x0 = v.iter().map(|p| p[0]).fold(f64::MAX, f64::min).max(0.0);
        let x1 = v.iter().map(|p| p[0]).fold(f64::MIN, f64::max).min(w - 1.0);
        let y0 = v.iter().map(|p| p[1]).fold(f64::MAX, f64::min).max(0.0);
        let y1 = v.iter().map(|p| p[1]).fold(f64::MIN, f64::max).min(h - 1.0);
        if x0 > x1 || y0 > y1 {
            return;
        }
        // Arista de a a b; con y hacia abajo y área positiva, adentro es positivo.
        let arista =
            |a: [f64; 3], b: [f64; 3], px: f64, py: f64| (b[0] - a[0]) * (py - a[1]) - (b[1] - a[1]) * (px - a[0]);
        // Una arista compartida va en sentidos opuestos en sus dos triángulos: solo uno
        // de los dos sentidos la incluye.
        let incluye = |a: [f64; 3], b: [f64; 3]| {
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            (dy == 0.0 && dx > 0.0) || dy < 0.0
        };
        let aristas = [(v[1], v[2]), (v[2], v[0]), (v[0], v[1])];
        let incl = aristas.map(|(a, b)| incluye(a, b));
        let ancho_m = self.ancho * MUESTREO;
        // Muestras con centro (i + 0.5) dentro de la caja.
        let (xa, xb) = ((x0 - 0.5).ceil().max(0.0), (x1 - 0.5).floor());
        let (ya, yb) = ((y0 - 0.5).ceil().max(0.0), (y1 - 0.5).floor());
        if xb < xa || yb < ya {
            return;
        }
        for y in ya as usize..=yb as usize {
            let py = y as f64 + 0.5;
            for x in xa as usize..=xb as usize {
                let px = x as f64 + 0.5;
                let e = [0, 1, 2].map(|k| arista(aristas[k].0, aristas[k].1, px, py));
                if (0..3).any(|k| e[k] < 0.0 || (e[k] == 0.0 && !incl[k])) {
                    continue;
                }
                let b = [e[0] / area, e[1] / area, e[2] / area];
                let z = (b[0] * v[0][2] + b[1] * v[1][2] + b[2] * v[2][2]) as f32;
                let i = y * ancho_m + x;
                if z > self.profundidad[i] {
                    self.profundidad[i] = z;
                    self.color[i] = color(b);
                }
            }
        }
    }
}

/// Bandas entre el color por el tinte de sombra y el color, más brillo y luz de borde.
/// `n` es la normal interpolada, sin normalizar.
fn sombrear(base: [u8; 4], n: [f64; 3], luz: [f64; 3], medio: [f64; 3], e: &Estilo) -> [u8; 4] {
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
    if e.borde && d > 0.0 && 1.0 - n[2] * inv > BORDE_UMBRAL {
        let borde = [255.0, 206.0, 160.0];
        for k in 0..3 {
            c[k] += (borde[k] - c[k]) * 0.6;
        }
    }
    if e.brillo && punto3(n, medio) * inv > BRILLO_UMBRAL {
        c = [255.0; 3];
    }
    // Todos en [0, 255]: sumar 0.5 y truncar redondea.
    [(c[0] + 0.5) as u8, (c[1] + 0.5) as u8, (c[2] + 0.5) as u8, 255]
}
