//! El perfil de cada pieza (globo o bisel, más el relieve a mano) y su altura en el
//! lienzo, que da la profundidad automática.

use super::malla::{self, Malla};
use super::relieve;
use crate::contorno::Punto;
use crate::raster::Imagen;

/// Pasadas de promedio con los vecinos sobre la pendiente de un bisel.
const PASADAS_BISEL: usize = 8;

/// El perfil de una pieza como dos campos por vértice: la altura es
/// g·escala·sqrt(2q) y su normal, proporcional a (−g·a, sqrt(2q)). Las dos formas
/// caben en la misma cuenta, así que el rasterizador no sabe cuál dibuja.
pub(super) struct Inflado {
    pub(super) q: Vec<f64>,
    pub(super) a: Vec<Punto>,
    pub(super) escala: f64,
    pub(super) con_cara: bool,
    /// Altura extra de los puntos puestos a mano, ya en pixeles (no la escala el grosor).
    pub(super) extra: Option<relieve::Relieve>,
}

impl Inflado {
    /// Altura extra del relieve en el vértice `i` y la parte horizontal de la normal del
    /// frente, g·a + ∇Δ·sqrt(2q). Un relieve que hundiría más del 90 % del perfil se
    /// topa ahí (Δ = −0.9·h, la misma cuenta): así no atraviesa la espalda.
    pub(super) fn frente(&self, i: usize, grosor: f64, raiz: f64) -> (f64, Punto) {
        let g = [grosor * self.a[i][0], grosor * self.a[i][1]];
        let Some(r) = &self.extra else { return (0.0, g) };
        let tope = -0.9 * grosor * self.escala * raiz;
        if r.extra[i] < tope {
            return (tope, [0.1 * g[0], 0.1 * g[1]]);
        }
        let d = r.gradiente[i];
        (r.extra[i], [g[0] + d[0] * raiz, g[1] + d[1] * raiz])
    }

    pub(super) fn de(m: &Malla, bisel: Option<f64>) -> Inflado {
        match bisel {
            // Globo: q = u (Poisson) y a = ∇u.
            None => Inflado {
                q: m.u.clone(),
                a: m.gradiente.clone(),
                escala: 1.0,
                con_cara: false,
                extra: None,
            },
            // Bisel de radio R: con s = min(d/R, 1), la altura R·sqrt(2s − s²) es un
            // cuarto de círculo que llega plano a la distancia R del borde; su pendiente
            // por sqrt(2s − s²) es (1 − s) en la dirección hacia adentro.
            Some(r) => {
                let (mut q, mut a) = (Vec::new(), Vec::new());
                let mut plana = Vec::new();
                for (d, dir) in m.distancias(r) {
                    let s = (d / r).min(1.0);
                    q.push((2.0 * s - s * s) / 2.0);
                    a.push([(1.0 - s) * dir[0], (1.0 - s) * dir[1]]);
                    plana.push(s >= 1.0);
                }
                // La escalera de pixeles que le queda al contorno tuerce un poco la
                // dirección al borde, y en un radio ancho eso se abre en rayos: un peine
                // en las bandas. La cara plana se queda exactamente plana.
                malla::suavizar(&mut a, &m.triangulos, PASADAS_BISEL);
                for (a, plana) in a.iter_mut().zip(plana) {
                    if plana {
                        *a = [0.0, 0.0];
                    }
                }
                Inflado {
                    q,
                    a,
                    escala: r,
                    con_cara: true,
                    extra: None,
                }
            }
        }
    }
}

/// Altura del frente de una pieza en cada pixel del lienzo que cubre, para la
/// profundidad automática.
pub(super) struct Alturas {
    /// Caja en pixeles enteros del lienzo: x0, y0, ancho, alto.
    caja: [i64; 4],
    /// Altura en el centro de cada pixel; negativa fuera de la silueta.
    h: Vec<f64>,
}

