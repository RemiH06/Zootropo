//! Colores del proyecto en texto (`#rrggbb` o `#rrggbbaa`).

use crate::{Result, error};

/// Color en sRGB de 8 bits por canal, sin premultiplicar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgba(pub [u8; 4]);

impl Rgba {
    pub fn desde_hex(texto: &str) -> Result<Rgba> {
        let hex = texto
            .strip_prefix('#')
            .filter(|h| (h.len() == 6 || h.len() == 8) && h.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or_else(|| error!("color inválido «{texto}»: se espera #rrggbb o #rrggbbaa"))?;
        let canal = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).expect("ya validado");
        let alfa = if hex.len() == 8 { canal(6) } else { 255 };
        Ok(Rgba([canal(0), canal(2), canal(4), alfa]))
    }

    /// `#rrggbb`, o `#rrggbbaa` si no es opaco.
    pub fn a_hex(self) -> String {
        let [r, g, b, a] = self.0;
        if a == 255 {
            format!("#{r:02x}{g:02x}{b:02x}")
        } else {
            format!("#{r:02x}{g:02x}{b:02x}{a:02x}")
        }
    }

    pub fn a_skia(self) -> tiny_skia::Color {
        let [r, g, b, a] = self.0;
        tiny_skia::Color::from_rgba8(r, g, b, a)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_hex_con_y_sin_alfa() {
        assert_eq!(Rgba::desde_hex("#ff8000").unwrap(), Rgba([255, 128, 0, 255]));
        assert_eq!(Rgba::desde_hex("#0000ff80").unwrap(), Rgba([0, 0, 255, 128]));
        assert!(Rgba::desde_hex("ff8000").is_err());
        assert!(Rgba::desde_hex("#ff80").is_err());
        assert!(Rgba::desde_hex("#gg8000").is_err());
        assert_eq!(Rgba([255, 128, 0, 255]).a_hex(), "#ff8000");
        assert_eq!(Rgba([0, 0, 255, 128]).a_hex(), "#0000ff80");
    }
}
