//! Deformación de una pieza dentro de su plano: se dobla en arco desde su pivote y una
//! onda la recorre hacia la punta. Con eso una venda o un mechón ondea en vez de girar
//! como cartón. Es geometría directa por vértice: cada cuadro sale de su tiempo, sin
//! simulación que arrastrar.

use super::muneco::Vertice;
use crate::capas::volumen::Onda;

/// Cómo está la tela de una pieza en un cuadro.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tela {
    pub onda: Onda,
    /// Multiplica la amplitud: 0 sin viento.
    pub fuerza: f64,
    /// Grados que se dobla de la raíz a la punta, a favor de las manecillas.
    pub dobla: f64,
    pub t: f64,
}

/// Un vértice ya deformado: su lugar, el giro local y lo que los pliegues inclinan la
/// normal, en el eje de la tela y a través.
pub(super) struct Deformado {
    pub p: [f64; 3],
    pub giro: (f64, f64),
    pub pliegue: [f64; 2],
}

/// Cuánto inclinan los pliegues la normal, solo para la luz.
const PLIEGUE: f64 = 0.55;

impl Tela {
    /// Lo que mide la tela del pivote a la punta, en el sentido de la onda.
    fn extension(&self, vertices: &[Vertice], pivote: [f64; 3], eje: [f64; 2]) -> f64 {
        vertices
            .iter()
            .map(|v| (v.p[0] - pivote[0]) * eje[0] + (v.p[1] - pivote[1]) * eje[1])
            .fold(1.0, f64::max)
    }

    pub(super) fn deformar(&self, vertices: &[Vertice], pivote: [f64; 3]) -> Vec<Deformado> {
        let o = &self.onda;
        let (s, c) = libm::sincos(o.direccion.to_radians());
        let (eje, lado) = ([c, s], [-s, c]);
        let total = self.extension(vertices, pivote, eje);
        let arco = self.dobla.to_radians() / total;
        let vuelta = core::f64::consts::TAU;
        let k = vuelta / o.largo;
        let avance = vuelta * (o.velocidad * self.t + o.fase);
        vertices
            .iter()
            .map(|v| {
                let d = [v.p[0] - pivote[0], v.p[1] - pivote[1]];
                let a = d[0] * eje[0] + d[1] * eje[1];
                let b = d[0] * lado[0] + d[1] * lado[1];
                if a <= 0.0 {
                    return Deformado {
                        p: v.p,
                        giro: (0.0, 1.0),
                        pliegue: [0.0; 2],
                    };
                }
                // Dos ondas que no se repiten juntas; crecen hacia la punta suelta.
                let u = a / total;
                let peso = u * (0.35 + 0.65 * u) * self.fuerza;
                let sesgada = b * 0.6; // la onda cruza la tela al sesgo
                let (s1, c1) = libm::sincos(k * (a + sesgada) - avance);
                let (s2, c2) = libm::sincos(k * 2.3 * (a - sesgada) - 1.7 * avance + 1.9);
                let corre = o.amplitud * peso * (s1 + 0.32 * s2);
                let pendiente = o.amplitud * peso * k * (c1 + 0.32 * 2.3 * c2);
                // Arco de la línea media y, sobre él, la onda a través.
                let giro = arco * a;
                let (sg, cg) = libm::sincos(giro);
                let (x, y) = if arco.abs() * total < 1e-6 {
                    (a, 0.0)
                } else {
                    (sg / arco, (1.0 - cg) / arco)
                };
                let b = b + corre;
                let (x, y) = (x - sg * b, y + cg * b);
                let total_giro = giro + libm::atan(pendiente);
                Deformado {
                    p: [
                        pivote[0] + x * eje[0] + y * lado[0],
                        pivote[1] + x * eje[1] + y * lado[1],
                        v.p[2],
                    ],
                    giro: libm::sincos(total_giro),
                    pliegue: {
                        let f = PLIEGUE * self.fuerza.min(1.5) * u.min(0.25) * 4.0;
                        let (l, t) = (-c1 * f - 0.5 * c2 * f, -0.5 * c1 * f + 0.4 * c2 * f);
                        [l * eje[0] + t * lado[0], l * eje[1] + t * lado[1]]
                    },
                }
            })
            .collect()
    }
}
