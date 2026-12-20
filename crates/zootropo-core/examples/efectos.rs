//! Cuánto tarda cada efecto en un cuadro de 1080 × 1920 (RNF-K-02: ≤ 20 ms).
//!
//!   cargo run --release -p zootropo-core --example efectos

use std::time::Instant;
use zootropo_core::efectos::Efectos;
use zootropo_core::raster::Imagen;

fn main() {
    let (ancho, alto) = (1080u32, 1920u32);
    let pixeles = (0..ancho * alto)
        .map(|i| {
            let (x, y) = (i % ancho, i / ancho);
            [(x % 256) as u8, (y % 256) as u8, ((x + y) % 256) as u8, 255]
        })
        .collect();
    let base = Imagen { ancho, alto, pixeles };
    let casos = [
        r#"{"brightness": 1.1}"#,
        r#"{"contrast": 1.1}"#,
        r#"{"saturation": 0.8}"#,
        r#"{"vignette": 0.35}"#,
        r#"{"grain": 0.08}"#,
        r#"{"shift": 0.004}"#,
        r#"{"halftone": 0.008}"#,
        r#"{"halftone": {"mode": "cmyk"}}"#,
        r#"{"dither": 4}"#,
        r#"{"dither": {"levels": 4, "color": true}}"#,
        r#"{"vignette": 0.35, "grain": 0.08}"#,
    ];
    for caso in casos {
        let efectos = Efectos::desde_json(caso).unwrap();
        let mut mejor = f64::MAX;
        for cuadro in 0..10 {
            let mut img = base.clone();
            let t = Instant::now();
            efectos.aplicar(&mut img, 1, cuadro);
            mejor = mejor.min(t.elapsed().as_secs_f64() * 1000.0);
        }
        println!("{mejor:7.2} ms  {caso}");
    }
}
