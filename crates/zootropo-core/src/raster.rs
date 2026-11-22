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

    /// Si un lado pasa de `lado_max`, la imagen reducida por el menor factor entero que
    /// la deja dentro, y ese factor. Cada pixel nuevo promedia un bloque de k × k con
    /// el color ponderado por el alfa, todo en enteros: mismos pixeles en nativo y en
    /// WASM. Las orillas que no completan un bloque se promedian con lo que tienen.
    pub fn reducida(&self, lado_max: u32) -> Option<(Imagen, u32)> {
        let lado = self.ancho.max(self.alto);
        if lado <= lado_max {
            return None;
        }
        let k = lado.div_ceil(lado_max);
        let (ancho, alto) = (self.ancho.div_ceil(k), self.alto.div_ceil(k));
        let mut pixeles = Vec::with_capacity(ancho as usize * alto as usize);
        for by in 0..alto {
            for bx in 0..ancho {
                let (mut rgb, mut a, mut n) = ([0u64; 3], 0u64, 0u64);
                for y in by * k..((by + 1) * k).min(self.alto) {
                    for x in bx * k..((bx + 1) * k).min(self.ancho) {
                        let p = self.pixeles[(y * self.ancho + x) as usize];
                        let pa = p[3] as u64;
                        for c in 0..3 {
                            rgb[c] += p[c] as u64 * pa;
                        }
                        a += pa;
                        n += 1;
                    }
                }
                // Redondeo al más cercano; sin alfa en el bloque, negro transparente.
                let canal = |s: u64| if a == 0 { 0 } else { ((s + a / 2) / a) as u8 };
                pixeles.push([canal(rgb[0]), canal(rgb[1]), canal(rgb[2]), ((a + n / 2) / n) as u8]);
            }
        }
        Some((Imagen { ancho, alto, pixeles }, k))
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
    let img = Imagen::nueva(ancho, alto, pixeles)?;
    // Un teléfono guarda la foto como la ve el sensor y anota en el EXIF cómo girarla.
    Ok(match decoder.exif().map(|e| orientacion(e)) {
        Some(o @ 2..=8) => orientar(&img, o),
        _ => img,
    })
}

/// Etiqueta Orientation (0x0112) del IFD0 del EXIF, que empieza en la cabecera TIFF.
/// 1 si no está o el EXIF viene roto.
fn orientacion(exif: &[u8]) -> u16 {
    let le = match exif.get(..2) {
        Some(b"II") => true,
        Some(b"MM") => false,
        _ => return 1,
    };
    let u16_en = |i: usize| exif.get(i..i + 2).map(|b| if le { u16::from_le_bytes([b[0], b[1]]) } else { u16::from_be_bytes([b[0], b[1]]) });
    let u32_en = |i: usize| {
        exif.get(i..i + 4)
            .map(|b| if le { u32::from_le_bytes([b[0], b[1], b[2], b[3]]) } else { u32::from_be_bytes([b[0], b[1], b[2], b[3]]) })
    };
    let Some(ifd) = u32_en(4).map(|v| v as usize) else { return 1 };
    let Some(n) = u16_en(ifd) else { return 1 };
    for k in 0..n as usize {
        let e = ifd + 2 + k * 12;
        if u16_en(e) == Some(0x0112) {
            // Tipo SHORT: el valor va en los primeros 2 bytes del campo de 4.
            return u16_en(e + 8).unwrap_or(1);
        }
    }
    1
}

/// La imagen como se ve con la orientación EXIF `o` (2 a 8): espejos y giros de 90°.
fn orientar(img: &Imagen, o: u16) -> Imagen {
    let (w, h) = (img.ancho, img.alto);
    let gira = o >= 5;
    let (ancho, alto) = if gira { (h, w) } else { (w, h) };
    let mut pixeles = Vec::with_capacity(img.pixeles.len());
    for y in 0..alto {
        for x in 0..ancho {
            // De cada pixel de salida, el de entrada.
            let (ix, iy) = match o {
                2 => (w - 1 - x, y),
                3 => (w - 1 - x, h - 1 - y),
                4 => (x, h - 1 - y),
                5 => (y, x),
                6 => (y, h - 1 - x),
                7 => (w - 1 - y, h - 1 - x),
                _ => (w - 1 - y, x), // 8
            };
            pixeles.push(img.pixeles[(iy * w + ix) as usize]);
        }
    }
    Imagen { ancho, alto, pixeles }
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
    fn reducir_promedia_bloques_con_alfa() {
        // 5 × 3 con lado máximo 2: factor 3, queda de 2 × 1.
        let mut pixeles = vec![[0, 0, 0, 0]; 15];
        pixeles[0] = [255, 0, 0, 255];
        pixeles[1] = [0, 0, 255, 255];
        pixeles[4] = [10, 20, 30, 255]; // la orilla: su bloque tiene 2 × 3 pixeles
        let img = Imagen { ancho: 5, alto: 3, pixeles };
        let (r, k) = img.reducida(2).unwrap();
        assert_eq!((r.ancho, r.alto, k), (2, 1, 3));
        // El color solo cuenta donde hay alfa; el alfa es el promedio del bloque.
        assert_eq!(r.pixeles[0], [128, 0, 128, 57]);
        assert_eq!(r.pixeles[1], [10, 20, 30, 43]);
        assert!(img.reducida(5).is_none());
    }

    #[test]
    fn orientacion_exif() {
        // TIFF little endian con un IFD0 de una entrada: Orientation = 6.
        let mut exif = b"II*     ".to_vec();
        exif.extend([0x12, 0x01, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0]);
        assert_eq!(orientacion(&exif), 6);
        assert_eq!(orientacion(b"MM *"), 1);
        assert_eq!(orientacion(b"basura"), 1);

        // 3 × 2: a b c / d e f.
        let px = |v: u8| [v, 0, 0, 255];
        let img = Imagen { ancho: 3, alto: 2, pixeles: (1..=6).map(px).collect() };
        let fila = |o| {
            let r = orientar(&img, o);
            (r.ancho, r.pixeles.iter().map(|p| p[0]).collect::<Vec<_>>())
        };
        // 6: girar 90° a la derecha. d a / e b / f c.
        assert_eq!(fila(6), (2, vec![4, 1, 5, 2, 6, 3]));
        // 8: girar 90° a la izquierda. c f / b e / a d.
        assert_eq!(fila(8), (2, vec![3, 6, 2, 5, 1, 4]));
        assert_eq!(fila(3), (3, vec![6, 5, 4, 3, 2, 1]));
        assert_eq!(fila(2), (3, vec![3, 2, 1, 6, 5, 4]));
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
