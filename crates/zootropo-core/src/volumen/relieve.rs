//! Puntos de altura puestos a mano (V2.3): un spline de placa delgada (RBF, como en
//! el taller P1) que vale lo que pide cada punto y cero en el contorno, sumado a la
//! altura del perfil. P1 mostró que el RBF sirve como control, no como perfil
//! automático: unos cuantos puntos sobre la base de Poisson.
//!
//! φ(r) = r² ln r más término afín, en coordenadas escaladas a la caja de la pieza
//! (mejor condicionado), resuelto por eliminación gaussiana con pivoteo parcial. Todo
//! en `f64` con `ln` de `libm`: mismos bytes en nativo y en WASM.

use super::malla::Malla;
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

/// `puntos`: [x, y, altura] en pixeles de la imagen de la pieza. `None` si no hay.
pub fn relieve(m: &Malla, puntos: &[[f64; 3]]) -> Result<Option<Relieve>> {
    if puntos.is_empty() {
        return Ok(None);
    }
    for p in puntos {
        if !dentro(m, [p[0], p[1]]) {
            return Err(error!("el punto de altura ({:.0}, {:.0}) cae fuera de la pieza", p[0], p[1]));
        }
    }
    // Centros: los puntos con su valor y una muestra del contorno con cero.
    let borde: Vec<usize> = (0..m.puntos.len()).filter(|&i| m.en_borde[i]).collect();
    let paso = borde.len().div_ceil(MAX_BORDE).max(1);
    let mut centros: Vec<Punto> = puntos.iter().map(|p| [p[0], p[1]]).collect();
    let mut valores: Vec<f64> = puntos.iter().map(|p| p[2]).collect();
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
    let w = resolver(a).ok_or_else(|| error!("los puntos de altura no dan un sistema resoluble (¿dos en el mismo lugar?)"))?;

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
    Ok(Some(Relieve { extra, gradiente }))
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
        for r in col + 1..n {
            let f = a[r][col] / a[col][col];
            if f != 0.0 {
                for k in col..=n {
                    a[r][k] -= f * a[col][k];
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

    #[test]
    fn pasa_por_el_punto_y_vale_cero_en_la_orilla() {
        let m = disco(100.0);
        let r = relieve(&m, &[[20.0, -10.0, 30.0]]).unwrap().unwrap();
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
        assert!(relieve(&m, &[[80.0, 0.0, 10.0]]).unwrap_err().0.contains("fuera"));
        assert!(relieve(&m, &[]).unwrap().is_none());
    }
}
