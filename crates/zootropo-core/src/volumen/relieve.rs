//! Puntos de altura puestos a mano (V2.3), sumados a la altura del perfil. P1 mostró
//! que el RBF sirve como control, no como perfil automático: unos cuantos puntos
//! sobre la base de Poisson. Hay dos clases:
//!
//! - Sin radio, un spline de placa delgada pasa por todos y vale cero en el contorno:
//!   la altura se reparte por la pieza (una panza). φ(r) = r² ln r más término afín, en
//!   coordenadas escaladas a la caja de la pieza (mejor condicionado), resuelto por
//!   eliminación gaussiana con pivoteo parcial.
//! - Con radio R, una campana altura·(1 − (r/R)²)² que vale cero de R en adelante: un
//!   bulto local (una nariz). Acotar el spline con un anillo de ceros no sirve: rebota
//!   un tercio de la altura fuera del anillo.
//!
//! Todo en `f64` con `ln` de `libm`: mismos bytes en nativo y en WASM.

use super::malla::Malla;
use crate::capas::volumen::PuntoRelieve;
use crate::contorno::Punto;
use crate::{Result, error};

/// Puntos del contorno como mucho que entran al sistema (fijan el cero en la orilla).
const MAX_BORDE: usize = 160;

/// Altura extra y su gradiente por vértice, en pixeles de la imagen de la pieza.
#[derive(Debug)]
pub struct Relieve {
    pub extra: Vec<f64>,
    pub gradiente: Vec<Punto>,
}

/// `puntos` en pixeles de la imagen de la pieza. `None` si no hay.
pub fn relieve(m: &Malla, puntos: &[PuntoRelieve]) -> Result<Option<Relieve>> {
    if puntos.is_empty() {
        return Ok(None);
    }
    for p in puntos {
        if !dentro(m, [p.x, p.y]) {
            return Err(error!(
                "el punto de altura ({:.0}, {:.0}) cae fuera de la pieza",
                p.x, p.y
            ));
        }
    }
    let borde: Vec<usize> = (0..m.puntos.len()).filter(|&i| m.en_borde[i]).collect();
    let amplios: Vec<&PuntoRelieve> = puntos.iter().filter(|p| p.radio.is_none()).collect();
    let mut r = if amplios.is_empty() {
        Relieve {
            extra: vec![0.0; m.puntos.len()],
            gradiente: vec![[0.0; 2]; m.puntos.len()],
        }
    } else {
        spline(m, &borde, &amplios)?
    };
    for p in puntos {
        let Some(radio) = p.radio else { continue };
        // Recortada al contorno, para que la costura no se mueva.
        let hasta_borde = borde
            .iter()
            .map(|&i| dist(m.puntos[i], [p.x, p.y]))
            .fold(f64::MAX, f64::min);
        let radio = radio.min(hasta_borde).max(1e-6);
        for (i, v) in m.puntos.iter().enumerate() {
            let (dx, dy) = ((v[0] - p.x) / radio, (v[1] - p.y) / radio);
            let t = 1.0 - (dx * dx + dy * dy);
            if t > 0.0 {
                r.extra[i] += p.altura * t * t;
                let f = -4.0 * p.altura * t / radio;
                r.gradiente[i][0] += f * dx;
                r.gradiente[i][1] += f * dy;
            }
        }
    }
    Ok(Some(r))
}

/// Spline de placa delgada por los puntos, con cero en una muestra del contorno.
fn spline(m: &Malla, borde: &[usize], puntos: &[&PuntoRelieve]) -> Result<Relieve> {
    let paso = borde.len().div_ceil(MAX_BORDE).max(1);
    let mut centros: Vec<Punto> = puntos.iter().map(|p| [p.x, p.y]).collect();
    let mut valores: Vec<f64> = puntos.iter().map(|p| p.altura).collect();
    for &i in borde.iter().step_by(paso) {
        centros.push(m.puntos[i]);
        valores.push(0.0);
    }
    // Escala a la caja de la pieza.
    let (mut x0, mut y0, mut lado) = (f64::MAX, f64::MAX, 0.0f64);
    for p in &m.puntos {
        x0 = x0.min(p[0]);
        y0 = y0.min(p[1]);
    }
    for p in &m.puntos {
        lado = lado.max(p[0] - x0).max(p[1] - y0);
    }
    let lado = lado.max(1.0);
    let escalar = |p: Punto| [(p[0] - x0) / lado, (p[1] - y0) / lado];
    let c: Vec<Punto> = centros.iter().map(|&p| escalar(p)).collect();

    let n = c.len();
    let tam = n + 3;
    let mut a = vec![vec![0.0; tam + 1]; tam];
    for i in 0..n {
        for j in 0..n {
            a[i][j] = phi(dist(c[i], c[j]));
        }
        a[i][n] = 1.0;
        a[i][n + 1] = c[i][0];
        a[i][n + 2] = c[i][1];
        a[n][i] = 1.0;
        a[n + 1][i] = c[i][0];
        a[n + 2][i] = c[i][1];
        a[i][tam] = valores[i];
    }
    let w = resolver(a)
        .ok_or_else(|| error!("los puntos de altura no dan un sistema resoluble (¿dos en el mismo lugar?)"))?;

    let mut extra = Vec::with_capacity(m.puntos.len());
    let mut gradiente = Vec::with_capacity(m.puntos.len());
    for (i, &p) in m.puntos.iter().enumerate() {
        if m.en_borde[i] {
            // La costura no se mueve.
            extra.push(0.0);
            gradiente.push([0.0, 0.0]);
            continue;
        }
        let q = escalar(p);
        let (mut v, mut gx, mut gy) = (w[n] + w[n + 1] * q[0] + w[n + 2] * q[1], w[n + 1], w[n + 2]);
        for (k, ck) in c.iter().enumerate() {
            let (dx, dy) = (q[0] - ck[0], q[1] - ck[1]);
            let r = (dx * dx + dy * dy).sqrt();
            v += w[k] * phi(r);
            if r > 0.0 {
                // ∇(r² ln r) = (2 ln r + 1)·(q − c).
                let f = w[k] * (2.0 * libm::log(r) + 1.0);
                gx += f * dx;
                gy += f * dy;
            }
        }
        extra.push(v);
        // De vuelta a pixeles: la coordenada se dividió entre `lado`.
        gradiente.push([gx / lado, gy / lado]);
    }
    Ok(Relieve { extra, gradiente })
}

