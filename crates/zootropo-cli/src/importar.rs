//! Importar un personaje por capas (RF-V2-01): de un `.ora` de Krita o de varios PNG a
//! assets y piezas de una capa `volumen`. Lo usan el CLI y el editor.

use crate::ruta_relativa;
use std::path::{Path, PathBuf};
use zootropo_core::ora::{self, CapaOra};
use zootropo_core::proyecto::{Asset, PiezaVolumen};
use zootropo_core::raster::Imagen;
use zootropo_core::{Result, error};

/// De abajo a arriba, un asset por pieza con su mismo id.
pub struct Importado {
    pub assets: Vec<Asset>,
    pub piezas: Vec<PiezaVolumen>,
}

fn leer(ruta: &Path) -> Result<Vec<u8>> {
    std::fs::read(ruta).map_err(|e| error!("no se pudo leer {}: {e}", ruta.display()))
}

/// Los PNG de una carpeta.
pub fn pngs_de(carpeta: &Path) -> Result<Vec<PathBuf>> {
    let pngs: Vec<PathBuf> = std::fs::read_dir(carpeta)
        .map_err(|e| error!("no se pudo leer {}: {e}", carpeta.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| es(p, "png"))
        .collect();
    if pngs.is_empty() {
        return Err(error!("{} no tiene PNG", carpeta.display()));
    }
    Ok(pngs)
}

fn es(ruta: &Path, extension: &str) -> bool {
    ruta.extension().is_some_and(|x| x.eq_ignore_ascii_case(extension))
}

/// `archivos`: un solo `.ora`, o uno o más PNG (en orden de nombre, el primero es la
/// pieza de abajo). Los PNG se usan donde están; los de un `.ora` se copian tal cual a
/// una carpeta junto a `proyecto`, sin pisar nunca un archivo con otro contenido.
pub fn importar(archivos: &[PathBuf], proyecto: &Path) -> Result<Importado> {
    let carpeta_proyecto = proyecto
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    // Capas de arriba a abajo y el archivo de cada una.
    let (capas, rutas) = match archivos {
        [uno] if es(uno, "ora") => {
            let (capas, _) = ora::leer(&leer(uno)?).map_err(|e| error!("{}: {e}", uno.display()))?;
            let rutas = copiar(&capas, proyecto, carpeta_proyecto)?;
            (capas, rutas)
        }
        _ => {
            if let Some(otro) = archivos.iter().find(|a| !es(a, "png")) {
                return Err(error!("{}: elige un solo .ora o uno o más PNG", otro.display()));
            }
            let mut rutas = archivos.to_vec();
            rutas.sort();
            rutas.reverse();
            let mut capas = Vec::new();
            for ruta in &rutas {
                capas.push(CapaOra {
                    nombre: ruta.file_stem().and_then(|s| s.to_str()).unwrap_or("pieza").to_string(),
                    x: 0,
                    y: 0,
                    visible: true,
                    png: leer(ruta)?,
                });
            }
            (capas, rutas)
        }
    };
    let ids = ora::ids(&capas);
    let mut piezas = ora::piezas(&capas, &ids)?;
    let mut assets = Vec::new();
    let mut imagenes = Vec::new();
    // De abajo a arriba, como las piezas.
    for (c, (id, ruta)) in capas.iter().zip(ids.iter().zip(&rutas)).rev() {
        if c.visible {
            assets.push(Asset {
                id: id.clone(),
                ruta: ruta_relativa(ruta, carpeta_proyecto)?,
                hash: zootropo_core::sha256(&c.png),
            });
            imagenes.push(Imagen::decodificar(&c.png).map_err(|e| error!("capa «{}»: {e}", c.nombre))?);
        }
    }
    ora::proponer_padres(&mut piezas, &imagenes);
    Ok(Importado { assets, piezas })
}

/// Copia los PNG a `<proyecto>.piezas/`, o a `<proyecto>-2.piezas/`... si ahí hay
/// archivos con el mismo nombre y otro contenido (una versión anterior del dibujo).
fn copiar(capas: &[CapaOra], proyecto: &Path, carpeta_proyecto: &Path) -> Result<Vec<PathBuf>> {
    let nombre = proyecto.file_name().and_then(|n| n.to_str()).unwrap_or("proyecto");
    let base = nombre.trim_end_matches(".zoo.json");
    let ids = ora::ids(capas);
    for n in 1.. {
        let sufijo = if n == 1 { String::new() } else { format!("-{n}") };
        let carpeta = carpeta_proyecto.join(format!("{base}{sufijo}.piezas"));
        let rutas: Vec<PathBuf> = ids.iter().map(|id| carpeta.join(format!("{id}.png"))).collect();
        let choca = rutas
            .iter()
            .zip(capas)
            .any(|(r, c)| r.exists() && std::fs::read(r).ok().as_deref() != Some(c.png.as_slice()));
        if choca {
            continue;
        }
        std::fs::create_dir_all(&carpeta).map_err(|e| error!("no se pudo crear {}: {e}", carpeta.display()))?;
        for (r, c) in rutas.iter().zip(capas) {
            if !r.exists() {
                std::fs::write(r, &c.png).map_err(|e| error!("no se pudo escribir {}: {e}", r.display()))?;
            }
        }
        return Ok(rutas);
    }
    unreachable!("siempre hay un número libre")
}
