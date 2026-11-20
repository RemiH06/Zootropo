//! Contornos: polilíneas sacadas de un SVG o de la vectorización, y su remuestreo
//! por longitud de arco.

use crate::color::Rgba;
use crate::{Result, error};
use tiny_skia::{PathSegment, Point, Transform};

pub type Punto = [f64; 2];

/// Curva sacada de la imagen, ya aplanada a polilínea en coordenadas del SVG.
#[derive(Debug, Clone, PartialEq)]
pub struct Contorno {
    pub puntos: Vec<Punto>,
    pub cerrado: bool,
}

/// Lo que se dibuja y se rellena junto: un `<path>` del SVG o una región de color de
/// la imagen (su borde exterior más sus huecos).
#[derive(Debug, Clone, PartialEq)]
pub struct Figura {
    pub contornos: Vec<Contorno>,
    /// Color de la fuente (relleno sólido del SVG, color de la región), si lo tiene.
    pub color: Option<Rgba>,
}

/// Tramos rectos por cada curva Bézier al aplanar. Con 32 el error de cuerda de una
/// curva que ocupa toda la pantalla a 1080p queda muy por debajo de medio pixel.
const SUBDIVISIONES: usize = 32;
const EPSILON: f64 = 1e-9;

/// Extrae una figura por cada `<path>` de un SVG (o rect, circle, polygon...) con
/// sus transformaciones ya aplicadas, en el orden del documento.
pub fn desde_svg(datos: &[u8]) -> Result<Vec<Figura>> {
    let opciones = usvg::Options::default();
    let arbol = usvg::Tree::from_data(datos, &opciones).map_err(|e| error!("SVG inválido: {e}"))?;
    let mut figuras = Vec::new();
    recorrer(arbol.root(), &mut figuras);
    if figuras.is_empty() {
        return Err(error!("el SVG no tiene trazos con longitud"));
    }
    Ok(figuras)
}

fn recorrer(grupo: &usvg::Group, salida: &mut Vec<Figura>) {
    for nodo in grupo.children() {
        match nodo {
            usvg::Node::Group(g) => recorrer(g, salida),
            usvg::Node::Path(p) => {
                let mut contornos = Vec::new();
                aplanar(p.data(), p.abs_transform(), &mut contornos);
                if !contornos.is_empty() {
                    salida.push(Figura {
                        contornos,
                        color: color_solido(p),
                    });
                }
            }
            // Imágenes y texto no aportan contornos en la v1.
            _ => {}
        }
    }
}

/// Relleno sólido del path o, si no tiene, su trazo sólido.
fn color_solido(p: &usvg::Path) -> Option<Rgba> {
    let (paint, opacidad) = match (p.fill(), p.stroke()) {
        (Some(f), _) => (f.paint(), f.opacity()),
        (None, Some(s)) => (s.paint(), s.opacity()),
        (None, None) => return None,
    };
    match paint {
        usvg::Paint::Color(c) => Some(Rgba([c.red, c.green, c.blue, opacidad.to_u8()])),
        _ => None,
    }
}

fn aplicar(t: &Transform, p: Point) -> Punto {
    let (x, y) = (p.x as f64, p.y as f64);
    [
        t.sx as f64 * x + t.kx as f64 * y + t.tx as f64,
        t.ky as f64 * x + t.sy as f64 * y + t.ty as f64,
    ]
}

fn aplanar(path: &tiny_skia::Path, t: Transform, salida: &mut Vec<Contorno>) {
    let mut actual: Vec<Punto> = Vec::new();
    let mut inicio: Punto = [0.0, 0.0];
    for segmento in path.segments() {
        // Un LineTo justo después de Close sigue desde el inicio del subtrazo cerrado.
        if actual.is_empty() && !matches!(segmento, PathSegment::MoveTo(_)) {
            actual.push(inicio);
        }
        match segmento {
            PathSegment::MoveTo(p) => {
                cerrar(&mut actual, false, salida);
                inicio = aplicar(&t, p);
                actual.push(inicio);
            }
            PathSegment::LineTo(p) => actual.push(aplicar(&t, p)),
            PathSegment::QuadTo(c, p) => {
                // Una afinidad conserva las Bézier: se transforman los puntos de control.
                let (a, c, p) = (*actual.last().unwrap(), aplicar(&t, c), aplicar(&t, p));
                for i in 1..=SUBDIVISIONES {
                    let s = i as f64 / SUBDIVISIONES as f64;
                    let u = 1.0 - s;
                    actual.push(combinar(&[(a, u * u), (c, 2.0 * u * s), (p, s * s)]));
                }
            }
            PathSegment::CubicTo(c1, c2, p) => {
                let (a, c1, c2, p) = (
                    *actual.last().unwrap(),
                    aplicar(&t, c1),
                    aplicar(&t, c2),
                    aplicar(&t, p),
                );
                for i in 1..=SUBDIVISIONES {
                    let s = i as f64 / SUBDIVISIONES as f64;
                    let u = 1.0 - s;
                    actual.push(combinar(&[
                        (a, u * u * u),
                        (c1, 3.0 * u * u * s),
                        (c2, 3.0 * u * s * s),
                        (p, s * s * s),
                    ]));
                }
            }
            PathSegment::Close => cerrar(&mut actual, true, salida),
        }
    }
    cerrar(&mut actual, false, salida);
}

