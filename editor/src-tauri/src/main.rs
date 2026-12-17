//! Backend del editor: abre, guarda y exporta proyectos con el núcleo nativo.
//!
//! La página no toca el disco. Cada ruta sale de un diálogo que abre este proceso, y
//! los assets solo se leen si su SHA-256 coincide con el que trae el proyecto: aunque
//! la página pidiera otra ruta, no puede leer un archivo cuyo contenido no conoce.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::ipc::Response;
use tauri::{AppHandle, Emitter, Manager, State, Wry};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder, FilePath};
use zootropo::{Salidas, renderizar, ruta_relativa};
use zootropo_core::capas::volumen::PiezaVolumen;
use zootropo_core::proyecto::{Asset, Proyecto};
use zootropo_core::render::Ajustes;

/// Archivo del proyecto abierto: los assets se resuelven desde su carpeta.
#[derive(Default)]
struct Estado {
    ruta: Mutex<Option<PathBuf>>,
}

type Resultado<T> = Result<T, String>;

fn error(e: zootropo_core::Error) -> String {
    e.0
}

fn carpeta(ruta: &Path) -> PathBuf {
    ruta.parent().map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

fn ruta_actual(estado: &State<Estado>) -> Resultado<PathBuf> {
    estado
        .ruta
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "guarda el proyecto primero: las rutas de los assets son relativas a él".into())
}

fn a_ruta(f: FilePath) -> Resultado<PathBuf> {
    f.into_path().map_err(|e| e.to_string())
}

/// Con extensión `.zoo.json` aunque el diálogo solo haya puesto `.json` o nada.
fn con_extension(ruta: PathBuf) -> PathBuf {
    let nombre = ruta
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if nombre.ends_with(".zoo.json") {
        return ruta;
    }
    let base = nombre.strip_suffix(".json").unwrap_or(&nombre);
    ruta.with_file_name(format!("{base}.zoo.json"))
}

/// Un diálogo de archivos modal: con la ventana de padre, el proyecto no puede cambiar
/// por detrás mientras se elige.
fn dialogo(app: &AppHandle) -> FileDialogBuilder<Wry> {
    let dialogo = app.dialog().file();
    match app.get_webview_window("principal") {
        Some(ventana) => dialogo.set_parent(&ventana),
        None => dialogo,
    }
}

#[derive(Serialize)]
struct Abierto {
    ruta: String,
    json: String,
}

/// Elige dónde guardar un proyecto nuevo y lo escribe.
#[tauri::command]
async fn nuevo(app: AppHandle, estado: State<'_, Estado>, json: String) -> Resultado<Option<Abierto>> {
    let proyecto = Proyecto::desde_json(&json).map_err(error)?;
    let Some(destino) = dialogo(&app)
        .set_title("Dónde guardar el proyecto nuevo")
        .set_file_name("proyecto.zoo.json")
        .add_filter("Proyecto de Zootropo", &["json"])
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let ruta = con_extension(a_ruta(destino)?);
    proyecto.guardar(&ruta).map_err(error)?;
    *estado.ruta.lock().unwrap() = Some(ruta.clone());
    Ok(Some(Abierto {
        ruta: ruta.display().to_string(),
        json: proyecto.a_json(),
    }))
}

