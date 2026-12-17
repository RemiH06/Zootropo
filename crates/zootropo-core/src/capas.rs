//! Las capas de una toma: sus campos en el proyecto y lo que cada tipo sabe hacer.
//!
//! Cada tipo valida sus parámetros y, ya preparado, cumple `Preparada`; `preparar` es el
//! único lugar que elige por tipo. Agregar una capa es su módulo, su variante de
//! `TipoCapa`, su campo en `Capa`, su validación y su brazo en `preparar`.
//!
//! La única dependencia entre capas es la de las dunas con la silueta de un muñeco: se
//! resuelve dibujando primero los muñecos (`Preparada::adelantar`).

pub mod dunas;
pub mod humo;

use crate::color::Rgba;
use crate::pistas::{Parametro, Pista};
use crate::proyecto::{ParametrosFourier, ParametrosVolumen, Toma};
use crate::render::CapaPreparada;
use crate::vectorizar::ParametrosVectorizacion;
use crate::{Result, error};
use dunas::{Dunas, ParametrosDunas};
use humo::{Humo, ParametrosHumo};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use tiny_skia::Pixmap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TipoCapa {
    /// Contornos de un asset dibujados con epiciclos.
    Fourier,
    /// Igual, pero la forma se transforma de `fuente` a cada asset de `destinos`, en
    /// orden, según el parámetro `forma`.
    Morph,
    /// La silueta de un asset PNG o JPG inflada como pieza con volumen y dibujada en
    /// 3D (v2). De `parametros` usa `escala`, `x`, `y`, `color` y
    /// `colores_originales`; lo demás va en `volumen`.
    Volumen,
    /// Una columna de humo o vapor dibujada por fórmula. De `parametros` usa `x` e `y`
    /// (de dónde sale), `escala` (cuánto sube, en fracción del lado menor del cuadro) y
    /// `color` (el de la luz; su alfa, la opacidad); lo demás va en `humo`.
    Humo,
    /// Un desierto con su cielo, dibujado por fórmula (ver `ParametrosDunas`).
    Dunas,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Capa {
    pub id: String,
    pub tipo: TipoCapa,
    /// Id del asset del que salen los contornos. Vacío (y se omite) en una capa
    /// `volumen`, que lleva un asset por pieza, y en una `humo`, que no usa ninguno.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub fuente: String,
    /// Solo en `morph`: assets a los que se transforma la fuente, en orden. Un asset
    /// puede repetirse (ir y volver).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub destinos: Vec<String>,
    /// En una capa `volumen` puede omitirse: toma los valores por omisión.
    #[serde(default)]
    pub parametros: ParametrosFourier,
    /// Cómo pasar un asset PNG o JPG a contornos. Obligatorio en esos assets y
    /// prohibido en una capa solo de SVG. En `morph` aplica a todos sus raster.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vectorizacion: Option<ParametrosVectorizacion>,
    /// Obligatorio en las capas `volumen` y prohibido en las demás.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volumen: Option<ParametrosVolumen>,
    /// Obligatorio en las capas `humo` y prohibido en las demás.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub humo: Option<ParametrosHumo>,
    /// Obligatorio en las capas `dunas` y prohibido en las demás.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dunas: Option<ParametrosDunas>,
    /// Lo que una pista anima reemplaza al valor fijo de `parametros`.
    pub pistas: Vec<Pista>,
}

/// Lo que una capa necesita saber de su toma para prepararse o retocarse.
pub(crate) struct Contexto<'a> {
    pub toma: &'a Toma,
    /// La del proyecto.
    pub semilla: u64,
    pub resolucion: [u32; 2],
}

/// El cuadro que se dibuja.
pub(crate) struct Cuadro<'a> {
    /// Segundo de la toma.
    pub t: f64,
    pub resolucion: [u32; 2],
    /// Pixeles de este render por pixel de referencia (1 a 1080p).
    pub unidad: f64,
    /// La silueta de la capa que pidió en `Preparada::figura`.
    pub figura: Option<&'a [u8]>,
}

impl Cuadro<'_> {
    pub fn lados(&self) -> [f64; 2] {
        self.resolucion.map(f64::from)
    }
}

/// Una capa lista para dibujar cualquier cuadro.
pub(crate) trait Preparada {
    /// Si puede tomar los valores de `capa` sin prepararse de nuevo. Lo que puede fallar
    /// se hace aquí y se guarda aparte, sin cambiar lo que se dibuja: se revisan todas
    /// las capas antes de retocar la primera.
    fn revisar(&mut self, capa: &Capa) -> Result<bool>;

    /// Toma los valores de `capa`, que ya pasó por `revisar`.
    fn retocar(&mut self, capa: &Capa, c: &Contexto) -> Result<()>;

