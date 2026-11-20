//! Transformada de Fourier discreta de un contorno y sus epiciclos.
//!
//! El contorno muestreado se trata como una señal compleja z_n = x_n + i·y_n. Sus
//! coeficientes c_k son los círculos: radio |c_k|, fase arg(c_k), velocidad k vueltas
//! por recorrido. Sumar los primeros K círculos aproxima la forma; con K = N la
//! reproduce exacta en las muestras.
//!
//! La DFT es directa (O(N²)) con una tabla de giros calculada con `libm`, no con
//! rustfft ni con el seno del sistema: así el resultado es el mismo bit a bit en
//! Windows, Linux y WASM (RNF-02, RNF-03). Se calcula una vez por contorno al
//! preparar la toma; con N = 4096 son 16 M multiplicaciones, menos de un segundo.

use crate::contorno::Punto;
use std::f64::consts::TAU;

/// Frecuencia del término en la posición `j`: 0, 1, -1, 2, -2, ...
///
/// Tomar los K primeros en este orden es un filtro pasa-bajas simétrico: la forma
/// gana detalle de manera continua al subir K. Con K = N se cubren todas las
/// clases módulo N, así que la reconstrucción es exacta.
pub fn frecuencia(j: usize) -> i64 {
    if j % 2 == 1 {
        (j as i64 + 1) / 2
    } else {
        -(j as i64 / 2)
    }
}

/// (k·m) mod N en u64: en WASM `usize` es de 32 bits y el producto se desbordaría.
fn indice(k: usize, m: usize, n: usize) -> usize {
    ((k as u64 * m as u64) % n as u64) as usize
}

fn mul(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]]
}

#[derive(Debug, Clone)]
pub struct Espectro {
    /// Coeficientes en el orden de `frecuencia(j)`.
    coeficientes: Vec<[f64; 2]>,
    /// giros[m] = e^{2πi·m/N}
    giros: Vec<[f64; 2]>,
}

impl Espectro {
    /// DFT de `muestras` (N puntos equiespaciados de un contorno cerrado).
    pub fn analizar(muestras: &[Punto]) -> Espectro {
        let n = muestras.len();
        assert!(n > 0);
        let giros: Vec<[f64; 2]> = (0..n)
            .map(|m| {
                let (s, c) = libm::sincos(TAU * m as f64 / n as f64);
                [c, s]
            })
            .collect();
        let coeficientes = (0..n)
            .map(|j| {
                let k = frecuencia(j).rem_euclid(n as i64) as usize;
                let mut suma = [0.0, 0.0];
                for (m, z) in muestras.iter().enumerate() {
                    // e^{-2πi·k·m/N}: conjugado del giro (k·m mod N).
                    let g = giros[indice(k, m, n)];
                    let p = mul(*z, [g[0], -g[1]]);
                    suma = [suma[0] + p[0], suma[1] + p[1]];
                }
                [suma[0] / n as f64, suma[1] / n as f64]
            })
            .collect();
        Espectro { coeficientes, giros }
    }

    /// Número de muestras N (y de coeficientes).
    pub fn n(&self) -> usize {
        self.coeficientes.len()
    }

    /// Coeficientes en el orden de `frecuencia(j)`.
    pub fn coeficientes(&self) -> &[[f64; 2]] {
        &self.coeficientes
    }

    /// Reemplaza los coeficientes por (1 − t)·a + t·b (morphing). Con t = 0 quedan
    /// exactamente `a` y con t = 1 exactamente `b`.
    ///
    /// La DFT es lineal, así que esto es lo mismo que interpolar las muestras de dos
    /// contornos con el mismo N; los epiciclos de en medio también son una mezcla.
    pub fn mezclar(&mut self, a: &[[f64; 2]], b: &[[f64; 2]], t: f64) {
        assert!(
            a.len() == self.n() && b.len() == self.n(),
            "mezcla con otro número de muestras"
        );
        for ((c, a), b) in self.coeficientes.iter_mut().zip(a).zip(b) {
            *c = [(1.0 - t) * a[0] + t * b[0], (1.0 - t) * a[1] + t * b[1]];
        }
    }

    /// Espectro del mismo N con otros coeficientes (reusa la tabla de giros).
    pub fn con_coeficientes(&self, coeficientes: Vec<[f64; 2]>) -> Espectro {
        assert_eq!(coeficientes.len(), self.n(), "coeficientes con otro número de muestras");
        Espectro {
            coeficientes,
            giros: self.giros.clone(),
        }
    }

