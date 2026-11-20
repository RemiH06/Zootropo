//! Codificación de video con ffmpeg como proceso aparte: le llegan los cuadros RGBA
//! por stdin, uno tras otro, sin pasar por disco.

use std::io::Write;
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use zootropo_core::{Result, error};

pub struct Codificador {
    hijo: Child,
    entrada: Option<ChildStdin>,
}

impl Codificador {
    pub fn abrir(salida: &Path, [ancho, alto]: [u32; 2], fps: u32) -> Result<Codificador> {
        let extension = salida.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
        let codec: &[&str] = match extension.as_deref() {
            Some("mp4") => &[
                "-c:v",
                "libx264",
                "-preset",
                "medium",
                "-crf",
                "18",
                "-movflags",
                "+faststart",
            ],
            // AV1 con SVT-AV1: en Aerilate codifica 10 s a 1080p en ~8 s; VP9 tarda ~28 s.
            Some("webm") => &["-c:v", "libsvtav1", "-preset", "8", "-crf", "32"],
            _ => return Err(error!("--salida debe terminar en .mp4 o .webm")),
        };
        if let Some(carpeta) = salida.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(carpeta).map_err(|e| error!("no se pudo crear {}: {e}", carpeta.display()))?;
        }
        let tamano = format!("{ancho}x{alto}");
        let fps = fps.to_string();
        let mut comando = Command::new("ffmpeg");
        comando
            .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y"])
            .args([
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
                "-s",
                &tamano,
                "-framerate",
                &fps,
                "-i",
                "-",
            ])
            // RGB a YUV con la matriz BT.709 y etiquetado igual, para que los reproductores no cambien los colores.
            .args(["-vf", "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p"])
            .args([
                "-colorspace",
                "bt709",
                "-color_primaries",
                "bt709",
                "-color_trc",
                "bt709",
                "-color_range",
                "tv",
            ])
            .args(codec)
            // Sin fecha ni versión del codificador en el archivo: mismo proyecto, mismo video.
            .args(["-map_metadata", "-1", "-fflags", "+bitexact", "-flags:v", "+bitexact"])
            .arg(salida)
            // SVT-AV1 escribe su banner directo a stderr aunque ffmpeg vaya en silencio.
            .env("SVT_LOG", "1")
            .stdin(Stdio::piped());
        let mut hijo = comando
            .spawn()
            .map_err(|e| error!("no se pudo ejecutar ffmpeg ({e}); instálalo y ponlo en el PATH"))?;
        let entrada = hijo.stdin.take();
        Ok(Codificador { hijo, entrada })
    }

    pub fn escribir(&mut self, rgba: &[u8]) -> Result<()> {
        let entrada = self.entrada.as_mut().expect("abierto hasta cerrar");
        if let Err(e) = entrada.write_all(rgba) {
            // Si ffmpeg murió, su código de salida explica más que el tubo roto.
            let estado = self.hijo.wait().map(|s| s.to_string()).unwrap_or_default();
            return Err(error!(
                "ffmpeg dejó de recibir cuadros ({e}; {estado}); revisa su mensaje arriba"
            ));
        }
        Ok(())
    }

    pub fn cerrar(mut self) -> Result<()> {
        drop(self.entrada.take()); // fin de archivo: ffmpeg termina de escribir
        let estado = self
            .hijo
            .wait()
            .map_err(|e| error!("no se pudo esperar a ffmpeg: {e}"))?;
        if !estado.success() {
            return Err(error!("ffmpeg terminó con {estado}"));
        }
        Ok(())
    }
}
