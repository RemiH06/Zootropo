//! `zootropo filtrar` (RF-K-01): los efectos del contrato sobre una imagen o un video que ya
//! existen. El video entra y sale por ffmpeg en RGBA; el audio se copia tal cual.

use crate::video::Codificador;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::num::NonZero;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, sync_channel};
use zootropo_core::efectos::{self, Efectos};
use zootropo_core::raster::Imagen;
use zootropo_core::{Result, error};

/// Filtra un PNG o JPG a PNG y devuelve el SHA-256 de sus pixeles.
pub fn imagen(datos: &[u8], salida: &Path, efectos: &Efectos, semilla: u32) -> Result<String> {
    if !salida.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")) {
        return Err(error!("de una imagen sale un .png"));
    }
    let mut img = Imagen::decodificar(datos)?;
    efectos.aplicar(&mut img, semilla, 0);
    let pixeles = img.pixeles.as_flattened();
    let mal = |e: &dyn std::fmt::Display| error!("no se pudo escribir {}: {e}", salida.display());
    let archivo = std::fs::File::create(salida).map_err(|e| mal(&e))?;
    let mut png = png::Encoder::new(std::io::BufWriter::new(archivo), img.ancho, img.alto);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header()
        .and_then(|mut w| w.write_image_data(pixeles))
        .map_err(|e| mal(&e))?;
    Ok(hex(Sha256::digest(pixeles).as_slice()))
}

struct Fuente {
    ancho: u32,
    alto: u32,
    /// Como la da ffprobe: `30/1`, `30000/1001`.
    fps: String,
    /// Sin matriz declarada se lee como BT.709, que es como se escribe la salida.
    sin_matriz: bool,
}

fn sondear(entrada: &Path) -> Result<Fuente> {
    let salida = Command::new("ffprobe")
        .args(["-v", "error", "-select_streams", "v:0", "-of", "json", "-show_entries"])
        .arg("stream=width,height,r_frame_rate,color_space:stream_side_data=rotation")
        .arg(entrada)
        .output()
        .map_err(|e| error!("no se pudo ejecutar ffprobe ({e}); instala ffmpeg y ponlo en el PATH"))?;
    let json: serde_json::Value = serde_json::from_slice(&salida.stdout).unwrap_or_default();
    let s = &json["streams"][0];
    let lado = |k: &str| s[k].as_u64().filter(|&n| n > 0).map(|n| n as u32);
    let (Some(mut ancho), Some(mut alto), Some(fps)) = (lado("width"), lado("height"), s["r_frame_rate"].as_str())
    else {
        return Err(error!("{} no es un video que ffprobe entienda", entrada.display()));
    };
    // ffmpeg endereza solo al decodificar: un video de teléfono girado 90° sale traspuesto.
    let giro = s["side_data_list"]
        .as_array()
        .and_then(|l| l.iter().find_map(|d| d["rotation"].as_i64()));
    if giro.is_some_and(|g| g.rem_euclid(180) == 90) {
        std::mem::swap(&mut ancho, &mut alto);
    }
    Ok(Fuente {
        ancho,
        alto,
        fps: fps.to_string(),
        sin_matriz: s["color_space"].as_str().is_none_or(|c| c == "unknown"),
    })
}

/// Llena `destino` con el siguiente cuadro; `false` si el video ya terminó.
fn leer_cuadro(origen: &mut impl Read, destino: &mut [u8]) -> Result<bool> {
    let mut hechos = 0;
    while hechos < destino.len() {
        match origen.read(&mut destino[hechos..]) {
            Ok(0) if hechos == 0 => return Ok(false),
            Ok(0) => return Err(error!("ffmpeg cortó un cuadro a la mitad")),
            Ok(n) => hechos += n,
            Err(e) => return Err(error!("no se pudo leer de ffmpeg: {e}")),
        }
    }
    Ok(true)
}

