//! Dibujo de cuadros con tiny-skia, en CPU.
//!
//! Es el único código que pinta: el CLI lo usa para el render final y el editor lo
//! usará compilado a WASM para la vista previa, así que solo cambia la resolución
//! (RNF-03). Cada cuadro depende solo de su número, no de los anteriores: se puede
//! renderizar en cualquier orden o repartir en lotes, y la memoria no crece con la
//! duración (RNF-10).

use crate::capas::{self, Capa, Comun, Contexto, Cuadro, Preparada, TipoCapa};
use crate::cine::{self, ParametrosCine};
use crate::color::Rgba;
use crate::pistas::{Parametro, Pista};
use crate::proyecto::{ParametrosVolumen, Perfil, PiezaVolumen, Proyecto, validar_resolucion};
use crate::raster::{Formato, Imagen};
use crate::volumen::{Base, Detalle, EntradaPieza, Estilo, Lienzo, Muneco, Pose, Tela, Vista};
use crate::{Result, error};
use std::collections::BTreeMap;
use std::rc::Rc;
use tiny_skia::{Pixmap, PixmapPaint, Transform};

/// Alto de referencia: los grosores del proyecto están en pixeles a esta altura.
const ALTO_REFERENCIA: f64 = 1080.0;

/// Resolución y cuadros por segundo del render, que pueden diferir del proyecto
/// (vista previa a menor tamaño, prueba rápida).
#[derive(Debug, Clone, Copy)]
pub struct Ajustes {
    pub resolucion: [u32; 2],
    pub fps: u32,
}

/// Lo que se hornea al armar el muñeco: las piezas y el grosor global. Si no cambia,
/// `Renderizador::retocar` reusa la preparación.
#[derive(Debug, Clone, PartialEq)]
struct Geometria {
    piezas: Vec<PiezaVolumen>,
    grosor: f64,
}

impl Geometria {
    fn de(p: &ParametrosVolumen) -> Geometria {
        Geometria {
            piezas: p.piezas.clone(),
            grosor: p.grosor,
        }
    }
}

/// Una capa `volumen` lista para dibujar.
pub(crate) struct CapaVolumen {
    geometria: Geometria,
    comun: Comun,
    /// Lado mayor de la caja del muñeco.
    lado: f64,
    volumen: VolumenPreparado,
    /// Lo que `revisar` armó y `retocar` pone en su lugar.
    rearmado: Option<(Geometria, (Vec<String>, Muneco))>,
}

/// Imágenes ya preparadas, por asset y si cuentan completas.
type Bases = BTreeMap<(String, bool), Rc<Base>>;

fn clave(q: &PiezaVolumen) -> (String, bool) {
    (q.fuente.clone(), q.completa)
}

/// El muñeco (se arma al preparar) y los búferes del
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
        contenido: impl Fn(&str) -> Result<&'a [u8]>,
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

/// El bloque `volumen` de la capa.
fn bloque(capa: &Capa) -> Result<&ParametrosVolumen> {
    capa.volumen
        .as_ref()
        .ok_or_else(|| error!("capa {}: falta el bloque volumen", capa.id))
}

impl CapaVolumen {
    pub fn preparar(capa: &Capa, c: &Contexto, assets: &BTreeMap<String, Vec<u8>>) -> Result<Self> {
        let p = bloque(capa)?;
        let volumen = VolumenPreparado::nuevo(p, |id| capas::contenido(assets, id), c.resolucion)
            .map_err(|e| error!("capa {}: {e}", capa.id))?;
        let mut preparada = CapaVolumen {
            geometria: Geometria::de(p),
            comun: Comun::de(capa)?,
            lado: volumen.muneco.lado,
            volumen,
            rearmado: None,
        };
        preparada.retocar(capa, c)?;
        Ok(preparada)
    }
}

impl Preparada for CapaVolumen {
    /// Con las mismas imágenes, rearma el muñeco con las mallas que ya tiene.
    fn revisar(&mut self, capa: &Capa) -> Result<bool> {
        self.rearmado = None;
        if capa.tipo != TipoCapa::Volumen {
            return Ok(false);
        }
        let nuevo = bloque(capa)?;
        let geometria = Geometria::de(nuevo);
        if geometria == self.geometria {
            return Ok(true);
        }
        let bases = &self.volumen.bases;
        if !nuevo.piezas.iter().all(|q| bases.contains_key(&clave(q))) {
            return Ok(false);
        }
        let armado = armar(nuevo, bases).map_err(|e| error!("capa {}: {e}", capa.id))?;
        self.rearmado = Some((geometria, armado));
        Ok(true)
    }

    /// Toma lo que solo se usa al dibujar de `capa`, y el muñeco rearmado si lo hay.
    fn retocar(&mut self, capa: &Capa, c: &Contexto) -> Result<()> {
        let p = bloque(capa)?;
        let v = &mut self.volumen;
        if let Some((geometria, (ids, muneco))) = self.rearmado.take() {
            self.lado = muneco.lado;
            self.geometria = geometria;
            v.poses = vec![[0.0; 5]; ids.len()];
            v.ids = ids;
            v.muneco = muneco;
            v.detalles = detalles_quietos(p);
        }
        self.comun = Comun::de(capa)?;
        v.sombra = Rgba::desde_hex(&p.sombra)?;
        v.tinta = Rgba::desde_hex(&p.tinta)?;
        v.color_luz = p.color_luz.as_deref().map(Rgba::desde_hex).transpose()?;
        v.parametros = p.clone();
        if [v.capa.width(), v.capa.height()] != c.resolucion {
            v.redimensionar(c.resolucion);
        }
        Ok(())
    }

