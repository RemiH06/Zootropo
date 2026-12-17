//! Capas `dunas`: un desierto por fórmula, con sol, sombras y arena en el aire.
//!
//! - El terreno es una función de altura en metros. La cámara mira de frente y solo se
//!   corre de lado o sube, así que cada columna del cuadro es un corte vertical del
//!   terreno y se llena de cerca a lejos en una pasada, sin buscar el cruce de cada rayo.
//! - La luz es geométrica: cada punto camina hacia el sol por el terreno, y hacia la
//!   figura, que es un plano a su distancia: su sombra cae donde debe y se abre al
//!   alejarse.
//! - La bruma toma el color del cielo en esa dirección; la arena que vuela va en planos
//!   a varias distancias, pegada al suelo.
//! - Cada cuadro sale solo de su número.

use super::{Capa, Comun, Contexto, Cuadro, Preparada, TipoCapa};
use crate::color::Rgba;
use crate::hilos;
use crate::pistas::Parametro;
use crate::proyecto::Toma;
use crate::ruido::ruido;
use crate::volumen::acabado::difuminar;
use crate::{Result, error};
use serde::{Deserialize, Serialize};
use tiny_skia::Pixmap;

/// Un desierto visto de frente. Las distancias van en metros y los ángulos en grados. De
/// `parametros`, la capa usa `x` (metros que la cámara está corrida a la derecha), `y`
/// (su altura sobre el suelo) y `escala` (distancia focal, en altos de cuadro).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ParametrosDunas {
    /// Sin terreno ni cielo, solo la arena que vuela: un velo delante de la figura.
    pub terreno: bool,
    /// Altura del horizonte en el cuadro, de 0 (arriba) a 1.
    pub horizonte: f64,
    /// Altura de las dunas del fondo, separación entre ellas y hasta dónde llega el llano.
    pub alto: f64,
    pub largo: f64,
    pub llano: f64,
    /// Una duna puesta a mano: puntos [x, distancia, altura] de su filo, por x.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cresta: Vec<[f64; 3]>,
    /// Pisadas: [x, distancia, segundo en que aparecen].
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub huellas: Vec<[f64; 3]>,
    /// Cuánto se marcan las ondas del viento en la arena.
    pub ondas: f64,
    /// El sol: azimut desde el frente (positivo a la derecha), altura y radio del disco en
    /// radianes.
    pub sol_azimut: f64,
    pub sol_altura: f64,
    pub sol_radio: f64,
    /// Arena al sol y en la sombra; cielo arriba y en el horizonte, que es la bruma.
    pub arena: String,
    pub sombra: String,
    pub cielo: String,
    pub bruma: String,
    pub color_sol: String,
    /// Brillo de la arena a contraluz.
    pub reflejo: f64,
    /// Distancia a la que la bruma ya se comió dos tercios del color.
    pub niebla: f64,
    /// Arena en el aire: cuánta, a qué velocidad va (m/s a la derecha) y entre qué
    /// distancias se dibuja.
    pub polvo: f64,
    pub viento: f64,
    pub desde: f64,
    pub hasta: f64,
    /// Fuera de foco, en pixeles a 1080p.
    pub desenfoque: f64,
    /// Capa `volumen` de la misma toma que le hace sombra a la arena, y a qué distancia está.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub figura: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub distancia: Option<f64>,
    pub semilla: u32,
}

impl Default for ParametrosDunas {
    fn default() -> Self {
        ParametrosDunas {
            terreno: true,
            horizonte: 0.5,
            alto: 14.0,
            largo: 60.0,
            llano: 14.0,
            cresta: Vec::new(),
            huellas: Vec::new(),
            ondas: 1.0,
            sol_azimut: 25.0,
            sol_altura: 12.0,
            sol_radio: 0.02,
            arena: "#d9a066".into(),
            sombra: "#5a3d4a".into(),
            cielo: "#6f93a8".into(),
            bruma: "#e9c99a".into(),
            color_sol: "#fff0c8".into(),
            reflejo: 0.5,
            niebla: 220.0,
            polvo: 0.5,
            viento: 3.0,
            desde: 0.0,
            hasta: 1000.0,
            desenfoque: 0.0,
            figura: None,
            distancia: None,
            semilla: 0,
        }
    }
}

