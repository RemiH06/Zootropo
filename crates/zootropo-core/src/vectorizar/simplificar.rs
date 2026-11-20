//! Simplificación de polilíneas con Ramer-Douglas-Peucker.
//!
//! Se queda con el punto más lejano a la cuerda mientras esté a más de `tolerancia`
//! y repite en cada mitad. El resultado nunca se aleja de la original más que la
//! tolerancia.

use crate::contorno::{Punto, distancia};

/// Distancia de `p` al segmento `a`-`b`.
fn al_segmento(p: Punto, a: Punto, b: Punto) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let largo2 = dx * dx + dy * dy;
    let s = if largo2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / largo2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (qx, qy) = (a[0] + s * dx - p[0], a[1] + s * dy - p[1]);
    (qx * qx + qy * qy).sqrt()
}

/// Polilínea abierta: conserva los extremos.
pub fn abierta(puntos: &[Punto], tolerancia: f64) -> Vec<Punto> {
    if puntos.len() <= 2 {
        return puntos.to_vec();
    }
    let mut conservar = vec![false; puntos.len()];
    conservar[0] = true;
    conservar[puntos.len() - 1] = true;
    // Pila en vez de recursión: un borde de miles de puntos no desborda.
    let mut pendientes = vec![(0, puntos.len() - 1)];
    while let Some((i, j)) = pendientes.pop() {
        let mut lejano = (0, -1.0);
        for k in i + 1..j {
            let d = al_segmento(puntos[k], puntos[i], puntos[j]);
            if d > lejano.1 {
                lejano = (k, d);
            }
        }
        if lejano.1 > tolerancia {
            conservar[lejano.0] = true;
            pendientes.push((i, lejano.0));
            pendientes.push((lejano.0, j));
        }
    }
    puntos
        .iter()
        .zip(conservar)
        .filter(|(_, c)| *c)
        .map(|(p, _)| *p)
        .collect()
}

/// Polilínea cerrada (sin repetir el primer punto al final). Se parte en el punto 0
/// y en el más lejano a él, que siempre quedan.
pub fn cerrada(puntos: &[Punto], tolerancia: f64) -> Vec<Punto> {
    if puntos.len() <= 3 {
        return puntos.to_vec();
    }
    let lejano = (1..puntos.len())
        .max_by(|&a, &b| {
            let (da, db) = (distancia(puntos[a], puntos[0]), distancia(puntos[b], puntos[0]));
            da.total_cmp(&db).then(b.cmp(&a))
        })
        .unwrap();
    let mut ida = abierta(&puntos[..=lejano], tolerancia);
    let mut vuelta: Vec<Punto> = puntos[lejano..].to_vec();
    vuelta.push(puntos[0]);
    let vuelta = abierta(&vuelta, tolerancia);
    ida.extend_from_slice(&vuelta[1..vuelta.len() - 1]);
    ida
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn quita_puntos_colineales_y_ruido_chico() {
        let p = [[0.0, 0.0], [1.0, 0.1], [2.0, -0.1], [3.0, 0.0], [3.0, 3.0]];
        assert_eq!(abierta(&p, 0.5), [[0.0, 0.0], [3.0, 0.0], [3.0, 3.0]]);
        assert_eq!(abierta(&p, 0.0).len(), 5);
    }

    #[test]
    fn cuadrado_con_puntos_intermedios() {
        let mut p = Vec::new();
        for i in 0..4 {
            p.push([i as f64, 0.0]);
        }
        for i in 0..4 {
            p.push([4.0, i as f64]);
        }
        for i in 0..4 {
            p.push([4.0 - i as f64, 4.0]);
        }
        for i in 0..4 {
            p.push([0.0, 4.0 - i as f64]);
        }
        let s = cerrada(&p, 0.1);
        assert_eq!(s, [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]]);
    }
}
