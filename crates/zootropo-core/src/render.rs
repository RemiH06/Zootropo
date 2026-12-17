//! Dibujo de cuadros con tiny-skia, en CPU.
//!
//! Es el único código que pinta: el CLI lo usa para el render final y el editor lo
//! usará compilado a WASM para la vista previa, así que solo cambia la resolución
//! (RNF-03). Cada cuadro depende solo de su número, no de los anteriores: se puede
//! renderizar en cualquier orden o repartir en lotes, y la memoria no crece con la
//! duración (RNF-10).

use crate::cine::{self, ParametrosCine};
use crate::color::Rgba;
use crate::contorno::{self, Figura, Punto};
use crate::dunas::{self, ParametrosDunas};
use crate::fourier::Espectro;
use crate::humo;
use crate::morph::{self, Lado};
use crate::pistas::{Parametro, Pista};
use crate::proyecto::{
    Capa, Orden, ParametrosFourier, ParametrosHumo, ParametrosVolumen, Perfil, PiezaVolumen, Proyecto, TipoCapa, Toma,
    validar_resolucion,
};
use crate::raster::{Formato, Imagen};
use crate::vectorizar::{self, ParametrosVectorizacion};
use crate::volumen::{Base, Detalle, EntradaPieza, Estilo, Lienzo, Muneco, Pose, Tela, Vista};
use crate::{Result, error};
use std::collections::BTreeMap;
use std::rc::Rc;
use tiny_skia::{FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform};

/// Alto de referencia: los grosores del proyecto están en pixeles a esta altura.
const ALTO_REFERENCIA: f64 = 1080.0;
/// Círculos de epiciclo más chicos que esto no se ven; se omiten para ahorrar tiempo.
const RADIO_MINIMO_PX: f64 = 0.5;

/// Resolución y cuadros por segundo del render, que pueden diferir del proyecto
/// (vista previa a menor tamaño, prueba rápida).
#[derive(Debug, Clone, Copy)]
pub struct Ajustes {
    pub resolucion: [u32; 2],
    pub fps: u32,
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
    /// En `volumen`: las piezas y el grosor global, que se hornean al preparar.
    piezas: Vec<PiezaVolumen>,
    grosor: f64,
}

impl Geometria {
    fn de(capa: &Capa) -> Geometria {
        Geometria {
            tipo: capa.tipo,
            fuente: capa.fuente.clone(),
            destinos: capa.destinos.clone(),
            muestras: capa.parametros.muestras,
            vectorizacion: capa.vectorizacion.clone(),
            piezas: capa.volumen.as_ref().map(|v| v.piezas.clone()).unwrap_or_default(),
            grosor: capa.volumen.as_ref().map_or(1.0, |v| v.grosor),
        }
    }
}

struct CapaPreparada {
    geometria: Geometria,
    parametros: ParametrosFourier,
    /// `parametros.color` ya leído: el color cuando no hay pista de color.
    color: Rgba,
    pistas: Vec<Pista>,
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
    /// Solo en capas `volumen`.
    volumen: Option<Box<VolumenPreparado>>,
    /// Solo en capas `humo`: sus parámetros, con la semilla del proyecto ya mezclada.
    humo: Option<ParametrosHumo>,
    /// Solo en capas `dunas`: igual, y cuál de las capas le da sombra.
    dunas: Option<(ParametrosDunas, Option<usize>)>,
}

/// Imágenes ya preparadas, por asset y si cuentan completas.
type Bases = BTreeMap<(String, bool), Rc<Base>>;

fn clave(q: &PiezaVolumen) -> (String, bool) {
    (q.fuente.clone(), q.completa)
}

/// Una capa `volumen`: el muñeco (se arma al preparar) y los búferes del
/// rasterizador a la resolución del render.
struct VolumenPreparado {
    muneco: Muneco,
    /// Imagen, malla y textura de cada asset, para rearmar el muñeco sin triangular.
    bases: Bases,
    /// Id de cada pieza del muñeco (sin los detalles), para sus pistas.
    ids: Vec<String>,
    /// Cómo está cada detalle en `muneco`, en el orden de `parametros.piezas`.
    detalles: Vec<EstadoDetalle>,
    /// Búfer de la pose de cada pieza en el cuadro actual.
    poses: Vec<Pose>,
    parametros: ParametrosVolumen,
    sombra: Rgba,
    tinta: Rgba,
    color_luz: Option<Rgba>,
    lienzo: Lienzo,
    capa: Pixmap,
}