impl Alturas {
    pub(super) fn de(m: &Malla, f: &Inflado, img: &Imagen, origen: [f64; 2], grosor: f64) -> Alturas {
        // Solo la caja de la malla: una pieza chica en un lienzo grande es casi vacío.
        let (mut a, mut b) = ([f64::MAX; 2], [f64::MIN; 2]);
        for p in &m.puntos {
            for k in 0..2 {
                a[k] = a[k].min(p[k]);
                b[k] = b[k].max(p[k]);
            }
        }
        let (cx, cy) = (a[0].floor().max(0.0) as usize, a[1].floor().max(0.0) as usize);
        let w = (b[0].ceil().max(0.0) as usize).min(img.ancho as usize);
        let alto = (b[1].ceil().max(0.0) as usize).min(img.alto as usize);
        let ancho = w - cx;
        let mut h = vec![-1.0; ancho * (alto - cy)];
        for t in &m.triangulos {
            let p = t.map(|i| m.puntos[i as usize]);
            let u = t.map(|i| f.q[i as usize]);
            let ex = t.map(|i| f.frente(i as usize, grosor, (2.0 * f.q[i as usize]).sqrt()).0);
            let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
            if area <= 0.0 {
                continue;
            }
            let x0 = p.iter().map(|q| q[0]).fold(f64::MAX, f64::min).floor().max(0.0) as usize;
            let x1 = (p.iter().map(|q| q[0]).fold(f64::MIN, f64::max).ceil().max(0.0) as usize).min(w);
            let y0 = p.iter().map(|q| q[1]).fold(f64::MAX, f64::min).floor().max(0.0) as usize;
            let y1 = (p.iter().map(|q| q[1]).fold(f64::MIN, f64::max).ceil().max(0.0) as usize).min(alto);
            for y in y0..y1 {
                for x in x0..x1 {
                    let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                    let e = [(1usize, 2usize), (2, 0), (0, 1)]
                        .map(|(a, b)| (p[b][0] - p[a][0]) * (py - p[a][1]) - (p[b][1] - p[a][1]) * (px - p[a][0]));
                    if e.iter().all(|&v| v >= 0.0) {
                        let uu = (e[0] * u[0] + e[1] * u[1] + e[2] * u[2]) / area;
                        let extra = (e[0] * ex[0] + e[1] * ex[1] + e[2] * ex[2]) / area;
                        h[(y - cy) * ancho + x - cx] = grosor * f.escala * (2.0 * uu.max(0.0)).sqrt() + extra;
                    }
                }
            }
        }
        Alturas {
            caja: [
                origen[0].floor() as i64 + cx as i64,
                origen[1].floor() as i64 + cy as i64,
                ancho as i64,
                (alto - cy) as i64,
            ],
            h,
        }
    }

    /// Centro de los pixeles que cubre, en pixeles del lienzo.
    pub(super) fn centro(&self) -> [f64; 2] {
        self.centro_comun(self).unwrap_or([
            self.caja[0] as f64 + self.caja[2] as f64 / 2.0,
            self.caja[1] as f64 + self.caja[3] as f64 / 2.0,
        ])
    }

    /// Centro de los pixeles que cubren las dos piezas.
    pub(super) fn centro_comun(&self, otra: &Alturas) -> Option<[f64; 2]> {
        let [ax, ay, aw, ah] = self.caja;
        let [bx, by, bw, bh] = otra.caja;
        let (mut sx, mut sy, mut n) = (0.0, 0.0, 0u64);
        for y in ay.max(by)..(ay + ah).min(by + bh) {
            for x in ax.max(bx)..(ax + aw).min(bx + bw) {
                if self.h[((y - ay) * aw + (x - ax)) as usize] >= 0.0
                    && otra.h[((y - by) * bw + (x - bx)) as usize] >= 0.0
                {
                    sx += x as f64 + 0.5;
                    sy += y as f64 + 0.5;
                    n += 1;
                }
            }
        }
        (n > 0).then(|| [sx / n as f64, sy / n as f64])
    }