/// Filtra un video con un cuadro por hilo y devuelve el SHA-256 de todos los cuadros y
/// cuántos fueron. `codec` se agrega al final de las opciones del codificador (`-crf`, …).
pub fn video(entrada: &Path, salida: &Path, efectos: &Efectos, semilla: u32, codec: &[String]) -> Result<(String, u64)> {
    let fuente = sondear(entrada)?;
    let matriz = if fuente.sin_matriz { "bt709" } else { "auto" };
    let mut decodificador = Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-i"])
        .arg(entrada)
        .args(["-map", "0:v:0", "-fps_mode", "cfr", "-r", &fuente.fps])
        .args(["-vf", &format!("scale=in_color_matrix={matriz},format=rgba")])
        .args(["-f", "rawvideo", "-"])
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| error!("no se pudo ejecutar ffmpeg ({e}); instálalo y ponlo en el PATH"))?;
    let mut tubo = decodificador.stdout.take().expect("stdout entubado");
    let mut codificador = Codificador::abrir_con(
        salida,
        [fuente.ancho, fuente.alto],
        &fuente.fps,
        false,
        Some(entrada),
        codec,
    )?;

    let hilos = std::thread::available_parallelism().map_or(1, NonZero::get).min(8);
    efectos::un_hilo_por_cuadro();
    let vacio = Imagen {
        ancho: fuente.ancho,
        alto: fuente.alto,
        pixeles: vec![[0; 4]; fuente.ancho as usize * fuente.alto as usize],
    };

    // Leer, filtrar y escribir van a la vez, en tandas de un cuadro por hilo: si no, los dos
    // ffmpeg se quedan parados mientras tanto. Las tandas dan la vuelta y no se piden de nuevo.
    let (a_filtrar, leidas) = sync_channel::<Vec<Imagen>>(1);
    let (a_escribir, filtradas) = sync_channel::<Vec<Imagen>>(1);
    let (devolver, libres) = channel();
    for _ in 0..3 {
        devolver.send(vec![vacio.clone(); hilos]).expect("la otra punta sigue abierta");
    }
    let (hash, hechos) = std::thread::scope(|s| {
        let lector = s.spawn(move || -> Result<()> {
            while let Ok(mut tanda) = libres.recv() {
                let mut llenos = 0;
                for img in &mut tanda {
                    if !leer_cuadro(&mut tubo, img.pixeles.as_flattened_mut())? {
                        break;
                    }
                    llenos += 1;
                }
                tanda.truncate(llenos);
                if llenos == 0 || a_filtrar.send(tanda).is_err() || llenos < hilos {
                    break;
                }
            }
            Ok(())
        });
        let escritor = s.spawn(move || -> Result<(String, u64)> {
            let mut hash = Sha256::new();
            let mut hechos = 0u64;
            for tanda in filtradas {
                for img in &tanda {
                    let rgba = img.pixeles.as_flattened();
                    hash.update(rgba);
                    codificador.escribir(rgba)?;
                }
                hechos += tanda.len() as u64;
                // El lector ya pudo haber terminado.
                let _ = devolver.send(tanda);
            }
            // Sin cuadros no hay video que cerrar: lo que falló es la decodificación, abajo se dice.
            if hechos > 0 {
                codificador.cerrar()?;
            }
            Ok((hex(hash.finalize().as_slice()), hechos))
        });
        let mut primero = 0;
        for mut tanda in leidas {
            std::thread::scope(|s| {
                for (i, img) in tanda.iter_mut().enumerate() {
                    let cuadro = (primero + i) as u32;
                    s.spawn(move || efectos.aplicar(img, semilla, cuadro));
                }
            });
            primero += tanda.len();
            if a_escribir.send(tanda).is_err() {
                break;
            }
        }
        drop(a_escribir);
        let escrito = escritor.join().expect("el hilo que escribe no truena");
        lector.join().expect("el hilo que lee no truena")?;
        escrito
    })?;
    let estado = decodificador
        .wait()
        .map_err(|e| error!("no se pudo esperar a ffmpeg: {e}"))?;
    if !estado.success() || hechos == 0 {
        return Err(error!("ffmpeg no pudo decodificar {} ({estado})", entrada.display()));
    }
    Ok((hash, hechos))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
