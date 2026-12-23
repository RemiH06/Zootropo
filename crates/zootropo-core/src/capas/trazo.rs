//! Capas `fourier` y `morph`: contornos dibujados con epiciclos. Comparten las figuras, la
//! DFT y el dibujo; un morph es, entre cada forma y la siguiente, la mezcla de los
//! coeficientes de los dos extremos (`crate::morph` los empareja).

use super::{Capa, Comun, Contexto, Cuadro, Preparada, TipoCapa, contenido, es_cero};
use crate::color::Rgba;
use crate::contorno::{self, Figura, Punto};
use crate::fourier::Espectro;
use crate::morph::{self, Lado};
use crate::pistas::Parametro;
use crate::raster::{Formato, Imagen};
use crate::vectorizar::{self, ParametrosVectorizacion};
use crate::{Result, error};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tiny_skia::{FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform};

/// Tope de muestras por contorno: la DFT directa cuesta N², y con 16 384 ya tarda
/// cerca de un segundo por contorno.
pub const MAX_MUESTRAS: u32 = 16_384;

/// Círculos de epiciclo más chicos que esto no se ven; se omiten para ahorrar tiempo.
const RADIO_MINIMO_PX: f64 = 0.5;

/// Cómo se reparte el avance entre los contornos de una capa.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Orden {
    /// Todos los contornos se dibujan a la vez.
    #[default]
    Simultaneo,
    /// Uno tras otro, en el orden de la fuente; cada uno recibe una parte del avance
    /// proporcional a su largo. Solo el que se está dibujando muestra epiciclos.
    Secuencial,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParametrosFourier {
    /// N: puntos del contorno más largo para la DFT (par). Los demás contornos de la
    /// capa reciben la misma densidad, con un mínimo de 8.
    pub muestras: u32,
    /// K: epiciclos usados (de 1 a N).
    pub terminos: u32,
    /// Fracción dibujada del recorrido, de 0 a 1.
    pub avance: f64,
    #[serde(default)]
    pub orden: Orden,
    /// Grosor del trazo en pixeles de referencia (1 = 1 px a 1080p).
    pub grosor: f64,
    /// Lado mayor de la figura como fracción del lado menor del cuadro.
    pub escala: f64,
    pub color: String,
    /// Usa el color de cada figura de la fuente (relleno del SVG, color de la región)
    /// en vez de `color`, cuando lo tiene.
    #[serde(default)]
    pub colores_originales: bool,
    /// Opacidad del relleno de las figuras cerradas, de 0 a 1. En orden secuencial,
    /// cada figura se rellena cuando termina de dibujarse.
    #[serde(default)]
    pub relleno: f64,
    /// Dibuja los círculos y brazos de los epiciclos (RF-17).
    pub epiciclos: bool,
    pub color_epiciclos: String,
    /// Solo en `morph`: 0 es la fuente, 1 el primer destino, 1.5 la mitad entre el
    /// primero y el segundo. Se omite en 0.
    #[serde(default, skip_serializing_if = "es_cero")]
    pub forma: f64,
    /// Corrimiento del centro en fracciones del ancho del cuadro. Se omite en 0.
    #[serde(default, skip_serializing_if = "es_cero")]
    pub x: f64,
    /// Corrimiento del centro en fracciones del alto, hacia abajo. Se omite en 0.
    #[serde(default, skip_serializing_if = "es_cero")]
    pub y: f64,
    /// Giro sobre el centro de la figura, en grados y en el sentido de las manecillas.
    /// Se omite en 0.
    #[serde(default, skip_serializing_if = "es_cero")]
    pub rotacion: f64,
}

impl Default for ParametrosFourier {
    fn default() -> Self {
        ParametrosFourier {
            muestras: 1024,
            terminos: 1024,
            avance: 1.0,
            orden: Orden::Simultaneo,
            grosor: 4.0,
            escala: 0.8,
            color: "#f2ead8".into(),
            colores_originales: false,
            relleno: 0.0,
            epiciclos: true,
            color_epiciclos: "#8f88b880".into(),
            forma: 0.0,
            x: 0.0,
            y: 0.0,
            rotacion: 0.0,
        }
    }
}