    /// Lo que se dibuja aparte antes que cualquier capa, porque otra lo necesita.
    fn adelantar(&mut self, _cuadro: &Cuadro) {}

    /// Los pixeles (RGBA premultiplicado) que dejó `adelantar`.
    fn silueta(&self) -> Option<&[u8]> {
        None
    }

    /// Índice en la toma de la capa cuya silueta necesita.
    fn figura(&self) -> Option<usize> {
        None
    }

    fn dibujar(&mut self, cuadro: &Cuadro, lienzo: &mut Pixmap);
}

pub(crate) fn preparar(capa: &Capa, c: &Contexto, assets: &BTreeMap<String, Vec<u8>>) -> Result<Box<dyn Preparada>> {
    Ok(match capa.tipo {
        TipoCapa::Humo => Box::new(Humo::preparar(capa, c)?),
        TipoCapa::Dunas => Box::new(Dunas::preparar(capa, c)?),
        // Estas tres todavía viven en `render`.
        TipoCapa::Fourier | TipoCapa::Morph | TipoCapa::Volumen => Box::new(CapaPreparada::preparar(capa, c, assets)?),
    })
}

/// Lo que toda capa puede animar: sus parámetros fijos y las pistas que los reemplazan.
pub(crate) struct Comun {
    pub parametros: ParametrosFourier,
    /// `parametros.color` ya leído: el color cuando no hay pista de color.
    color: Rgba,
    pub pistas: Vec<Pista>,
}

impl Comun {
    pub fn de(capa: &Capa) -> Result<Comun> {
        Ok(Comun {
            color: Rgba::desde_hex(&capa.parametros.color)?,
            parametros: capa.parametros.clone(),
            pistas: capa.pistas.clone(),
        })
    }

    pub fn valor(&self, parametro: Parametro, fijo: f64, t: f64) -> f64 {
        self.pistas
            .iter()
            .find(|p| p.parametro == parametro && p.pieza.is_none())
            .map_or(fijo, |p| p.valor(t))
    }

    pub fn color(&self, t: f64) -> Rgba {
        self.pistas
            .iter()
            .find(|p| p.parametro == Parametro::Color && p.pieza.is_none())
            .map_or(self.color, |p| p.color(t))
    }
}

impl Capa {
    /// Una capa de Fourier sobre el asset `fuente`.
    pub fn fourier(
        id: &str,
        fuente: &str,
        parametros: ParametrosFourier,
        vectorizacion: Option<ParametrosVectorizacion>,
        pistas: Vec<Pista>,
    ) -> Capa {
        Capa {
            id: id.into(),
            tipo: TipoCapa::Fourier,
            fuente: fuente.into(),
            destinos: Vec::new(),
            parametros,
            vectorizacion,
            volumen: None,
            humo: None,
            dunas: None,
            pistas,
        }
    }