fn phi(r: f64) -> f64 {
    if r > 0.0 { r * r * libm::log(r) } else { 0.0 }
}

fn dist(a: Punto, b: Punto) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// ¿Cae `p` en algún triángulo de la malla?
fn dentro(m: &Malla, p: Punto) -> bool {
    m.triangulos.iter().any(|t| {
        let v = t.map(|i| m.puntos[i as usize]);
        (0..3).all(|k| {
            let (a, b) = (v[k], v[(k + 1) % 3]);
            (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) >= 0.0
        })
    })
}

/// Eliminación gaussiana con pivoteo parcial sobre la matriz aumentada. `None` si es
/// singular.
fn resolver(mut a: Vec<Vec<f64>>) -> Option<Vec<f64>> {
    let n = a.len();
    for col in 0..n {
        // Empate: el primer renglón, para que el orden sea fijo.
        let piv = (col..n).fold(col, |m, r| if a[r][col].abs() > a[m][col].abs() { r } else { m });
        if a[piv][col].abs() < 1e-14 {
            return None;
        }
        a.swap(col, piv);
        let (arriba, abajo) = a.split_at_mut(col + 1);
        let pivote = &arriba[col];
        for fila in abajo {
            let f = fila[col] / pivote[col];
            if f != 0.0 {
                for (v, p) in fila[col..].iter_mut().zip(&pivote[col..]) {
                    *v -= f * p;
                }
            }
        }
    }
    let mut x = vec![0.0; n];
    for r in (0..n).rev() {
        let mut s = a[r][n];
        for k in r + 1..n {
            s -= a[r][k] * x[k];
        }
        x[r] = s / a[r][r];
    }
    Some(x)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn disco(r: f64) -> Malla {
        let n = 300;
        let borde: Vec<Punto> = (0..n)
            .map(|i| {
                let (s, c) = libm::sincos(i as f64 / n as f64 * std::f64::consts::TAU);
                [r * c, r * s]
            })
            .collect();
        Malla::de_contorno(&borde).unwrap()
    }

    fn punto(x: f64, y: f64, altura: f64, radio: Option<f64>) -> PuntoRelieve {
        PuntoRelieve { x, y, altura, radio }
    }

    /// Con radio, el bulto es local: fuera de él no cambia nada.
    #[test]
    fn con_radio_es_local() {
        let m = disco(100.0);
        let r = relieve(&m, &[punto(0.0, 0.0, 30.0, Some(25.0))]).unwrap().unwrap();
        let fuera = |r: &Relieve| {
            let lejos = m
                .puntos
                .iter()
                .zip(&r.extra)
                .filter(|(p, _)| dist(**p, [0.0, 0.0]) > 25.0);
            lejos.map(|(_, e)| e.abs()).fold(0.0, f64::max)
        };
        assert_eq!(fuera(&r), 0.0);
        assert!(r.extra.iter().cloned().fold(0.0, f64::max) > 28.0);
        // Pegado al borde, el radio se recorta y la costura no se mueve.
        let orilla = relieve(&m, &[punto(90.0, 0.0, 30.0, Some(60.0))]).unwrap().unwrap();
        assert!(
            m.en_borde
                .iter()
                .zip(&orilla.extra)
                .all(|(&b, &e)| !b || e.abs() < 1e-9)
        );
        let ancho = relieve(&m, &[punto(0.0, 0.0, 30.0, None)]).unwrap().unwrap();
        assert!(fuera(&ancho) > 15.0);
    }

    #[test]
    fn pasa_por_el_punto_y_vale_cero_en_la_orilla() {
        let m = disco(100.0);
        let r = relieve(&m, &[punto(20.0, -10.0, 30.0, None)]).unwrap().unwrap();
        // El vértice más cercano al punto vale casi lo pedido.
        let (i, _) = m
            .puntos
            .iter()
            .enumerate()
            .map(|(i, p)| (i, dist(*p, [20.0, -10.0])))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        assert!(dist(m.puntos[i], [20.0, -10.0]) < 3.0);
        assert!((r.extra[i] - 30.0).abs() < 2.0, "{}", r.extra[i]);
        assert!(m.en_borde.iter().zip(&r.extra).all(|(&b, &e)| !b || e == 0.0));
        // A menos de 5 px de la orilla, menos del 7 % de lo pedido (el spline cae
        // suave entre las muestras del contorno; la costura misma queda en cero).
        for (p, e) in m.puntos.iter().zip(&r.extra) {
            if dist(*p, [0.0, 0.0]) > 95.0 {
                assert!(e.abs() < 2.0, "{p:?}: {e}");
            }
        }
    }

    #[test]
    fn rechaza_un_punto_fuera() {
        let m = disco(50.0);
        assert!(
            relieve(&m, &[punto(80.0, 0.0, 10.0, None)])
                .unwrap_err()
                .0
                .contains("fuera")
        );
        assert!(relieve(&m, &[]).unwrap().is_none());
    }
}