impl ParametrosFourier {
    pub fn validar(&self) -> Result<()> {
        if self.muestras < 4 || !self.muestras.is_multiple_of(2) || self.muestras > MAX_MUESTRAS {
            return Err(error!(
                "muestras = {} debe ser par, de 4 a {MAX_MUESTRAS}",
                self.muestras
            ));
        }
        if self.terminos < 1 || self.terminos > self.muestras {
            return Err(error!(
                "terminos = {} debe ir de 1 a muestras ({})",
                self.terminos, self.muestras
            ));
        }
        if !(0.0..=1.0).contains(&self.avance) {
            return Err(error!("avance = {} fuera de 0 a 1", self.avance));
        }
        if !(self.forma >= 0.0 && self.forma.is_finite()) {
            return Err(error!("forma = {} debe ser 0 o más", self.forma));
        }
        if !(0.0..=1.0).contains(&self.relleno) {
            return Err(error!("relleno = {} fuera de 0 a 1", self.relleno));
        }
        if !(self.grosor > 0.0 && self.grosor.is_finite()) || !(self.escala > 0.0 && self.escala.is_finite()) {
            return Err(error!("grosor y escala deben ser positivos"));
        }
        if ![self.x, self.y, self.rotacion].iter().all(|v| v.is_finite()) {
            return Err(error!("x, y y rotacion deben ser finitos"));
        }
        Rgba::desde_hex(&self.color)?;
        Rgba::desde_hex(&self.color_epiciclos)?;
        Ok(())
    }
}

/// Reglas de `destinos` y `forma`, que solo son de las capas morph. Se revisan en todas:
/// en las demás esos campos están prohibidos.
pub(super) fn validar_morph(capa: &Capa) -> Result<()> {
    let morph = capa.tipo.es_morph();
    if morph && capa.destinos.is_empty() {
        return Err(error!("capa {}: una capa morph necesita al menos un destino", capa.id));
    }
    if !morph && !capa.destinos.is_empty() {
        return Err(error!("capa {}: «destinos» solo aplica a capas morph", capa.id));
    }
    if capa.parametros.forma > capa.destinos.len() as f64 {
        return Err(error!(
            "capa {}: forma = {} pasa del último destino ({})",
            capa.id,
            capa.parametros.forma,
            capa.destinos.len()
        ));
    }
    if !morph && capa.pistas.iter().any(|p| p.parametro == Parametro::Forma) {
        return Err(error!("capa {}: la pista de forma solo aplica a capas morph", capa.id));
    }
    Ok(())
}

struct ContornoPreparado {
    espectro: Espectro,
    cerrado: bool,
    /// Tramo del avance que le toca en orden secuencial: de `inicio` a `fin`.
    inicio: f64,
    fin: f64,
    /// Última forma reconstruida y su K: K casi nunca cambia entre cuadros seguidos.
    forma: Option<(usize, Vec<Punto>)>,
    /// Opacidad relativa: en morph, un contorno sin pareja se desvanece mientras se encoge.
    presencia: f64,
    /// En morph, los dos extremos; `espectro` y lo demás guardan la mezcla actual.
    mezcla: Option<Box<Mezcla>>,
}

/// Extremos de un contorno en una transición de morph: salida (0) y llegada (1).
struct Mezcla {
    espectros: [Espectro; 2],
    cerrado: [bool; 2],
    presencia: [f64; 2],
    /// [inicio, fin] del tramo de avance en orden secuencial.
    tramo: [[f64; 2]; 2],
    /// Fracción mezclada ahora.
    t: f64,
    /// Formas de los dos extremos con K términos. La reconstrucción es lineal en los
    /// coeficientes, así que la forma mezclada es la mezcla de estas dos: N operaciones
    /// por cuadro en vez de N·K.
    formas: Option<(usize, [Vec<Punto>; 2])>,
}

impl ContornoPreparado {
    fn forma(&mut self, k: usize) -> &[Punto] {
        if self.forma.as_ref().is_none_or(|(k_guardado, _)| *k_guardado != k) {
            let puntos = match self.mezcla.as_deref_mut() {
                None => self.espectro.reconstruir(k),
                Some(m) => {
                    if m.formas.as_ref().is_none_or(|(k_guardado, _)| *k_guardado != k) {
                        m.formas = Some((k, [0, 1].map(|lado| m.espectros[lado].reconstruir(k))));
                    }
                    let [a, b] = &m.formas.as_ref().unwrap().1;
                    let t = m.t;
                    a.iter()
                        .zip(b)
                        .map(|(p, q)| [(1.0 - t) * p[0] + t * q[0], (1.0 - t) * p[1] + t * q[1]])
                        .collect()
                }
            };
            self.forma = Some((k, puntos));
        }
        &self.forma.as_ref().unwrap().1
    }

