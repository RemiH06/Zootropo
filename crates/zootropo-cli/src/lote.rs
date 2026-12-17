//! Lotes (RF-15): varias tomas, de uno o más proyectos, en una sola corrida. Si una
//! falla, queda anotada en el reporte y siguen las demás.
//!
//! El archivo de lote es JSON y sus rutas son relativas a él:
//!
//! ```json
//! {
//!   "version": 1,
//!   "trabajos": [
//!     { "proyecto": "escenas.zoo.json", "toma": "morph", "salida": "../salidas/morph.mp4" }
//!   ]
//! }
//! ```

use crate::{Salidas, elegir_toma, renderizar};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};
use std::time::Instant;
use zootropo_core::proyecto::Proyecto;
use zootropo_core::render::Ajustes;
use zootropo_core::{Result, error};

/// Versión del formato de lote; como en los proyectos, una mayor se rechaza.
pub const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lote {
    pub version: u32,
    pub trabajos: Vec<Trabajo>,
}

/// Una toma por renderizar. Lo que se omite sale del proyecto, como en `zootropo render`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trabajo {
    /// Ruta del proyecto, relativa al archivo de lote.
    pub proyecto: String,
    /// Se puede omitir si el proyecto tiene una sola toma.
    #[serde(default)]
    pub toma: Option<String>,
    /// Video MP4 o WebM. Sin `salida` ni `cuadros`, solo se calcula el hash.
    #[serde(default)]
    pub salida: Option<String>,
    /// Carpeta para un PNG por cuadro.
    #[serde(default)]
    pub cuadros: Option<String>,
    #[serde(default)]
    pub resolucion: Option<[u32; 2]>,
    #[serde(default)]
    pub fps: Option<u32>,
    /// Sin fondo, con alfa (como `--transparente` de `render`).
    #[serde(default)]
    pub transparente: bool,
    /// SHA-256 que deben dar los cuadros; si sale otro, el trabajo falla.
    #[serde(default)]
    pub sha256: Option<String>,
}

/// Lo que pasó con un trabajo. `segundos` es lo único que cambia entre corridas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Resultado {
    pub proyecto: String,
    pub toma: Option<String>,
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cuadros: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolucion: Option<[u32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fps: Option<u32>,
    /// SHA-256 de todos los cuadros, el mismo que imprime `zootropo render`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    pub segundos: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reporte {
    pub version: u32,
    pub fallidos: usize,
    pub trabajos: Vec<Resultado>,
}

impl Lote {
    pub fn cargar(ruta: &Path) -> Result<Lote> {
        let texto = std::fs::read_to_string(ruta).map_err(|e| error!("no se pudo leer {}: {e}", ruta.display()))?;
        let lote: Lote = serde_json::from_str(&texto).map_err(|e| error!("{}: lote inválido: {e}", ruta.display()))?;
        if lote.version == 0 || lote.version > VERSION {
            return Err(error!(
                "{}: lote de la versión {}; esta versión de Zootropo lee hasta la {VERSION}",
                ruta.display(),
                lote.version
            ));
        }
        if lote.trabajos.is_empty() {
            return Err(error!("{}: el lote no tiene trabajos", ruta.display()));
        }
        Ok(lote)
    }
}

impl Trabajo {
    /// Renderiza la toma. Un error de esta toma vuelve como `Resultado` con `ok: false`,
    /// no como `Err`, para que el lote siga.
    pub fn correr(&self, carpeta_lote: &Path, progreso: impl FnMut(u64, u64)) -> Resultado {
        let inicio = Instant::now();
        let mut resultado = Resultado {
            proyecto: self.proyecto.clone(),
            toma: self.toma.clone(),
            ok: false,
            error: None,
            cuadros: None,
            resolucion: None,
            fps: None,
            sha256: None,
            segundos: 0.0,
        };
        if let Err(e) = self.correr_en(carpeta_lote, &mut resultado, progreso) {
            resultado.error = Some(e.0);
        }
        resultado.segundos = (inicio.elapsed().as_secs_f64() * 10.0).round() / 10.0;
        resultado
    }

    fn correr_en(&self, carpeta_lote: &Path, r: &mut Resultado, mut progreso: impl FnMut(u64, u64)) -> Result<()> {
        let ruta = carpeta_lote.join(&self.proyecto);
        let proyecto = Proyecto::cargar(&ruta)?;
        let toma = elegir_toma(&proyecto, self.toma.as_deref())?;
        r.toma = Some(toma.clone());
        let ajustes = Ajustes {
            resolucion: self.resolucion.unwrap_or(proyecto.resolucion),
            fps: self.fps.unwrap_or(proyecto.fps),
        };
        let video = self.salida.as_ref().map(|s| carpeta_lote.join(s));
        let cuadros = self.cuadros.as_ref().map(|c| carpeta_lote.join(c));
        let salidas = Salidas {
            video: video.as_deref(),
            cuadros: cuadros.as_deref(),
            transparente: self.transparente,
        };
        let mut total = 0;
        let hash = renderizar(&proyecto, carpeta(&ruta), &toma, ajustes, salidas, |i, n| {
            total = n;
            progreso(i, n);
        })?;
        r.cuadros = Some(total);
        r.resolucion = Some(ajustes.resolucion);
        r.fps = Some(ajustes.fps);
        r.sha256 = Some(hash.clone());
        if let Some(esperado) = self.sha256.as_ref().filter(|e| **e != hash) {
            return Err(error!(
                "los cuadros cambiaron\n  esperado: {esperado}\n  obtenido: {hash}"
            ));
        }
        r.ok = true;
        Ok(())
    }
}