fn combinar(terminos: &[(Punto, f64)]) -> Punto {
    terminos
        .iter()
        .fold([0.0, 0.0], |acc, (p, w)| [acc[0] + p[0] * w, acc[1] + p[1] * w])
}

pub fn distancia(a: Punto, b: Punto) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// Limpia el subtrazo en curso y lo agrega si tiene longitud.
fn cerrar(actual: &mut Vec<Punto>, mut cerrado: bool, salida: &mut Vec<Contorno>) {
    let mut puntos = std::mem::take(actual);
    puntos.dedup_by(|b, a| distancia(*a, *b) < EPSILON);
    if puntos.len() >= 2 && distancia(puntos[0], *puntos.last().unwrap()) < EPSILON {
        puntos.pop();
        cerrado = true;
    }
    if puntos.len() < 2 {
        return;
    }
    salida.push(Contorno { puntos, cerrado });
}

impl Contorno {
    /// Longitud de la polilínea, contando el cierre si es cerrada.
    pub fn largo(&self) -> f64 {
        let cierre = if self.cerrado {
            distancia(*self.puntos.last().unwrap(), self.puntos[0])
        } else {
            0.0
        };
        self.puntos.windows(2).map(|p| distancia(p[0], p[1])).sum::<f64>() + cierre
    }