    fn mezclar(&mut self, t: f64) {
        let Some(m) = self.mezcla.as_deref_mut() else { return };
        m.t = t;
        let lerp = |a: f64, b: f64| (1.0 - t) * a + t * b;
        let [a, b] = &m.espectros;
        self.espectro.mezclar(a.coeficientes(), b.coeficientes(), t);
        self.forma = None;
        // shortcut: un par abierto-cerrado cambia de tipo a la mitad (relleno y ida y
        // vuelta); mezclarlo suave pide un relleno con opacidad propia por contorno.
        self.cerrado = m.cerrado[usize::from(t >= 0.5)];
        self.presencia = lerp(m.presencia[0], m.presencia[1]);
        self.inicio = lerp(m.tramo[0][0], m.tramo[1][0]);
        self.fin = lerp(m.tramo[0][1], m.tramo[1][1]);
    }
}

struct FiguraPreparada {
    contornos: Vec<ContornoPreparado>,
    /// Color propio de la figura en la fuente (relleno del SVG, color de la región). En
    /// morph, el de salida y el de llegada; en fourier solo cuenta el primero.
    originales: [Option<Rgba>; 2],
}

impl FiguraPreparada {
    fn mezclar(&mut self, t: f64) {
        for c in &mut self.contornos {
            c.mezclar(t);
        }
    }
}

/// Lo que se calcula al preparar una capa (figuras, DFT, emparejamiento). Si no cambia,
/// `Renderizador::retocar` reusa la preparación.
#[derive(Debug, Clone, PartialEq)]
struct Geometria {
    tipo: TipoCapa,
    fuente: String,
    destinos: Vec<String>,
    muestras: u32,
    vectorizacion: Option<ParametrosVectorizacion>,
}

impl Geometria {
    fn de(capa: &Capa) -> Geometria {
        Geometria {
            tipo: capa.tipo,
            fuente: capa.fuente.clone(),
            destinos: capa.destinos.clone(),
            muestras: capa.parametros.muestras,
            vectorizacion: capa.vectorizacion.clone(),
        }
    }
}

/// Una capa fourier o morph lista para dibujar.
pub(super) struct Trazo {
    geometria: Geometria,
    comun: Comun,
    /// Capa fourier: una sola lista de figuras. Morph: una por transición entre formas
    /// seguidas.
    transiciones: Vec<Vec<FiguraPreparada>>,
    morph: bool,
    /// Transición y fracción mezcladas ahora, para no repetir la mezcla si no cambian.
    actual: Option<(usize, f64)>,
    /// Centro y lado mayor de la caja de la figura, en coordenadas de la fuente (en
    /// morph las formas ya vienen centradas y de lado 1).
    centro: Punto,
    lado: f64,
    color_epiciclos: Rgba,
    /// Búfer de la cadena de epiciclos.
    cadena: Vec<Punto>,
}

/// Figuras de una capa: las del SVG tal cual, o las que da vectorizar el PNG o JPG.
fn figuras_de(capa: &Capa, datos: &[u8]) -> Result<Vec<Figura>> {
    match (Formato::de(datos), &capa.vectorizacion) {
        (Formato::Svg, None) => contorno::desde_svg(datos),
        (Formato::Svg, Some(_)) => Err(error!("«vectorizacion» solo aplica a PNG y JPG; este asset es SVG")),
        (_, None) => Err(error!(
            "el asset es una imagen raster y la capa no tiene «vectorizacion»"
        )),
        (_, Some(v)) => vectorizar::vectorizar(&Imagen::decodificar(datos)?, v),
    }
}

/// Muestras de cada contorno: el de recorrido más largo recibe `maximo` y los demás la
/// misma densidad (muestras por unidad de recorrido), con un mínimo de 8. Un trazo
/// abierto se recorre de ida y vuelta, así que cuenta doble. Una foto da miles de
/// regiones chicas, y con 1 024 muestras cada una la DFT (N² por contorno) tardaría
/// minutos en vez de segundos.
pub(crate) fn muestras_por_contorno(figuras: &[Figura], maximo: usize) -> Vec<usize> {
    let recorridos: Vec<f64> = figuras
        .iter()
        .flat_map(|f| &f.contornos)
        .map(|c| if c.cerrado { c.largo() } else { 2.0 * c.largo() })
        .collect();
    let mayor = recorridos.iter().copied().fold(0.0, f64::max);
    recorridos
        .iter()
        .map(|r| {
            let n = (maximo as f64 * r / mayor).ceil() as usize;
            let n = n.clamp(MUESTRAS_MINIMAS, maximo);
            n + n % 2
        })
        .map(|n| n.min(maximo))
        .collect()
}

