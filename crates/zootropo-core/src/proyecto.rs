//! Formato de proyecto: JSON legible y versionable con git.
//!
//! El orden de las llaves es el de los structs, y serde_json escribe cada `f64` con
//! la representación más corta que se lee de vuelta igual, así que guardar, abrir y
//! volver a guardar da el mismo archivo byte a byte (RF-11).

use crate::capas::Capa;
use crate::capas::trazo::ParametrosFourier;
use crate::cine::ParametrosCine;
use crate::color::Rgba;
use crate::ora;
use crate::pistas::Pista;
use crate::vectorizar::ParametrosVectorizacion;
use crate::{Result, error};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

/// Versión del formato que escribe esta versión de Zootropo. Un archivo con versión
/// menor se migra al abrir; uno con versión mayor se rechaza (RNF-08).
///
/// - 1: iteración 1 (SVG con epiciclos).
/// - 2: vectorización de PNG y JPG, orden de trazos, relleno y colores de la fuente.
///   Un archivo de la 1 se lee igual: los campos nuevos toman su valor por omisión,
///   que dibuja lo mismo que antes.
/// - 3: capas `morph` (`destinos` y el parámetro `forma`). Las capas de antes no
///   cambian: los dos campos se omiten cuando no se usan.
/// - 4: curvas `ease-in`, `ease-out`, `ease-in-out` y `bezier` en los keyframes;
///   parámetros `x`, `y` y `rotacion` (se omiten en 0) y pista de `color`. Un
///   archivo de antes solo cambia su número de versión.
/// - 5: capas `volumen` (v2): un muñeco de piezas, cada una la silueta de un PNG o
///   JPG inflada, girado en 3D, con el bloque `volumen` y los parámetros `giro`,
///   `inclinacion`, `luz_azimut` y `luz_altura`. Las capas de antes no cambian.
/// - 6: capas `humo`, la pista `visible` de los detalles de un muñeco y su `color_luz`.
///   Las capas de antes no cambian.
/// - 7: pistas `mueve_x` y `mueve_y` de las piezas y detalles de un muñeco, y el
///   `recorte` de un detalle. Las capas de antes no cambian.
/// - 8: capas `dunas`, el acabado `cine` de una toma y la `onda` de una pieza. Lo de antes no cambia.
/// - 9: la `capa` de un asset, que lee el PNG de adentro de un `.ora`. Sin ella, el
///   asset es el archivo completo, como antes.
/// - 10: la `piel` de una pieza de un muñeco, que se une con su padre sin ganarle
///   encima. Sin ella, todo sale como antes.
/// - 11: la `malla` de una pieza, que trae su forma en 3D en vez de inflarse. Sin ella,
///   todo sale como antes.
/// - 12: los `limites` de una pieza y las pistas de un `hueso` (`flexion`, `abduccion`,
///   `torsion`), con los huesos en el asset de la malla. Sin ellos, todo sale como antes.
/// - 13: las pistas de un `musculo` (`activacion`), con los músculos en el asset de la
///   malla y lo que encoge cada uno al tensarse (`encoge`). Sin ellas, todo sale como antes.
pub const VERSION: u32 = 13;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proyecto {
    pub version: u32,
    pub fps: u32,
    /// [ancho, alto] en pixeles.
    pub resolucion: [u32; 2],
    /// Se mezcla (XOR) con la semilla de cada capa dibujada por fórmula (`crate::capas`): el
    /// mismo número da el mismo resultado. Las demás capas no la usan.
    pub semilla: u64,
    /// Color de fondo, opaco.
    pub fondo: String,
    pub assets: Vec<Asset>,
    pub escenas: Vec<Escena>,
}