    /// El mismo contorno cerrado, al revés si `invertir` y empezando en la fracción
    /// `inicio` ∈ [0, 1) de su recorrido (medida ya en el sentido nuevo).
    ///
    /// Muestrearlo con N da las muestras de antes rotadas `inicio·N` lugares (e
    /// invertidas), para cualquier N: el morphing alinea con un N y dibuja con otro.
    pub fn reorientado(&self, invertir: bool, inicio: f64) -> Contorno {
        assert!(self.cerrado, "solo un contorno cerrado puede mover su inicio");
        let mut v = self.puntos.clone();
        if invertir {
            v[1..].reverse();
        }
        let objetivo = self.largo() * inicio;
        let n = v.len();
        let mut recorrido = 0.0;
        for i in 0..n {
            let (a, b) = (v[i], v[(i + 1) % n]);
            let tramo = distancia(a, b);
            if recorrido + tramo > objetivo || i == n - 1 {
                let s = if tramo > 0.0 {
                    ((objetivo - recorrido) / tramo).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let q = [a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s];
                // Si q cae sobre un vértice, se empieza en él en vez de repetirlo.
                if distancia(q, a) < EPSILON {
                    v.rotate_left(i);
                } else if distancia(q, b) < EPSILON {
                    v.rotate_left((i + 1) % n);
                } else {
                    v.insert(i + 1, q);
                    v.rotate_left(i + 1);
                }
                return Contorno {
                    puntos: v,
                    cerrado: true,
                };
            }
            recorrido += tramo;
        }
        unreachable!("el ciclo siempre regresa en el último tramo")
    }

    /// `n` puntos equiespaciados por longitud de arco, listos para la DFT (`n` par).
    ///
    /// Un contorno abierto se recorre de ida y de vuelta para volverlo cerrado sin
    /// salto: la vuelta pasa encima de la ida, así que no se nota al dibujar, y el
    /// trazo completo queda en la primera mitad del avance.
    pub fn muestrear(&self, n: usize) -> Vec<Punto> {
        assert!(n >= 4 && n.is_multiple_of(2), "muestras debe ser par y ≥ 4");
        if self.cerrado {
            let mut vertices = self.puntos.clone();
            vertices.push(self.puntos[0]);
            equiespaciar(&vertices, n, false)
        } else {
            let ida = equiespaciar(&self.puntos, n / 2 + 1, true);
            let vuelta = ida[1..ida.len() - 1].iter().rev().copied();
            ida.iter().copied().chain(vuelta).collect()
        }
    }
}

/// `cuenta` puntos sobre la polilínea, separados por la misma longitud de arco.
/// Con `incluir_final` el último punto cae en el extremo; sin él, el reparto es
/// periódico (el punto siguiente al último sería el primero).
fn equiespaciar(vertices: &[Punto], cuenta: usize, incluir_final: bool) -> Vec<Punto> {
    let mut acumulada = Vec::with_capacity(vertices.len());
    let mut total = 0.0;
    acumulada.push(0.0);
    for par in vertices.windows(2) {
        total += distancia(par[0], par[1]);
        acumulada.push(total);
    }
    let pasos = if incluir_final { cuenta - 1 } else { cuenta };
    let mut salida = Vec::with_capacity(cuenta);
    let mut tramo = 0;
    for j in 0..cuenta {
        let objetivo = total * j as f64 / pasos as f64;
        while tramo + 2 < acumulada.len() && acumulada[tramo + 1] < objetivo {
            tramo += 1;
        }
        let largo = acumulada[tramo + 1] - acumulada[tramo];
        let s = if largo > 0.0 {
            ((objetivo - acumulada[tramo]) / largo).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let (a, b) = (vertices[tramo], vertices[tramo + 1]);
        salida.push([a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s]);
    }
    salida
}

/// Caja envolvente `[min_x, min_y, max_x, max_y]` de varios conjuntos de puntos.
pub fn caja(conjuntos: &[Vec<Punto>]) -> [f64; 4] {
    let mut c = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for p in conjuntos.iter().flatten() {
        c = [c[0].min(p[0]), c[1].min(p[1]), c[2].max(p[0]), c[3].max(p[1])];
    }
    c
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const CUADRADO: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">
        <rect x="10" y="10" width="40" height="40"/></svg>"#;

    #[test]
    fn rect_da_un_contorno_cerrado() {
        let f = desde_svg(CUADRADO.as_bytes()).unwrap();
        assert_eq!(f.len(), 1);
        let c = &f[0].contornos;
        assert_eq!(c.len(), 1);
        assert!(c[0].cerrado);
        assert_eq!(c[0].puntos.len(), 4);
        assert_eq!(c[0].largo(), 160.0);
        // Sin `fill`, el SVG rellena de negro.
        assert_eq!(f[0].color, Some(Rgba([0, 0, 0, 255])));
    }

    #[test]
    fn muestreo_equiespaciado_en_cerrado() {
        let c = &desde_svg(CUADRADO.as_bytes()).unwrap()[0].contornos[0];
        let m = c.muestrear(16);
        assert_eq!(m.len(), 16);
        // Perímetro 160, 16 muestras: 10 unidades entre vecinas, incluida la última con la primera.
        for i in 0..16 {
            let d = distancia(m[i], m[(i + 1) % 16]);
            assert!((d - 10.0).abs() < 1e-4, "muestra {i}: {d}");
        }
    }

    #[test]
    fn abierto_va_y_regresa() {
        let svg =
            r##"<svg xmlns="http://www.w3.org/2000/svg"><path d="M0 0 L100 0" fill="none" stroke="#ff8000"/></svg>"##;
        let f = &desde_svg(svg.as_bytes()).unwrap()[0];
        assert_eq!(f.color, Some(Rgba([255, 128, 0, 255])));
        let c = &f.contornos[0];
        assert!(!c.cerrado);
        let m = c.muestrear(8);
        let xs: Vec<f64> = m.iter().map(|p| p[0]).collect();
        let esperado = [0.0, 25.0, 50.0, 75.0, 100.0, 75.0, 50.0, 25.0];
        for (x, e) in xs.iter().zip(esperado) {
            assert!((x - e).abs() < 1e-4, "{xs:?}");
        }
    }

    #[test]
    fn transformaciones_y_varios_subtrazos() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg">
            <g transform="translate(100 0)"><circle cx="0" cy="0" r="10"/></g>
            <path d="M0 0 L10 0 L10 10 Z M20 20 L30 20 L30 30 Z"/></svg>"#;
        let f = desde_svg(svg.as_bytes()).unwrap();
        assert_eq!(f.len(), 2);
        assert_eq!(f[1].contornos.len(), 2);
        let [x0, _, x1, _] = caja(&[f[0].contornos[0].puntos.clone()]);
        assert!((x0 - 90.0).abs() < 1e-3 && (x1 - 110.0).abs() < 1e-3);
    }

    #[test]
    fn reorientar_rota_e_invierte_las_muestras() {
        let c = &desde_svg(CUADRADO.as_bytes()).unwrap()[0].contornos[0];
        for n in [16, 64] {
            let m = c.muestrear(n);
            // Un cuarto del recorrido: n/4 lugares, cae justo en un vértice.
            let r = c.reorientado(false, 0.25).muestrear(n);
            let i = c.reorientado(true, 0.0).muestrear(n);
            let ri = c.reorientado(true, 3.0 / 16.0).muestrear(n);
            for j in 0..n {
                assert!(distancia(r[j], m[(j + n / 4) % n]) < 1e-9, "n = {n}, j = {j}");
                assert!(distancia(i[j], m[(n - j) % n]) < 1e-9, "n = {n}, j = {j}");
                assert!(
                    distancia(ri[j], m[(2 * n - j - 3 * n / 16) % n]) < 1e-9,
                    "n = {n}, j = {j}"
                );
            }
        }
        assert_eq!(c.reorientado(false, 0.25).puntos.len(), 4);
        assert_eq!(c.reorientado(false, 0.1).puntos.len(), 5);
        assert!((c.reorientado(true, 0.37).largo() - 160.0).abs() < 1e-9);
    }

    #[test]
    fn svg_vacio_o_roto_falla() {
        assert!(desde_svg(b"<svg xmlns='http://www.w3.org/2000/svg'/>").is_err());
        assert!(desde_svg(b"no es svg").is_err());
    }
}
