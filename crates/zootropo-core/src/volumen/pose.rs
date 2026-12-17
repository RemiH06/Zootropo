//! Dónde queda cada pieza en un cuadro: la vista, el giro de cada pieza sobre su
//! pivote y el de sus padres, y su lugar en las muestras de pantalla.

use super::lienzo::MUESTREO;
use super::muneco::Muneco;
use super::tela::Deformado;

/// Cómo se ve el muñeco en un cuadro.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vista {
    /// Grados alrededor del eje vertical; positivo, la cara gira hacia la derecha de
    /// quien mira.
    pub giro: f64,
    /// Grados alrededor del eje horizontal; positivo, la cara mira hacia arriba.
    pub inclinacion: f64,
    /// Pixeles de pantalla por pixel del lienzo del personaje.
    pub escala: f64,
    /// Dónde cae el centro del muñeco en pantalla, en pixeles.
    pub centro: [f64; 2],
}

pub(super) fn normalizar([x, y, z]: [f64; 3]) -> [f64; 3] {
    let l = (x * x + y * y + z * z).sqrt();
    if l > 0.0 {
        [x / l, y / l, z / l]
    } else {
        [0.0, 0.0, 1.0]
    }
}

pub(super) fn punto3(a: [f64; 3], b: [f64; 3]) -> f64 {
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

/// Matriz de 3 × 3 para girar una pieza sobre su pivote.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Mat3([[f64; 3]; 3]);

impl Mat3 {
    /// Primero `rotacion` en el plano del dibujo (a favor de las manecillas, con y
    /// hacia abajo), luego `giro` (eje vertical) y luego `inclinacion` (eje
    /// horizontal), con los mismos signos que la vista.
    fn de_pose([giro, inclinacion, rotacion]: [f64; 3]) -> Mat3 {
        let (sr, cr) = libm::sincos(rotacion.to_radians());
        let (sg, cg) = libm::sincos(giro.to_radians());
        let (si, ci) = libm::sincos(inclinacion.to_radians());
        let rz = Mat3([[cr, -sr, 0.0], [sr, cr, 0.0], [0.0, 0.0, 1.0]]);
        let ry = Mat3([[cg, 0.0, sg], [0.0, 1.0, 0.0], [-sg, 0.0, cg]]);
        let rx = Mat3([[1.0, 0.0, 0.0], [0.0, ci, -si], [0.0, si, ci]]);
        rx.por(&ry).por(&rz)
    }

    fn por(&self, o: &Mat3) -> Mat3 {
        let mut m = [[0.0; 3]; 3];
        for (i, fila) in m.iter_mut().enumerate() {
            for (j, v) in fila.iter_mut().enumerate() {
                *v = self.0[i][0] * o.0[0][j] + self.0[i][1] * o.0[1][j] + self.0[i][2] * o.0[2][j];
            }
        }
        Mat3(m)
    }

    pub(super) fn aplicar(&self, v: [f64; 3]) -> [f64; 3] {
        let m = &self.0;
        [
            m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
            m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
            m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
        ]
    }
}

/// Pose de una pieza en un cuadro: giro, inclinacion y rotacion en grados sobre su
/// pivote, y luego cuánto se corre en x e y, en pixeles del lienzo.
pub type Pose = [f64; 5];

/// Giro y traslación de una pieza en el mundo; `None` si no se mueve.
pub(super) type Mundo = Option<(Mat3, [f64; 3])>;

/// Dónde queda cada pieza con las poses del cuadro: giro y traslación del mundo, o
/// `None` si ni ella ni sus padres se mueven (así, sin poses, los bytes son los de
/// antes). Cada pieza gira sobre su pivote y luego con su padre.
pub(super) fn mundos(m: &Muneco, poses: &[Pose]) -> Vec<Mundo> {
    let n = m.piezas.len();
    let mut salida: Vec<Option<Mundo>> = vec![None; n];
    fn uno(i: usize, m: &Muneco, poses: &[Pose], hechas: &mut Vec<Option<Mundo>>, pasos: usize) -> Mundo {
        if let Some(h) = hechas[i] {
            return h;
        }
        let pose = poses.get(i).copied().unwrap_or([0.0; 5]);
        let local = (pose != [0.0; 5]).then(|| {
            let [giro, inclinacion, rotacion, x, y] = pose;
            let r = Mat3::de_pose([giro, inclinacion, rotacion]);
            let c = m.piezas[i].pivote;
            let rc = r.aplicar(c);
            (r, [c[0] - rc[0] + x, c[1] - rc[1] + y, c[2] - rc[2]])
        });
        let padre = match m.piezas[i].padre {
            Some(p) if pasos < m.piezas.len() => uno(p, m, poses, hechas, pasos + 1),
            _ => None,
        };
        let total = match (padre, local) {
            (None, l) => l,
            (Some(w), None) => Some(w),
            (Some((rp, tp)), Some((rl, tl))) => {
                let t = rp.aplicar(tl);
                Some((rp.por(&rl), [t[0] + tp[0], t[1] + tp[1], t[2] + tp[2]]))
            }
        };
        hechas[i] = Some(total);
        total
    }
    (0..n).map(|i| uno(i, m, poses, &mut salida, 0)).collect()
}

/// La vista de un cuadro en muestras de pantalla (`MUESTREO` por pixel).
pub(super) struct Camara {
    rot: Rotacion,
    centro: [f64; 2],
    /// Muestras de pantalla por pixel del lienzo del personaje.
    pub(super) k: f64,
    /// Centro del muñeco, sobre el que gira la vista.
    c: [f64; 3],
}

impl Camara {
    pub(super) fn de(vista: &Vista, muneco: &Muneco) -> Camara {
        let s = MUESTREO as f64;
        Camara {
            rot: Rotacion::de(vista),
            centro: [vista.centro[0] * s, vista.centro[1] * s],
            k: vista.escala * s,
            c: muneco.centro,
        }
    }

    fn a_pantalla(&self, p: [f64; 3]) -> [f64; 3] {
        let (c, k) = (self.c, self.k);
        let q = self.rot.aplicar([p[0] - c[0], p[1] - c[1], p[2] - c[2]]);
        [self.centro[0] + q[0] * k, self.centro[1] + q[1] * k, q[2] * k]
    }

    /// Una dirección (normal) de una pieza: su giro y luego el de la vista.
    pub(super) fn girar(&self, w: &Mundo, d: [f64; 3]) -> [f64; 3] {
        match w {
            Some((r, _)) => self.rot.aplicar(r.aplicar(d)),
            None => self.rot.aplicar(d),
        }
    }

    /// Los vértices de cada pieza en muestras de pantalla, con su tela, su pose y su
    /// sesgo de profundidad.
    pub(super) fn pantallas(
        &self,
        muneco: &Muneco,
        mundos: &[Mundo],
        telas: &[Option<Vec<Deformado>>],
    ) -> Vec<Vec<[f64; 3]>> {
        let k = self.k;
        muneco
            .piezas
            .iter()
            .zip(mundos)
            .zip(telas)
            .map(|((p, w), tela)| {
                let sesgo = p.sesgo * k;
                p.vertices
                    .iter()
                    .enumerate()
                    .map(|(i, v)| {
                        let vp = tela.as_ref().map_or(v.p, |d| d[i].p);
                        let q = match w {
                            Some((r, t)) => {
                                let q = r.aplicar(vp);
                                [q[0] + t[0], q[1] + t[1], q[2] + t[2]]
                            }
                            None => vp,
                        };
                        let mut s = self.a_pantalla(q);
                        s[2] += sesgo;
                        s
                    })
                    .collect()
            })
            .collect()
    }
}