/// Imagen de entrada guardada por referencia, no embebida.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Asset {
    pub id: String,
    /// Ruta relativa a la carpeta del proyecto, con `/`.
    pub ruta: String,
    /// Si `ruta` es un `.ora`, el id de la capa que se usa (el que da `ora::ids`). Sin
    /// ella, el asset es el archivo completo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capa: Option<String>,
    /// `sha256:...` del archivo, o del PNG de la capa; si cambia, el render se detiene en vez de dar otro resultado.
    pub hash: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Escena {
    pub id: String,
    pub nombre: String,
    pub tomas: Vec<Toma>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Toma {
    pub id: String,
    /// Segundos.
    pub duracion: f64,
    pub capas: Vec<Capa>,
    /// Lo que la cámara le hace al cuadro ya compuesto: resplandor, viñeta, grano. No se
    /// aplica con fondo transparente.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cine: Option<ParametrosCine>,
}

impl Proyecto {
    pub fn desde_json(texto: &str) -> Result<Proyecto> {
        // Se lee la versión antes que el resto para dar un error claro con archivos más nuevos.
        #[derive(Deserialize)]
        struct SoloVersion {
            version: u32,
        }
        let SoloVersion { version } =
            serde_json::from_str(texto).map_err(|e| error!("el proyecto no es JSON válido o no tiene versión: {e}"))?;
        if version > VERSION {
            return Err(error!(
                "el proyecto es de la versión {version} del formato; esta versión de Zootropo lee hasta la {VERSION}"
            ));
        }
        if version == 0 {
            return Err(error!("versión de formato 0 inválida"));
        }
        let mut proyecto: Proyecto = serde_json::from_str(texto).map_err(|e| error!("proyecto inválido: {e}"))?;
        // De la 1 a la 11: solo agregan campos o curvas con valor por omisión; serde ya los llenó.
        proyecto.version = VERSION;
        proyecto.validar()?;
        Ok(proyecto)
    }

    pub fn a_json(&self) -> String {
        let mut texto = serde_json::to_string_pretty(self).expect("un Proyecto siempre se serializa");
        texto.push('\n');
        texto
    }

    pub fn cargar(ruta: &Path) -> Result<Proyecto> {
        let texto = std::fs::read_to_string(ruta).map_err(|e| error!("no se pudo leer {}: {e}", ruta.display()))?;
        Proyecto::desde_json(&texto).map_err(|e| error!("{}: {e}", ruta.display()))
    }

    pub fn guardar(&self, ruta: &Path) -> Result<()> {
        self.validar()?;
        std::fs::write(ruta, self.a_json()).map_err(|e| error!("no se pudo escribir {}: {e}", ruta.display()))
    }

    /// Proyecto de una toma con una capa de Fourier sobre `asset`, listo para renderizar.
    /// `vectorizacion` va solo si el asset es PNG o JPG.
    pub fn nuevo(
        asset: Asset,
        duracion: f64,
        parametros: ParametrosFourier,
        vectorizacion: Option<ParametrosVectorizacion>,
        pistas: Vec<Pista>,
    ) -> Proyecto {
        Proyecto {
            version: VERSION,
            fps: 24,
            resolucion: [1920, 1080],
            semilla: 0,
            fondo: "#16141c".into(),
            escenas: vec![Escena {
                id: "escena-1".into(),
                nombre: "Escena 1".into(),
                tomas: vec![Toma {
                    id: "toma-1".into(),
                    duracion,
                    capas: vec![Capa::fourier("capa-1", &asset.id, parametros, vectorizacion, pistas)],
                    cine: None,
                }],
            }],
            assets: vec![asset],
        }
    }

    pub fn validar(&self) -> Result<()> {
        if self.version != VERSION {
            return Err(error!("versión de formato {} (se esperaba {VERSION})", self.version));
        }
        if !(1..=240).contains(&self.fps) {
            return Err(error!("fps = {} fuera de 1 a 240", self.fps));
        }
        validar_resolucion(self.resolucion)?;
        if Rgba::desde_hex(&self.fondo)?.0[3] != 255 {
            return Err(error!("el fondo debe ser opaco"));
        }

        let mut ids_assets = HashSet::new();
        for a in &self.assets {
            if !ids_assets.insert(a.id.as_str()) {
                return Err(error!("asset repetido: {}", a.id));
            }
            if a.ruta.is_empty() || Path::new(&a.ruta).is_absolute() || a.ruta.contains('\\') {
                return Err(error!(
                    "asset {}: la ruta debe ser relativa al proyecto y con «/»",
                    a.id
                ));
            }
            if !a.hash.starts_with("sha256:") || a.hash.len() != 71 {
                return Err(error!("asset {}: hash inválido «{}»", a.id, a.hash));
            }
            if a.capa.as_ref().is_some_and(String::is_empty) {
                return Err(error!("asset {}: la capa está vacía; sin capa, omite el campo", a.id));
            }
        }

        // Ids de escenas y tomas únicos en todo el proyecto: `--toma X` no puede ser ambiguo.
        let mut ids = HashSet::new();
        for e in &self.escenas {
            if !ids.insert(e.id.as_str()) {
                return Err(error!("id repetido: {}", e.id));
            }
            for t in &e.tomas {
                if !ids.insert(t.id.as_str()) {
                    return Err(error!("id repetido: {}", t.id));
                }
                if !(t.duracion > 0.0 && t.duracion <= 86_400.0) {
                    return Err(error!("toma {}: duración {} s fuera de rango", t.id, t.duracion));
                }
                if let Some(c) = &t.cine {
                    c.validar().map_err(|e| error!("toma {}: {e}", t.id))?;
                }
                let mut ids_capas = HashSet::new();
                for c in &t.capas {
                    if !ids_capas.insert(c.id.as_str()) {
                        return Err(error!("toma {}: capa repetida {}", t.id, c.id));
                    }
                    c.validar(t, &ids_assets)?;
                }
            }
        }
        Ok(())
    }

    /// Todas las tomas en orden de escenas.
    pub fn tomas(&self) -> impl Iterator<Item = &Toma> {
        self.escenas.iter().flat_map(|e| &e.tomas)
    }

    pub fn toma(&self, id: &str) -> Result<&Toma> {
        self.tomas().find(|t| t.id == id).ok_or_else(|| {
            let ids: Vec<&str> = self.tomas().map(|t| t.id.as_str()).collect();
            error!("no existe la toma «{id}»; hay: {}", ids.join(", "))
        })
    }

    /// Lee los bytes de cada asset desde la carpeta del proyecto y verifica su hash. Un
    /// `.ora` se abre una sola vez aunque dé muchas capas.
    pub fn leer_assets(&self, carpeta: &Path) -> Result<BTreeMap<String, Vec<u8>>> {
        let mut salida = BTreeMap::new();
        let mut oras: BTreeMap<&str, BTreeMap<String, Vec<u8>>> = BTreeMap::new();
        for a in &self.assets {
            let ruta = carpeta.join(&a.ruta);
            let leer =
                || std::fs::read(&ruta).map_err(|e| error!("asset {}: no se pudo leer {}: {e}", a.id, ruta.display()));
            let datos = if let Some(capa) = &a.capa {
                if !oras.contains_key(a.ruta.as_str()) {
                    let (capas, _) =
                        ora::leer(&leer()?).map_err(|e| error!("asset {}: {}: {e}", a.id, ruta.display()))?;
                    let ids = ora::ids(&capas);
                    oras.insert(&a.ruta, ids.into_iter().zip(capas.into_iter().map(|c| c.png)).collect());
                }
                let capas = &oras[a.ruta.as_str()];
                let png = capas.get(capa).ok_or_else(|| {
                    let hay: Vec<&str> = capas.keys().map(String::as_str).collect();
                    error!(
                        "asset {}: {} no tiene la capa «{capa}»; hay: {}.\nSi le cambiaste el nombre o la quitaste, usa «actualizar» con ese .ora.",
                        a.id,
                        ruta.display(),
                        hay.join(", ")
                    )
                })?;
                png.clone()
            } else {
                leer()?
            };
            let hash = crate::sha256(&datos);
            if hash != a.hash {
                if let Some(capa) = &a.capa {
                    return Err(error!(
                        "la capa «{capa}» de {} cambió desde que se agregó al proyecto (asset {}).\nSi el cambio es a propósito, usa «actualizar» con ese .ora en cada toma donde salga.",
                        ruta.display(),
                        a.id
                    ));
                }
                return Err(error!(
                    "el asset {} cambió desde que se agregó al proyecto ({}).\n  guardado: {}\n  actual:   {}\nSi el cambio es a propósito, pon el hash actual en el proyecto.",
                    a.id,
                    ruta.display(),
                    a.hash,
                    hash
                ));
            }
            salida.insert(a.id.clone(), datos);
        }
        Ok(salida)
    }
}

pub fn validar_resolucion([ancho, alto]: [u32; 2]) -> Result<()> {
    // Pares porque el video sale en yuv420p, que submuestrea el color en bloques de 2×2.
    let valido = |v: u32| (16..=8192).contains(&v) && v.is_multiple_of(2);
    if !valido(ancho) || !valido(alto) {
        return Err(error!(
            "resolución {ancho}x{alto} inválida: cada lado debe ser par y de 16 a 8192"
        ));
    }
    Ok(())
}
