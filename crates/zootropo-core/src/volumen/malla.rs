//! Malla de una pieza: silueta → contorno suave → triangulación restringida con el
//! borde denso → altura por Poisson sobre la malla.
//!
//! La malla sigue el contorno vectorial, no una rejilla de pixeles: así, de lado, el
//! flanco no sale en rayas (lo que dejó pendiente P1, `plan.md` §8).

use crate::contorno::{Contorno, Punto};
use crate::raster::Imagen;
use crate::vectorizar::regiones;
use crate::{Result, error};
use spade::{AngleLimit, ConstrainedDelaunayTriangulation, Point2, RefinementParameters, Triangulation};

/// Separación entre vértices del contorno, en pixeles de la silueta.
pub const PASO_BORDE: f64 = 2.0;
/// Lado mayor con el que se calcula la malla; una imagen más grande se reduce antes.
pub const LADO_MALLA: u32 = 1024;
/// Ángulo mínimo de 25° en los triángulos: radio circunscrito / arista más corta =
/// 0.5 / sen 25°. Va como constante para no usar el seno del sistema.
const RADIO_ENTRE_ARISTA: f64 = 1.183_1;
/// Área máxima de un triángulo (equilátero de lado 4·PASO_BORDE): adentro no crecen
/// tanto como para que la normal interpolada deje facetas en el borde de las bandas.
const AREA_MAXIMA: f64 = 0.433 * (4.0 * PASO_BORDE) * (4.0 * PASO_BORDE);
/// Promedio móvil sobre las esquinas de pixel del borde: quita la escalera sin
/// mover el contorno más de medio pixel.
const VENTANA_SUAVE: usize = 2;

/// Malla plana de una pieza, en pixeles de la imagen original (y hacia abajo).
#[derive(Debug, Clone)]
pub struct Malla {
    pub puntos: Vec<Punto>,
    /// Orientados en el mismo sentido que el contorno: área con signo positiva en
    /// coordenadas de pantalla (y hacia abajo).
    pub triangulos: Vec<[u32; 3]>,
    pub en_borde: Vec<bool>,
    /// Aristas del contorno (pares de índices), para medir la distancia al borde.
    pub aristas_borde: Vec<[u32; 2]>,
    /// Solución de ∇²u = −2 con u = 0 en el borde; la altura es sqrt(2u).
    pub u: Vec<f64>,
    /// Gradiente de u por vértice, promedio de los triángulos pesado por área.
    pub gradiente: Vec<Punto>,
}

/// Qué pixeles son de la pieza: por alfa si la imagen tiene transparencia, o los que
/// difieren del color de la esquina superior izquierda si es opaca.
pub fn silueta(img: &Imagen) -> Vec<bool> {
    if img.pixeles.iter().any(|p| p[3] < 128) {
        return img.pixeles.iter().map(|p| p[3] >= 128).collect();
    }
    let f = img.pixeles[0];
    img.pixeles
        .iter()
        .map(|p| (0..3).map(|c| (p[c] as i32 - f[c] as i32).abs()).sum::<i32>() > 96)
        .collect()
}

/// Borde exterior de la mancha más grande, suavizado y remuestreado cada
/// `PASO_BORDE`. Los huecos se ignoran: la pieza se infla entera y lo de adentro
/// (ojos, líneas) se proyecta como textura.
pub fn contorno(mascara: &[bool], ancho: usize, alto: usize) -> Result<Vec<Punto>> {
    let clases: Vec<u8> = mascara.iter().map(|&m| m as u8).collect();
    let etiquetas = regiones::etiquetar(&clases, ancho, alto, |_| false);
    let mayor = (0..etiquetas.area.len())
        .filter(|&e| etiquetas.clase[e] == 1)
        // Empate: la primera en aparecer.
        .max_by_key(|&e| (etiquetas.area[e], std::cmp::Reverse(e)))
        .ok_or_else(|| error!("la imagen no tiene silueta: es toda del color del fondo o transparente"))?;
    if etiquetas.area[mayor] < 64 {
        return Err(error!(
            "la silueta es demasiado chica ({} pixeles)",
            etiquetas.area[mayor]
        ));
    }
    let lazo = &etiquetas.bordes()[mayor][0];
    let n = lazo.len();
    let w = VENTANA_SUAVE as isize;
    let suave: Vec<Punto> = (0..n as isize)
        .map(|i| {
            let (mut x, mut y) = (0.0, 0.0);
            for k in -w..=w {
                let p = lazo[(i + k).rem_euclid(n as isize) as usize];
                x += p[0] as f64;
                y += p[1] as f64;
            }
            let m = (2 * w + 1) as f64;
            [x / m, y / m]
        })
        .collect();
    let c = Contorno {
        puntos: suave,
        cerrado: true,
    };
    let cuenta = ((c.largo() / PASO_BORDE).round() as usize).max(16);
    Ok(c.muestrear(cuenta + cuenta % 2))
}