    /// Radio del epiciclo `j` (en unidades del contorno).
    pub fn radio(&self, j: usize) -> f64 {
        let c = self.coeficientes[j];
        (c[0] * c[0] + c[1] * c[1]).sqrt()
    }

    /// Forma con los primeros `k` términos, evaluada en las N posiciones s = m/N.
    pub fn reconstruir(&self, k: usize) -> Vec<Punto> {
        let n = self.n();
        let k = k.clamp(1, n);
        let frecuencias: Vec<usize> = (0..k).map(|j| frecuencia(j).rem_euclid(n as i64) as usize).collect();
        (0..n)
            .map(|m| {
                let mut suma = [0.0, 0.0];
                for (j, f) in frecuencias.iter().enumerate() {
                    let p = mul(self.coeficientes[j], self.giros[indice(*f, m, n)]);
                    suma = [suma[0] + p[0], suma[1] + p[1]];
                }
                suma
            })
            .collect()
    }

    /// Centros de la cadena de epiciclos en la posición `s` ∈ [0, 1] del recorrido.
    ///
    /// `salida[0]` es c_0 (el centroide, fijo); `salida[j]` es la suma de los
    /// primeros j + 1 términos. El último punto es la punta que dibuja.
    pub fn cadena(&self, k: usize, s: f64, salida: &mut Vec<Punto>) {
        let k = k.clamp(1, self.n());
        salida.clear();
        let mut suma = [0.0, 0.0];
        for j in 0..k {
            // Fase reducida a [0, 1) antes de multiplicar por 2π para no perder precisión con k grande.
            let vueltas = frecuencia(j) as f64 * s;
            let (sen, cos) = libm::sincos(TAU * (vueltas - libm::floor(vueltas)));
            let p = mul(self.coeficientes[j], [cos, sen]);
            suma = [suma[0] + p[0], suma[1] + p[1]];
            salida.push(suma);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::contorno;

    fn corazon() -> Vec<Punto> {
        let svg = include_bytes!("../../../muestras/corazon.svg");
        contorno::desde_svg(svg).unwrap()[0].contornos[0].muestrear(512)
    }

    fn error_maximo(a: &[Punto], b: &[Punto]) -> f64 {
        a.iter()
            .zip(b)
            .map(|(p, q)| ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt())
            .fold(0.0, f64::max)
    }

    #[test]
    fn orden_de_frecuencias() {
        let f: Vec<i64> = (0..7).map(frecuencia).collect();
        assert_eq!(f, [0, 1, -1, 2, -2, 3, -3]);
    }

    /// RF-05: con K = N la reconstrucción coincide con el contorno. Se escala el
    /// corazón a 1000 px de alto (lo que ocupa en un cuadro de 1080p).
    #[test]
    fn k_igual_a_n_reproduce_el_contorno() {
        let muestras = corazon();
        let [_, y0, _, y1] = contorno::caja(std::slice::from_ref(&muestras));
        let escala = 1000.0 / (y1 - y0);
        let px: Vec<Punto> = muestras.iter().map(|p| [p[0] * escala, p[1] * escala]).collect();
        let espectro = Espectro::analizar(&px);
        let error = error_maximo(&espectro.reconstruir(px.len()), &px);
        assert!(error < 0.5, "error máximo {error} px");
        assert!(error < 1e-6, "la DFT directa debería ser casi exacta: {error} px");
    }

    #[test]
    fn pocos_terminos_aproximan_y_mas_terminos_mejoran() {
        let muestras = corazon();
        let espectro = Espectro::analizar(&muestras);
        let e8 = error_maximo(&espectro.reconstruir(8), &muestras);
        let e64 = error_maximo(&espectro.reconstruir(64), &muestras);
        assert!(e64 < e8, "e8 = {e8}, e64 = {e64}");
    }

    #[test]
    fn la_punta_de_la_cadena_cae_en_la_reconstruccion() {
        let muestras = corazon();
        let espectro = Espectro::analizar(&muestras);
        let forma = espectro.reconstruir(40);
        let mut cadena = Vec::new();
        for m in [0, 17, 255, 511] {
            espectro.cadena(40, m as f64 / 512.0, &mut cadena);
            assert_eq!(cadena.len(), 40);
            assert!(error_maximo(&[*cadena.last().unwrap()], &[forma[m]]) < 1e-9);
        }
    }

    #[test]
    fn c0_es_el_centroide() {
        let cuadrado = [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]];
        let espectro = Espectro::analizar(&cuadrado);
        let mut cadena = Vec::new();
        espectro.cadena(1, 0.3, &mut cadena);
        assert!(error_maximo(&cadena, &[[1.0, 1.0]]) < 1e-12);
    }
}
