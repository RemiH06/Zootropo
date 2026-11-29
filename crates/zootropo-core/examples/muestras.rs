//! Genera el set de figuras de prueba en `muestras/` (SVG y PNG hechos por código,
//! bajo la licencia del repo). Cada una ejercita una parte distinta de la lectura de
//! SVG o de la vectorización.
//!
//!     cargo run -p zootropo-core --example muestras
//!
//! `ilustracion.jpg` no sale de aquí: es `ilustracion.png` guardada como JPG con
//! Pillow (calidad 90), para probar la lectura de JPG y el ruido de compresión.

use std::f64::consts::{PI, TAU};
use std::fmt::Write;
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Stroke, Transform};
use zootropo_core::ora::{self, CapaOra};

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

fn pintura(hex: u32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255);
    p.anti_alias = true;
    p
}

fn rellenar(lienzo: &mut Pixmap, pb: PathBuilder, color: u32) {
    let path = pb.finish().expect("figura válida");
    lienzo.fill_path(&path, &pintura(color), FillRule::Winding, Transform::identity(), None);
}

fn circulo(lienzo: &mut Pixmap, x: f32, y: f32, r: f32, color: u32) {
    let mut pb = PathBuilder::new();
    pb.push_circle(x, y, r);
    rellenar(lienzo, pb, color);
}

fn poligono(lienzo: &mut Pixmap, puntos: &[(f32, f32)], color: u32) {
    let mut pb = PathBuilder::new();
    pb.move_to(puntos[0].0, puntos[0].1);
    for &(x, y) in &puntos[1..] {
        pb.line_to(x, y);
    }
    pb.close();
    rellenar(lienzo, pb, color);
}

/// Silueta negra de un gato sentado sobre blanco, 1024 px, con los ojos como huecos.
/// Prueba RF-02: curvas, picos (orejas), una cola fina y huecos.
fn silueta() -> Pixmap {
    let mut l = Pixmap::new(1024, 1024).unwrap();
    l.fill(Color::WHITE);
    let negro = 0x111111;
    // Cuerpo: gota con curvas cúbicas.
    let mut pb = PathBuilder::new();
    pb.move_to(512.0, 380.0);
    pb.cubic_to(700.0, 400.0, 760.0, 700.0, 720.0, 900.0);
    pb.line_to(304.0, 900.0);
    pb.cubic_to(264.0, 700.0, 324.0, 400.0, 512.0, 380.0);
    pb.close();
    rellenar(&mut l, pb, negro);
    // Cabeza y orejas.
    circulo(&mut l, 512.0, 300.0, 150.0, negro);
    poligono(&mut l, &[(380.0, 230.0), (400.0, 90.0), (480.0, 170.0)], negro);
    poligono(&mut l, &[(644.0, 230.0), (624.0, 90.0), (544.0, 170.0)], negro);
    // Cola: trazo grueso curvo.
    let mut cola = PathBuilder::new();
    cola.move_to(700.0, 870.0);
    cola.cubic_to(880.0, 860.0, 900.0, 640.0, 820.0, 560.0);
    let cola = cola.finish().unwrap();
    let trazo = Stroke {
        width: 40.0,
        line_cap: tiny_skia::LineCap::Round,
        ..Stroke::default()
    };
    l.stroke_path(&cola, &pintura(negro), &trazo, Transform::identity(), None);
    // Ojos: huecos.
    circulo(&mut l, 455.0, 290.0, 28.0, 0xffffff);
    circulo(&mut l, 569.0, 290.0, 28.0, 0xffffff);
    l
}

