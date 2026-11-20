//! Genera el set de figuras de prueba en `muestras/` (SVG hechos por código, bajo la
//! licencia del repo). Cada una ejercita una parte distinta de la lectura de SVG.
//!
//!     cargo run -p zootropo-core --example muestras

use std::f64::consts::{PI, TAU};
use std::fmt::Write;

fn svg(contenido: &str) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 100 100\" width=\"1000\" height=\"1000\">\n{contenido}</svg>\n"
    )
}

/// Corazón con curvas Bézier cúbicas: prueba el aplanado de `C`.
fn corazon() -> String {
    svg(
        "  <path fill=\"#c0392b\" d=\"M50 30 C50 22 42 12 28 12 C14 12 6 24 6 36 C6 58 30 74 50 92 \
         C70 74 94 58 94 36 C94 24 86 12 72 12 C58 12 50 22 50 30 Z\"/>\n",
    )
}

/// Estrella de 5 puntas como `<polygon>`: esquinas agudas (fenómeno de Gibbs con K bajo).
fn estrella() -> String {
    let mut puntos = String::new();
    for i in 0..10 {
        let r = if i % 2 == 0 { 45.0 } else { 18.0 };
        let a = -PI / 2.0 + i as f64 * PI / 5.0;
        write!(puntos, "{:.2},{:.2} ", 50.0 + r * a.cos(), 52.0 + r * a.sin()).unwrap();
    }
    svg(&format!(
        "  <polygon fill=\"#f1c40f\" points=\"{}\"/>\n",
        puntos.trim_end()
    ))
}

/// Trébol: una hoja cerrada en coordenadas polares más un tallo abierto con `Q`.
/// Prueba varios contornos en un archivo y el manejo de trazos abiertos.
fn trebol() -> String {
    let mut d = String::new();
    let pasos = 240;
    for i in 0..pasos {
        let t = TAU * i as f64 / pasos as f64;
        // |cos(1.5 t)| da tres lóbulos; se gira para que uno apunte hacia arriba.
        let r = 14.0 + 22.0 * (1.5 * t).cos().abs();
        let a = t - PI / 2.0;
        let comando = if i == 0 { 'M' } else { 'L' };
        write!(d, "{comando}{:.2} {:.2} ", 50.0 + r * a.cos(), 44.0 + r * a.sin()).unwrap();
    }
    d.push('Z');
    svg(&format!(
        "  <path fill=\"#27ae60\" d=\"{d}\"/>\n  <path fill=\"none\" stroke=\"#1e8449\" stroke-width=\"3\" d=\"M50 58 Q52 78 64 94\"/>\n"
    ))
}

/// Círculo y elipse girada con `transform`: prueba figuras básicas y transformaciones.
fn anillos() -> String {
    svg(
        "  <circle cx=\"34\" cy=\"50\" r=\"22\" fill=\"none\" stroke=\"#2980b9\" stroke-width=\"4\"/>\n  \
         <ellipse cx=\"0\" cy=\"0\" rx=\"26\" ry=\"14\" transform=\"translate(66 50) rotate(35)\" fill=\"none\" stroke=\"#8e44ad\" stroke-width=\"4\"/>\n",
    )
}

fn main() {
    let carpeta = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../muestras");
    std::fs::create_dir_all(&carpeta).expect("crear muestras/");
    for (nombre, contenido) in [
        ("corazon", corazon()),
        ("estrella", estrella()),
        ("trebol", trebol()),
        ("anillos", anillos()),
    ] {
        let ruta = carpeta.join(format!("{nombre}.svg"));
        std::fs::write(&ruta, contenido).expect("escribir muestra");
        println!("{}", ruta.display());
    }
}
