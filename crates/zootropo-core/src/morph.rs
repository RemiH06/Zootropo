//! Morphing entre formas: emparejar contornos y alinear su inicio y sentido de giro
//! (RF-07, RF-08).
//!
//! Cada forma se centra y se escala a lado 1, para que dos assets de tamaños
//! distintos se transformen uno en otro sin saltar. Las figuras se emparejan por
//! posición y tamaño, y dentro de cada par, sus contornos; lo que sobra de un lado
//! se encoge hasta un punto (o crece desde él). Los dos contornos de un par se
//! muestrean con el mismo N, y el de llegada se invierte y se rota hasta que sus
//! muestras quedan lo más cerca posible de las de salida. Sin eso, la forma gira o
//! se cruza a la mitad.
//!
//! Interpolar los coeficientes de Fourier de dos contornos con el mismo N es lo mismo
//! que interpolar sus muestras (la DFT es lineal): por eso se alinean las muestras.

use crate::color::Rgba;
use crate::contorno::{Contorno, Figura, Punto, distancia};
use crate::{Result, error};

/// Un lado de un par: el contorno muestreado, o el punto al que se encoge si no tiene pareja.
#[derive(Debug, Clone, PartialEq)]
pub enum Lado {
    Muestras(Vec<Punto>),
    Punto(Punto),
}

#[derive(Debug, Clone)]
pub struct ContornoPar {
    /// Salida (t = 0) y llegada (t = 1). Si los dos son muestras, tienen el mismo N.
    pub lados: [Lado; 2],
    pub cerrado: [bool; 2],
    /// Largo del contorno en cada lado (0 en el lado que es un punto), para repartir
    /// el avance en orden secuencial.
    pub largo: [f64; 2],
}

#[derive(Debug, Clone)]
pub struct FiguraPar {
    pub contornos: Vec<ContornoPar>,
    /// Color de la fuente en cada lado. Una figura sin pareja repite el suyo.
    pub color: [Option<Rgba>; 2],
}

/// Tope de candidatos al emparejar (figuras de un lado por las del otro): la lista de
/// costos de dos fotos de miles de regiones no cabría en memoria.
const MAX_CANDIDATOS: usize = 4_000_000;

/// Transiciones entre formas seguidas: la `j` va de `formas[j]` a `formas[j + 1]`.
///
/// `muestras(figuras)` da las muestras de cada contorno de todas las formas juntas (ya
/// normalizadas, en orden). Las formas se reorientan en cadena: la llegada de la
/// transición `j` es la salida de la `j + 1` con el mismo inicio y sentido, así que al
/// pasar de una a otra nada salta.
pub fn transiciones(
    mut formas: Vec<Vec<Figura>>,
    muestras: impl Fn(&[Figura]) -> Vec<usize>,
) -> Result<Vec<Vec<FiguraPar>>> {
    if formas.len() < 2 {
        return Err(error!("el morphing necesita al menos dos formas"));
    }
    for (i, f) in formas.iter_mut().enumerate() {
        normalizar(f).map_err(|e| error!("forma {}: {e}", i + 1))?;
    }
    let todas: Vec<Figura> = formas.concat();
    let mut cuentas = muestras(&todas).into_iter();
    let ns: Vec<Vec<Vec<usize>>> = formas
        .iter()
        .map(|f| {
            f.iter()
                .map(|fig| fig.contornos.iter().map(|_| cuentas.next().unwrap()).collect())
                .collect()
        })
        .collect();

    let mut salida = Vec::with_capacity(formas.len() - 1);
    for j in 0..formas.len() - 1 {
        let (antes, despues) = formas.split_at_mut(j + 1);
        let (a, b) = (&antes[j], &mut despues[0]);
        let (na, nb) = (&ns[j], &ns[j + 1]);
        let rasgos = |figs: &[Figura]| figs.iter().map(|f| rasgo(&f.contornos)).collect::<Vec<_>>();
        let mut figuras = Vec::new();
        for par in emparejar(&rasgos(a), &rasgos(b))? {
            figuras.push(match par {
                (Some(i), Some(k)) => {
                    let ra: Vec<_> = a[i].contornos.iter().map(|c| rasgo(std::slice::from_ref(c))).collect();
                    let rb: Vec<_> = b[k].contornos.iter().map(|c| rasgo(std::slice::from_ref(c))).collect();
                    let mut contornos = Vec::new();
                    for par in emparejar(&ra, &rb)? {
                        contornos.push(match par {
                            (Some(x), Some(y)) => {
                                let n = na[i][x].max(nb[k][y]);
                                let muestras_a = a[i].contornos[x].muestrear(n);
                                let alineado = alinear(&muestras_a, &b[k].contornos[y], n);
                                b[k].contornos[y] = alineado;
                                let cb = &b[k].contornos[y];
                                let ca = &a[i].contornos[x];
                                ContornoPar {
                                    lados: [Lado::Muestras(muestras_a), Lado::Muestras(cb.muestrear(n))],
                                    cerrado: [ca.cerrado, cb.cerrado],
                                    largo: [ca.largo(), cb.largo()],
                                }
                            }
                            (Some(x), None) => solo(&a[i].contornos[x], na[i][x], None, 0),
                            (None, Some(y)) => solo(&b[k].contornos[y], nb[k][y], None, 1),
                            (None, None) => unreachable!(),
                        });
                    }
                    FiguraPar {
                        contornos,
                        color: [a[i].color, b[k].color],
                    }
                }
                // Una figura sin pareja se encoge hacia su centro, toda junta.
                (Some(i), None) => figura_sola(&a[i], &na[i], 0),
                (None, Some(k)) => figura_sola(&b[k], &nb[k], 1),
                (None, None) => unreachable!(),
            });
        }
        salida.push(figuras);
    }
    Ok(salida)
}