/// Si un detalle se ve y cuánto se corre, en pixeles enteros del lienzo.
type EstadoDetalle = (bool, [f64; 2]);

fn detalles_quietos(p: &ParametrosVolumen) -> Vec<EstadoDetalle> {
    vec![(true, [0.0; 2]); p.piezas.iter().filter(|q| q.detalle).count()]
}

/// Lo que se pega en la pieza `padre` con sus detalles como dice `estado`.
fn detalles_de(p: &ParametrosVolumen, bases: &Bases, padre: &str, estado: &[EstadoDetalle]) -> Vec<Detalle> {
    let suyos: Vec<(&PiezaVolumen, EstadoDetalle)> = p
        .piezas
        .iter()
        .filter(|q| q.detalle)
        .zip(estado.iter().copied())
        .collect();
    let puesto = |(d, (_, m)): &(&PiezaVolumen, EstadoDetalle)| {
        (bases[&clave(d)].clone(), [d.origen[0] + m[0], d.origen[1] + m[1]])
    };
    suyos
        .iter()
        .filter(|(d, (visible, _))| *visible && d.padre.as_deref() == Some(padre))
        .map(|d| {
            let (imagen, origen) = puesto(d);
            let recorte =
                d.0.recorte
                    .as_ref()
                    .and_then(|r| suyos.iter().find(|(q, _)| q.id == *r))
                    .map(puesto);
            Detalle {
                imagen,
                origen,
                recorte,
            }
        })
        .collect()
}

/// El muñeco de `p` y el id de cada una de sus piezas sólidas, con las imágenes de
/// `bases` (todas las que usa `p`). Los detalles, todos visibles y en su lugar.
fn armar(p: &ParametrosVolumen, bases: &Bases) -> Result<(Vec<String>, Muneco)> {
    let quietos = detalles_quietos(p);
    let solidas: Vec<&PiezaVolumen> = p.piezas.iter().filter(|q| !q.detalle).collect();
    let indice = |id: &str| solidas.iter().position(|q| q.id == id);
    let entradas = solidas
        .iter()
        .map(|pieza| EntradaPieza {
            imagen: bases[&clave(pieza)].clone(),
            origen: pieza.origen,
            grosor: pieza.grosor * p.grosor,
            profundidad: pieza.profundidad,
            bisel: pieza
                .radio
                .or(pieza.perfil.radio_por_omision())
                .filter(|_| pieza.perfil != Perfil::Globo),
            relieve: pieza.relieve.clone(),
            detalles: detalles_de(p, bases, &pieza.id, &quietos),
            padre: pieza.padre.as_deref().and_then(indice),
            pivote: pieza.pivote,
        })
        .collect();
    Ok((solidas.iter().map(|q| q.id.clone()).collect(), Muneco::nuevo(entradas)?))
}

