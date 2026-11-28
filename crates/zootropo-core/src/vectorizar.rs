//! Raster a vector (RF-02, RF-03, RF-04): de una imagen PNG o JPG a figuras listas
//! para Fourier.
//!
//! Dos modos:
//! - **regiones**: cuantizar a N colores, separar componentes conexas, absorber
//!   manchas chicas y trazar el borde exacto de cada región. Para ilustraciones,
//!   siluetas y logos.
//! - **línea**: umbral de luminancia, limpieza de manchas y huecos chicos, esqueleto y
//!   trazos por el eje central. Para dibujos de línea: trazar el borde de cada línea
//!   daría dos trazos por línea.
//!
//! Todo es determinista y sin azar. Las figuras salen en orden de dibujo: cada una
//! empieza cerca de donde terminó la anterior, como una pluma que no da saltos largos.

pub mod cuantizar;
mod esqueleto;
pub(crate) mod regiones;
mod simplificar;

use crate::color::Rgba;
use crate::contorno::{Contorno, Figura, Punto, distancia};
use crate::raster::Imagen;
use crate::{Result, error};
use cuantizar::TRANSPARENTE;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Modo {
    Regiones,
    Linea,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParametrosVectorizacion {
    pub modo: Modo,
    /// Regiones: colores de la paleta, de 2 a 16.
    pub colores: u32,
    /// Línea: un pixel es tinta si su luminancia (0 negro, 1 blanco) es menor que esto.
    pub umbral: f64,
    /// Distancia máxima en pixeles entre el trazo simplificado y el borde exacto.
    pub tolerancia: f64,
    /// Manchas de menos pixeles se absorben en su vecina. En modo línea también se
    /// rellenan los huecos de menos pixeles dentro de la tinta.
    pub area_minima: u32,
    /// Regiones: no trazar el color que domina el borde de la imagen (el papel).
    pub omitir_fondo: bool,
}

impl ParametrosVectorizacion {
    pub fn por_modo(modo: Modo) -> Self {
        ParametrosVectorizacion {
            modo,
            colores: 8,
            umbral: 0.5,
            tolerancia: if modo == Modo::Linea { 0.8 } else { 1.0 },
            area_minima: 16,
            omitir_fondo: true,
        }
    }

    pub fn validar(&self) -> Result<()> {
        if !(2..=16).contains(&self.colores) {
            return Err(error!("colores = {} fuera de 2 a 16", self.colores));
        }
        if !(0.0..=1.0).contains(&self.umbral) {
            return Err(error!("umbral = {} fuera de 0 a 1", self.umbral));
        }
        if !(0.0..=100.0).contains(&self.tolerancia) {
            return Err(error!("tolerancia = {} fuera de 0 a 100 px", self.tolerancia));
        }
        Ok(())
    }
}

/// Lado mayor con el que se vectoriza. Una foto de teléfono (4032 × 3024) se reduce a
/// la mitad: vectorizarla completa tardaba de 4 a 16 s y daba miles de regiones de
/// ruido que ni el morphing acepta; al cuadro final no le agrega detalle. Con la imagen
/// reducida, la tolerancia y el área mínima cuentan en sus pixeles.
pub const LADO_VECTORIZAR: u32 = 2048;

/// Vectoriza la imagen. Las coordenadas son pixeles de la imagen, con (0, 0) en la
/// esquina superior izquierda del primer pixel.
pub fn vectorizar(img: &Imagen, p: &ParametrosVectorizacion) -> Result<Vec<Figura>> {
    vectorizar_con_fondo(img, p).map(|(figuras, _)| figuras)
}

/// Como `vectorizar`, y además el color del fondo que se omitió (modo regiones con
/// `omitir_fondo`). Sirve de color de lienzo: sin él, en una imagen que no es un
/// dibujo sobre papel, lo omitido se vería como huecos.
pub fn vectorizar_con_fondo(img: &Imagen, p: &ParametrosVectorizacion) -> Result<(Vec<Figura>, Option<Rgba>)> {
    p.validar()?;
    let reducida = img.reducida(LADO_VECTORIZAR);
    let (fuente, k) = reducida.as_ref().map_or((img, 1), |(r, k)| (r, *k));
    let (mut figuras, fondo) = match p.modo {
        Modo::Regiones => regiones(fuente, p),
        Modo::Linea => (linea(fuente, p), None),
    };
    // De vuelta a pixeles de la imagen original: lo de después no se entera.
    if k > 1 {
        let k = k as f64;
        for punto in figuras.iter_mut().flat_map(|f| &mut f.contornos).flat_map(|c| &mut c.puntos) {
            *punto = [punto[0] * k, punto[1] * k];
        }
    }
    if figuras.is_empty() {
        return Err(error!(
            "la vectorización no dejó trazos; prueba otro umbral, menos área mínima u omitir_fondo = false"
        ));
    }
    Ok((ordenar(figuras), fondo))
}

fn regiones(img: &Imagen, p: &ParametrosVectorizacion) -> (Vec<Figura>, Option<Rgba>) {
    let (ancho, alto) = (img.ancho as usize, img.alto as usize);
    let q = cuantizar::cuantizar(img, p.colores as usize);
    let mut et = regiones::etiquetar(&q.indices, ancho, alto, |_| false);
    et.absorber_chicas(p.area_minima);

    let fondo = if p.omitir_fondo { clase_del_borde(&et) } else { None };
    let bordes = et.bordes();
    let mut figuras = Vec::new();
    for (e, lazos) in bordes.into_iter().enumerate() {
        let clase = et.clase[e];
        if clase == TRANSPARENTE || Some(clase) == fondo {
            continue;
        }
        let contornos: Vec<Contorno> = lazos
            .iter()
            .map(|lazo| {
                // Puntos medios de cada arista de pixel: quita la escalera de medio pixel
                // sin sacar el borde de su sitio.
                let n = lazo.len();
                let medios: Vec<Punto> = (0..n)
                    .map(|i| {
                        let (a, b) = (lazo[i], lazo[(i + 1) % n]);
                        [(a[0] + b[0]) as f64 / 2.0, (a[1] + b[1]) as f64 / 2.0]
                    })
                    .collect();
                simplificar::cerrada(&medios, p.tolerancia)
            })
            .filter(|puntos| puntos.len() >= 3)
            .map(|puntos| Contorno { puntos, cerrado: true })
            .collect();
        if !contornos.is_empty() {
            let [r, g, b] = q.paleta[clase as usize];
            figuras.push(Figura {
                contornos,
                color: Some(Rgba([r, g, b, 255])),
            });
        }
    }
    let color_fondo = fondo.map(|c| {
        let [r, g, b] = q.paleta[c as usize];
        Rgba([r, g, b, 255])
    });
    (figuras, color_fondo)
}

/// Clase más frecuente en el borde de la imagen; si es la transparente, ninguna (lo
/// transparente ya se omite siempre).
fn clase_del_borde(et: &regiones::Etiquetas) -> Option<u8> {
    let (w, h) = (et.ancho, et.alto);
    let mut cuenta = [0u32; 256];
    for x in 0..w {
        for y in [0, h - 1] {
            cuenta[et.clase[et.etiqueta[y * w + x] as usize] as usize] += 1;
        }
    }
    for y in 0..h {
        for x in [0, w - 1] {
            cuenta[et.clase[et.etiqueta[y * w + x] as usize] as usize] += 1;
        }
    }
    // En empate gana la clase menor.
    let clase = (0..256).max_by_key(|&c| (cuenta[c], std::cmp::Reverse(c))).unwrap() as u8;
    (clase != TRANSPARENTE).then_some(clase)
}

fn linea(img: &Imagen, p: &ParametrosVectorizacion) -> Vec<Figura> {
    let (ancho, alto) = (img.ancho as usize, img.alto as usize);
    // Luminancia Rec. 601 sobre papel blanco, en enteros: misma cuenta en cualquier plataforma.
    let limite = p.umbral * 255_000.0;
    let clases: Vec<u8> = img
        .pixeles
        .iter()
        .map(|&[r, g, b, a]| {
            let sobre_blanco = |c: u8| (c as u32 * a as u32 + 255 * (255 - a as u32)) / 255;
            let luz = 299 * sobre_blanco(r) + 587 * sobre_blanco(g) + 114 * sobre_blanco(b);
            ((luz as f64) < limite) as u8
        })
        .collect();
    // La tinta se conecta en diagonal (una línea fina en diagonal es una sola), el papel no.
    let mut et = regiones::etiquetar(&clases, ancho, alto, |c| c == 1);
    et.absorber_chicas(p.area_minima);
    let mut tinta: Vec<bool> = et.etiqueta.iter().map(|&e| et.clase[e as usize] == 1).collect();
    let radio = esqueleto::radios(&tinta, ancho, alto);
    esqueleto::adelgazar(&mut tinta, ancho, alto);
    esqueleto::trazos(&tinta, ancho, alto, &radio, p.tolerancia)
        .into_iter()
        .map(|c| Figura {
            contornos: vec![c],
            color: None,
        })
        .collect()
}

/// Orden de dibujo: desde la esquina superior izquierda, la figura siguiente es la que
/// empieza más cerca de donde quedó la pluma. Cada trazo abierto se recorre desde su
/// extremo más cercano y cada contorno cerrado empieza en su punto más cercano.
///
/// La búsqueda de la siguiente usa una rejilla: se revisan las celdas en anillos
/// alrededor de la pluma y se para cuando ningún anillo más lejano puede ganar. Da el
/// mismo orden que comparar contra todas, sin el costo cuadrático (miles de regiones
/// en una foto).
fn ordenar(figuras: Vec<Figura>) -> Vec<Figura> {
    // Puntos de entrada de cada figura (con tope, para que el costo no crezca con el detalle).
    const MUESTRAS: usize = 32;
    let entradas: Vec<Vec<Punto>> = figuras
        .iter()
        .map(|f| {
            let c = &f.contornos[0];
            if c.cerrado {
                let paso = c.puntos.len().div_ceil(MUESTRAS);
                c.puntos.iter().step_by(paso).copied().collect()
            } else {
                vec![c.puntos[0], *c.puntos.last().unwrap()]
            }
        })
        .collect();

    // La rejilla cubre todos los puntos y el origen, así que la pluma siempre cae dentro.
    let mut caja = [0.0f64, 0.0, 0.0, 0.0];
    for q in figuras.iter().flat_map(|f| &f.contornos).flat_map(|c| &c.puntos) {
        caja = [
            caja[0].min(q[0]),
            caja[1].min(q[1]),
            caja[2].max(q[0]),
            caja[3].max(q[1]),
        ];
    }
    let lados = ((figuras.len() as f64).sqrt().ceil() as usize).clamp(1, 256);
    let celda = ((caja[2] - caja[0]).max(caja[3] - caja[1]) / lados as f64).max(1.0);
    let indice = |q: Punto| -> (usize, usize) {
        let a = |v: f64, min: f64| (((v - min) / celda) as usize).min(lados - 1);
        (a(q[0], caja[0]), a(q[1], caja[1]))
    };
    let mut rejilla: Vec<Vec<(u32, Punto)>> = vec![Vec::new(); lados * lados];
    for (i, es) in entradas.iter().enumerate() {
        for q in es {
            let (x, y) = indice(*q);
            rejilla[y * lados + x].push((i as u32, *q));
        }
    }

    let mut figuras: Vec<Option<Figura>> = figuras.into_iter().map(Some).collect();
    let mut pluma: Punto = [0.0, 0.0];
    let mut salida = Vec::with_capacity(figuras.len());
    for _ in 0..figuras.len() {
        // Menor distancia y, en empate, la figura que venía primero.
        let mut mejor = (f64::INFINITY, u32::MAX);
        let (px, py) = indice(pluma);
        for anillo in 0..lados {
            // Todo punto de este anillo o más lejos está a más de (anillo − 1) celdas.
            if mejor.0 < (anillo as f64 - 1.0) * celda {
                break;
            }
            let (x0, x1) = (px.saturating_sub(anillo), (px + anillo).min(lados - 1));
            let (y0, y1) = (py.saturating_sub(anillo), (py + anillo).min(lados - 1));
            for y in y0..=y1 {
                for x in x0..=x1 {
                    if x.abs_diff(px).max(y.abs_diff(py)) != anillo {
                        continue;
                    }
                    for &(i, q) in &rejilla[y * lados + x] {
                        let d = distancia(pluma, q);
                        if d < mejor.0 || (d == mejor.0 && i < mejor.1) {
                            mejor = (d, i);
                        }
                    }
                }
            }
        }
        let elegida = mejor.1 as usize;
        for q in &entradas[elegida] {
            let (x, y) = indice(*q);
            rejilla[y * lados + x].retain(|(i, _)| *i as usize != elegida);
        }
        let mut f = figuras[elegida].take().unwrap();
        for c in &mut f.contornos {
            if c.cerrado {
                let inicio = cercano(&c.puntos, pluma);
                c.puntos.rotate_left(inicio);
                pluma = c.puntos[0];
            } else {
                if distancia(pluma, *c.puntos.last().unwrap()) < distancia(pluma, c.puntos[0]) {
                    c.puntos.reverse();
                }
                pluma = *c.puntos.last().unwrap();
            }
        }
        salida.push(f);
    }
    salida
}

fn cercano(puntos: &[Punto], a: Punto) -> usize {
    let mut mejor = (0, f64::INFINITY);
    for (i, q) in puntos.iter().enumerate() {
        let d = distancia(a, *q);
        if d < mejor.1 {
            mejor = (i, d);
        }
    }
    mejor.0
}

/// SVG con las figuras, para revisar la vectorización o usarla en otro programa.
/// Las regiones van como rellenos con regla par-impar (los huecos quedan huecos) y los
/// trazos abiertos como líneas.
pub fn a_svg(figuras: &[Figura], ancho: u32, alto: u32) -> String {
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {ancho} {alto}\" width=\"{ancho}\" height=\"{alto}\">\n"
    );
    for f in figuras {
        let mut d = String::new();
        for c in &f.contornos {
            for (i, q) in c.puntos.iter().enumerate() {
                let letra = if i == 0 { 'M' } else { 'L' };
                d.push_str(&format!("{letra}{} {}", numero(q[0]), numero(q[1])));
            }
            if c.cerrado {
                d.push('Z');
            }
        }
        let color = f.color.map_or("#000000".to_string(), |c| c.a_hex());
        if f.contornos.iter().all(|c| c.cerrado) && f.color.is_some() {
            svg.push_str(&format!("  <path fill=\"{color}\" fill-rule=\"evenodd\" d=\"{d}\"/>\n"));
        } else {
            svg.push_str(&format!(
                "  <path fill=\"none\" stroke=\"{color}\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\" d=\"{d}\"/>\n"
            ));
        }
    }
    svg.push_str("</svg>\n");
    svg
}