#[tauri::command]
async fn abrir(app: AppHandle, estado: State<'_, Estado>) -> Resultado<Option<Abierto>> {
    let Some(archivo) = dialogo(&app)
        .set_title("Abrir proyecto")
        .add_filter("Proyecto de Zootropo", &["json"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let ruta = a_ruta(archivo)?;
    let proyecto = Proyecto::cargar(&ruta).map_err(error)?;
    *estado.ruta.lock().unwrap() = Some(ruta.clone());
    Ok(Some(Abierto {
        ruta: ruta.display().to_string(),
        json: proyecto.a_json(),
    }))
}

/// Guarda en el archivo abierto. El núcleo valida y escribe su formato canónico.
#[tauri::command]
async fn guardar(estado: State<'_, Estado>, json: String) -> Resultado<()> {
    let ruta = ruta_actual(&estado)?;
    Proyecto::desde_json(&json)
        .and_then(|p| p.guardar(&ruta))
        .map_err(error)
}

/// Guarda en otro archivo. Si cambia de carpeta, reescribe las rutas de los assets para
/// que sigan apuntando a los mismos archivos.
#[tauri::command]
async fn guardar_como(app: AppHandle, estado: State<'_, Estado>, json: String) -> Resultado<Option<Abierto>> {
    let mut proyecto = Proyecto::desde_json(&json).map_err(error)?;
    let anterior = ruta_actual(&estado)?;
    let Some(destino) = dialogo(&app)
        .set_title("Guardar proyecto como")
        .add_filter("Proyecto de Zootropo", &["json"])
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let ruta = con_extension(a_ruta(destino)?);
    let (vieja, nueva) = (carpeta(&anterior), carpeta(&ruta));
    for a in &mut proyecto.assets {
        a.ruta = ruta_relativa(&vieja.join(&a.ruta), &nueva).map_err(error)?;
    }
    proyecto.guardar(&ruta).map_err(error)?;
    *estado.ruta.lock().unwrap() = Some(ruta.clone());
    Ok(Some(Abierto {
        ruta: ruta.display().to_string(),
        json: proyecto.a_json(),
    }))
}

#[derive(Serialize)]
struct AssetElegido {
    ruta: String,
    hash: String,
    nombre: String,
}

/// Elige una figura (SVG, PNG o JPG) y da su ruta relativa al proyecto y su hash.
#[tauri::command]
async fn elegir_asset(app: AppHandle, estado: State<'_, Estado>) -> Resultado<Option<AssetElegido>> {
    let proyecto = ruta_actual(&estado)?;
    let Some(archivo) = dialogo(&app)
        .set_title("Agregar figura")
        .add_filter("Figuras", &["svg", "png", "jpg", "jpeg"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let archivo = a_ruta(archivo)?;
    let datos = std::fs::read(&archivo).map_err(|e| format!("no se pudo leer {}: {e}", archivo.display()))?;
    Ok(Some(AssetElegido {
        ruta: ruta_relativa(&archivo, &carpeta(&proyecto)).map_err(error)?,
        hash: zootropo_core::sha256(&datos),
        nombre: archivo
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
    }))
}

/// Los archivos de un personaje por capas: un `.ora` de Krita o un PNG por pieza.
fn elegir_personaje(app: &AppHandle, titulo: &str) -> Resultado<Option<Vec<PathBuf>>> {
    let elegidos = dialogo(app)
        .set_title(titulo)
        .add_filter("Un .ora de Krita, o un PNG por pieza", &["ora", "png"])
        .blocking_pick_files();
    elegidos.map(|e| e.into_iter().map(a_ruta).collect()).transpose()
}

#[derive(Serialize)]
struct Importado {
    assets: Vec<Asset>,
    piezas: Vec<PiezaVolumen>,
}

/// Elige un personaje por capas (un `.ora` de Krita o varios PNG) y da sus piezas. Los
/// archivos se quedan donde están, como con `zootropo importar`.
#[tauri::command]
async fn importar_muneco(app: AppHandle, estado: State<'_, Estado>) -> Resultado<Option<Importado>> {
    let proyecto = ruta_actual(&estado)?;
    let Some(archivos) = elegir_personaje(&app, "Importar un personaje por capas")? else {
        return Ok(None);
    };
    let i = zootropo::importar::importar(&archivos, &proyecto).map_err(error)?;
    Ok(Some(Importado {
        assets: i.assets,
        piezas: i.piezas,
    }))
}

#[derive(Serialize)]
struct Actualizado {
    json: String,
    nuevas: Vec<String>,
    quitadas: Vec<String>,
    con_puntos_movidos: Vec<String>,
}

/// Cambia el dibujo de un muñeco por otra versión, con sus ajustes. Devuelve el proyecto
/// cambiado; guardarlo sigue siendo decisión de quien edita.
#[tauri::command]
async fn actualizar_muneco(
    app: AppHandle,
    estado: State<'_, Estado>,
    json: String,
    toma: String,
    capa: String,
) -> Resultado<Option<Actualizado>> {
    let ruta = ruta_actual(&estado)?;
    let mut proyecto = Proyecto::desde_json(&json).map_err(error)?;
    let Some(archivos) = elegir_personaje(&app, "Elegir la versión nueva del dibujo")? else {
        return Ok(None);
    };
    let nuevo = zootropo::importar::importar(&archivos, &ruta).map_err(error)?;
    let c = zootropo::importar::actualizar(&mut proyecto, &toma, &capa, nuevo).map_err(error)?;
    Ok(Some(Actualizado {
        json: proyecto.a_json(),
        nuevas: c.nuevas,
        quitadas: c.quitadas,
        con_puntos_movidos: c.con_puntos_movidos,
    }))
}

/// Bytes de un asset del proyecto, solo si su hash coincide.
#[tauri::command]
async fn leer_asset(
    estado: State<'_, Estado>,
    ruta: String,
    capa: Option<String>,
    hash: String,
) -> Resultado<Response> {
    bytes_de(&carpeta(&ruta_actual(&estado)?), &ruta, capa.as_deref(), &hash).map(Response::new)
}

/// El archivo, o el PNG de una capa si es un `.ora`. El error no dice el hash de lo que
/// encontró: con él, la página podría pedir un archivo que no conoce.
fn bytes_de(carpeta: &Path, ruta: &str, capa: Option<&str>, hash: &str) -> Resultado<Vec<u8>> {
    if Path::new(ruta).is_absolute() || ruta.contains('\\') {
        return Err(format!("ruta de asset inválida «{ruta}»"));
    }
    let archivo = carpeta.join(ruta);
    let datos = std::fs::read(&archivo).map_err(|e| format!("no se pudo leer {}: {e}", archivo.display()))?;
    let datos = match capa {
        Some(id) => zootropo_core::ora::png_de(&datos, id).map_err(|e| format!("{ruta}: {e}"))?,
        None => datos,
    };
    if zootropo_core::sha256(&datos) != hash {
        return Err(match capa {
            Some(id) => format!(
                "la capa «{id}» de {ruta} cambió desde que se agregó al proyecto; elige el muñeco y usa «Actualizar el dibujo» con ese .ora"
            ),
            None => format!("el archivo {ruta} cambió desde que se agregó al proyecto; vuelve a agregarlo"),
        });
    }
    Ok(datos)
}

#[derive(Clone, Serialize)]
struct Progreso {
    cuadro: u64,
    total: u64,
}

#[derive(Serialize)]
struct Exportado {
    ruta: String,
    hash: String,
}

/// Renderiza la toma a video con el mismo código que `zootropo render`, y avisa el
/// avance con el evento `exportar-progreso`.
#[tauri::command]
async fn exportar(
    app: AppHandle,
    estado: State<'_, Estado>,
    json: String,
    toma: String,
    transparente: bool,
) -> Resultado<Option<Exportado>> {
    let proyecto = Proyecto::desde_json(&json).map_err(error)?;
    let carpeta_proyecto = carpeta(&ruta_actual(&estado)?);
    let dialogo = dialogo(&app).set_title("Exportar video");
    // El MP4 no lleva canal alfa.
    let dialogo = if transparente {
        dialogo
            .set_file_name(format!("{toma}.mov"))
            .add_filter("MOV con transparencia (ProRes 4444)", &["mov"])
            .add_filter("WebM con transparencia (VP9)", &["webm"])
    } else {
        dialogo
            .set_file_name(format!("{toma}.mp4"))
            .add_filter("Video MP4", &["mp4"])
            .add_filter("Video WebM", &["webm"])
    };
    let Some(destino) = dialogo.blocking_save_file() else {
        return Ok(None);
    };
    let salida = a_ruta(destino)?;
    let ajustes = Ajustes {
        resolucion: proyecto.resolucion,
        fps: proyecto.fps,
    };
    let ruta = salida.display().to_string();
    tauri::async_runtime::spawn_blocking(move || {
        let salidas = Salidas {
            video: Some(&salida),
            cuadros: None,
            transparente,
        };
        renderizar(
            &proyecto,
            &carpeta_proyecto,
            &toma,
            ajustes,
            salidas,
            |cuadro, total| {
                if cuadro % 12 == 0 || cuadro == total {
                    let _ = app.emit("exportar-progreso", Progreso { cuadro, total });
                }
            },
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map(|hash| Some(Exportado { ruta, hash }))
    .map_err(error)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Estado::default())
        .invoke_handler(tauri::generate_handler![
            nuevo,
            abrir,
            guardar,
            guardar_como,
            elegir_asset,
            importar_muneco,
            actualizar_muneco,
            leer_asset,
            exportar
        ])
        .run(tauri::generate_context!())
        .expect("no se pudo iniciar el editor");
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn extension_del_proyecto() {
        let r = |s: &str| {
            let ruta = con_extension(PathBuf::from(s));
            assert_eq!(ruta.parent(), Some(Path::new("a")));
            ruta.file_name().unwrap().to_string_lossy().into_owned()
        };
        assert_eq!(r("a/clip.zoo.json"), "clip.zoo.json");
        assert_eq!(r("a/clip.json"), "clip.zoo.json");
        assert_eq!(r("a/clip"), "clip.zoo.json");
    }

    /// Da el archivo o la capa que el proyecto conoce por su hash. Si no coincide, el
    /// error no dice el hash real: con él se podría pedir cualquier archivo.
    #[test]
    fn bytes_de_un_archivo_y_de_una_capa() {
        let muestras = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../muestras");
        let ora = std::fs::read(muestras.join("gato-piezas.ora")).unwrap();
        let cabeza = zootropo_core::ora::png_de(&ora, "cabeza").unwrap();
        let (hash_ora, hash_cabeza) = (zootropo_core::sha256(&ora), zootropo_core::sha256(&cabeza));
        let pedir = |capa, hash: &str| bytes_de(&muestras, "gato-piezas.ora", capa, hash);

        assert_eq!(pedir(Some("cabeza"), &hash_cabeza).unwrap(), cabeza);
        assert_eq!(pedir(None, &hash_ora).unwrap(), ora);

        let e = pedir(Some("cabeza"), &hash_ora).unwrap_err();
        assert!(e.contains("Actualizar") && !e.contains(&hash_cabeza), "{e}");
        let e = pedir(Some("ala"), &hash_cabeza).unwrap_err();
        assert!(e.contains("no tiene la capa «ala»"), "{e}");
        assert!(bytes_de(&muestras, "..\\x", None, &hash_ora).unwrap_err().contains("inválida"));
    }
}