/// Paisaje plano de 6 colores, 1024x768: cielo, sol, cerro, muro, techo, puerta y ventana.
/// Prueba RF-03 (N colores) y regiones que se tocan entre sí.
fn ilustracion() -> Pixmap {
    let mut l = Pixmap::new(1024, 768).unwrap();
    l.fill(Color::from_rgba8(0x8e, 0xca, 0xe6, 255));
    circulo(&mut l, 820.0, 150.0, 80.0, 0xffb703);
    let mut cerro = PathBuilder::new();
    cerro.move_to(0.0, 560.0);
    cerro.cubic_to(300.0, 380.0, 700.0, 420.0, 1024.0, 520.0);
    cerro.line_to(1024.0, 768.0);
    cerro.line_to(0.0, 768.0);
    cerro.close();
    rellenar(&mut l, cerro, 0x2a9d8f);
    poligono(
        &mut l,
        &[(300.0, 400.0), (620.0, 400.0), (620.0, 640.0), (300.0, 640.0)],
        0xe9c46a,
    );
    poligono(&mut l, &[(270.0, 405.0), (460.0, 250.0), (650.0, 405.0)], 0xe76f51);
    poligono(
        &mut l,
        &[(420.0, 500.0), (500.0, 500.0), (500.0, 640.0), (420.0, 640.0)],
        0x264653,
    );
    poligono(
        &mut l,
        &[(530.0, 450.0), (590.0, 450.0), (590.0, 510.0), (530.0, 510.0)],
        0x264653,
    );
    l
}

/// Logo de 512 px sobre fondo transparente: anillo rojo y estrella oscura.
/// Prueba el canal alfa (lo transparente nunca se traza).
fn logo() -> Pixmap {
    let mut l = Pixmap::new(512, 512).unwrap();
    let mut anillo = PathBuilder::new();
    anillo.push_circle(256.0, 256.0, 210.0);
    anillo.push_circle(256.0, 256.0, 170.0);
    let anillo = anillo.finish().unwrap();
    l.fill_path(
        &anillo,
        &pintura(0xc0392b),
        FillRule::EvenOdd,
        Transform::identity(),
        None,
    );
    let estrella: Vec<(f32, f32)> = (0..10)
        .map(|i| {
            let r = if i % 2 == 0 { 140.0 } else { 58.0 };
            let a = -PI / 2.0 + i as f64 * PI / 5.0;
            ((256.0 + r * a.cos()) as f32, (262.0 + r * a.sin()) as f32)
        })
        .collect();
    poligono(&mut l, &estrella, 0x2c3e50);
    l
}

/// Una capa transparente de 1024 px con lo que dibuje `f`.
fn capa(nombre: &str, f: impl FnOnce(&mut Pixmap)) -> CapaOra {
    let mut l = Pixmap::new(1024, 1024).unwrap();
    f(&mut l);
    CapaOra {
        nombre: nombre.into(),
        x: 0,
        y: 0,
        visible: true,
        png: l.encode_png().unwrap(),
    }
}

/// Relleno con contorno de tinta, como lo entintaría alguien a mano.
fn entintado(l: &mut Pixmap, pb: PathBuilder, relleno: u32) {
    let path = pb.finish().expect("figura válida");
    l.fill_path(&path, &pintura(relleno), FillRule::Winding, Transform::identity(), None);
    let trazo = Stroke {
        width: 6.0,
        ..Stroke::default()
    };
    l.stroke_path(&path, &pintura(0x2a2030), &trazo, Transform::identity(), None);
}

fn ovalo(cx: f32, cy: f32, rx: f32, ry: f32) -> PathBuilder {
    let mut pb = PathBuilder::new();
    pb.push_oval(tiny_skia::Rect::from_ltrb(cx - rx, cy - ry, cx + rx, cy + ry).unwrap());
    pb
}

fn triangulo(p: [(f32, f32); 3]) -> PathBuilder {
    let mut pb = PathBuilder::new();
    pb.move_to(p[0].0, p[0].1);
    pb.line_to(p[1].0, p[1].1);
    pb.line_to(p[2].0, p[2].1);
    pb.close();
    pb
}

/// Ojos con pupila: un detalle, no se infla.
fn ojos(l: &mut Pixmap, izq: (f32, f32), der: (f32, f32), r: f32) {
    for (x, y) in [izq, der] {
        entintado(l, ovalo(x, y, r, r * 1.25), 0xffffff);
        circulo(l, x + r * 0.15, y + r * 0.2, r * 0.5, 0x2a2030);
    }
}