impl ParametrosDunas {
    /// `toma`: la de la capa, donde debe estar su figura.
    pub fn validar(&self, toma: &Toma) -> Result<()> {
        for (nombre, v, a, b) in [
            ("horizonte", self.horizonte, -1.0, 2.0),
            ("alto", self.alto, 0.0, 500.0),
            ("largo", self.largo, 1.0, 5000.0),
            ("llano", self.llano, 0.0, 5000.0),
            ("ondas", self.ondas, 0.0, 5.0),
            ("sol_azimut", self.sol_azimut, -180.0, 180.0),
            ("sol_altura", self.sol_altura, 0.5, 89.0),
            ("sol_radio", self.sol_radio, 0.0, 1.0),
            ("reflejo", self.reflejo, 0.0, 5.0),
            ("niebla", self.niebla, 1.0, 1e6),
            ("polvo", self.polvo, 0.0, 5.0),
            ("viento", self.viento, -100.0, 100.0),
            ("desde", self.desde, 0.0, 1e6),
            ("hasta", self.hasta, 0.0, 1e6),
            ("desenfoque", self.desenfoque, 0.0, 200.0),
            ("distancia", self.distancia.unwrap_or(1.0), 0.1, 2000.0),
        ] {
            if !(a..=b).contains(&v) {
                return Err(error!("dunas: {nombre} = {v} fuera de {a} a {b}"));
            }
        }
        for (nombre, puntos) in [("cresta", &self.cresta), ("huellas", &self.huellas)] {
            if puntos.len() > 500 || puntos.iter().flatten().any(|v| !v.is_finite() || v.abs() > 1e5) {
                return Err(error!(
                    "dunas: {nombre}: hasta 500 puntos con números de menos de 100 000"
                ));
            }
        }
        if self.cresta.len() == 1 || self.cresta.windows(2).any(|w| w[1][0] <= w[0][0]) {
            return Err(error!("dunas: cresta necesita dos puntos o más, en orden de x"));
        }
        if self.figura.is_some() != self.distancia.is_some() {
            return Err(error!("dunas: «figura» y «distancia» van juntas"));
        }
        for c in [&self.arena, &self.sombra, &self.cielo, &self.bruma, &self.color_sol] {
            Rgba::desde_hex(c).map_err(|e| error!("dunas: {e}"))?;
        }
        if let Some(f) = &self.figura
            && !toma.capas.iter().any(|q| q.id == *f && q.tipo == TipoCapa::Volumen)
        {
            return Err(error!("la figura «{f}» no es una capa volumen de la toma"));
        }
        Ok(())
    }
}

/// Una capa `dunas` preparada.
pub(super) struct Dunas {
    comun: Comun,
    /// Con la semilla del proyecto ya mezclada.
    dunas: ParametrosDunas,
    /// Cuál de las capas de la toma le da sombra.
    figura: Option<usize>,
}

impl Dunas {
    pub fn preparar(capa: &Capa, c: &Contexto) -> Result<Dunas> {
        let mut d = capa
            .dunas
            .clone()
            .ok_or_else(|| error!("capa {}: falta el bloque dunas", capa.id))?;
        d.semilla ^= c.semilla as u32;
        let figura = d
            .figura
            .as_ref()
            .and_then(|f| c.toma.capas.iter().position(|c| c.id == *f));
        Ok(Dunas {
            comun: Comun::de(capa)?,
            dunas: d,
            figura,
        })
    }
}

impl Preparada for Dunas {
    fn revisar(&mut self, capa: &Capa) -> Result<bool> {
        Ok(capa.tipo == TipoCapa::Dunas)
    }