/// Centra la forma en el origen y la escala a lado mayor 1.
fn normalizar(figuras: &mut [Figura]) -> Result<()> {
    let [x0, y0, x1, y1] = caja(figuras.iter().flat_map(|f| &f.contornos));
    let lado = (x1 - x0).max(y1 - y0);
    if !(lado > 0.0 && lado.is_finite()) {
        return Err(error!("la figura no tiene tamaño"));
    }
    let centro = [(x0 + x1) / 2.0, (y0 + y1) / 2.0];
    for p in figuras
        .iter_mut()
        .flat_map(|f| &mut f.contornos)
        .flat_map(|c| &mut c.puntos)
    {
        *p = [(p[0] - centro[0]) / lado, (p[1] - centro[1]) / lado];
    }
    Ok(())
}

fn caja<'a>(contornos: impl IntoIterator<Item = &'a Contorno>) -> [f64; 4] {
    let mut c = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for p in contornos.into_iter().flat_map(|c| &c.puntos) {
        c = [c[0].min(p[0]), c[1].min(p[1]), c[2].max(p[0]), c[3].max(p[1])];
    }
    c
}

/// Centro de la caja y tamaño (promedio de ancho y alto: una línea recta también mide).
fn rasgo(contornos: &[Contorno]) -> (Punto, f64) {
    let [x0, y0, x1, y1] = caja(contornos);
    ([(x0 + x1) / 2.0, (y0 + y1) / 2.0], ((x1 - x0) + (y1 - y0)) / 2.0)
}