/// Muestras mínimas por contorno: suficientes para un triángulo o un cuadrado de pixel.
const MUESTRAS_MINIMAS: usize = 8;

/// Color con que se dibuja una figura: el de la fuente si la capa lo pide y lo tiene.
fn color_de(parametros: &ParametrosFourier, fuente: Option<Rgba>, color: Rgba) -> Rgba {
    match fuente {
        Some(c) if parametros.colores_originales => c,
        _ => color,
    }
}

/// Tramos [inicio, fin] del avance en orden secuencial, proporcionales a cada largo.
/// El último termina justo en 1: la suma de flotantes podría quedarse corta.
fn tramos(largos: &[f64]) -> Vec<[f64; 2]> {
    let total: f64 = largos.iter().sum();
    let mut recorrido = 0.0;
    largos
        .iter()
        .enumerate()
        .map(|(i, largo)| {
            let inicio = recorrido / total;
            recorrido += largo;
            let fin = if i + 1 == largos.len() { 1.0 } else { recorrido / total };
            [inicio, fin.min(1.0)]
        })
        .collect()
}

/// Figuras de una capa fourier con su DFT, y el centro y lado de su caja.
fn preparar_fourier(capa: &Capa, datos: &[u8]) -> Result<(Vec<FiguraPreparada>, Punto, f64)> {
    let figuras = figuras_de(capa, datos).map_err(|e| error!("capa {}: {e}", capa.id))?;
    let muestras: Vec<Vec<Punto>> = figuras
        .iter()
        .flat_map(|f| &f.contornos)
        .zip(muestras_por_contorno(&figuras, capa.parametros.muestras as usize))
        .map(|(c, n)| c.muestrear(n))
        .collect();
    let [x0, y0, x1, y1] = contorno::caja(&muestras);
    let lado = (x1 - x0).max(y1 - y0);
    if lado.is_nan() || lado <= 0.0 {
        return Err(error!("capa {}: la figura no tiene tamaño", capa.id));
    }

    let largos: Vec<f64> = figuras.iter().flat_map(|f| &f.contornos).map(|c| c.largo()).collect();
    let mut tramos = tramos(&largos).into_iter();
    let mut muestras = muestras.iter();
    let figuras = figuras
        .iter()
        .map(|f| FiguraPreparada {
            originales: [f.color, None],
            contornos: f
                .contornos
                .iter()
                .map(|c| {
                    let [inicio, fin] = tramos.next().unwrap();
                    ContornoPreparado {
                        espectro: Espectro::analizar(muestras.next().unwrap()),
                        cerrado: c.cerrado,
                        inicio,
                        fin,
                        forma: None,
                        presencia: 1.0,
                        mezcla: None,
                    }
                })
                .collect(),
        })
        .collect();
    Ok((figuras, [(x0 + x1) / 2.0, (y0 + y1) / 2.0], lado))
}

