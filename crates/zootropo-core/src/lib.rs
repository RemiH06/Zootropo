//! Núcleo de Zootropo: formato de proyecto, contornos, Fourier, pistas y dibujo de cuadros.
//!
//! No depende de interfaz, de ffmpeg ni de la red (RNF-09). El CLI y el editor lo usan igual.

pub mod capas;
pub mod cine;
pub mod color;
pub mod contorno;
pub mod efectos;
pub mod fourier;
mod hilos;
pub mod morph;
pub mod ora;
pub mod pistas;
pub mod proyecto;
pub mod raster;
pub mod render;
mod ruido;
pub mod vectorizar;
pub mod volumen;

use std::fmt;

/// Error del núcleo: un mensaje en español listo para mostrarse.
#[derive(Debug, Clone, PartialEq)]
pub struct Error(pub String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

/// Atajo para construir un `Error` con `format!`.
#[macro_export]
macro_rules! error {
    ($($arg:tt)*) => { $crate::Error(format!($($arg)*)) };
}

/// SHA-256 en hexadecimal, con prefijo `sha256:` como se guarda en el proyecto.
pub fn sha256(datos: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let resumen = Sha256::digest(datos);
    let mut hex = String::with_capacity(7 + 64);
    hex.push_str("sha256:");
    for byte in resumen.iter() {
        hex.push_str(&format!("{byte:02x}"));
    }
    hex
}