    /// El bloque de parámetros propio del tipo `tipo`: obligatorio en sus capas y
    /// prohibido en las demás.
    fn bloque<'a, T>(&self, nombre: &str, bloque: &'a Option<T>, tipo: TipoCapa) -> Result<Option<&'a T>> {
        match (bloque, self.tipo == tipo) {
            (None, true) => Err(error!(
                "capa {}: una capa {nombre} necesita el bloque «{nombre}»",
                self.id
            )),
            (Some(_), false) => Err(error!("capa {}: «{nombre}» solo aplica a capas {nombre}", self.id)),
            (bloque, _) => Ok(bloque.as_ref()),
        }
    }

    /// Revisa la capa dentro de su toma; `assets` son los ids que existen.
    pub(crate) fn validar(&self, toma: &Toma, assets: &HashSet<&str>) -> Result<()> {
        let volumen = self.tipo == TipoCapa::Volumen;
        // Las que se dibujan por fórmula no llevan asset y solo animan lo común.
        let formula = matches!(self.tipo, TipoCapa::Humo | TipoCapa::Dunas);
        if (volumen || formula) != self.fuente.is_empty() {
            return Err(error!(
                "capa {}: {}",
                self.id,
                match self.tipo {
                    TipoCapa::Volumen => "una capa volumen no lleva fuente: cada pieza tiene la suya",
                    TipoCapa::Humo | TipoCapa::Dunas => "una capa humo o dunas no lleva fuente",
                    _ => "falta la fuente",
                }
            ));
        }
        if let Some(h) = self.bloque("humo", &self.humo, TipoCapa::Humo)? {
            h.validar().map_err(|e| error!("capa {}: {e}", self.id))?;
        }
        if let Some(d) = self.bloque("dunas", &self.dunas, TipoCapa::Dunas)? {
            d.validar(toma).map_err(|e| error!("capa {}: {e}", self.id))?;
        }
        let piezas = self.volumen.iter().flat_map(|v| &v.piezas).map(|p| &p.fuente);
        for fuente in std::iter::once(&self.fuente)
            .filter(|f| !f.is_empty())
            .chain(&self.destinos)
            .chain(piezas)
        {
            if !assets.contains(fuente.as_str()) {
                return Err(error!("capa {}: no existe el asset «{fuente}»", self.id));
            }
        }
        self.parametros.validar().map_err(|e| error!("capa {}: {e}", self.id))?;
        let morph = self.tipo == TipoCapa::Morph;
        if morph && self.destinos.is_empty() {
            return Err(error!("capa {}: una capa morph necesita al menos un destino", self.id));
        }
        if !morph && !self.destinos.is_empty() {
            return Err(error!("capa {}: «destinos» solo aplica a capas morph", self.id));
        }
        if self.parametros.forma > self.destinos.len() as f64 {
            return Err(error!(
                "capa {}: forma = {} pasa del último destino ({})",
                self.id,
                self.parametros.forma,
                self.destinos.len()
            ));
        }
        if !morph && self.pistas.iter().any(|p| p.parametro == Parametro::Forma) {
            return Err(error!("capa {}: la pista de forma solo aplica a capas morph", self.id));
        }
        if let Some(v) = self.bloque("volumen", &self.volumen, TipoCapa::Volumen)? {
            v.validar().map_err(|e| error!("capa {}: {e}", self.id))?;
        }
        if (volumen || formula) && self.vectorizacion.is_some() {
            return Err(error!(
                "capa {}: una capa volumen, humo o dunas no se vectoriza",
                self.id
            ));
        }
        for p in &self.pistas {
            let visible = p.parametro == Parametro::Visible;
            let tela = matches!(p.parametro, Parametro::Onda | Parametro::Dobla);
            let mueve = matches!(p.parametro, Parametro::MueveX | Parametro::MueveY);
            let Some(id) = &p.pieza else {
                if visible || mueve || tela {
                    return Err(error!(
                        "capa {}: la pista de {:?} necesita en «pieza» lo que anima",
                        self.id, p.parametro
                    ));
                }
                continue;
            };
            let pieza = self.volumen.iter().flat_map(|v| &v.piezas).find(|q| &q.id == id);
            if visible {
                if !matches!(pieza, Some(q) if q.detalle) {
                    return Err(error!(
                        "capa {}: la pista visible anima «{id}», que no es un detalle",
                        self.id
                    ));
                }
                continue;
            }
            if tela && pieza.is_some_and(|q| q.onda.is_none() || q.detalle) {
                return Err(error!("capa {}: la pieza «{id}» no tiene «onda» que animar", self.id));
            }
            if (mueve || tela) && pieza.is_some() {
                continue;
            }
            if !matches!(pieza, Some(q) if !q.detalle) {
                return Err(error!(
                    "capa {}: la pista de {:?} anima la pieza «{id}», que no existe o es un detalle",
                    self.id, p.parametro
                ));
            }
            if !matches!(
                p.parametro,
                Parametro::Giro | Parametro::Inclinacion | Parametro::Rotacion
            ) {
                return Err(error!(
                    "capa {}: una pieza solo anima giro, inclinacion, rotacion, mueve_x o mueve_y, no {:?}",
                    self.id, p.parametro
                ));
            }
        }
        if let Some(p) = self.pistas.iter().filter(|p| p.pieza.is_none()).find(|p| {
            p.parametro.es_de_volumen() != volumen
                && !matches!(
                    p.parametro,
                    Parametro::X | Parametro::Y | Parametro::Escala | Parametro::Color
                )
        }) {
            let cual = if volumen { "una capa volumen" } else { "capas volumen" };
            return Err(error!(
                "capa {}: la pista {:?} no aplica a {cual}",
                self.id, p.parametro
            ));
        }
        if formula
            && let Some(p) = self.pistas.iter().find(|p| {
                !matches!(
                    p.parametro,
                    Parametro::X | Parametro::Y | Parametro::Escala | Parametro::Color
                )
            })
        {
            return Err(error!(
                "capa {}: la pista {:?} no aplica a una capa humo o dunas",
                self.id, p.parametro
            ));
        }
        if let Some(v) = &self.vectorizacion {
            v.validar()
                .map_err(|e| error!("capa {}: vectorizacion: {e}", self.id))?;
        }
        let mut animados = HashSet::new();
        for p in &self.pistas {
            p.validar().map_err(|e| error!("capa {}: {e}", self.id))?;
            if !animados.insert((p.parametro, p.pieza.clone())) {
                return Err(error!("capa {}: dos pistas para {:?}", self.id, p.parametro));
            }
        }
        Ok(())
    }
}