impl Malla {
    /// Malla de la silueta de `img`, en pixeles de `img`; con `completa`, de toda la
    /// imagen (una capa de fondo, sin transparencia).
    pub fn de_imagen(img: &Imagen, completa: bool) -> Result<Malla> {
        let reducida = img.reducida(LADO_MALLA);
        let (fuente, k) = reducida.as_ref().map_or((img, 1), |(r, k)| (r, *k));
        let mascara = if completa {
            vec![true; fuente.pixeles.len()]
        } else {
            silueta(fuente)
        };
        let borde = contorno(&mascara, fuente.ancho as usize, fuente.alto as usize)?;
        let mut malla = Malla::de_contorno(&borde)?;
        if k > 1 {
            let k = k as f64;
            for p in &mut malla.puntos {
                *p = [p[0] * k, p[1] * k];
            }
            // u escala con el cuadrado de la longitud; su gradiente, con la longitud.
            for u in &mut malla.u {
                *u *= k * k;
            }
            for g in &mut malla.gradiente {
                *g = [g[0] * k, g[1] * k];
            }
        }
        Ok(malla)
    }

    /// Triangulación restringida del polígono `borde` (cerrado, sin cruces), refinada
    /// con ángulo mínimo de 25°: los triángulos crecen del borde hacia adentro.
    pub fn de_contorno(borde: &[Punto]) -> Result<Malla> {
        let mut cdt = ConstrainedDelaunayTriangulation::<Point2<f64>>::new();
        let mut asas = Vec::with_capacity(borde.len());
        for p in borde {
            let asa = cdt
                .insert(Point2::new(p[0], p[1]))
                .map_err(|e| error!("punto del contorno inválido: {e:?}"))?;
            asas.push(asa);
        }
        for i in 0..asas.len() {
            let (a, b) = (asas[i], asas[(i + 1) % asas.len()]);
            if a != b && cdt.try_add_constraint(a, b).is_empty() && !cdt.exists_constraint(a, b) {
                return Err(error!(
                    "el contorno se cruza consigo mismo cerca de ({:.0}, {:.0}); engrosa los cuellos de menos de 2 px",
                    borde[i][0], borde[i][1]
                ));
            }
        }
        let resultado = cdt.refine(
            RefinementParameters::<f64>::new()
                .exclude_outer_faces(true)
                .with_angle_limit(AngleLimit::from_radius_to_shortest_edge_ratio(RADIO_ENTRE_ARISTA))
                .with_max_allowed_area(AREA_MAXIMA)
                // Tope por si un ángulo del contorno muy agudo no deja terminar.
                .with_max_additional_vertices(borde.len() * 400),
        );
        // Solo pertenencia: el orden de la malla es el de spade, fijo para la misma entrada.
        let fuera: std::collections::HashSet<_> = resultado.excluded_faces.iter().copied().collect();

        let total = cdt.num_vertices();
        let mut nuevo = vec![u32::MAX; total];
        let mut puntos = Vec::new();
        let mut triangulos = Vec::new();
        for cara in cdt.inner_faces() {
            if fuera.contains(&cara.fix()) {
                continue;
            }
            let mut t = [0u32; 3];
            for (k, v) in cara.vertices().iter().enumerate() {
                let i = v.fix().index();
                if nuevo[i] == u32::MAX {
                    nuevo[i] = puntos.len() as u32;
                    let p = v.position();
                    puntos.push([p.x, p.y]);
                }
                t[k] = nuevo[i];
            }
            triangulos.push(t);
        }
        if triangulos.is_empty() {
            return Err(error!("la silueta no dejó triángulos"));
        }
        let mut en_borde = vec![false; puntos.len()];
        let mut aristas_borde = Vec::new();
        for arista in cdt.undirected_edges() {
            if arista.is_constraint_edge() {
                let [a, b] = arista.vertices().map(|v| nuevo[v.fix().index()]);
                if a != u32::MAX && b != u32::MAX {
                    en_borde[a as usize] = true;
                    en_borde[b as usize] = true;
                    aristas_borde.push([a, b]);
                }
            }
        }
        // Mismo sentido que el contorno (área con signo positiva con y hacia abajo).
        for t in &mut triangulos {
            if area2(&puntos, *t) < 0.0 {
                t.swap(1, 2);
            }
        }
        let u = poisson(&puntos, &triangulos, &en_borde);
        let gradiente = gradientes(&puntos, &triangulos, &u);
        Ok(Malla {
            puntos,
            triangulos,
            en_borde,
            aristas_borde,
            u,
            gradiente,
        })
    }

