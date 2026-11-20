//! Dibujo de cuadros con tiny-skia, en CPU.
//!
//! Es el único código que pinta: el CLI lo usa para el render final y el editor lo
//! usará compilado a WASM para la vista previa, así que solo cambia la resolución
//! (RNF-03). Cada cuadro depende solo de su número, no de los anteriores: se puede
//! renderizar en cualquier orden o repartir en lotes, y la memoria no crece con la
//! duración (RNF-10).

use crate::color::Rgba;
use crate::contorno::{self, Figura, Punto};
use crate::fourier::Espectro;
use crate::pistas::{Parametro, Pista};
use crate::proyecto::{Capa, Orden, ParametrosFourier, Proyecto, validar_resolucion};
use crate::raster::{Formato, Imagen};
use crate::{Result, error, vectorizar};
use std::collections::BTreeMap;
use tiny_skia::{FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform};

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
}

impl ContornoPreparado {
    fn forma(&mut self, k: usize) -> &[Punto] {
        if self.forma.as_ref().is_none_or(|(k_guardado, _)| *k_guardado != k) {
            self.forma = Some((k, self.espectro.reconstruir(k)));
        }
        &self.forma.as_ref().unwrap().1
    }
}

struct FiguraPreparada {
    contornos: Vec<ContornoPreparado>,
    color: Rgba,
}

struct CapaPreparada {
    parametros: ParametrosFourier,
    pistas: Vec<Pista>,
    figuras: Vec<FiguraPreparada>,
    /// Centro y lado mayor de la caja de la figura, en coordenadas de la fuente.
    centro: Punto,
    lado: f64,
    color_epiciclos: Rgba,
}

impl CapaPreparada {
    fn valor(&self, parametro: Parametro, fijo: f64, t: f64) -> f64 {
        self.pistas
            .iter()
            .find(|p| p.parametro == parametro)
            .map_or(fijo, |p| p.valor(t))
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
fn muestras_por_contorno(figuras: &[Figura], maximo: usize) -> Vec<usize> {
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

pub struct Renderizador {
    ajustes: Ajustes,
    cuadros: u64,
    fondo: Rgba,
    capas: Vec<CapaPreparada>,
    pixmap: Pixmap,
    cadena: Vec<Punto>,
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
        validar_resolucion(ajustes.resolucion)?;
        if !(1..=240).contains(&ajustes.fps) {
            return Err(error!("fps = {} fuera de 1 a 240", ajustes.fps));
        }
        let toma = proyecto.toma(toma_id)?;
        let mut capas = Vec::new();
        for capa in &toma.capas {
            let datos = assets
                .get(&capa.fuente)
                .ok_or_else(|| error!("falta el contenido del asset {}", capa.fuente))?;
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
            let largo_total: f64 = largos.iter().sum();
            let total_contornos = largos.len();
            let color = Rgba::desde_hex(&capa.parametros.color)?;
            let mut muestras = muestras.iter();
            let mut recorrido = 0.0;
            let mut indice = 0;
            let figuras = figuras
                .iter()
                .map(|f| FiguraPreparada {
                    color: match f.color {
                        Some(c) if capa.parametros.colores_originales => c,
                        _ => color,
                    },
                    contornos: f
                        .contornos
                        .iter()
                        .map(|c| {
                            let inicio = recorrido / largo_total;
                            recorrido += largos[indice];
                            indice += 1;
                            // El último termina justo en 1: la suma de flotantes podría quedarse corta.
                            let fin = if indice == total_contornos {
                                1.0
                            } else {
                                recorrido / largo_total
                            };
                            ContornoPreparado {
                                espectro: Espectro::analizar(muestras.next().unwrap()),
                                cerrado: c.cerrado,
                                inicio,
                                fin,
                                forma: None,
                            }
                        })
                        .collect(),
                })
                .collect();
            capas.push(CapaPreparada {
                parametros: capa.parametros.clone(),
                pistas: capa.pistas.clone(),
                figuras,
                centro: [(x0 + x1) / 2.0, (y0 + y1) / 2.0],
                lado,
                color_epiciclos: Rgba::desde_hex(&capa.parametros.color_epiciclos)?,
            });
        }
        let [ancho, alto] = ajustes.resolucion;
        Ok(Renderizador {
            ajustes,
            cuadros: (toma.duracion * ajustes.fps as f64).round() as u64,
            fondo: Rgba::desde_hex(&proyecto.fondo)?,
            capas,
            pixmap: Pixmap::new(ancho, alto).expect("resolución validada"),
            cadena: Vec::new(),
        })
    }

    pub fn cuadros(&self) -> u64 {
        self.cuadros
    }

    pub fn ajustes(&self) -> Ajustes {
        self.ajustes
    }

    /// Dibuja el cuadro `i` (desde 0). Los pixeles quedan en RGBA de 8 bits; como el
    /// fondo es opaco, premultiplicado y directo coinciden y se pueden mandar tal cual
    /// a ffmpeg.
    pub fn dibujar(&mut self, i: u64) -> &Pixmap {
        let t = i as f64 / self.ajustes.fps as f64;
        let [ancho, alto] = self.ajustes.resolucion.map(f64::from);
        let unidad = alto / ALTO_REFERENCIA;
        self.pixmap.fill(self.fondo.a_skia());

        for capa in &mut self.capas {
            let p = &capa.parametros;
            let terminos = capa.valor(Parametro::Terminos, p.terminos as f64, t);
            let avance = capa.valor(Parametro::Avance, p.avance, t).clamp(0.0, 1.0);
            let grosor = capa.valor(Parametro::Grosor, p.grosor, t).max(0.0) * unidad;
            let escala = capa.valor(Parametro::Escala, p.escala, t).max(0.0) * ancho.min(alto) / capa.lado;
            let relleno = capa.valor(Parametro::Relleno, p.relleno, t).clamp(0.0, 1.0);
            let secuencial = p.orden == Orden::Secuencial;
            let (centro, color_epiciclos, con_epiciclos) = (capa.centro, capa.color_epiciclos, p.epiciclos);
            let a_pixel = |q: Punto| -> (f32, f32) {
                (
                    (ancho / 2.0 + escala * (q[0] - centro[0])) as f32,
                    (alto / 2.0 + escala * (q[1] - centro[1])) as f32,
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

            for figura in &mut capa.figuras {
                let color = figura.color;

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
                        let mut c = color;
                        c.0[3] = (c.0[3] as f64 * relleno).round() as u8;
                        self.pixmap
                            .fill_path(&path, &pintura(c), FillRule::EvenOdd, Transform::identity(), None);
                    }
                }

                for c in &mut figura.contornos {
                    let fraccion = propio(c);
                    if secuencial && fraccion <= 0.0 {
                        continue;
                    }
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
        &self.pixmap
    }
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
    use crate::pistas::{Curva, Keyframe};
    use crate::proyecto::Asset;

    fn proyecto() -> (Proyecto, BTreeMap<String, Vec<u8>>) {
        let svg = include_bytes!("../../../muestras/trebol.svg").to_vec();
        let asset = Asset {
            id: "trebol".into(),
            ruta: "trebol.svg".into(),
            hash: crate::sha256(&svg),
        };
        let pistas = vec![Pista {
            parametro: Parametro::Avance,
            keyframes: vec![
                Keyframe {
                    t: 0.0,
                    valor: 0.0,
                    curva: Curva::Lineal,
                },
                Keyframe {
                    t: 1.0,
                    valor: 1.0,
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
}