/// Transiciones de una capa morph entre sus assets (`(id, bytes)` en orden), con los
/// coeficientes de salida y llegada de cada contorno.
fn preparar_morph(capa: &Capa, assets: &[(&str, &[u8])]) -> Result<Vec<Vec<FiguraPreparada>>> {
    let mut formas = Vec::with_capacity(assets.len());
    for (id, datos) in assets {
        let figuras = match (Formato::de(datos), &capa.vectorizacion) {
            (Formato::Svg, _) => contorno::desde_svg(datos),
            (_, None) => Err(error!("es una imagen raster y la capa no tiene «vectorizacion»")),
            (_, Some(v)) => vectorizar::vectorizar(&Imagen::decodificar(datos)?, v),
        };
        formas.push(figuras.map_err(|e| error!("asset {id}: {e}"))?);
    }
    if capa.vectorizacion.is_some() && assets.iter().all(|(_, d)| Formato::de(d) == Formato::Svg) {
        return Err(error!(
            "«vectorizacion» solo aplica a PNG y JPG; esta capa solo tiene SVG"
        ));
    }
    let maximo = capa.parametros.muestras as usize;
    let transiciones = morph::transiciones(formas, |f| muestras_por_contorno(f, maximo))?;

    Ok(transiciones
        .into_iter()
        .map(|figuras| {
            let pares = || figuras.iter().flat_map(|f| &f.contornos);
            let tramos = [0, 1].map(|lado| tramos(&pares().map(|c| c.largo[lado]).collect::<Vec<_>>()));
            let mut indice = 0;
            figuras
                .iter()
                .map(|f| {
                    let contornos = f
                        .contornos
                        .iter()
                        .map(|par| {
                            let analizados = [0, 1].map(|lado| match &par.lados[lado] {
                                Lado::Muestras(m) => Some(Espectro::analizar(m)),
                                Lado::Punto(_) => None,
                            });
                            let base = analizados
                                .iter()
                                .flatten()
                                .next()
                                .expect("al menos un lado tiene muestras")
                                .clone();
                            let espectros = [0, 1].map(|lado| match (&analizados[lado], &par.lados[lado]) {
                                (Some(e), _) => e.clone(),
                                // Un punto es el término 0 solo: encoger es escalar los demás a 0.
                                (None, Lado::Punto(p)) => {
                                    let mut c = vec![[0.0, 0.0]; base.n()];
                                    c[0] = *p;
                                    base.con_coeficientes(c)
                                }
                                (None, Lado::Muestras(_)) => unreachable!(),
                            });
                            let presencia = [0, 1].map(|lado| {
                                if matches!(par.lados[lado], Lado::Muestras(_)) {
                                    1.0
                                } else {
                                    0.0
                                }
                            });
                            let tramo = [tramos[0][indice], tramos[1][indice]];
                            indice += 1;
                            ContornoPreparado {
                                espectro: base,
                                cerrado: par.cerrado[0],
                                inicio: tramo[0][0],
                                fin: tramo[0][1],
                                forma: None,
                                presencia: presencia[0],
                                mezcla: Some(Box::new(Mezcla {
                                    espectros,
                                    cerrado: par.cerrado,
                                    presencia,
                                    tramo,
                                    t: 0.0,
                                    formas: None,
                                })),
                            }
                        })
                        .collect();
                    FiguraPreparada {
                        contornos,
                        originales: f.color,
                    }
                })
                .collect()
        })
        .collect())
}

impl Trazo {
    pub fn preparar(capa: &Capa, assets: &BTreeMap<String, Vec<u8>>) -> Result<Trazo> {
        let morph = capa.tipo.es_morph();
        let (transiciones, centro, lado) = if morph {
            let datos = std::iter::once(&capa.fuente)
                .chain(&capa.destinos)
                .map(|id| contenido(assets, id).map(|d| (id.as_str(), d)))
                .collect::<Result<Vec<_>>>()?;
            let transiciones = preparar_morph(capa, &datos).map_err(|e| error!("capa {}: {e}", capa.id))?;
            (transiciones, [0.0, 0.0], 1.0)
        } else {
            let (figuras, centro, lado) = preparar_fourier(capa, contenido(assets, &capa.fuente)?)?;
            (vec![figuras], centro, lado)
        };
        Ok(Trazo {
            geometria: Geometria::de(capa),
            comun: Comun::de(capa)?,
            transiciones,
            morph,
            actual: None,
            centro,
            lado,
            color_epiciclos: Rgba::desde_hex(&capa.parametros.color_epiciclos)?,
            cadena: Vec::new(),
        })
    }
}

impl Preparada for Trazo {
    fn revisar(&mut self, capa: &Capa) -> Result<bool> {
        Ok(Geometria::de(capa) == self.geometria)
    }

    /// Toma lo que solo se usa al dibujar.
    fn retocar(&mut self, capa: &Capa, _c: &Contexto) -> Result<()> {
        self.comun = Comun::de(capa)?;
        self.color_epiciclos = Rgba::desde_hex(&capa.parametros.color_epiciclos)?;
        Ok(())
    }