impl VolumenPreparado {
    fn nuevo<'a>(
        p: &ParametrosVolumen,
        contenido: impl Fn(&String) -> Result<&'a [u8]>,
        [ancho, alto]: [u32; 2],
    ) -> Result<Self> {
        let mut bases: Bases = BTreeMap::new();
        for pieza in &p.piezas {
            if bases.contains_key(&clave(pieza)) {
                continue;
            }
            let datos = contenido(&pieza.fuente)?;
            if Formato::de(datos) == Formato::Svg {
                return Err(error!("pieza {}: una pieza necesita un PNG o JPG", pieza.id));
            }
            let imagen = Imagen::decodificar(datos).map_err(|e| error!("pieza {}: {e}", pieza.id))?;
            bases.insert(clave(pieza), Base::nueva(imagen, pieza.completa));
        }
        let (ids, muneco) = armar(p, &bases)?;
        Ok(VolumenPreparado {
            detalles: detalles_quietos(p),
            poses: vec![[0.0; 5]; ids.len()],
            ids,
            muneco,
            bases,
            parametros: p.clone(),
            sombra: Rgba([0; 4]),
            tinta: Rgba([0; 4]),
            color_luz: None,
            lienzo: Lienzo::new(ancho, alto),
            capa: Pixmap::new(ancho, alto).expect("resolución validada"),
        })
    }

    /// Deja los detalles de `muneco` como tocan en el segundo `t`. Solo cambia la
    /// textura de las piezas cuyos detalles se movieron: nada se vuelve a inflar.
    fn mostrar(&mut self, pistas: &[Pista], t: f64) {
        let p = &self.parametros;
        let quiere: Vec<EstadoDetalle> = p
            .piezas
            .iter()
            .filter(|q| q.detalle)
            .map(|q| {
                let valor = |parametro: Parametro| {
                    pistas
                        .iter()
                        .find(|p| p.parametro == parametro && p.pieza.as_deref() == Some(&q.id))
                        .map(|p| p.valor(t))
                };
                (
                    valor(Parametro::Visible).is_none_or(|v| v >= 0.5),
                    [Parametro::MueveX, Parametro::MueveY].map(|k| valor(k).unwrap_or(0.0).round()),
                )
            })
            .collect();
        if quiere == self.detalles {
            return;
        }
        for (i, id) in self.ids.iter().enumerate() {
            let cambia = p
                .piezas
                .iter()
                .filter(|q| q.detalle)
                .zip(quiere.iter().zip(&self.detalles))
                .any(|(q, (a, b))| a != b && q.padre.as_ref() == Some(id));
            if cambia {
                let pieza = p.piezas.iter().find(|q| q.id == *id).expect("pieza del muñeco");
                let detalles = detalles_de(p, &self.bases, id, &quiere);
                self.muneco
                    .vestir(i, &self.bases[&clave(pieza)], pieza.origen, &detalles)
                    .expect("pieza ya armada");
            }
        }
        self.detalles = quiere;
    }

    fn redimensionar(&mut self, [ancho, alto]: [u32; 2]) {
        self.lienzo = Lienzo::new(ancho, alto);
        self.capa = Pixmap::new(ancho, alto).expect("resolución validada");
    }
}

impl CapaPreparada {
    fn valor(&self, parametro: Parametro, fijo: f64, t: f64) -> f64 {
        self.pistas
            .iter()
            .find(|p| p.parametro == parametro && p.pieza.is_none())
            .map_or(fijo, |p| p.valor(t))
    }

    fn color(&self, t: f64) -> Rgba {
        self.pistas
            .iter()
            .find(|p| p.parametro == Parametro::Color && p.pieza.is_none())
            .map_or(self.color, |p| p.color(t))
    }

    /// Toma lo que solo se usa al dibujar de `capa` (misma geometría).
    fn retocar(&mut self, capa: &Capa) -> Result<()> {
        self.color = Rgba::desde_hex(&capa.parametros.color)?;
        self.color_epiciclos = Rgba::desde_hex(&capa.parametros.color_epiciclos)?;
        self.parametros = capa.parametros.clone();
        self.pistas = capa.pistas.clone();
        if let (Some(v), Some(p)) = (self.volumen.as_deref_mut(), &capa.volumen) {
            v.sombra = Rgba::desde_hex(&p.sombra)?;
            v.tinta = Rgba::desde_hex(&p.tinta)?;
            v.color_luz = p.color_luz.as_deref().map(Rgba::desde_hex).transpose()?;
            v.parametros = p.clone();
        }
        Ok(())
    }
}