/// Personaje original por código para la v2 (RF-V2-01): 9 piezas y 2 detalles, en
/// capas de arriba a abajo como las guarda Krita.
fn personaje() -> Vec<CapaOra> {
    let piel = 0xeda97a;
    let cafe = 0xc98060;
    vec![
        capa("detalle ojos", |l| ojos(l, (430.0, 330.0), (540.0, 330.0), 22.0)),
        capa("detalle boca", |l| {
            let mut pb = PathBuilder::new();
            pb.move_to(455.0, 395.0);
            pb.quad_to(485.0, 425.0, 515.0, 395.0);
            let trazo = Stroke {
                width: 7.0,
                line_cap: tiny_skia::LineCap::Round,
                ..Stroke::default()
            };
            l.stroke_path(&pb.finish().unwrap(), &pintura(0x2a2030), &trazo, Transform::identity(), None);
        }),
        capa("cabeza", |l| entintado(l, ovalo(485.0, 350.0, 150.0, 135.0), piel)),
        capa("brazo derecho", |l| entintado(l, ovalo(660.0, 600.0, 55.0, 75.0), cafe)),
        capa("cuerpo", |l| entintado(l, ovalo(485.0, 620.0, 115.0, 160.0), 0x7a97c9)),
        capa("pierna derecha", |l| entintado(l, ovalo(560.0, 830.0, 45.0, 90.0), cafe)),
        capa("pierna izquierda", |l| entintado(l, ovalo(410.0, 830.0, 45.0, 90.0), cafe)),
        capa("oreja derecha", |l| entintado(l, triangulo([(570.0, 260.0), (640.0, 110.0), (650.0, 290.0)]), piel)),
        capa("oreja izquierda", |l| entintado(l, triangulo([(400.0, 260.0), (330.0, 110.0), (320.0, 290.0)]), piel)),
        capa("brazo izquierdo", |l| entintado(l, ovalo(310.0, 600.0, 55.0, 75.0), cafe)),
        capa("cola", |l| entintado(l, ovalo(720.0, 720.0, 170.0, 40.0), cafe)),
    ]
}

/// El gato de `silueta` partido en piezas y con color (V2.2): cola, cuerpo, orejas,
/// cabeza y los ojos como detalle.
fn gato_partido() -> Vec<CapaOra> {
    let pelo = 0xd9925a;
    vec![
        capa("detalle ojos", |l| ojos(l, (455.0, 290.0), (569.0, 290.0), 26.0)),
        capa("cabeza", |l| circulo(l, 512.0, 300.0, 150.0, pelo)),
        capa("oreja derecha", |l| poligono(l, &[(644.0, 230.0), (624.0, 90.0), (544.0, 170.0)], 0xc47e48)),
        capa("oreja izquierda", |l| poligono(l, &[(380.0, 230.0), (400.0, 90.0), (480.0, 170.0)], 0xc47e48)),
        capa("cuerpo", |l| {
            let mut pb = PathBuilder::new();
            pb.move_to(512.0, 380.0);
            pb.cubic_to(700.0, 400.0, 760.0, 700.0, 720.0, 900.0);
            pb.line_to(304.0, 900.0);
            pb.cubic_to(264.0, 700.0, 324.0, 400.0, 512.0, 380.0);
            pb.close();
            rellenar(l, pb, pelo);
        }),
        capa("cola", |l| {
            let mut cola = PathBuilder::new();
            cola.move_to(700.0, 870.0);
            cola.cubic_to(880.0, 860.0, 900.0, 640.0, 820.0, 560.0);
            let trazo = Stroke {
                width: 40.0,
                line_cap: tiny_skia::LineCap::Round,
                ..Stroke::default()
            };
            l.stroke_path(&cola.finish().unwrap(), &pintura(0xc47e48), &trazo, Transform::identity(), None);
        }),
    ]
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
    for (nombre, capas) in [("personaje", personaje()), ("gato-piezas", gato_partido())] {
        let ruta = carpeta.join(format!("{nombre}.ora"));
        std::fs::write(&ruta, ora::escribir([1024, 1024], &capas)).expect("escribir muestra");
        println!("{}", ruta.display());
    }
    for (nombre, imagen) in [("silueta", silueta()), ("ilustracion", ilustracion()), ("logo", logo())] {
        let ruta = carpeta.join(format!("{nombre}.png"));
        imagen.save_png(&ruta).expect("escribir muestra");
        println!("{}", ruta.display());
    }
}