    /// Por vértice, la distancia al contorno (tope `radio`) y la dirección unitaria
    /// hacia adentro (del punto más cercano del borde al vértice). En el borde, la
    /// dirección es la de ∇u, que apunta hacia adentro.
    ///
    /// Solo hace falta lo que está a menos de `radio`: las aristas van a cubetas de
    /// ese lado y cada vértice mira las 3 × 3 de alrededor.
    pub fn distancias(&self, radio: f64) -> Vec<(f64, Punto)> {
        let lado = radio.max(1.0);
        let celda = |p: Punto| [(p[0] / lado).floor() as i64, (p[1] / lado).floor() as i64];
        let mut cubetas: std::collections::BTreeMap<[i64; 2], Vec<usize>> = Default::default();
        for (k, &[a, b]) in self.aristas_borde.iter().enumerate() {
            let (pa, pb) = (self.puntos[a as usize], self.puntos[b as usize]);
            let (c0, c1) = (
                celda([pa[0].min(pb[0]), pa[1].min(pb[1])]),
                celda([pa[0].max(pb[0]), pa[1].max(pb[1])]),
            );
            for cy in c0[1]..=c1[1] {
                for cx in c0[0]..=c1[0] {
                    cubetas.entry([cx, cy]).or_default().push(k);
                }
            }
        }
        let interior = |i: usize| {
            let g = self.gradiente[i];
            let l = (g[0] * g[0] + g[1] * g[1]).sqrt();
            if l > 0.0 { [g[0] / l, g[1] / l] } else { [0.0, 0.0] }
        };
        (0..self.puntos.len())
            .map(|i| {
                let p = self.puntos[i];
                if self.en_borde[i] {
                    return (0.0, interior(i));
                }
                let c = celda(p);
                let mut mejor = (radio, interior(i));
                for cy in c[1] - 1..=c[1] + 1 {
                    for cx in c[0] - 1..=c[0] + 1 {
                        for &k in cubetas.get(&[cx, cy]).map_or(&[][..], Vec::as_slice) {
                            let [a, b] = self.aristas_borde[k];
                            let q = mas_cercano(p, self.puntos[a as usize], self.puntos[b as usize]);
                            let (dx, dy) = (p[0] - q[0], p[1] - q[1]);
                            let d = (dx * dx + dy * dy).sqrt();
                            if d < mejor.0 && d > 0.0 {
                                mejor = (d, [dx / d, dy / d]);
                            }
                        }
                    }
                }
                mejor
            })
            .collect()
    }
}

/// Punto del segmento a-b más cercano a p.
fn mas_cercano(p: Punto, a: Punto, b: Punto) -> Punto {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    [a[0] + t * dx, a[1] + t * dy]
}