    fn adelantar(&mut self, cuadro: &Cuadro) {
        dibujar_volumen(self, cuadro);
    }

    fn silueta(&self) -> Option<&[u8]> {
        Some(self.volumen.capa.data())
    }

    fn dibujar(&mut self, _cuadro: &Cuadro, lienzo: &mut Pixmap) {
        lienzo.draw_pixmap(
            0,
            0,
            self.volumen.capa.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }
}

pub struct Renderizador {
    ajustes: Ajustes,
    cuadros: u64,
    fondo: Rgba,
    transparente: bool,
    capas: Vec<Box<dyn Preparada>>,
    pixmap: Pixmap,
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
        let contexto = Contexto {
            toma,
            semilla: proyecto.semilla,
            resolucion: ajustes.resolucion,
        };
        let capas = toma
            .capas
            .iter()
            .map(|capa| capas::preparar(capa, &contexto, assets))
            .collect::<Result<_>>()?;
        let [ancho, alto] = ajustes.resolucion;
        Ok(Renderizador {
            ajustes,
            cuadros: (toma.duracion * ajustes.fps as f64).round() as u64,
            fondo: Rgba::desde_hex(&proyecto.fondo)?,
            transparente: false,
            capas,
            pixmap: Pixmap::new(ancho, alto).expect("resolución validada"),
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
        // Todas se revisan antes de tocar la primera: si una falla (un punto de altura fuera
        // de su pieza), el renderizador sigue como estaba.
        for (capa, preparada) in toma.capas.iter().zip(&mut self.capas) {
            if !preparada.revisar(capa)? {
                return Ok(false);
            }
        }
        let fondo = Rgba::desde_hex(&proyecto.fondo)?;
        let contexto = Contexto {
            toma,
            semilla: proyecto.semilla,
            resolucion: ajustes.resolucion,
        };
        for (capa, preparada) in toma.capas.iter().zip(&mut self.capas) {
            preparada.retocar(capa, &contexto)?;
        }
        if ajustes.resolucion != self.ajustes.resolucion {
            let [ancho, alto] = ajustes.resolucion;
            self.pixmap = Pixmap::new(ancho, alto).expect("resolución validada");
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
        let unidad = self.ajustes.resolucion[1] as f64 / ALTO_REFERENCIA;
        if self.transparente {
            self.pixmap.fill(tiny_skia::Color::TRANSPARENT);
        } else {
            self.pixmap.fill(self.fondo.a_skia());
        }

        let cuadro = Cuadro {
            t,
            resolucion: self.ajustes.resolucion,
            unidad,
            figura: None,
        };
        // Lo que otra capa necesita va antes que nada: la silueta que da sombra.
        for capa in &mut self.capas {
            capa.adelantar(&cuadro);
        }
        for n in 0..self.capas.len() {
            if let Some(i) = self.capas[n].figura() {
                let [capa, otra] = self.capas.get_disjoint_mut([n, i]).expect("una capa y otra");
                let cuadro = Cuadro {
                    figura: otra.silueta(),
                    ..cuadro
                };
                capa.dibujar(&cuadro, &mut self.pixmap);
            } else {
                self.capas[n].dibujar(&cuadro, &mut self.pixmap);
            }
        }
        if let Some(c) = self.cine.as_ref().filter(|_| !self.transparente) {
            let tam = self.ajustes.resolucion.map(|v| v as usize);
            cine::aplicar(c, i, tam, self.pixmap.data_mut());
        }
        &self.pixmap
    }
}

/// Dibuja una capa `volumen` en su propio pixmap.
fn dibujar_volumen(capa: &mut CapaVolumen, cuadro: &Cuadro) {
    let (t, unidad) = (cuadro.t, cuadro.unidad);
    let [ancho, alto] = cuadro.lados();
    let p = &capa.comun.parametros;
    let base = capa.comun.color(t);
    let escala = capa.comun.valor(Parametro::Escala, p.escala, t).max(0.0) * ancho.min(alto) / capa.lado;
    let centro = [
        ancho / 2.0 + capa.comun.valor(Parametro::X, p.x, t) * ancho,
        alto / 2.0 + capa.comun.valor(Parametro::Y, p.y, t) * alto,
    ];
    let colores_originales = p.colores_originales;
    let pv = &capa.volumen.parametros;
    let (bandas, brillo, borde, contorno) = (pv.bandas, pv.brillo, pv.borde, pv.contorno);
    let (acabado, pinceladas) = (pv.acabado, pv.pinceladas);
    let vista = Vista {
        giro: capa.comun.valor(Parametro::Giro, pv.giro, t),
        inclinacion: capa.comun.valor(Parametro::Inclinacion, pv.inclinacion, t),
        escala,
        centro,
    };
    let luz = [
        capa.comun.valor(Parametro::LuzAzimut, pv.luz_azimut, t),
        capa.comun.valor(Parametro::LuzAltura, pv.luz_altura, t),
    ];
    let v = &mut capa.volumen;
    v.mostrar(&capa.comun.pistas, t);
    for (pose, id) in v.poses.iter_mut().zip(&v.ids) {
        *pose = [0.0; 5];
        for p in capa
            .comun
            .pistas
            .iter()
            .filter(|p| p.pieza.as_deref() == Some(id.as_str()))
        {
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
            let mut suyas = capa.comun.pistas.iter().filter(|p| p.parametro == q);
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
        let mut p = Proyecto::nuevo(asset, 1.0, Default::default(), None, pistas);
        let parametros = &mut p.escenas[0].tomas[0].capas[0].parametros;
        (parametros.muestras, parametros.terminos) = (256, 256);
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