    fn dibujar(&mut self, cuadro: &Cuadro, lienzo: &mut Pixmap) {
        let (capa, t, unidad) = (self, cuadro.t, cuadro.unidad);
        let [ancho, alto] = cuadro.lados();
        // En morph, `forma` elige la transición y cuánto de ella: 1.25 es un cuarto
        // del camino de la forma 1 a la 2. En un entero se usa la transición que sale
        // de esa forma; la que llega a ella da lo mismo (salen alineadas en cadena).
        let (j, u) = if capa.morph {
            let ultima = capa.transiciones.len();
            let forma = capa
                .comun
                .valor(Parametro::Forma, capa.comun.parametros.forma, t)
                .clamp(0.0, ultima as f64);
            let j = (forma.floor() as usize).min(ultima - 1);
            (j, forma - j as f64)
        } else {
            (0, 0.0)
        };
        if capa.morph && capa.actual != Some((j, u)) {
            for figura in &mut capa.transiciones[j] {
                figura.mezclar(u);
            }
            capa.actual = Some((j, u));
        }
        let p = &capa.comun.parametros;
        let terminos = capa.comun.valor(Parametro::Terminos, p.terminos as f64, t);
        let avance = capa.comun.valor(Parametro::Avance, p.avance, t).clamp(0.0, 1.0);
        let grosor = capa.comun.valor(Parametro::Grosor, p.grosor, t).max(0.0) * unidad;
        let escala = capa.comun.valor(Parametro::Escala, p.escala, t).max(0.0) * ancho.min(alto) / capa.lado;
        let relleno = capa.comun.valor(Parametro::Relleno, p.relleno, t).clamp(0.0, 1.0);
        let secuencial = p.orden == Orden::Secuencial;
        let (centro, color_epiciclos, con_epiciclos) = (capa.centro, capa.color_epiciclos, p.epiciclos);
        let base = capa.comun.color(t);
        let destino = [
            ancho / 2.0 + capa.comun.valor(Parametro::X, p.x, t) * ancho,
            alto / 2.0 + capa.comun.valor(Parametro::Y, p.y, t) * alto,
        ];
        // En grados y a favor de las manecillas: con y hacia abajo, es el giro positivo.
        let (sen, cos) = libm::sincos(capa.comun.valor(Parametro::Rotacion, p.rotacion, t).to_radians());
        // Con giro 0 (sen = 0, cos = 1) da los mismos bits que sin giro.
        let a_pixel = |q: Punto| -> (f32, f32) {
            let (dx, dy) = (q[0] - centro[0], q[1] - centro[1]);
            (
                (destino[0] + escala * (dx * cos - dy * sen)) as f32,
                (destino[1] + escala * (dx * sen + dy * cos)) as f32,
            )
        };
        // Fracción propia de un contorno: en secuencial, cuánto de su tramo ya pasó.
        let propio = |c: &ContornoPreparado| {
            if !secuencial {
                avance
            } else if avance >= c.fin {
                1.0
            } else {
                ((avance - c.inicio) / (c.fin - c.inicio)).clamp(0.0, 1.0)
            }
        };

        for figura in &mut capa.transiciones[j] {
            let color = if capa.morph {
                let [a, b] = figura.originales.map(|o| color_de(p, o, base));
                a.mezclar(b, u)
            } else {
                color_de(p, figura.originales[0], base)
            };

            // Relleno debajo de los trazos; en secuencial, solo cuando la figura ya está completa.
            let completa = !secuencial || figura.contornos.iter().all(|c| propio(c) >= 1.0);
            if relleno > 0.0 && completa {
                let mut pb = PathBuilder::new();
                for c in figura.contornos.iter_mut().filter(|c| c.cerrado) {
                    let k = (terminos.round() as usize).clamp(1, c.espectro.n());
                    let forma = c.forma(k);
                    let (x, y) = a_pixel(forma[0]);
                    pb.move_to(x, y);
                    for q in &forma[1..] {
                        let (x, y) = a_pixel(*q);
                        pb.line_to(x, y);
                    }
                    pb.close();
                }
                if let Some(path) = pb.finish() {
                    let presencia = figura.contornos.iter().map(|c| c.presencia).fold(0.0, f64::max);
                    let mut c = color;
                    c.0[3] = (c.0[3] as f64 * relleno * presencia).round() as u8;
                    lienzo.fill_path(&path, &pintura(c), FillRule::EvenOdd, Transform::identity(), None);
                }
            }

            for c in &mut figura.contornos {
                let fraccion = propio(c);
                if (secuencial && fraccion <= 0.0) || c.presencia <= 0.0 {
                    continue;
                }
                let (color, color_epiciclos) = (atenuar(color, c.presencia), atenuar(color_epiciclos, c.presencia));
                // En secuencial, un contorno abierto termina a la mitad de su ida y vuelta.
                let avance = if secuencial && !c.cerrado {
                    fraccion / 2.0
                } else {
                    fraccion
                };
                // En secuencial, los ya terminados no muestran epiciclos ni punta.
                let activo = !secuencial || fraccion < 1.0;
                let n = c.espectro.n();
                let k = (terminos.round() as usize).clamp(1, n);
                c.espectro.cadena(k, avance, &mut capa.cadena);
                let punta = *capa.cadena.last().unwrap();
                let forma = c.forma(k);

                // Trazo: muestras ya recorridas y, al final, la punta exacta de la cadena.
                if avance > 0.0 {
                    let hasta = ((avance * n as f64).floor() as usize).min(n);
                    let mut pb = PathBuilder::new();
                    let (x, y) = a_pixel(forma[0]);
                    pb.move_to(x, y);
                    for m in 1..=hasta {
                        let (x, y) = a_pixel(forma[m % n]);
                        pb.line_to(x, y);
                    }
                    let (x, y) = a_pixel(punta);
                    pb.line_to(x, y);
                    trazar(lienzo, pb, color, grosor);
                }
                if !activo {
                    continue;
                }

                if con_epiciclos && k > 1 {
                    let mut circulos = PathBuilder::new();
                    let mut brazos = PathBuilder::new();
                    let (x, y) = a_pixel(capa.cadena[0]);
                    brazos.move_to(x, y);
                    for j in 1..k {
                        let r = c.espectro.radio(j) * escala;
                        let (cx, cy) = a_pixel(capa.cadena[j - 1]);
                        if r >= RADIO_MINIMO_PX {
                            circulos.push_circle(cx, cy, r as f32);
                        }
                        let (x, y) = a_pixel(capa.cadena[j]);
                        brazos.line_to(x, y);
                    }
                    trazar(lienzo, circulos, color_epiciclos, unidad);
                    trazar(lienzo, brazos, color_epiciclos, unidad);
                }

                // Punto en la punta que dibuja.
                let (x, y) = a_pixel(punta);
                let radio_punta = (grosor * 0.6 + 1.5 * unidad) as f32;
                if let Some(circulo) = PathBuilder::from_circle(x, y, radio_punta) {
                    lienzo.fill_path(
                        &circulo,
                        &pintura(color),
                        FillRule::Winding,
                        Transform::identity(),
                        None,
                    );
                }
            }
        }
    }
}