    fn retocar(&mut self, capa: &Capa, c: &Contexto) -> Result<()> {
        *self = Dunas::preparar(capa, c)?;
        Ok(())
    }

    fn figura(&self) -> Option<usize> {
        self.figura
    }

    fn dibujar(&mut self, cuadro: &Cuadro, lienzo: &mut Pixmap) {
        let (capa, t) = (&self.comun, cuadro.t);
        let p = &capa.parametros;
        let vista = Vista {
            x: capa.valor(Parametro::X, p.x, t),
            y: capa.valor(Parametro::Y, p.y, t).max(0.05),
            foco: capa.valor(Parametro::Escala, p.escala, t).max(0.05),
            t,
        };
        let tam = cuadro.resolucion.map(|v| v as usize);
        dibujar(&self.dunas, &vista, cuadro.figura, tam, lienzo.data_mut());
    }
}

/// Muestras por lado de pixel del terreno.
const SS: usize = 2;
/// Cuánto crece la distancia en cada paso de una columna.
const PASO: f64 = 0.004;
const CERCA: f64 = 0.6;
const LEJOS: f64 = 4000.0;
/// Talud de la cara que mira a la cámara y de la de atrás en la cresta principal.
const TALUD: [f64; 2] = [0.62, 0.22];
/// Distancias de los planos de arena en el aire, en metros.
const PLANOS: [f64; 9] = [160.0, 80.0, 42.0, 24.0, 14.0, 8.5, 5.6, 3.6, 2.3];
const TONOS: f64 = 5.0;

/// La cámara en un cuadro.
struct Vista {
    /// Metros que está corrida a la derecha y altura sobre el suelo.
    pub x: f64,
    pub y: f64,
    /// Distancia focal, en altos de cuadro.
    pub foco: f64,
    pub t: f64,
}

fn escalon(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mezclar(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
}

/// Ruido de gradiente en [-1, 1] aproximado: sus líneas de cero serpentean sin la
/// cuadrícula que deja el de valor, y de ahí salen las crestas.
// 0.7071 a propósito: con más cifras cambiarían los pixeles ya publicados.
#[allow(clippy::approx_constant)]
fn gradiente(x: f64, y: f64, semilla: u32) -> f64 {
    const G: [[f64; 2]; 8] = [
        [1.0, 0.0],
        [0.7071, 0.7071],
        [0.0, 1.0],
        [-0.7071, 0.7071],
        [-1.0, 0.0],
        [-0.7071, -0.7071],
        [0.0, -1.0],
        [0.7071, -0.7071],
    ];
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let nodo = |dx: i64, dy: i64| {
        let (a, b) = ((ix as i64 + dx) as u32, (iy as i64 + dy) as u32);
        let mut h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77) ^ semilla.wrapping_mul(0xC2B2_AE3D);
        h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
        h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
        let g = G[((h ^ (h >> 15)) & 7) as usize];
        g[0] * (fx - dx as f64) + g[1] * (fy - dy as f64)
    };
    let s = |t: f64| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v) = (s(fx), s(fy));
    let a = nodo(0, 0) + (nodo(1, 0) - nodo(0, 0)) * u;
    let b = nodo(0, 1) + (nodo(1, 1) - nodo(0, 1)) * u;
    (a + (b - a) * v) * 1.5
}

/// Lo que no cambia en el cuadro.
struct Escena<'a> {
    p: &'a ParametrosDunas,
    v: &'a Vista,
    /// Hacia el sol: derecha, arriba, adelante.
    sol: [f64; 3],
    arena: [[f64; 3]; 2],
    cielo: [[f64; 3]; 2],
    color_sol: [f64; 3],
    ancho: f64,
    alto: f64,
    /// Pixeles por (metro / metro de distancia).
    f: f64,
    horizonte: f64,
    figura: Option<(f64, &'a [u8])>,
}