/// Empareja elementos de `a` y `b` por cercanía de centro y tamaño, de forma voraz: el
/// par más barato primero, empates por índice. Devuelve los de `a` en orden (con su
/// pareja o sin ella) y después los de `b` que sobraron.
fn emparejar(a: &[(Punto, f64)], b: &[(Punto, f64)]) -> Result<Vec<(Option<usize>, Option<usize>)>> {
    // shortcut: voraz y con todos los candidatos; si hacen falta fotos de miles de
    // regiones por lado, buscar solo entre vecinos con la rejilla de `ordenar`.
    if a.len().saturating_mul(b.len()) > MAX_CANDIDATOS {
        return Err(error!(
            "morphing entre {} y {} figuras: el tope es {MAX_CANDIDATOS} pares; usa menos colores (4 a 6 en una foto) o más área mínima (200 o más)",
            a.len(),
            b.len()
        ));
    }
    let mut candidatos = Vec::with_capacity(a.len() * b.len());
    for (i, (ca, ta)) in a.iter().enumerate() {
        for (j, (cb, tb)) in b.iter().enumerate() {
            candidatos.push((distancia(*ca, *cb) + (ta - tb).abs(), i, j));
        }
    }
    candidatos.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2)));
    let mut de_a = vec![None; a.len()];
    let mut usado_b = vec![false; b.len()];
    let mut faltan = a.len().min(b.len());
    for (_, i, j) in candidatos {
        if faltan == 0 {
            break;
        }
        if de_a[i].is_none() && !usado_b[j] {
            de_a[i] = Some(j);
            usado_b[j] = true;
            faltan -= 1;
        }
    }
    let mut pares: Vec<_> = de_a.into_iter().enumerate().map(|(i, j)| (Some(i), j)).collect();
    pares.extend((0..b.len()).filter(|j| !usado_b[*j]).map(|j| (None, Some(j))));
    Ok(pares)
}

fn centrar(muestras: &[Punto]) -> Vec<Punto> {
    let c = centroide(muestras);
    muestras.iter().map(|p| [p[0] - c[0], p[1] - c[1]]).collect()
}

fn centroide(muestras: &[Punto]) -> Punto {
    let n = muestras.len() as f64;
    let s = muestras.iter().fold([0.0, 0.0], |s, p| [s[0] + p[0], s[1] + p[1]]);
    [s[0] / n, s[1] / n]
}

fn d2(a: Punto, b: Punto) -> f64 {
    (a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1])
}