/// Carpeta de un archivo, `.` si la ruta no tiene.
pub fn carpeta(archivo: &Path) -> &Path {
    archivo
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

/// Copia a `destino` el lote, sus proyectos y los assets de cada uno, con la misma
/// disposición relativa, para correrlo en otra máquina (Pixilate) con `zootropo lote`.
/// La raíz del paquete es la carpeta común más baja de entradas y salidas, así que los
/// videos también quedan adentro. Devuelve la ruta del lote dentro del paquete.
pub fn empacar(ruta_lote: &Path, lote: &Lote, destino: &Path) -> Result<PathBuf> {
    if destino.read_dir().is_ok_and(|mut d| d.next().is_some()) {
        return Err(error!("{} ya tiene archivos; no los sobrescribo", destino.display()));
    }
    let carpeta_lote = carpeta(ruta_lote);
    // Una ruta absoluta seguiría apuntando a esta máquina dentro del paquete.
    for t in &lote.trabajos {
        for r in [Some(&t.proyecto), t.salida.as_ref(), t.cuadros.as_ref()]
            .into_iter()
            .flatten()
        {
            if Path::new(r).is_absolute() {
                return Err(error!("para empacar, las rutas del lote deben ser relativas: {r}"));
            }
        }
    }
    let mut entradas = BTreeSet::from([normal(ruta_lote)?]);
    let mut carpetas_salida = Vec::new();
    for t in &lote.trabajos {
        let ruta = carpeta_lote.join(&t.proyecto);
        let proyecto = Proyecto::cargar(&ruta)?;
        // Verifica los hashes aquí: un asset cambiado fallaría hasta llegar a la otra máquina.
        proyecto.leer_assets(carpeta(&ruta))?;
        for a in &proyecto.assets {
            entradas.insert(normal(&carpeta(&ruta).join(&a.ruta))?);
        }
        entradas.insert(normal(&ruta)?);
        if let Some(s) = &t.salida {
            carpetas_salida.push(normal(carpeta(&carpeta_lote.join(s)))?);
        }
        if let Some(c) = &t.cuadros {
            carpetas_salida.push(normal(&carpeta_lote.join(c))?);
        }
    }

    let carpetas: Vec<&Path> = entradas
        .iter()
        .map(|e| e.parent().expect("una ruta absoluta de archivo tiene carpeta"))
        .chain(carpetas_salida.iter().map(PathBuf::as_path))
        .collect();
    let mut raiz: Vec<Component> = carpetas[0].components().collect();
    for c in &carpetas[1..] {
        let comunes = raiz.iter().zip(c.components()).take_while(|(a, b)| **a == *b).count();
        raiz.truncate(comunes);
    }
    // Sin nada en común, o solo la unidad (`C:` sin `\`), no hay carpeta común.
    if raiz.is_empty() || matches!(raiz.last(), Some(Component::Prefix(_))) {
        return Err(error!(
            "el lote, sus proyectos, assets y salidas están en unidades distintas; ponlos en la misma"
        ));
    }
    let raiz: PathBuf = raiz.iter().collect();

    for e in &entradas {
        let copia = destino.join(e.strip_prefix(&raiz).expect("bajo la raíz común"));
        std::fs::create_dir_all(carpeta(&copia))
            .map_err(|err| error!("no se pudo crear {}: {err}", copia.display()))?;
        std::fs::copy(e, &copia).map_err(|err| error!("no se pudo copiar {}: {err}", e.display()))?;
    }
    Ok(normal(ruta_lote)?
        .strip_prefix(&raiz)
        .expect("bajo la raíz común")
        .to_path_buf())
}

/// Ruta absoluta sin `.` ni `..`, sin tocar el disco (las salidas aún no existen).
fn normal(ruta: &Path) -> Result<PathBuf> {
    let absoluta = std::path::absolute(ruta).map_err(|e| error!("no se pudo resolver {}: {e}", ruta.display()))?;
    let mut r = PathBuf::new();
    for c in absoluta.components() {
        match c {
            Component::ParentDir => {
                r.pop();
            }
            Component::CurDir => {}
            otro => r.push(otro),
        }
    }
    Ok(r)
}