impl Escena<'_> {
    /// Cresta principal en `x`: [distancia, altura]. Cúbica de Hermite por los puntos.
    fn cresta(&self, x: f64) -> Option<[f64; 2]> {
        let c = &self.p.cresta;
        let n = c.len();
        if n < 2 {
            return None;
        }
        let i = c.partition_point(|q| q[0] <= x).clamp(1, n - 1) - 1;
        let pendiente = |j: usize, k: usize| {
            let (a, b) = (j.saturating_sub(1), (j + 1).min(n - 1));
            (c[b][k] - c[a][k]) / (c[b][0] - c[a][0])
        };
        let l = c[i + 1][0] - c[i][0];
        let t = ((x - c[i][0]) / l).clamp(0.0, 1.0);
        let (t2, t3) = (t * t, t * t * t);
        Some([1, 2].map(|k| {
            (2.0 * t3 - 3.0 * t2 + 1.0) * c[i][k]
                + (t3 - 2.0 * t2 + t) * l * pendiente(i, k)
                + (3.0 * t2 - 2.0 * t3) * c[i + 1][k]
                + (t3 - t2) * l * pendiente(i + 1, k)
        }))
    }

    /// Altura del terreno en metros.
    fn altura(&self, x: f64, z: f64) -> f64 {
        let p = self.p;
        let s = p.semilla;
        let mut h = 0.0;
        if p.alto > 0.0 && z > p.llano {
            let l = p.largo;
            let qx = x + 0.22 * l * gradiente(x / (0.9 * l), z / (0.7 * l), s ^ 1);
            let qz = z + 0.22 * l * gradiente(x / (0.8 * l) + 9.0, z / (0.9 * l), s ^ 2);
            let filo = |v: f64| (1.0 - v.abs() * 1.7).max(0.0);
            let grande = filo(gradiente(qx / l, qz / (0.62 * l), s ^ 3));
            let chica = filo(gradiente(qx / (0.37 * l), qz / (0.25 * l), s ^ 4));
            h += p.alto
                * escalon(p.llano, p.llano * 4.0, z)
                * (grande * grande * 0.82 + chica * chica * 0.18 * (0.4 + grande));
        }
        // Ondulación suave de cerca; bajo los pies de la figura, suelo parejo.
        let quieto = self.figura.map_or(1.0, |(d, _)| escalon(0.4, 3.0, (z - d).abs()));
        h += 0.16 * quieto * gradiente(x / 6.0, z / 4.5, s ^ 5)
            + 0.5 * quieto * escalon(6.0, 30.0, z) * gradiente(x / 23.0, z / 17.0, s ^ 6);
        if let Some([zc, hc]) = self.cresta(x) {
            let cara = if z < zc {
                hc - (zc - z) * TALUD[0]
            } else {
                hc - (z - zc) * TALUD[1]
            };
            h = h.max(cara);
        }
        h
    }

    /// Color del cielo hacia (`u`, `e`): tangentes a la derecha y hacia arriba.
    fn cielo(&self, u: f64, e: f64) -> [f64; 3] {
        // Vetas de polvo, tendidas.
        let veta = 0.05 * gradiente(u * 1.3, e * 9.0, self.p.semilla ^ 21)
            + 0.025 * gradiente(u * 4.0, e * 31.0, self.p.semilla ^ 22);
        let s = escalon(-0.02, 0.62, e + veta);
        let base = mezclar(self.cielo[1], self.cielo[0], s);
        let l = (u * u + e * e + 1.0).sqrt();
        let c = ((u * self.sol[0] + e * self.sol[1] + self.sol[2]) / l).clamp(-1.0, 1.0);
        let lejos = (2.0 * (1.0 - c)).sqrt(); // casi el ángulo, en radianes
        let halo = 0.62 * libm::exp(-lejos * 3.4) + 0.5 * libm::exp(-lejos * 12.0) * (1.0 + 6.0 * veta);
        let con_halo = mezclar(base, self.color_sol, halo.min(1.0));
        let disco = escalon(self.p.sol_radio * 1.12, self.p.sol_radio, lejos);
        mezclar(con_halo, [255.0, 250.0, 226.0], disco)
    }

    /// Cuánto sol llega a un punto del terreno, de 0 a 1.
    fn sol_en(&self, x: f64, y: f64, z: f64) -> f64 {
        let [lx, ly, lz] = self.sol;
        let mut luz = 1.0f64;
        let tope = self.p.alto.max(self.p.cresta.iter().map(|c| c[2]).fold(0.0, f64::max)) + 1.0;
        let mut s = 0.12 + 0.004 * z;
        for _ in 0..30 {
            let a = y + ly * s;
            if a > tope {
                break;
            }
            let libre = a - self.altura(x + lx * s, z + lz * s);
            luz = luz.min(0.5 + libre / (s * 0.05 + 0.02));
            if luz <= 0.0 {
                return 0.0;
            }
            s *= 1.32;
        }
        luz = escalon(0.0, 1.0, luz);
        if let Some((d, alfa)) = self.figura
            && lz > 0.0
            && z < d
        {
            let s = (d - z) / lz;
            let (qx, qy) = (x + lx * s, y + ly * s);
            let px = self.ancho / 2.0 + (qx - self.v.x) / d * self.f;
            let py = self.horizonte - (qy - self.v.y) / d * self.f;
            // La penumbra se abre con la distancia.
            let r = (0.4 + s * 0.011 * self.f / d).min(40.0);
            let mut tapa = 0.0;
            for (a, b) in [
                (0.0, 0.0),
                (0.9, 0.3),
                (-0.3, 0.9),
                (-0.9, -0.3),
                (0.3, -0.9),
                (0.5, 0.6),
                (-0.6, 0.5),
                (-0.5, -0.6),
                (0.6, -0.5),
            ] {
                let (i, j) = (px + a * r, py + b * r);
                if i >= 0.0 && j >= 0.0 && i < self.ancho && j < self.alto {
                    tapa += alfa[(j as usize * self.ancho as usize + i as usize) * 4 + 3] as f64 / 255.0 / 9.0;
                }
            }
            luz *= 1.0 - 0.94 * tapa;
        }
        luz
    }

    /// Color de la arena en (x, z), vista desde la tangente `u`.
    fn arena(&self, u: f64, x: f64, y: f64, z: f64) -> [f64; 3] {
        let e = (z * 0.004).max(0.03);
        let mut dx = (self.altura(x + e, z) - self.altura(x - e, z)) / (2.0 * e);
        let mut dz = (self.altura(x, z + e) - self.altura(x, z - e)) / (2.0 * e);
        let s = self.p.semilla;
        // Ondas que deja el viento: crestas finas, atravesadas, que se pierden de lejos.
        let cerca = libm::exp(-z / 26.0) * self.p.ondas;
        if cerca > 0.01 {
            let tuerce = 1.4 * gradiente(x / 2.3, z / 1.6, s ^ 31) + 0.35 * gradiente(x / 0.6, z / 0.5, s ^ 32);
            let fase = (x * 0.8 + z * 0.5) * 5.2 + tuerce * 2.4;
            let onda = fase - fase.floor(); // sube despacio y cae de golpe
            let d = if onda < 0.72 { 0.5 } else { -1.28 };
            let d = d
                * escalon(0.0, 0.08, onda)
                * escalon(1.0, 0.92, onda)
                * (0.65 + 0.35 * gradiente(x * 1.1, z * 1.1, s ^ 33));
            dx += d * 0.34 * cerca;
            dz += d * 0.2 * cerca;
        }
        let mut hundido = 0.0;
        for &[hx, hz, nace] in &self.p.huellas {
            let (a, b) = ((x - hx) / 0.15, (z - hz) / 0.085);
            let q = a * a + b * b;
            if q > 9.0 || self.v.t < nace {
                continue;
            }
            // Fondo plano y un borde levantado alrededor.
            let g = libm::exp(-q * q * 0.7);
            let borde = libm::exp(-(q - 2.1) * (q - 2.1) * 1.6);
            dx += (a * g * 1.5 - a * borde * 0.4) * self.p.ondas;
            dz += (b * g * 1.5 - b * borde * 0.4) * self.p.ondas;
            hundido += g * 0.45;
        }
        let l = (dx * dx + dz * dz + 1.0).sqrt();
        let n = [-dx / l, 1.0 / l, -dz / l];
        let d = n[0] * self.sol[0] + n[1] * self.sol[1] + n[2] * self.sol[2];
        let sol = self.sol_en(x, y, z);
        let grano = 0.6 * gradiente(x * 1.7 / (1.0 + z * 0.05), z * 0.9 / (1.0 + z * 0.05), s ^ 41)
            + 0.4 * gradiente(x * 7.0 / (1.0 + z * 0.08), z * 4.0 / (1.0 + z * 0.08), s ^ 42);
        // Sol rasante: se estira para que el suelo plano quede a media luz.
        let t = escalon(-0.05, self.sol[1] * 1.9 + 0.16, d) * sol + 0.07 * grano;
        // Por tonos, como el personaje, con algo del paso continuo.
        let k = t.clamp(0.0, 1.0) * TONOS;
        let t = (0.62 * (k.floor() + escalon(0.28, 0.72, k - k.floor())) / TONOS + 0.38 * t).clamp(0.0, 1.0);
        let mut c = mezclar(self.arena[1], self.arena[0], t);
        // En la sombra manda el cielo: lo que mira hacia arriba recibe algo de él.
        c = mezclar(c, self.cielo[0], 0.10 * (1.0 - t) * n[1]);
        // A contraluz la arena brilla hacia quien mira.
        let vista = {
            let q = [u, (y - self.v.y) / z, 1.0];
            let l = (q[0] * q[0] + q[1] * q[1] + 1.0).sqrt();
            q.map(|v| -v / l)
        };
        let m = [0, 1, 2].map(|k| self.sol[k] + vista[k]);
        let lm = (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt().max(1e-6);
        let b = ((n[0] * m[0] + n[1] * m[1] + n[2] * m[2]) / lm).clamp(0.0, 1.0);
        let reflejo = libm::pow(b, 26.0) * sol * self.p.reflejo * (0.75 + 0.5 * grano);
        c = mezclar(c, self.color_sol, reflejo.clamp(0.0, 0.85));
        c = c.map(|v| v * (1.0 + 0.05 * grano) * (1.0 - hundido.min(0.5)));
        c
    }

    /// Arena en el aire en el plano a `z` metros: cuánta y qué tan encendida.
    fn polvo(&self, u: f64, e: f64, z: f64) -> f64 {
        let (x, y) = (self.v.x + u * z, self.v.y + e * z);
        let alto = y - self.altura(x, z);
        if !(-0.02..7.0).contains(&alto) {
            return 0.0;
        }
        let va = x - self.p.viento * self.v.t;
        let s = self.p.semilla ^ (z * 10.0) as u32;
        let veta = 0.5
            + 0.5
                * (0.7 * gradiente(va * 0.45, alto * 2.2 - x * 0.05, s)
                    + 0.45 * gradiente(va * 1.5, alto * 6.0, s ^ 7));
        let racha = escalon(
            -0.25,
            0.55,
            gradiente(va * 0.07 + alto * 0.12, alto * 0.35 + self.v.t * 0.11, s ^ 9),
        );
        let abajo = libm::exp(-alto.max(0.0) / 0.22) * escalon(0.42, 0.95, veta) * 1.3;
        let velo = libm::exp(-alto.max(0.0) / 1.6) * escalon(0.35, 1.0, veta) * 0.42;
        (abajo + velo) * (0.25 + 0.75 * racha)
    }
}

