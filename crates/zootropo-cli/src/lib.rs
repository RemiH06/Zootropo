//! Lo que el CLI y el editor comparten: renderizar una toma (hash, video y PNG por
//! cuadro) y guardar rutas de assets relativas al proyecto. Al exportar desde el editor
//! corre este mismo código, así que da el mismo hash que `zootropo render`.

pub mod filtrar;
pub mod importar;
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
    /// Sin el fondo del proyecto, con canal alfa: PNG, MOV (ProRes 4444) o WebM (VP9).
    pub transparente: bool,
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
    renderizador.transparente(salidas.transparente);
    for a in renderizador.avisos() {
        eprintln!("aviso: {a}");
    }
    let total = renderizador.cuadros();
    if let Some(c) = salidas.cuadros {
        std::fs::create_dir_all(c).map_err(|e| error!("no se pudo crear {}: {e}", c.display()))?;
    }
    let mut codificador = salidas
        .video
        .map(|s| video::Codificador::abrir(s, ajustes.resolucion, ajustes.fps, salidas.transparente))
        .transpose()?;

    // El hash es de los pixeles premultiplicados, como salen del núcleo (y del WASM).
    let mut hash = Sha256::new();
    let mut directo = Vec::new();
    for i in 0..total {
        let cuadro = renderizador.dibujar(i);
        hash.update(cuadro.data());
        if let Some(c) = &mut codificador {
            if salidas.transparente {
                a_directo(cuadro.data(), &mut directo);
                c.escribir(&directo)?;
            } else {
                c.escribir(cuadro.data())?;
            }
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

/// RGBA premultiplicado a directo, que es lo que ffmpeg entiende por `rgba`. Solo
/// aritmética entera: mismo resultado en cualquier máquina.
fn a_directo(premultiplicado: &[u8], salida: &mut Vec<u8>) {
    salida.clear();
    salida.extend(premultiplicado.chunks_exact(4).flat_map(|p| {
        let a = u32::from(p[3]);
        let c = |v: u8| match a {
            0 => 0,
            255 => v,
            _ => ((u32::from(v) * 255 + a / 2) / a).min(255) as u8,
        };
        [c(p[0]), c(p[1]), c(p[2]), p[3]]
    }));
}

/// Ruta de `archivo` relativa a `carpeta`, con `/` para que el proyecto abra igual en Linux.
pub fn ruta_relativa(archivo: &Path, carpeta: &Path) -> Result<String> {
    let absoluta = |p: &Path| {
        p.canonicalize()
            .map_err(|e| error!("no se pudo resolver {}: {e}", p.display()))
    };
    relativa(&absoluta(archivo)?, &absoluta(carpeta)?).ok_or_else(|| {
        error!(
            "{} y el proyecto ({}) están en unidades de disco distintas; ponlos en la misma",
            archivo.display(),
            carpeta.display()
        )
    })
}

/// De una ruta absoluta a otra; `None` si no comparten ni la unidad.
fn relativa(archivo: &Path, carpeta: &Path) -> Option<String> {
    let a: Vec<Component> = archivo.components().collect();
    let c: Vec<Component> = carpeta.components().collect();
    let comunes = a.iter().zip(&c).take_while(|(x, y)| x == y).count();
    if comunes == 0 {
        return None;
    }
    let mut partes: Vec<String> = vec!["..".into(); c.len() - comunes];
    partes.extend(
        a[comunes..]
            .iter()
            .map(|x| x.as_os_str().to_string_lossy().into_owned()),
    );
    Some(partes.join("/"))
}

#[cfg(all(test, windows))]
mod pruebas {
    use super::*;

    #[test]
    fn relativa_solo_en_la_misma_unidad() {
        let r = |a: &str| relativa(Path::new(a), Path::new(r"C:\clips\gato"));
        assert_eq!(r(r"C:\dibujos\gato.ora").as_deref(), Some("../../dibujos/gato.ora"));
        assert_eq!(r(r"D:\dibujos\gato.ora"), None);
    }
}