/// Número con hasta 2 decimales y sin ceros sobrantes.
fn numero(v: f64) -> String {
    let texto = format!("{v:.2}");
    texto.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Círculo negro de radio `r` sobre blanco, con un hueco blanco de radio `r / 3`.
    fn dona(lado: u32, r: f64) -> Imagen {
        let c = lado as f64 / 2.0;
        let pixeles = (0..lado * lado)
            .map(|i| {
                let (x, y) = ((i % lado) as f64 + 0.5 - c, (i / lado) as f64 + 0.5 - c);
                let d = (x * x + y * y).sqrt();
                if d < r && d > r / 3.0 {
                    [0, 0, 0, 255]
                } else {
                    [255, 255, 255, 255]
                }
            })
            .collect();
        Imagen {
            ancho: lado,
            alto: lado,
            pixeles,
        }
    }

    #[test]
    fn imagen_grande_se_reduce_y_sale_en_sus_pixeles() {
        // 2100 px pasa de LADO_VECTORIZAR: se vectoriza a la mitad y las coordenadas
        // regresan a la escala original.
        let p = ParametrosVectorizacion {
            colores: 2,
            ..ParametrosVectorizacion::por_modo(Modo::Regiones)
        };
        let f = vectorizar(&dona(2100, 900.0), &p).unwrap();
        assert_eq!(f.len(), 1);
        let externo = f[0].contornos.iter().map(|c| crate::contorno::caja(std::slice::from_ref(&c.puntos))).fold(
            [f64::MAX, f64::MAX, f64::MIN, f64::MIN],
            |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])],
        );
        for (v, esperado) in externo.iter().zip([150.0, 150.0, 1950.0, 1950.0]) {
            assert!((v - esperado).abs() < 4.0, "caja {externo:?}");
        }
    }

    #[test]
    fn regiones_dona_con_hueco() {
        let p = ParametrosVectorizacion {
            colores: 2,
            ..ParametrosVectorizacion::por_modo(Modo::Regiones)
        };
        let f = vectorizar(&dona(64, 28.0), &p).unwrap();
        // Sin el fondo: la dona sola, con su borde y su hueco. El centro blanco es del
        // color del fondo, así que también se omite.
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].contornos.len(), 2);
        assert_eq!(f[0].color, Some(Rgba([0, 0, 0, 255])));

        let todo = vectorizar(
            &dona(64, 28.0),
            &ParametrosVectorizacion {
                omitir_fondo: false,
                ..p
            },
        )
        .unwrap();
        assert_eq!(todo.len(), 3);
    }

    #[test]
    fn linea_da_el_eje_y_no_dos_bordes() {
        // Anillo de grosor ~5 px: en modo línea es un solo trazo cerrado.
        let img = dona(64, 20.0);
        let mut img = img;
        for (i, p) in img.pixeles.iter_mut().enumerate() {
            let (x, y) = ((i % 64) as f64 - 31.5, (i / 64) as f64 - 31.5);
            let d = (x * x + y * y).sqrt();
            *p = if (15.0..20.0).contains(&d) {
                [0, 0, 0, 255]
            } else {
                [255, 255, 255, 255]
            };
        }
        let f = vectorizar(&img, &ParametrosVectorizacion::por_modo(Modo::Linea)).unwrap();
        assert_eq!(f.len(), 1, "{f:?}");
        assert!(f[0].contornos[0].cerrado);
        // El eje pasa por el radio medio.
        for q in &f[0].contornos[0].puntos {
            let r = ((q[0] - 32.0).powi(2) + (q[1] - 32.0).powi(2)).sqrt();
            assert!((r - 17.5).abs() < 1.5, "r = {r}");
        }
    }

    #[test]
    fn imagen_en_blanco_da_error_claro() {
        let img = Imagen {
            ancho: 8,
            alto: 8,
            pixeles: vec![[255; 4]; 64],
        };
        assert!(vectorizar(&img, &ParametrosVectorizacion::por_modo(Modo::Linea)).is_err());
        assert!(vectorizar(&img, &ParametrosVectorizacion::por_modo(Modo::Regiones)).is_err());
    }

    #[test]
    fn orden_sigue_a_la_pluma() {
        let abierto = |a: Punto, b: Punto| Figura {
            contornos: vec![Contorno {
                puntos: vec![a, b],
                cerrado: false,
            }],
            color: None,
        };
        let f = ordenar(vec![
            abierto([100.0, 0.0], [50.0, 0.0]),
            abierto([0.0, 0.0], [40.0, 0.0]),
        ]);
        assert_eq!(f[0].contornos[0].puntos, [[0.0, 0.0], [40.0, 0.0]]);
        // El segundo se voltea para empezar en el extremo cercano a la pluma.
        assert_eq!(f[1].contornos[0].puntos, [[50.0, 0.0], [100.0, 0.0]]);
    }

    #[test]
    fn svg_de_vuelta_da_las_mismas_figuras() {
        let p = ParametrosVectorizacion {
            colores: 2,
            ..ParametrosVectorizacion::por_modo(Modo::Regiones)
        };
        let f = vectorizar(&dona(64, 28.0), &p).unwrap();
        let svg = a_svg(&f, 64, 64);
        let leidas = crate::contorno::desde_svg(svg.as_bytes()).unwrap();
        assert_eq!(leidas.len(), 1);
        assert_eq!(leidas[0].color, f[0].color);
        assert_eq!(leidas[0].contornos.len(), 2);
    }
}
