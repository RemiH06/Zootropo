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

    /// Color a la fracción `t` entre `self` (t = 0) y `otro` (t = 1), interpolado en
    /// Oklab: el tono cambia con brillo parejo, y un rojo y un verde no pasan por un
    /// café oscuro a la mitad como en sRGB. El alfa se interpola directo.
    pub fn mezclar(self, otro: Rgba, t: f64) -> Rgba {
        if t <= 0.0 || self == otro {
            return self;
        }
        if t >= 1.0 {
            return otro;
        }
        let (a, b) = (oklab(self), oklab(otro));
        let lab = [0, 1, 2].map(|i| (1.0 - t) * a[i] + t * b[i]);
        let [r, g, b_] = desde_oklab(lab);
        let alfa = (1.0 - t) * self.0[3] as f64 + t * otro.0[3] as f64;
        Rgba([r, g, b_, alfa.round() as u8])
    }
}

/// Saturación de un color, de 0 (gris) a 1, como en HSV: cuánto le falta al canal más
/// chico para llegar al más grande.
pub fn saturacion([r, g, b, _]: [u8; 4]) -> f32 {
    let (alto, bajo) = (r.max(g).max(b), r.min(g).min(b));
    if alto == 0 { 0.0 } else { (alto - bajo) as f32 / alto as f32 }
}

// Oklab (Björn Ottosson, 2020, dominio público). Potencias y raíz cúbica de `libm`
// para que dé los mismos bits en nativo y en WASM.

fn a_lineal(c: u8) -> f64 {
    let c = c as f64 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        libm::pow((c + 0.055) / 1.055, 2.4)
    }
}

fn a_srgb(l: f64) -> u8 {
    let c = if l <= 0.003_130_8 {
        12.92 * l
    } else {
        1.055 * libm::pow(l, 1.0 / 2.4) - 0.055
    };
    (c * 255.0).round().clamp(0.0, 255.0) as u8
}

fn oklab(c: Rgba) -> [f64; 3] {
    let [r, g, b] = [c.0[0], c.0[1], c.0[2]].map(a_lineal);
    let l = libm::cbrt(0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b);
    let m = libm::cbrt(0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b);
    let s = libm::cbrt(0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b);
    [
        0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s,
        1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s,
        0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s,
    ]
}

fn desde_oklab([ll, a, b]: [f64; 3]) -> [u8; 3] {
    let cubo = |x: f64| x * x * x;
    let l = cubo(ll + 0.396_337_777_4 * a + 0.215_803_757_3 * b);
    let m = cubo(ll - 0.105_561_345_8 * a - 0.063_854_172_8 * b);
    let s = cubo(ll - 0.089_484_177_5 * a - 1.291_485_548_0 * b);
    [
        4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s,
        -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s,
        -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701_0 * s,
    ]
    .map(a_srgb)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Referencia compartida con el editor (`editor/src/pruebas/logica.test.ts`).
    #[test]
    fn mitad_de_rojo_y_azul() {
        let (rojo, azul) = (Rgba([255, 0, 0, 255]), Rgba([0, 0, 255, 255]));
        assert_eq!(rojo.mezclar(azul, 0.5).a_hex(), "#8c53a2");
    }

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

    #[test]
    fn oklab_ida_y_vuelta_exacta_en_8_bits() {
        for v in (0..=255).step_by(5) {
            for c in [[v, 0, 0], [0, v, 0], [0, 0, v], [v, v, v], [v, 255 - v, 128]] {
                assert_eq!(desde_oklab(oklab(Rgba([c[0], c[1], c[2], 255]))), c);
            }
        }
    }

    #[test]
    fn mezcla_en_los_extremos_y_a_la_mitad() {
        let (rojo, verde) = (Rgba([220, 40, 30, 255]), Rgba([30, 180, 60, 128]));
        assert_eq!(rojo.mezclar(verde, 0.0), rojo);
        assert_eq!(rojo.mezclar(verde, 1.0), verde);
        let mitad = rojo.mezclar(verde, 0.5);
        assert_eq!(mitad.0[3], 192);
        // En sRGB la mitad sería (125, 110, 45): más oscura que los dos extremos. En
        // Oklab el brillo queda entre ambos.
        let brillo = |c: Rgba| oklab(c)[0];
        assert!(brillo(mitad) > brillo(rojo).min(brillo(verde)), "{mitad:?}");
    }
}