/// Color con su alfa multiplicado por `f` (en morph, lo que se desvanece).
fn atenuar(color: Rgba, f: f64) -> Rgba {
    if f >= 1.0 {
        return color;
    }
    let mut c = color;
    c.0[3] = (c.0[3] as f64 * f).round() as u8;
    c
}

fn pintura(color: Rgba) -> Paint<'static> {
    let mut paint = Paint::default();
    let [r, g, b, a] = color.0;
    paint.set_color_rgba8(r, g, b, a);
    paint.anti_alias = true;
    paint
}

fn trazar(pixmap: &mut Pixmap, pb: PathBuilder, color: Rgba, grosor: f64) {
    let Some(path) = pb.finish() else { return };
    let stroke = Stroke {
        width: grosor as f32,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    };
    pixmap.stroke_path(&path, &pintura(color), &stroke, Transform::identity(), None);
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::pistas::{Curva, Keyframe, Pista, Valor};
    use crate::proyecto::{Asset, Proyecto};
    use crate::render::{Ajustes, Renderizador};

    #[test]
    fn muestras_proporcionales_al_recorrido() {
        let contorno = |largo: f64, cerrado: bool| crate::contorno::Contorno {
            puntos: vec![[0.0, 0.0], [largo / 2.0, 0.0], [largo / 2.0, 0.001]],
            cerrado,
        };
        let figuras = vec![Figura {
            contornos: vec![
                contorno(1000.0, true),
                contorno(250.0, true),
                contorno(250.0, false),
                contorno(1.0, true),
            ],
            color: None,
        }];
        let n = muestras_por_contorno(&figuras, 1024);
        assert_eq!(n[0], 1024);
        assert!((256..=258).contains(&n[1]), "{n:?}");
        // Abierto con los mismos puntos: mide la mitad (sin cierre), pero se recorre de
        // ida y vuelta, así que recibe lo mismo que el cerrado.
        assert!((256..=258).contains(&n[2]), "{n:?}");
        assert_eq!(n[3], MUESTRAS_MINIMAS);
        assert!(n.iter().all(|k| k % 2 == 0));
    }

    const AJUSTES: Ajustes = Ajustes {
        resolucion: [320, 320],
        fps: 4,
    };

    /// Rectángulo de 4:1 sin epiciclos: su caja de tinta muestra el giro y el corrimiento.
    fn rectangulo(ajuste: impl FnOnce(&mut Capa)) -> (Proyecto, BTreeMap<String, Vec<u8>>) {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="50"><rect width="200" height="50" fill="#ffffff"/></svg>"##.to_vec();
        let asset = Asset {
            id: "rect".into(),
            ruta: "rect.svg".into(),
            capa: None,
            hash: crate::sha256(&svg),
        };
        let parametros = ParametrosFourier {
            muestras: 256,
            terminos: 256,
            epiciclos: false,
            escala: 0.5,
            ..Default::default()
        };
        let mut p = Proyecto::nuevo(asset, 1.0, parametros, None, Vec::new());
        ajuste(&mut p.escenas[0].tomas[0].capas[0]);
        (p, BTreeMap::from([("rect".to_string(), svg)]))
    }

    fn cuadro(p: &Proyecto, assets: &BTreeMap<String, Vec<u8>>, i: u64) -> Pixmap {
        Renderizador::preparar(p, "toma-1", assets, AJUSTES)
            .unwrap()
            .dibujar(i)
            .clone()
    }

    /// [x0, y0, x1, y1] de los pixeles que no son fondo.
    fn caja_de_tinta(pixmap: &Pixmap) -> [u32; 4] {
        let fondo = pixmap.pixel(0, 0).unwrap();
        let mut caja = [u32::MAX, u32::MAX, 0, 0];
        for y in 0..pixmap.height() {
            for x in 0..pixmap.width() {
                if pixmap.pixel(x, y).unwrap() != fondo {
                    caja = [caja[0].min(x), caja[1].min(y), caja[2].max(x), caja[3].max(y)];
                }
            }
        }
        caja
    }

    fn cerca(a: [u32; 4], b: [u32; 4]) -> bool {
        a.iter().zip(&b).all(|(p, q)| p.abs_diff(*q) <= 1)
    }

    /// RF-09: x e y corren la figura en fracciones del cuadro y la rotación la gira
    /// sobre su centro.
    #[test]
    fn posicion_y_rotacion() {
        let (p, assets) = rectangulo(|_| {});
        let quieto = caja_de_tinta(&cuadro(&p, &assets, 0));
        // 160 px de ancho (escala 0.5 de 320) por 40 de alto, centrado.
        assert!(cerca(quieto, [78, 138, 241, 181]), "{quieto:?}");

        let (p, assets) = rectangulo(|c| {
            c.parametros.x = 0.125;
            c.parametros.y = -0.25;
        });
        let [x0, y0, x1, y1] = quieto;
        let corrido = caja_de_tinta(&cuadro(&p, &assets, 0));
        assert!(cerca(corrido, [x0 + 40, y0 - 80, x1 + 40, y1 - 80]), "{corrido:?}");

        let (p, assets) = rectangulo(|c| c.parametros.rotacion = 90.0);
        let girado = caja_de_tinta(&cuadro(&p, &assets, 0));
        assert!(cerca(girado, [y0, x0, y1, x1]), "{girado:?}");
    }

    /// Una pista de rotación anima el giro: a la mitad de 0° a 90° la caja es casi cuadrada.
    #[test]
    fn rotacion_animada() {
        let (p, assets) = rectangulo(|c| {
            c.pistas = vec![Pista {
                parametro: Parametro::Rotacion,
                pieza: None,
                hueso: None,
                musculo: None,
                keyframes: vec![
                    Keyframe {
                        t: 0.0,
                        valor: 0.0.into(),
                        curva: Curva::Lineal,
                    },
                    Keyframe {
                        t: 1.0,
                        valor: 90.0.into(),
                        curva: Curva::Lineal,
                    },
                ],
            }]
        });
        let [x0, y0, x1, y1] = caja_de_tinta(&cuadro(&p, &assets, 2));
        assert!((x1 - x0).abs_diff(y1 - y0) <= 2, "{:?}", [x0, y0, x1, y1]);
    }

    /// La pista de color da los mismos pixeles que el color fijo que vale en ese cuadro.
    #[test]
    fn color_animado_igual_al_fijo() {
        let (rojo, azul) = (Rgba([255, 0, 0, 255]), Rgba([0, 0, 255, 255]));
        let (p, assets) = rectangulo(|c| {
            c.pistas = vec![Pista {
                parametro: Parametro::Color,
                pieza: None,
                hueso: None,
                musculo: None,
                keyframes: vec![
                    Keyframe {
                        t: 0.0,
                        valor: Valor::Color(rojo.a_hex()),
                        curva: Curva::Lineal,
                    },
                    Keyframe {
                        t: 1.0,
                        valor: Valor::Color(azul.a_hex()),
                        curva: Curva::Lineal,
                    },
                ],
            }]
        });
        let (fijo, assets_fijo) = rectangulo(|c| c.parametros.color = rojo.mezclar(azul, 0.5).a_hex());
        assert_eq!(cuadro(&p, &assets, 2).data(), cuadro(&fijo, &assets_fijo, 0).data());
        let (fijo, assets_fijo) = rectangulo(|c| c.parametros.color = rojo.a_hex());
        assert_eq!(cuadro(&p, &assets, 0).data(), cuadro(&fijo, &assets_fijo, 0).data());
    }
}