/// Figuras de una capa: las del SVG tal cual, o las que da vectorizar el PNG o JPG.
pub fn figuras_de(capa: &Capa, datos: &[u8]) -> Result<Vec<Figura>> {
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

pub struct Renderizador {
    ajustes: Ajustes,
    cuadros: u64,
    fondo: Rgba,
    transparente: bool,
    capas: Vec<CapaPreparada>,
    pixmap: Pixmap,
    cadena: Vec<Punto>,
    cine: Option<ParametrosCine>,
}

impl Renderizador {
    /// Prepara una toma: saca las figuras de los assets (bytes ya leídos y
    /// verificados), vectorizando si hace falta, y calcula su DFT una sola vez.
    pub fn preparar(
        proyecto: &Proyecto,
        toma_id: &str,
        assets: &BTreeMap<String, Vec<u8>>,
        ajustes: Ajustes,
    ) -> Result<Self> {
        validar_ajustes(ajustes)?;
        let toma = proyecto.toma(toma_id)?;
        let mut capas = Vec::new();
        for capa in &toma.capas {
            let contenido = |id: &String| {
                assets
                    .get(id)
                    .map(Vec::as_slice)
                    .ok_or_else(|| error!("falta el contenido del asset {id}"))
            };
            let mut volumen = None;
            let (transiciones, centro, lado) = match capa.tipo {
                TipoCapa::Fourier => {
                    let (figuras, centro, lado) = preparar_fourier(capa, contenido(&capa.fuente)?)?;
                    (vec![figuras], centro, lado)
                }
                TipoCapa::Morph => {
                    let datos = std::iter::once(&capa.fuente)
                        .chain(&capa.destinos)
                        .map(|id| contenido(id).map(|d| (id.as_str(), d)))
                        .collect::<Result<Vec<_>>>()?;
                    let transiciones = preparar_morph(capa, &datos).map_err(|e| error!("capa {}: {e}", capa.id))?;
                    (transiciones, [0.0, 0.0], 1.0)
                }
                TipoCapa::Volumen => {
                    let p = capa
                        .volumen
                        .as_ref()
                        .ok_or_else(|| error!("capa {}: falta el bloque volumen", capa.id))?;
                    let v = VolumenPreparado::nuevo(p, contenido, ajustes.resolucion)
                        .map_err(|e| error!("capa {}: {e}", capa.id))?;
                    let lado = v.muneco.lado;
                    volumen = Some(Box::new(v));
                    (vec![Vec::new()], [0.0, 0.0], lado)
                }
                TipoCapa::Humo | TipoCapa::Dunas => (vec![Vec::new()], [0.0, 0.0], 1.0),
            };
            let mut preparada = CapaPreparada {
                geometria: Geometria::de(capa),
                parametros: capa.parametros.clone(),
                color: Rgba([0; 4]),
                pistas: Vec::new(),
                transiciones,
                morph: capa.tipo == TipoCapa::Morph,
                actual: None,
                centro,
                lado,
                color_epiciclos: Rgba([0; 4]),
                volumen,
                humo: None,
                dunas: None,
            };
            preparada.retocar(capa)?;
            preparada.humo = humo_de(capa, proyecto);
            preparada.dunas = dunas_de(capa, toma, proyecto);
            capas.push(preparada);
        }
        let [ancho, alto] = ajustes.resolucion;
        Ok(Renderizador {
            ajustes,
            cuadros: (toma.duracion * ajustes.fps as f64).round() as u64,
            fondo: Rgba::desde_hex(&proyecto.fondo)?,
            transparente: false,
            capas,
            pixmap: Pixmap::new(ancho, alto).expect("resolución validada"),
            cadena: Vec::new(),
            cine: toma.cine.clone(),
        })
    }

    /// Actualiza la toma sin volver a vectorizar ni calcular la DFT, si su geometría no
    /// cambió: así la vista previa del editor responde al mover un keyframe o un valor.
    ///
    /// Devuelve `false` y no toca nada si cambió algo que pide preparar de nuevo (las
    /// capas, su tipo, sus assets, las muestras o la vectorización); entonces hay que
    /// llamar a `preparar`. En una capa `volumen` con las mismas imágenes, rearma el
    /// muñeco con las mallas que ya tiene. Con `true`, los cuadros son los mismos que daría `preparar`.
    pub fn retocar(&mut self, proyecto: &Proyecto, toma_id: &str, ajustes: Ajustes) -> Result<bool> {
        validar_ajustes(ajustes)?;
        // Validado, ningún color falla a la mitad y el renderizador no queda a medias.
        proyecto.validar()?;
        let toma = proyecto.toma(toma_id)?;
        if toma.capas.len() != self.capas.len() {
            return Ok(false);
        }
        // Los muñecos que cambiaron se rearman antes de tocar nada: si uno falla (un
        // punto de altura fuera de su pieza), el renderizador sigue como estaba.
        let mut rearmados = Vec::with_capacity(toma.capas.len());
        for (c, p) in toma.capas.iter().zip(&self.capas) {
            let geometria = Geometria::de(c);
            if geometria == p.geometria {
                rearmados.push(None);
                continue;
            }
            match (&c.volumen, &p.volumen) {
                (Some(nuevo), Some(v))
                    if c.tipo == p.geometria.tipo && nuevo.piezas.iter().all(|q| v.bases.contains_key(&clave(q))) =>
                {
                    let armado = armar(nuevo, &v.bases).map_err(|e| error!("capa {}: {e}", c.id))?;
                    rearmados.push(Some((geometria, armado)));
                }
                _ => return Ok(false),
            }
        }
        let fondo = Rgba::desde_hex(&proyecto.fondo)?;
        for ((capa, preparada), rearmado) in toma.capas.iter().zip(&mut self.capas).zip(rearmados) {
            if let (Some((geometria, (ids, muneco))), Some(v)) = (rearmado, preparada.volumen.as_deref_mut()) {
                preparada.lado = muneco.lado;
                preparada.geometria = geometria;
                v.poses = vec![[0.0; 5]; ids.len()];
                v.ids = ids;
                v.muneco = muneco;
                v.detalles = detalles_quietos(capa.volumen.as_ref().expect("geometría de volumen"));
            }
            preparada.retocar(capa)?;
            preparada.humo = humo_de(capa, proyecto);
            preparada.dunas = dunas_de(capa, toma, proyecto);
        }
        if ajustes.resolucion != self.ajustes.resolucion {
            let [ancho, alto] = ajustes.resolucion;
            self.pixmap = Pixmap::new(ancho, alto).expect("resolución validada");
            for v in self.capas.iter_mut().filter_map(|c| c.volumen.as_deref_mut()) {
                v.redimensionar(ajustes.resolucion);
            }
        }
        self.ajustes = ajustes;
        self.cuadros = (toma.duracion * ajustes.fps as f64).round() as u64;
        self.fondo = fondo;
        self.cine = toma.cine.clone();
        Ok(true)
    }

    pub fn cuadros(&self) -> u64 {
        self.cuadros
    }

    pub fn ajustes(&self) -> Ajustes {
        self.ajustes
    }

    /// Sin el fondo del proyecto: lo que no es figura queda transparente, para componer
    /// el render sobre otra cosa (video con alfa o PNG). Las figuras dibujan igual.
    pub fn transparente(&mut self, si: bool) {
        self.transparente = si;
    }

    /// Dibuja el cuadro `i` (desde 0). Los pixeles quedan en RGBA de 8 bits
    /// premultiplicado; con el fondo opaco del proyecto coincide con el directo y se
    /// puede mandar tal cual a ffmpeg. Con `transparente`, hay que pasarlo a directo.
    pub fn dibujar(&mut self, i: u64) -> &Pixmap {
        let t = i as f64 / self.ajustes.fps as f64;
        let [ancho, alto] = self.ajustes.resolucion.map(f64::from);
        let unidad = alto / ALTO_REFERENCIA;
        if self.transparente {
            self.pixmap.fill(tiny_skia::Color::TRANSPARENT);
        } else {
            self.pixmap.fill(self.fondo.a_skia());
        }

        // Las figuras van antes que nada: las dunas necesitan su silueta para la sombra.
        for capa in self.capas.iter_mut().filter(|c| c.volumen.is_some()) {
            dibujar_volumen(capa, t, [ancho, alto], unidad);
        }
        for n in 0..self.capas.len() {
            let capa = &self.capas[n];
            if let Some(v) = &capa.volumen {
                self.pixmap.draw_pixmap(
                    0,
                    0,
                    v.capa.as_ref(),
                    &PixmapPaint::default(),
                    Transform::identity(),
                    None,
                );
                continue;
            }
            if let Some((d, figura)) = &capa.dunas {
                let p = &capa.parametros;
                let vista = dunas::Vista {
                    x: capa.valor(Parametro::X, p.x, t),
                    y: capa.valor(Parametro::Y, p.y, t).max(0.05),
                    foco: capa.valor(Parametro::Escala, p.escala, t).max(0.05),
                    t,
                };
                let figura = figura
                    .and_then(|i| self.capas[i].volumen.as_ref())
                    .map(|v| v.capa.data());
                let tam = self.ajustes.resolucion.map(|v| v as usize);
                dunas::dibujar(d, &vista, figura, tam, self.pixmap.data_mut());
                continue;
            }
            let capa = &mut self.capas[n];
            if let Some(h) = &capa.humo {
                let p = &capa.parametros;
                let vista = humo::Vista {
                    origen: [
                        ancho / 2.0 + capa.valor(Parametro::X, p.x, t) * ancho,
                        alto / 2.0 + capa.valor(Parametro::Y, p.y, t) * alto,
                    ],
                    altura: capa.valor(Parametro::Escala, p.escala, t).max(1e-3) * ancho.min(alto),
                    color: capa.color(t),
                    sombra: Rgba::desde_hex(&h.sombra).expect("color validado"),
                };
                let tam = self.ajustes.resolucion.map(|v| v as usize);
                humo::dibujar(h, &vista, t, tam, self.pixmap.data_mut());
                continue;
            }
            // En morph, `forma` elige la transición y cuánto de ella: 1.25 es un cuarto
            // del camino de la forma 1 a la 2. En un entero se usa la transición que sale
            // de esa forma; la que llega a ella da lo mismo (salen alineadas en cadena).
            let (j, u) = if capa.morph {
                let ultima = capa.transiciones.len();
                let forma = capa
                    .valor(Parametro::Forma, capa.parametros.forma, t)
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
            let p = &capa.parametros;
            let terminos = capa.valor(Parametro::Terminos, p.terminos as f64, t);
            let avance = capa.valor(Parametro::Avance, p.avance, t).clamp(0.0, 1.0);
            let grosor = capa.valor(Parametro::Grosor, p.grosor, t).max(0.0) * unidad;
            let escala = capa.valor(Parametro::Escala, p.escala, t).max(0.0) * ancho.min(alto) / capa.lado;
            let relleno = capa.valor(Parametro::Relleno, p.relleno, t).clamp(0.0, 1.0);
            let secuencial = p.orden == Orden::Secuencial;
            let (centro, color_epiciclos, con_epiciclos) = (capa.centro, capa.color_epiciclos, p.epiciclos);
            let base = capa.color(t);
            let destino = [
                ancho / 2.0 + capa.valor(Parametro::X, p.x, t) * ancho,
                alto / 2.0 + capa.valor(Parametro::Y, p.y, t) * alto,
            ];
            // En grados y a favor de las manecillas: con y hacia abajo, es el giro positivo.
            let (sen, cos) = libm::sincos(capa.valor(Parametro::Rotacion, p.rotacion, t).to_radians());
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
                        self.pixmap
                            .fill_path(&path, &pintura(c), FillRule::EvenOdd, Transform::identity(), None);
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
                    c.espectro.cadena(k, avance, &mut self.cadena);
                    let punta = *self.cadena.last().unwrap();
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
                        trazar(&mut self.pixmap, pb, color, grosor);
                    }
                    if !activo {
                        continue;
                    }

                    if con_epiciclos && k > 1 {
                        let mut circulos = PathBuilder::new();
                        let mut brazos = PathBuilder::new();
                        let (x, y) = a_pixel(self.cadena[0]);
                        brazos.move_to(x, y);
                        for j in 1..k {
                            let r = c.espectro.radio(j) * escala;
                            let (cx, cy) = a_pixel(self.cadena[j - 1]);
                            if r >= RADIO_MINIMO_PX {
                                circulos.push_circle(cx, cy, r as f32);
                            }
                            let (x, y) = a_pixel(self.cadena[j]);
                            brazos.line_to(x, y);
                        }
                        trazar(&mut self.pixmap, circulos, color_epiciclos, unidad);
                        trazar(&mut self.pixmap, brazos, color_epiciclos, unidad);
                    }

                    // Punto en la punta que dibuja.
                    let (x, y) = a_pixel(punta);
                    let radio_punta = (grosor * 0.6 + 1.5 * unidad) as f32;
                    if let Some(circulo) = PathBuilder::from_circle(x, y, radio_punta) {
                        self.pixmap.fill_path(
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
        if let Some(c) = self.cine.as_ref().filter(|_| !self.transparente) {
            let tam = self.ajustes.resolucion.map(|v| v as usize);
            cine::aplicar(c, i, tam, self.pixmap.data_mut());
        }
        &self.pixmap
    }
}

fn humo_de(capa: &Capa, proyecto: &Proyecto) -> Option<ParametrosHumo> {
    capa.humo.clone().map(|h| ParametrosHumo {
        semilla: h.semilla ^ proyecto.semilla as u32,
        ..h
    })
}

fn dunas_de(capa: &Capa, toma: &Toma, proyecto: &Proyecto) -> Option<(ParametrosDunas, Option<usize>)> {
    let mut d = capa.dunas.clone()?;
    d.semilla ^= proyecto.semilla as u32;
    let figura = d
        .figura
        .as_ref()
        .and_then(|f| toma.capas.iter().position(|c| c.id == *f));
    Some((d, figura))
}

/// Dibuja una capa `volumen` en su propio pixmap.
fn dibujar_volumen(capa: &mut CapaPreparada, t: f64, [ancho, alto]: [f64; 2], unidad: f64) {
    let p = &capa.parametros;
    let base = capa.color(t);
    let escala = capa.valor(Parametro::Escala, p.escala, t).max(0.0) * ancho.min(alto) / capa.lado;
    let centro = [
        ancho / 2.0 + capa.valor(Parametro::X, p.x, t) * ancho,
        alto / 2.0 + capa.valor(Parametro::Y, p.y, t) * alto,
    ];
    let colores_originales = p.colores_originales;
    let pv = &capa.volumen.as_ref().unwrap().parametros;
    let (bandas, brillo, borde, contorno) = (pv.bandas, pv.brillo, pv.borde, pv.contorno);
    let (acabado, pinceladas) = (pv.acabado, pv.pinceladas);
    let vista = Vista {
        giro: capa.valor(Parametro::Giro, pv.giro, t),
        inclinacion: capa.valor(Parametro::Inclinacion, pv.inclinacion, t),
        escala,
        centro,
    };
    let luz = [
        capa.valor(Parametro::LuzAzimut, pv.luz_azimut, t),
        capa.valor(Parametro::LuzAltura, pv.luz_altura, t),
    ];
    let v = capa.volumen.as_deref_mut().unwrap();
    v.mostrar(&capa.pistas, t);
    for (pose, id) in v.poses.iter_mut().zip(&v.ids) {
        *pose = [0.0; 5];
        for p in capa.pistas.iter().filter(|p| p.pieza.as_deref() == Some(id.as_str())) {
            let k = match p.parametro {
                Parametro::Giro => 0,
                Parametro::Inclinacion => 1,
                Parametro::Rotacion => 2,
                Parametro::MueveX => 3,
                Parametro::MueveY => 4,
                _ => continue,
            };
            pose[k] = p.valor(t);
        }
    }
    let VolumenPreparado {
        muneco,
        ids,
        parametros,
        ..
    } = &mut *v;
    for (pieza, id) in muneco.piezas.iter_mut().zip(ids.iter()) {
        let valor = |q: Parametro, fijo: f64| {
            let mut suyas = capa.pistas.iter().filter(|p| p.parametro == q);
            suyas
                .find(|p| p.pieza.as_deref() == Some(id.as_str()))
                .map_or(fijo, |p| p.valor(t))
        };
        let onda = parametros.piezas.iter().find(|q| q.id == *id).and_then(|q| q.onda);
        pieza.tela = onda.map(|onda| Tela {
            onda,
            fuerza: valor(Parametro::Onda, 1.0),
            dobla: valor(Parametro::Dobla, 0.0),
            t,
        });
    }
    let estilo = Estilo {
        luz,
        bandas,
        brillo,
        borde,
        contorno: contorno * unidad,
        color: if colores_originales { None } else { Some(base) },
        sombra: v.sombra,
        tinta: v.tinta,
        acabado,
        pinceladas,
        color_luz: v.color_luz,
    };
    v.lienzo
        .dibujar(&v.muneco, &vista, &v.poses, &estilo, v.capa.data_mut());
}

fn validar_ajustes(ajustes: Ajustes) -> Result<()> {
    validar_resolucion(ajustes.resolucion)?;
    if !(1..=240).contains(&ajustes.fps) {
        return Err(error!("fps = {} fuera de 1 a 240", ajustes.fps));
    }
    Ok(())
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
    use crate::pistas::{Curva, Keyframe, Valor};
    use crate::proyecto::Asset;

    fn proyecto() -> (Proyecto, BTreeMap<String, Vec<u8>>) {
        let svg = include_bytes!("../../../muestras/trebol.svg").to_vec();
        let asset = Asset {
            id: "trebol".into(),
            ruta: "trebol.svg".into(),
            capa: None,
            hash: crate::sha256(&svg),
        };
        let pistas = vec![Pista {
            parametro: Parametro::Avance,
            pieza: None,
            keyframes: vec![
                Keyframe {
                    t: 0.0,
                    valor: 0.0.into(),
                    curva: Curva::Lineal,
                },
                Keyframe {
                    t: 1.0,
                    valor: 1.0.into(),
                    curva: Curva::Lineal,
                },
            ],
        }];
        let parametros = ParametrosFourier {
            muestras: 256,
            terminos: 256,
            ..Default::default()
        };
        let p = Proyecto::nuevo(asset, 1.0, parametros, None, pistas);
        (p, BTreeMap::from([("trebol".to_string(), svg)]))
    }

    fn hashes(ajustes: Ajustes) -> Vec<String> {
        let (p, assets) = proyecto();
        let mut r = Renderizador::preparar(&p, "toma-1", &assets, ajustes).unwrap();
        (0..r.cuadros()).map(|i| crate::sha256(r.dibujar(i).data())).collect()
    }

    /// RNF-01: dos renders del mismo proyecto dan cuadros idénticos.
    #[test]
    fn dos_renders_dan_los_mismos_cuadros() {
        let ajustes = Ajustes {
            resolucion: [320, 180],
            fps: 12,
        };
        let a = hashes(ajustes);
        assert_eq!(a.len(), 12);
        assert_eq!(a, hashes(ajustes));
        // Y el dibujo sí avanza: no hay dos cuadros seguidos iguales.
        assert!(a.windows(2).all(|par| par[0] != par[1]));
    }

    /// El orden en que se piden los cuadros no cambia el resultado (lotes, saltos en la vista previa).
    #[test]
    fn cada_cuadro_no_depende_de_los_anteriores() {
        let ajustes = Ajustes {
            resolucion: [320, 180],
            fps: 12,
        };
        let (p, assets) = proyecto();
        let mut r = Renderizador::preparar(&p, "toma-1", &assets, ajustes).unwrap();
        let en_orden = hashes(ajustes);
        for i in [7, 2, 11, 0] {
            assert_eq!(crate::sha256(r.dibujar(i).data()), en_orden[i as usize]);
        }
    }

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

    #[test]
    fn rechaza_resolucion_impar_y_toma_inexistente() {
        let (p, assets) = proyecto();
        assert!(
            Renderizador::preparar(
                &p,
                "toma-1",
                &assets,
                Ajustes {
                    resolucion: [321, 180],
                    fps: 12
                }
            )
            .is_err()
        );
        assert!(
            Renderizador::preparar(
                &p,
                "otra",
                &assets,
                Ajustes {
                    resolucion: [320, 180],
                    fps: 12
                }
            )
            .is_err()
        );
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

    /// `retocar` da los mismos cuadros que preparar de nuevo, y se niega si cambió la geometría.
    #[test]
    fn retocar_igual_que_preparar() {
        let (p, assets) = proyecto();
        let mut r = Renderizador::preparar(&p, "toma-1", &assets, AJUSTES).unwrap();
        r.dibujar(1);

        let mut q = p.clone();
        let capa = &mut q.escenas[0].tomas[0].capas[0];
        capa.parametros.color = "#ff8800".into();
        capa.parametros.rotacion = 30.0;
        capa.parametros.relleno = 0.5;
        capa.pistas[0].keyframes[1].t = 0.5;
        q.escenas[0].tomas[0].duracion = 2.0;
        q.fondo = "#203040".into();
        let otros = Ajustes {
            resolucion: [160, 90],
            fps: 6,
        };
        assert!(r.retocar(&q, "toma-1", otros).unwrap());
        let mut nuevo = Renderizador::preparar(&q, "toma-1", &assets, otros).unwrap();
        assert_eq!(r.cuadros(), 12);
        for i in [0, 2, 5, 11] {
            assert_eq!(r.dibujar(i).data(), nuevo.dibujar(i).data(), "cuadro {i}");
        }

        let mut geometria = q.clone();
        geometria.escenas[0].tomas[0].capas[0].parametros.muestras = 128;
        geometria.escenas[0].tomas[0].capas[0].parametros.terminos = 128;
        assert!(!r.retocar(&geometria, "toma-1", otros).unwrap());
        // No tocó nada: sigue dibujando lo de `q`.
        assert_eq!(r.dibujar(5).data(), nuevo.dibujar(5).data());

        let mut invalido = q.clone();
        invalido.escenas[0].tomas[0].capas[0].parametros.color = "naranja".into();
        assert!(r.retocar(&invalido, "toma-1", otros).is_err());
    }
}
