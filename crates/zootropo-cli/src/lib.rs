//! Lo que el CLI y el editor comparten: renderizar una toma (hash, video y PNG por
//! cuadro) y guardar rutas de assets relativas al proyecto. Al exportar desde el editor
//! corre este mismo código, así que da el mismo hash que `zootropo render`.

pub mod lote;
pub mod video;

use sha2::{Digest, Sha256};
use std::path::{Component, Path};
use zootropo_core::proyecto::Proyecto;
use zootropo_core::render::{Ajustes, Renderizador};
use zootropo_core::{Result, error};

/// A dónde van los cuadros de un render; sin ninguno, solo se calcula el hash.
#[derive(Default)]
pub struct Salidas<'a> {
    /// Video MP4 o WebM codificado con ffmpeg.
    pub video: Option<&'a Path>,
    /// Carpeta para un PNG por cuadro.
    pub cuadros: Option<&'a Path>,
}

/// Renderiza la toma con los assets de `carpeta` (verificando su hash) y devuelve el
/// SHA-256 de todos los cuadros en hexadecimal. `progreso(hechos, total)` se llama
/// después de cada cuadro.
pub fn renderizar(
    proyecto: &Proyecto,
    carpeta: &Path,
    toma: &str,
    ajustes: Ajustes,
    salidas: Salidas,
    mut progreso: impl FnMut(u64, u64),
) -> Result<String> {
    let assets = proyecto.leer_assets(carpeta)?;
    let mut renderizador = Renderizador::preparar(proyecto, toma, &assets, ajustes)?;
    let total = renderizador.cuadros();
    if let Some(c) = salidas.cuadros {
        std::fs::create_dir_all(c).map_err(|e| error!("no se pudo crear {}: {e}", c.display()))?;
    }
    let mut codificador = salidas
        .video
        .map(|s| video::Codificador::abrir(s, ajustes.resolucion, ajustes.fps))
        .transpose()?;

    let mut hash = Sha256::new();
    for i in 0..total {
        let cuadro = renderizador.dibujar(i);
        hash.update(cuadro.data());
        if let Some(c) = &mut codificador {
            c.escribir(cuadro.data())?;
        }
        if let Some(carpeta) = salidas.cuadros {
            let png = carpeta.join(format!("{i:06}.png"));
            cuadro
                .save_png(&png)
                .map_err(|e| error!("no se pudo guardar {}: {e}", png.display()))?;
        }
        progreso(i + 1, total);
    }
    if let Some(c) = codificador {
        c.cerrar()?;
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// La toma `pedida`, o la única del proyecto si no se pide ninguna.
pub fn elegir_toma(proyecto: &Proyecto, pedida: Option<&str>) -> Result<String> {
    if let Some(t) = pedida {
        return proyecto.toma(t).map(|t| t.id.clone());
    }
    let ids: Vec<&str> = proyecto.tomas().map(|t| t.id.as_str()).collect();
    match ids.as_slice() {
        [una] => Ok(una.to_string()),
        _ => Err(error!(
            "el proyecto tiene {} tomas; elige una con --toma ({})",
            ids.len(),
            ids.join(", ")
        )),
    }
}

/// Ruta de `archivo` relativa a `carpeta`, con `/` para que el proyecto abra igual en Linux.
pub fn ruta_relativa(archivo: &Path, carpeta: &Path) -> Result<String> {
    let absoluta = |p: &Path| {
        p.canonicalize()
            .map_err(|e| error!("no se pudo resolver {}: {e}", p.display()))
    };
    let (archivo, carpeta) = (absoluta(archivo)?, absoluta(carpeta)?);
    let a: Vec<Component> = archivo.components().collect();
    let c: Vec<Component> = carpeta.components().collect();
    let comunes = a.iter().zip(&c).take_while(|(x, y)| x == y).count();
    if comunes == 0 {
        return Err(error!(
            "la figura y el proyecto están en unidades distintas; ponlos en la misma"
        ));
    }
    let mut partes: Vec<String> = vec!["..".into(); c.len() - comunes];
    partes.extend(
        a[comunes..]
            .iter()
            .map(|x| x.as_os_str().to_string_lossy().into_owned()),
    );
    Ok(partes.join("/"))
}