/// Reorienta `b` para que, muestreado con `n` y centrado, quede lo más cerca posible
/// de las muestras `a` (suma de distancias al cuadrado, punto por punto). Un contorno
/// cerrado puede invertir su sentido y mover su inicio; uno abierto solo invertirse,
/// porque tiene que empezar en un extremo.
fn alinear(a: &[Punto], b: &Contorno, n: usize) -> Contorno {
    let a = centrar(a);
    if b.cerrado {
        let muestras = centrar(&b.muestrear(n));
        let mut invertidas = muestras.clone();
        invertidas[1..].reverse();
        // Empates: gana el primero (sin invertir, menor rotación).
        let mut mejor = (f64::INFINITY, false, 0);
        for (invertir, bb) in [(false, &muestras), (true, &invertidas)] {
            for m in 0..n {
                let mut costo = 0.0;
                for (i, p) in a.iter().enumerate() {
                    costo += d2(*p, bb[(i + m) % n]);
                    if costo >= mejor.0 {
                        break;
                    }
                }
                if costo < mejor.0 {
                    mejor = (costo, invertir, m);
                }
            }
        }
        // La rotación entera puede quedar hasta media muestra corrida (varios px a
        // 1080p). Una parábola por el costo de m − 1, m y m + 1 da la fracción fina.
        let (_, invertir, m) = mejor;
        let bb = if invertir { &invertidas } else { &muestras };
        let costo = |m: usize| a.iter().enumerate().map(|(i, p)| d2(*p, bb[(i + m) % n])).sum::<f64>();
        let (c0, c1, c2) = (costo(m + n - 1), costo(m), costo(m + 1));
        let curvatura = c0 - 2.0 * c1 + c2;
        let fino = if curvatura > 0.0 {
            ((c0 - c2) / (2.0 * curvatura)).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        if !invertir && m == 0 && fino == 0.0 {
            return b.clone();
        }
        b.reorientado(invertir, ((m as f64 + fino) / n as f64).rem_euclid(1.0))
    } else {
        let invertido = Contorno {
            puntos: b.puntos.iter().rev().copied().collect(),
            cerrado: false,
        };
        let costo = |c: &Contorno| {
            a.iter()
                .zip(centrar(&c.muestrear(n)))
                .map(|(p, q)| d2(*p, q))
                .sum::<f64>()
        };
        if costo(&invertido) < costo(b) {
            invertido
        } else {
            b.clone()
        }
    }
}

/// Contorno sin pareja: en `lado` es él mismo y en el otro, un punto (su centro si no
/// se da otro).
fn solo(c: &Contorno, n: usize, punto: Option<Punto>, lado: usize) -> ContornoPar {
    let muestras = c.muestrear(n);
    let p = punto.unwrap_or_else(|| centroide(&muestras));
    let mut lados = [Lado::Punto(p), Lado::Punto(p)];
    lados[lado] = Lado::Muestras(muestras);
    let mut largo = [0.0; 2];
    largo[lado] = c.largo();
    ContornoPar {
        lados,
        cerrado: [c.cerrado; 2],
        largo,
    }
}

fn figura_sola(f: &Figura, ns: &[usize], lado: usize) -> FiguraPar {
    let (centro, _) = rasgo(&f.contornos);
    FiguraPar {
        contornos: f
            .contornos
            .iter()
            .zip(ns)
            .map(|(c, n)| solo(c, *n, Some(centro), lado))
            .collect(),
        color: [f.color; 2],
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::contorno;
    use std::f64::consts::TAU;

    /// Pixeles que ocupa el lado 1 de una forma normalizada en un cuadro de 1080p con escala 0.8.
    const PX: f64 = 864.0;

    fn por_densidad(figuras: &[Figura]) -> Vec<usize> {
        crate::capas::trazo::muestras_por_contorno(figuras, 256)
    }

    fn circulo(n: usize, inicio: f64, sentido: f64) -> Figura {
        let puntos = (0..n)
            .map(|i| {
                let a = inicio + sentido * TAU * i as f64 / n as f64;
                [100.0 + 50.0 * libm::cos(a), 80.0 + 50.0 * libm::sin(a)]
            })
            .collect();
        Figura {
            contornos: vec![Contorno { puntos, cerrado: true }],
            color: None,
        }
    }

    fn svg(nombre: &str) -> Vec<Figura> {
        let datos = match nombre {
            "corazon" => include_bytes!("../../../muestras/corazon.svg").as_slice(),
            "estrella" => include_bytes!("../../../muestras/estrella.svg").as_slice(),
            "trebol" => include_bytes!("../../../muestras/trebol.svg").as_slice(),
            _ => unreachable!(),
        };
        contorno::desde_svg(datos).unwrap()
    }

    fn muestras(l: &Lado) -> &[Punto] {
        match l {
            Lado::Muestras(m) => m,
            Lado::Punto(_) => panic!("se esperaban muestras"),
        }
    }

    /// Distancia de `p` a la polilínea cerrada o abierta.
    fn a_polilinea(p: Punto, c: &Contorno) -> f64 {
        let n = c.puntos.len();
        let tramos = if c.cerrado { n } else { n - 1 };
        (0..tramos)
            .map(|i| {
                let (a, b) = (c.puntos[i], c.puntos[(i + 1) % n]);
                let ab = [b[0] - a[0], b[1] - a[1]];
                let l2 = ab[0] * ab[0] + ab[1] * ab[1];
                let s = if l2 > 0.0 {
                    (((p[0] - a[0]) * ab[0] + (p[1] - a[1]) * ab[1]) / l2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                distancia(p, [a[0] + ab[0] * s, a[1] + ab[1] * s])
            })
            .fold(f64::INFINITY, f64::min)
    }

    /// ¿Se cruzan dos tramos no vecinos de un polígono cerrado?
    fn se_cruza(p: &[Punto]) -> bool {
        let n = p.len();
        let lado = |a: Punto, b: Punto, c: Punto| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        for i in 0..n {
            for j in i + 2..n {
                if i == 0 && j == n - 1 {
                    continue;
                }
                let (a, b, c, d) = (p[i], p[(i + 1) % n], p[j], p[(j + 1) % n]);
                if lado(a, b, c) * lado(a, b, d) < 0.0 && lado(c, d, a) * lado(c, d, b) < 0.0 {
                    return true;
                }
            }
        }
        false
    }

    /// RF-08: un círculo y el mismo círculo rotado 90° e invertido hacen morphing sin
    /// girar: cada muestra se queda donde está (a menos de 0.5 px a 1080p).
    #[test]
    fn circulo_rotado_e_invertido_no_gira() {
        for (inicio, sentido) in [(TAU / 4.0, -1.0), (TAU / 4.0, 1.0), (1.234, -1.0)] {
            let t = transiciones(
                vec![vec![circulo(360, 0.0, 1.0)], vec![circulo(360, inicio, sentido)]],
                por_densidad,
            )
            .unwrap();
            let par = &t[0][0].contornos[0];
            let (a, b) = (muestras(&par.lados[0]), muestras(&par.lados[1]));
            let error = a.iter().zip(b).map(|(p, q)| distancia(*p, *q)).fold(0.0, f64::max) * PX;
            assert!(error < 0.5, "inicio {inicio}, sentido {sentido}: se mueve {error} px");
        }
    }

    /// RF-08 con una forma sin simetría: el corazón con otro inicio y al revés vuelve a sí mismo.
    #[test]
    fn corazon_reorientado_se_alinea_consigo() {
        let a = svg("corazon");
        let mut b = a.clone();
        b[0].contornos[0] = b[0].contornos[0].reorientado(true, 0.37);
        let t = transiciones(vec![a, b], por_densidad).unwrap();
        let par = &t[0][0].contornos[0];
        let (a, b) = (muestras(&par.lados[0]), muestras(&par.lados[1]));
        let error = a.iter().zip(b).map(|(p, q)| distancia(*p, *q)).fold(0.0, f64::max) * PX;
        assert!(error < 0.5, "se mueve {error} px");
    }

    /// Muestras de un lado en la fracción `t` del par: la mezcla punto a punto (lo que
    /// dibuja la mezcla de coeficientes con K = N).
    fn mezcla(par: &ContornoPar, t: f64) -> Vec<Punto> {
        let n = par
            .lados
            .iter()
            .find_map(|l| match l {
                Lado::Muestras(m) => Some(m.len()),
                Lado::Punto(_) => None,
            })
            .expect("al menos un lado tiene muestras");
        let punto = |l: &Lado, i: usize| match l {
            Lado::Muestras(m) => m[i],
            Lado::Punto(p) => *p,
        };
        (0..n)
            .map(|i| {
                let (a, b) = (punto(&par.lados[0], i), punto(&par.lados[1], i));
                [(1.0 - t) * a[0] + t * b[0], (1.0 - t) * a[1] + t * b[1]]
            })
            .collect()
    }

    /// RF-07: en t = 0 y t = 1 el morphing coincide con cada forma (< 0.5 px), la
    /// llegada de una transición es la salida de la siguiente, y a 24 fps en un segundo
    /// ningún punto salta más del 5 % del tamaño entre cuadros seguidos.
    #[test]
    fn tres_formas_coinciden_en_los_extremos_y_no_saltan() {
        let formas = vec![svg("corazon"), svg("estrella"), svg("trebol")];
        let mut normalizadas = formas.clone();
        for f in &mut normalizadas {
            normalizar(f).unwrap();
        }
        let t = transiciones(formas, por_densidad).unwrap();
        assert_eq!(t.len(), 2);
        // Estrella → trébol: la estrella se empareja con las hojas y el tallo aparece.
        assert_eq!(t[1].len(), 2);
        assert!(matches!(t[1][1].contornos[0].lados[0], Lado::Punto(_)));

        for (j, transicion) in t.iter().enumerate() {
            for (lado, forma) in [(0, &normalizadas[j]), (1, &normalizadas[j + 1])] {
                for figura in transicion {
                    for par in &figura.contornos {
                        let Lado::Muestras(m) = &par.lados[lado] else { continue };
                        let error = m
                            .iter()
                            .map(|p| {
                                forma
                                    .iter()
                                    .flat_map(|f| &f.contornos)
                                    .map(|c| a_polilinea(*p, c))
                                    .fold(f64::INFINITY, f64::min)
                            })
                            .fold(0.0, f64::max)
                            * PX;
                        assert!(error < 0.5, "transición {j}, lado {lado}: {error} px");
                    }
                }
            }
            for figura in transicion {
                for par in &figura.contornos {
                    let cuadros = 24;
                    let mut anterior = mezcla(par, 0.0);
                    for i in 1..=cuadros {
                        let actual = mezcla(par, i as f64 / cuadros as f64);
                        let salto = anterior
                            .iter()
                            .zip(&actual)
                            .map(|(p, q)| distancia(*p, *q))
                            .fold(0.0, f64::max);
                        assert!(salto < 0.05, "transición {j}: salto de {salto}");
                        anterior = actual;
                    }
                }
            }
        }
        // La estrella llega en la transición 0 y sale en la 1 con el mismo inicio y
        // sentido (el N puede cambiar entre transiciones).
        let llegada = muestras(&t[0][0].contornos[0].lados[1]);
        let salida = muestras(&t[1][0].contornos[0].lados[0]);
        assert!(distancia(llegada[0], salida[0]) * PX < 0.5);
        let paso = |m: &[Punto]| [m[1][0] - m[0][0], m[1][1] - m[0][1]];
        let (u, v) = (paso(llegada), paso(salida));
        assert!(u[0] * v[0] + u[1] * v[1] > 0.0, "mismo sentido");
    }

    /// "Sin cruces": a la mitad de cada transición ningún contorno cerrado se cruza consigo mismo.
    #[test]
    fn tres_formas_no_se_cruzan() {
        let t = transiciones(vec![svg("corazon"), svg("estrella"), svg("trebol")], por_densidad).unwrap();
        for (j, transicion) in t.iter().enumerate() {
            for figura in transicion {
                for par in figura.contornos.iter().filter(|p| p.cerrado == [true, true]) {
                    for u in [0.25, 0.5, 0.75] {
                        assert!(!se_cruza(&mezcla(par, u)), "transición {j} en t = {u}");
                    }
                }
            }
        }
    }

    #[test]
    fn emparejar_por_posicion_y_tamano() {
        let a = [([0.0, 0.0], 1.0), ([10.0, 0.0], 1.0), ([5.0, 5.0], 3.0)];
        let b = [([10.2, 0.0], 1.1), ([0.1, 0.0], 0.9)];
        let pares = emparejar(&a, &b).unwrap();
        assert_eq!(pares, [(Some(0), Some(1)), (Some(1), Some(0)), (Some(2), None)]);
        let pares = emparejar(&b, &a).unwrap();
        assert_eq!(pares, [(Some(0), Some(1)), (Some(1), Some(0)), (None, Some(2))]);
    }

    #[test]
    fn abierto_se_invierte_si_conviene() {
        let linea = |de: f64, a: f64| Figura {
            contornos: vec![Contorno {
                puntos: vec![[de, 0.0], [a, 0.0]],
                cerrado: false,
            }],
            color: None,
        };
        let t = transiciones(vec![vec![linea(0.0, 100.0)], vec![linea(100.0, 0.0)]], por_densidad).unwrap();
        let par = &t[0][0].contornos[0];
        let (a, b) = (muestras(&par.lados[0]), muestras(&par.lados[1]));
        assert!(a.iter().zip(b).all(|(p, q)| distancia(*p, *q) < 1e-9));
    }

    #[test]
    fn rechaza_una_sola_forma_o_sin_tamano() {
        assert!(transiciones(vec![svg("corazon")], por_densidad).is_err());
        let punto = Figura {
            contornos: vec![Contorno {
                puntos: vec![[1.0, 1.0], [1.0, 1.0]],
                cerrado: false,
            }],
            color: None,
        };
        assert!(transiciones(vec![svg("corazon"), vec![punto]], por_densidad).is_err());
    }
}