/// Dibuja el desierto, o solo la arena del aire entre `desde` y `hasta`, sobre `salida`
/// (RGBA premultiplicado). `figura`: los pixeles de la capa que le da sombra.
fn dibujar(p: &ParametrosDunas, v: &Vista, figura: Option<&[u8]>, [ancho, alto]: [usize; 2], salida: &mut [u8]) {
    let color = |c: &String| {
        let q = Rgba::desde_hex(c).expect("color validado").0;
        [0, 1, 2].map(|k| q[k] as f64)
    };
    let sol = {
        let (sa, ca) = libm::sincos(p.sol_azimut.to_radians());
        let (se, ce) = libm::sincos(p.sol_altura.to_radians());
        [sa * ce, se, ca * ce]
    };
    let e = Escena {
        p,
        v,
        sol,
        arena: [color(&p.arena), color(&p.sombra)],
        cielo: [color(&p.cielo), color(&p.bruma)],
        color_sol: color(&p.color_sol),
        ancho: ancho as f64,
        alto: alto as f64,
        f: v.foco * alto as f64,
        horizonte: p.horizonte * alto as f64,
        figura: p.distancia.zip(figura),
    };
    let tangente = |x: f64| (x - e.ancho / 2.0) / e.f;
    let elevacion = |y: f64| (e.horizonte - y) / e.f;

    // Distancia y color de cada pixel.
    let mut cuadro = vec![[0.0f32; 4]; ancho * alto];
    if p.terreno {
        // Por columnas: una franja es un grupo de ellas, guardado traspuesto.
        let (wm, hm) = (ancho * SS, alto * SS);
        let grupo = hilos::franja(ancho);
        let mut traspuesto = vec![[0.0f32; 4]; ancho * alto];
        let franjas = traspuesto.chunks_mut(grupo * alto).enumerate().collect();
        hilos::repartir(franjas, |(g, columnas): (usize, &mut [[f32; 4]])| {
            let mut z_de = vec![0.0f64; hm];
            for (c, columna) in columnas.chunks_mut(alto).enumerate() {
                for sx in 0..SS {
                    let xm = (g * grupo + c) * SS + sx;
                    debug_assert!(xm < wm);
                    let u = tangente((xm as f64 + 0.5) / SS as f64);
                    // De abajo hacia arriba: `tope` es el primer renglón ya cubierto.
                    z_de.fill(f64::INFINITY);
                    let mut tope = hm;
                    let renglon = |z: f64| (e.horizonte + (v.y - e.altura(v.x + u * z, z)) / z * e.f) * SS as f64;
                    let (mut z0, mut y0) = (CERCA, renglon(CERCA));
                    let mut subia = false;
                    while z0 < LEJOS && tope > 0 {
                        let mut z1 = z0 * (1.0 + PASO);
                        let mut y1 = renglon(z1);
                        // Un filo entre dos pasos: se busca su punto más alto, o la
                        // silueta sale dentada.
                        if subia && y1 > y0 {
                            let (mut a, mut b) = (z0 / (1.0 + PASO), z1);
                            for _ in 0..14 {
                                let (p, q) = (a + (b - a) * 0.382, a + (b - a) * 0.618);
                                if renglon(p) < renglon(q) { b = q } else { a = p }
                            }
                            let z = (a + b) / 2.0;
                            if z > z0 {
                                (z1, y1) = (z, renglon(z));
                            } else if renglon(z) < y0 {
                                (z0, y0) = (z, renglon(z));
                                let y = y0;
                                while tope > 0 && tope as f64 - 0.5 >= y {
                                    tope -= 1;
                                    z_de[tope] = z0;
                                }
                            }
                            subia = false;
                        } else {
                            subia = y1 < y0;
                        }
                        while tope > 0 {
                            let y = tope as f64 - 0.5;
                            if y < y1 {
                                break;
                            }
                            let q = if y0 > y1 {
                                ((y0 - y) / (y0 - y1)).clamp(0.0, 1.0)
                            } else {
                                1.0
                            };
                            tope -= 1;
                            z_de[tope] = z0 + (z1 - z0) * q;
                        }
                        (z0, y0) = (z1, y1);
                    }
                    for (y, pixel) in columna.iter_mut().enumerate() {
                        for sy in 0..SS {
                            let j = y * SS + sy;
                            let el = elevacion((j as f64 + 0.5) / SS as f64);
                            let z = z_de[j];
                            let color = if z.is_finite() {
                                let x = v.x + u * z;
                                let a = e.altura(x, z);
                                let nube = 1.0 - libm::exp(-libm::pow(z / p.niebla, 1.25));
                                mezclar(e.arena(u, x, a, z), e.cielo(u, 0.015 + 0.2 * el.max(0.0)), nube)
                            } else {
                                e.cielo(u, el)
                            };
                            let peso = 1.0 / (SS * SS) as f32;
                            for k in 0..3 {
                                pixel[k] += color[k] as f32 * peso;
                            }
                            pixel[3] += z.min(LEJOS) as f32 * peso;
                        }
                    }
                }
            }
        });
        for (x, columna) in traspuesto.chunks(alto).enumerate() {
            for (y, c) in columna.iter().enumerate() {
                cuadro[y * ancho + x] = *c;
            }
        }
    }

    // La arena que vuela, de lejos a cerca, y lo que había abajo.
    let filas = cuadro.chunks_mut(ancho).enumerate().collect();
    hilos::repartir(filas, |(y, fila): (usize, &mut [[f32; 4]])| {
        let el = elevacion(y as f64 + 0.5);
        for (x, c) in fila.iter_mut().enumerate() {
            let u = tangente(x as f64 + 0.5);
            let fondo = if p.terreno { c[3] as f64 } else { f64::INFINITY };
            let mut q = [c[0] as f64, c[1] as f64, c[2] as f64];
            let mut alfa = p.terreno as u8 as f64;
            let mut luz = None;
            for z in PLANOS {
                if z > fondo || z < p.desde || z >= p.hasta || p.polvo <= 0.0 {
                    continue;
                }
                // Donde el plano toca el suelo se apaga poco a poco, o deja una raya.
                let roce = escalon(0.0, 0.35, (fondo - z) / z);
                let a = (p.polvo * e.polvo(u, el, z)).min(0.8) * roce;
                if a < 0.004 {
                    continue;
                }
                let color = *luz.get_or_insert_with(|| mezclar(e.arena[0], e.cielo(u, el.max(0.02)), 0.72));
                q = mezclar(q, color, a); // premultiplicado si no hay terreno
                alfa += (1.0 - alfa) * a;
            }
            *c = [q[0] as f32, q[1] as f32, q[2] as f32, alfa as f32];
        }
    });
    let radio = (p.desenfoque * alto as f64 / 1080.0).round() as usize;
    if radio > 0 {
        // Fuera del cuadro no hay nada: se divide entre lo cubierto para no oscurecer la orilla.
        let mut m: Vec<[f32; 5]> = cuadro.iter().map(|c| [c[0], c[1], c[2], c[3], 1.0]).collect();
        difuminar(&mut m, ancho, alto, radio, 2);
        for (c, m) in cuadro.iter_mut().zip(&m) {
            *c = [0, 1, 2, 3].map(|k| m[k] / m[4]);
        }
    }
    for (i, (pixel, c)) in salida.chunks_exact_mut(4).zip(&cuadro).enumerate() {
        // Un poco de ruido antes de redondear: sin él, el cielo sale en escalones.
        let trama = (ruido((i % ancho) as f64, (i / ancho) as f64, 0x51ed) * 0.5 + 0.5) as f32;
        for k in 0..3 {
            pixel[k] = (c[k] + pixel[k] as f32 * (1.0 - c[3]) + trama).clamp(0.0, 255.0) as u8;
        }
        pixel[3] = pixel[3].max((c[3] * 255.0 + 0.5) as u8);
    }
}