    /// Cuánto tiene que subir esta pieza para quedar delante de `abajo` donde las dos
    /// cubren el mismo pixel: el máximo de h_abajo − h_esta. `None` si no se tapan.
    pub(super) fn encima_de(&self, abajo: &Alturas) -> Option<f64> {
        let [ax, ay, aw, ah] = self.caja;
        let [bx, by, bw, bh] = abajo.caja;
        let (x0, x1) = (ax.max(bx), (ax + aw).min(bx + bw));
        let (y0, y1) = (ay.max(by), (ay + ah).min(by + bh));
        let mut maximo: Option<f64> = None;
        for y in y0..y1 {
            for x in x0..x1 {
                let a = self.h[((y - ay) * aw + (x - ax)) as usize];
                let b = abajo.h[((y - by) * bw + (x - bx)) as usize];
                if a >= 0.0 && b >= 0.0 {
                    maximo = Some(maximo.map_or(b - a, |m| m.max(b - a)));
                }
            }
        }
        maximo
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::volumen::muneco::Pieza;

    fn disco(r: f64) -> Malla {
        let n = 400;
        let borde: Vec<Punto> = (0..n)
            .map(|i| {
                let (s, c) = libm::sincos(i as f64 / n as f64 * std::f64::consts::TAU);
                [r * c, r * s]
            })
            .collect();
        Malla::de_contorno(&borde).unwrap()
    }

    /// Un bisel de radio 20 en un disco de radio 100: cara plana a altura 20 desde la
    /// distancia 20 del borde, y la normal ahí apunta de frente.
    #[test]
    fn bisel_plano_arriba_con_orilla_redonda() {
        let m = disco(100.0);
        let f = Inflado::de(&m, Some(20.0));
        for i in 0..m.puntos.len() {
            let rho = (m.puntos[i][0].powi(2) + m.puntos[i][1].powi(2)).sqrt();
            let h = f.escala * (2.0 * f.q[i]).sqrt();
            if rho < 75.0 {
                assert!((h - 20.0).abs() < 1e-9 && f.a[i] == [0.0, 0.0], "ρ = {rho}: h = {h}");
            }
            // En la orilla, un cuarto de círculo: h² + (20 − d)² = 20².
            let d = 100.0 - rho;
            if d > 1.0 && d < 19.0 {
                let esperada = (400.0 - (20.0 - d).powi(2)).sqrt();
                assert!((h - esperada).abs() < 0.6, "d = {d}: {h} contra {esperada}");
            }
        }
    }

    /// El globo es exactamente el Poisson de V2.1.
    #[test]
    fn globo_es_poisson() {
        let m = disco(60.0);
        let f = Inflado::de(&m, None);
        assert_eq!(f.q, m.u);
        assert_eq!(f.escala, 1.0);
    }

    /// El relieve sale por el frente y la espalda conserva su perfil: una nariz no
    /// abulta la nuca. Y uno muy hondo no atraviesa la espalda.
    #[test]
    fn el_relieve_es_solo_del_frente() {
        let m = disco(100.0);
        let pieza = |altura: f64| {
            let mut f = Inflado::de(&m, None);
            let punto = crate::capas::volumen::PuntoRelieve {
                x: 0.0,
                y: 0.0,
                altura,
                radio: None,
            };
            f.extra = relieve::relieve(&m, &[punto]).unwrap();
            let img = Imagen {
                ancho: 1,
                alto: 1,
                pixeles: vec![[0; 4]],
            };
            Pieza::nueva(&m, &f, img, [0.0, 0.0], 1.0, 0.0)
        };
        let limites = |p: &Pieza| {
            let z = p.vertices.iter().map(|v| v.p[2]);
            (z.clone().fold(f64::MAX, f64::min), z.fold(f64::MIN, f64::max))
        };
        let (atras, adelante) = limites(&pieza(30.0));
        assert!((adelante - 130.0).abs() < 2.0, "frente a {adelante}");
        assert!((atras + 100.0).abs() < 2.0, "espalda a {atras}");
        let hondo = pieza(-500.0);
        let n = m.puntos.len();
        assert!(hondo.vertices[..n].iter().all(|v| v.p[2] >= 0.0));
    }
}