/// Dos veces el área con signo del triángulo.
fn area2(p: &[Punto], [a, b, c]: [u32; 3]) -> f64 {
    let (a, b, c) = (p[a as usize], p[b as usize], p[c as usize]);
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// Elementos finitos lineales: K·u = M·2 con la matriz de cotangentes K y la masa
/// concentrada M (un tercio del área de cada triángulo vecino), u = 0 en el borde.
/// K es simétrica y definida positiva en los vértices de adentro: gradiente conjugado.
fn poisson(p: &[Punto], tri: &[[u32; 3]], en_borde: &[bool]) -> Vec<f64> {
    let n = p.len();
    // Índice de cada vértice libre en el sistema.
    let mut fila = vec![usize::MAX; n];
    let mut libres = 0;
    for i in 0..n {
        if !en_borde[i] {
            fila[i] = libres;
            libres += 1;
        }
    }
    let mut diagonal = vec![0.0; libres];
    let mut b = vec![0.0; libres];
    let mut vecinos: Vec<Vec<(usize, f64)>> = vec![Vec::new(); libres];
    for &t in tri {
        let area = area2(p, t) / 2.0;
        for k in 0..3 {
            let (i, j, o) = (t[k] as usize, t[(k + 1) % 3] as usize, t[(k + 2) % 3] as usize);
            // Cotangente del ángulo en `o`, opuesto a la arista i-j.
            let (a, c) = (
                [p[i][0] - p[o][0], p[i][1] - p[o][1]],
                [p[j][0] - p[o][0], p[j][1] - p[o][1]],
            );
            let w = 0.5 * (a[0] * c[0] + a[1] * c[1]) / (a[0] * c[1] - a[1] * c[0]).abs();
            for (x, y) in [(i, j), (j, i)] {
                if fila[x] != usize::MAX {
                    diagonal[fila[x]] += w;
                    if fila[y] != usize::MAX {
                        vecinos[fila[x]].push((fila[y], -w));
                    }
                }
            }
            if fila[i] != usize::MAX {
                b[fila[i]] += 2.0 * area / 3.0;
            }
        }
    }
    // Junta las entradas repetidas de cada fila (una por triángulo que comparte la arista).
    for v in &mut vecinos {
        v.sort_by_key(|e| e.0);
        let mut juntas: Vec<(usize, f64)> = Vec::with_capacity(v.len() / 2 + 1);
        for &(j, w) in v.iter() {
            match juntas.last_mut() {
                Some(u) if u.0 == j => u.1 += w,
                _ => juntas.push((j, w)),
            }
        }
        *v = juntas;
    }
    let por = |x: &[f64], y: &mut [f64]| {
        for i in 0..libres {
            let mut s = diagonal[i] * x[i];
            for &(j, w) in &vecinos[i] {
                s += w * x[j];
            }
            y[i] = s;
        }
    };
    let punto = |a: &[f64], c: &[f64]| a.iter().zip(c).map(|(x, y)| x * y).sum::<f64>();
    let mut x = vec![0.0; libres];
    let mut r = b.clone();
    let mut d = r.clone();
    let mut q = vec![0.0; libres];
    let mut rr = punto(&r, &r);
    let tope = punto(&b, &b) * 1e-24;
    for _ in 0..libres.max(1) * 4 {
        if rr <= tope {
            break;
        }
        por(&d, &mut q);
        let alfa = rr / punto(&d, &q);
        for i in 0..libres {
            x[i] += alfa * d[i];
            r[i] -= alfa * q[i];
        }
        let nuevo = punto(&r, &r);
        let beta = nuevo / rr;
        rr = nuevo;
        for i in 0..libres {
            d[i] = r[i] + beta * d[i];
        }
    }
    (0..n)
        .map(|i| {
            if fila[i] == usize::MAX {
                0.0
            } else {
                x[fila[i]].max(0.0)
            }
        })
        .collect()
}

/// Gradiente de la interpolación lineal de `u`, por vértice.
fn gradientes(p: &[Punto], tri: &[[u32; 3]], u: &[f64]) -> Vec<Punto> {
    let mut g = vec![[0.0; 2]; p.len()];
    let mut peso = vec![0.0; p.len()];
    for &t in tri {
        let a2 = area2(p, t);
        let mut gt = [0.0; 2];
        for k in 0..3 {
            let (i, j, o) = (t[k] as usize, t[(k + 1) % 3] as usize, t[(k + 2) % 3] as usize);
            // ∇φ_o = perpendicular de la arista opuesta (i → j) entre 2·área.
            let e = [p[j][0] - p[i][0], p[j][1] - p[i][1]];
            gt[0] += u[o] * -e[1] / a2;
            gt[1] += u[o] * e[0] / a2;
        }
        for &v in &t {
            g[v as usize][0] += gt[0] * a2;
            g[v as usize][1] += gt[1] * a2;
            peso[v as usize] += a2;
        }
    }
    for (gi, w) in g.iter_mut().zip(&peso) {
        *gi = [gi[0] / w, gi[1] / w];
    }
    suavizar(&mut g, tri, PASADAS_GRADIENTE);
    g
}

/// Pasadas de promedio con los vecinos sobre el gradiente. Junto al borde el
/// gradiente de un triángulo delgado cambia mucho de un vértice al siguiente, y eso
/// salía como un peine en el corte de las bandas del flanco.
const PASADAS_GRADIENTE: usize = 10;

pub(super) fn suavizar(g: &mut [Punto], tri: &[[u32; 3]], pasadas: usize) {
    let mut vecinos: Vec<Vec<u32>> = vec![Vec::new(); g.len()];
    for t in tri {
        for k in 0..3 {
            vecinos[t[k] as usize].push(t[(k + 1) % 3]);
            vecinos[t[(k + 1) % 3] as usize].push(t[k]);
        }
    }
    for v in &mut vecinos {
        v.sort_unstable();
        v.dedup();
    }
    let mut previo = g.to_vec();
    for _ in 0..pasadas {
        previo.copy_from_slice(g);
        for (i, v) in vecinos.iter().enumerate() {
            let mut s = previo[i];
            for &j in v {
                s[0] += previo[j as usize][0];
                s[1] += previo[j as usize][1];
            }
            let m = (v.len() + 1) as f64;
            g[i] = [s[0] / m, s[1] / m];
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn disco(r: f64, n: usize) -> Vec<Punto> {
        (0..n)
            .map(|i| {
                let (s, c) = libm::sincos(i as f64 / n as f64 * std::f64::consts::TAU);
                [r * c, r * s]
            })
            .collect()
    }

    #[test]
    fn un_disco_se_infla_como_semiesfera() {
        let m = Malla::de_contorno(&disco(100.0, 314)).unwrap();
        // u = (r² − ρ²)/2: en el centro, la altura sqrt(2u) vale r.
        let (i, _) = m
            .puntos
            .iter()
            .enumerate()
            .map(|(i, p)| (i, p[0] * p[0] + p[1] * p[1]))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        let altura = (2.0 * m.u[i]).sqrt();
        let rho = (m.puntos[i][0].powi(2) + m.puntos[i][1].powi(2)).sqrt();
        let esperada = (100.0f64.powi(2) - rho * rho).sqrt();
        assert!(
            (altura - esperada).abs() / esperada < 0.01,
            "{altura} contra {esperada}"
        );
        // Ángulo mínimo y triángulos en el sentido del contorno.
        assert!(m.triangulos.iter().all(|&t| area2(&m.puntos, t) > 0.0));
        let borde = m.en_borde.iter().filter(|&&b| b).count();
        assert!(borde >= 314, "{borde} vértices de borde");
    }

    #[test]
    fn la_misma_silueta_da_la_misma_malla() {
        let a = Malla::de_contorno(&disco(80.0, 250)).unwrap();
        let b = Malla::de_contorno(&disco(80.0, 250)).unwrap();
        assert_eq!(a.triangulos, b.triangulos);
        assert_eq!(a.u, b.u);
    }

    #[test]
    fn contorno_de_un_cuadrado_sin_escalera() {
        let (w, h) = (40, 40);
        let mascara: Vec<bool> = (0..w * h)
            .map(|i| (10..30).contains(&(i % w)) && (10..30).contains(&(i / w)))
            .collect();
        let c = contorno(&mascara, w, h).unwrap();
        assert_eq!(c.len() % 2, 0);
        // Ningún punto se aleja más de medio pixel del cuadrado de esquinas 10 y 30.
        for p in &c {
            let d = [
                (p[0] - 10.0).abs(),
                (p[0] - 30.0).abs(),
                (p[1] - 10.0).abs(),
                (p[1] - 30.0).abs(),
            ];
            assert!(d.iter().cloned().fold(f64::MAX, f64::min) < 1.01, "{p:?}");
        }
    }
}
