//! Lectura de imágenes raster (PNG y JPG) a RGBA de 8 bits sin premultiplicar.
//!
//! El formato se reconoce por los primeros bytes, no por la extensión. Los dos
//! decodificadores son Rust puro y sin SIMD, así que dan los mismos pixeles en
//! nativo y en WASM.

use crate::{Result, error};
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

/// Lado máximo aceptado. 8192 px cubre de sobra un 4K y acota la memoria (256 MB en RGBA).
pub const LADO_MAXIMO: u32 = 8192;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Formato {
    Svg,
    Png,
    Jpg,
}

impl Formato {
    /// Lo que no es PNG ni JPG se intenta leer como SVG.
    pub fn de(datos: &[u8]) -> Formato {
        if datos.starts_with(b"\x89PNG\r\n\x1a\n") {
            Formato::Png
        } else if datos.starts_with(&[0xFF, 0xD8, 0xFF]) {
            Formato::Jpg
        } else {
            Formato::Svg
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Imagen {
    pub ancho: u32,
    pub alto: u32,
    /// Fila por fila, de arriba abajo.
    pub pixeles: Vec<[u8; 4]>,
}

impl Imagen {
    pub fn decodificar(datos: &[u8]) -> Result<Imagen> {
        match Formato::de(datos) {
            Formato::Png => png(datos),
            Formato::Jpg => jpg(datos),
            Formato::Svg => Err(error!("no es PNG ni JPG")),
        }
    }

    fn nueva(ancho: u32, alto: u32, pixeles: Vec<[u8; 4]>) -> Result<Imagen> {
        debug_assert_eq!(pixeles.len(), ancho as usize * alto as usize);
        Ok(Imagen { ancho, alto, pixeles })
    }
}

fn revisar_tamano(ancho: u32, alto: u32) -> Result<()> {
    if ancho == 0 || alto == 0 || ancho > LADO_MAXIMO || alto > LADO_MAXIMO {
        return Err(error!(
            "imagen de {ancho}x{alto}: cada lado debe ir de 1 a {LADO_MAXIMO} px"
        ));
    }
    Ok(())
}

fn png(datos: &[u8]) -> Result<Imagen> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(datos));
    // Paleta y gris de pocos bits a 8 bits; 16 bits a 8.
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut lector = decoder.read_info().map_err(|e| error!("PNG inválido: {e}"))?;
    let (ancho, alto) = (lector.info().width, lector.info().height);
    revisar_tamano(ancho, alto)?;
    let tamano = lector
        .output_buffer_size()
        .ok_or_else(|| error!("PNG demasiado grande"))?;
    let mut buffer = vec![0; tamano];
    let info = lector
        .next_frame(&mut buffer)
        .map_err(|e| error!("PNG inválido: {e}"))?;
    let bytes = &buffer[..info.buffer_size()];
    let pixeles: Vec<[u8; 4]> = match info.color_type {
        png::ColorType::Rgba => bytes.chunks_exact(4).map(|p| [p[0], p[1], p[2], p[3]]).collect(),
        png::ColorType::Rgb => bytes.chunks_exact(3).map(|p| [p[0], p[1], p[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => bytes.chunks_exact(2).map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        png::ColorType::Grayscale => bytes.iter().map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return Err(error!("PNG con paleta sin expandir")),
    };
    Imagen::nueva(ancho, alto, pixeles)
}

fn jpg(datos: &[u8]) -> Result<Imagen> {
    let opciones = DecoderOptions::default()
        .jpeg_set_out_colorspace(ColorSpace::RGB)
        .set_max_width(LADO_MAXIMO as usize)
        .set_max_height(LADO_MAXIMO as usize);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(datos), opciones);
    let bytes = decoder.decode().map_err(|e| error!("JPG inválido: {e:?}"))?;
    let info = decoder.info().ok_or_else(|| error!("JPG sin encabezado"))?;
    let (ancho, alto) = (info.width as u32, info.height as u32);
    revisar_tamano(ancho, alto)?;
    let pixeles = bytes.chunks_exact(3).map(|p| [p[0], p[1], p[2], 255]).collect();
    Imagen::nueva(ancho, alto, pixeles)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reconoce_formato_por_bytes() {
        assert_eq!(Formato::de(b"\x89PNG\r\n\x1a\nresto"), Formato::Png);
        assert_eq!(Formato::de(&[0xFF, 0xD8, 0xFF, 0xE0]), Formato::Jpg);
        assert_eq!(Formato::de(b"<svg"), Formato::Svg);
    }

    #[test]
    fn png_de_prueba() {
        let img = Imagen::decodificar(include_bytes!("../../../muestras/dresscat.png")).unwrap();
        assert_eq!((img.ancho, img.alto), (868, 556));
        // Esquina: papel blanco.
        assert_eq!(img.pixeles[0][..3], [255, 255, 255]);
    }

    #[test]
    fn basura_falla_sin_panico() {
        assert!(Imagen::decodificar(b"\x89PNG\r\n\x1a\nbasura").is_err());
        assert!(Imagen::decodificar(&[0xFF, 0xD8, 0xFF, 0x00, 0x01]).is_err());
    }
}
