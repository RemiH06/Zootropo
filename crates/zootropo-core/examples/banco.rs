//! Banco de vectorización: corre los dos modos sobre todas las imágenes de una carpeta
//! y deja, por imagen, una lámina original | regiones | línea, más una tabla con
//! tiempos, conteos y el error de color de la reconstrucción por regiones.
//!
//!     cargo run --release -p zootropo-core --example banco -- muestras/externas salidas/banco [colores]
//!
//! La reconstrucción por regiones se hace con el fondo incluido, para medir cuánto se
//! parece la imagen entera. El error es el promedio de |diferencia| por canal (0 a 255).

use std::path::Path;
use std::time::Instant;
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform};
use zootropo_core::contorno::Figura;
use zootropo_core::raster::Imagen;
use zootropo_core::vectorizar::{Modo, ParametrosVectorizacion, vectorizar};

/// Alto de cada panel de la lámina.
const ALTO_PANEL: f32 = 360.0;

fn ruta(pb: &mut PathBuilder, f: &Figura) {
    for c in &f.contornos {
        pb.move_to(c.puntos[0][0] as f32, c.puntos[0][1] as f32);
        for q in &c.puntos[1..] {
            pb.line_to(q[0] as f32, q[1] as f32);
        }
        if c.cerrado {
            pb.close();
        }
    }
}

fn rellenar(figuras: &[Figura], ancho: u32, alto: u32) -> Pixmap {
    let mut l = Pixmap::new(ancho, alto).unwrap();
    l.fill(Color::WHITE);
    for f in figuras {
        let mut pb = PathBuilder::new();
        ruta(&mut pb, f);
        let Some(path) = pb.finish() else { continue };
        let [r, g, b, _] = f.color.unwrap().0;
        let mut paint = Paint::default();
        paint.set_color_rgba8(r, g, b, 255);
        paint.anti_alias = true;
        l.fill_path(&path, &paint, FillRule::EvenOdd, Transform::identity(), None);
    }
    l
}

fn trazar(figuras: &[Figura], ancho: u32, alto: u32) -> Pixmap {
    let mut l = Pixmap::new(ancho, alto).unwrap();
    l.fill(Color::WHITE);
    let mut pb = PathBuilder::new();
    for f in figuras {
        ruta(&mut pb, f);
    }
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color_rgba8(20, 20, 20, 255);
        paint.anti_alias = true;
        let grosor = (ancho.max(alto) as f32 / 400.0).max(1.0);
        let trazo = Stroke {
            width: grosor,
            line_cap: tiny_skia::LineCap::Round,
            line_join: tiny_skia::LineJoin::Round,
            ..Stroke::default()
        };
        l.stroke_path(&path, &paint, &trazo, Transform::identity(), None);
    }
    l
}

/// La imagen sobre blanco, como pixmap.
fn original(img: &Imagen) -> Pixmap {
    let mut l = Pixmap::new(img.ancho, img.alto).unwrap();
    for (p, q) in l.pixels_mut().iter_mut().zip(&img.pixeles) {
        let sobre_blanco = |c: u8| ((c as u32 * q[3] as u32 + 255 * (255 - q[3] as u32)) / 255) as u8;
        *p =
            tiny_skia::PremultipliedColorU8::from_rgba(sobre_blanco(q[0]), sobre_blanco(q[1]), sobre_blanco(q[2]), 255)
                .unwrap();
    }
    l
}

fn error_medio(a: &Pixmap, b: &Pixmap) -> f64 {
    let suma: u64 = a
        .data()
        .chunks_exact(4)
        .zip(b.data().chunks_exact(4))
        .map(|(p, q)| (0..3).map(|k| p[k].abs_diff(q[k]) as u64).sum::<u64>())
        .sum();
    suma as f64 / (a.width() as f64 * a.height() as f64 * 3.0)
}

fn lamina(paneles: &[&Pixmap]) -> Pixmap {
    let escala = ALTO_PANEL / paneles[0].height() as f32;
    let ancho_panel = (paneles[0].width() as f32 * escala).ceil() as u32;
    let mut l = Pixmap::new(
        ancho_panel * paneles.len() as u32 + 8 * (paneles.len() as u32 - 1),
        ALTO_PANEL as u32,
    )
    .unwrap();
    l.fill(Color::from_rgba8(60, 60, 60, 255));
    for (i, p) in paneles.iter().enumerate() {
        let x = (i as u32 * (ancho_panel + 8)) as f32;
        let calidad = PixmapPaint {
            quality: tiny_skia::FilterQuality::Bicubic,
            ..PixmapPaint::default()
        };
        l.draw_pixmap(
            0,
            0,
            p.as_ref(),
            &calidad,
            Transform::from_row(escala, 0.0, 0.0, escala, x, 0.0),
            None,
        );
    }
    l
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let entrada = Path::new(args.first().map_or("muestras/externas", String::as_str));
    let salida = Path::new(args.get(1).map_or("salidas/banco", String::as_str));
    let colores: u32 = args.get(2).map_or(8, |c| c.parse().expect("colores"));
    std::fs::create_dir_all(salida).unwrap();

    let mut archivos: Vec<_> = std::fs::read_dir(entrada)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file())
        .collect();
    archivos.sort();

    println!("| imagen | px | regiones ms | figuras | contornos | puntos | error | línea ms | trazos |");
    println!("|---|---|---|---|---|---|---|---|---|");
    for archivo in archivos {
        let nombre = archivo.file_stem().unwrap().to_string_lossy().to_string();
        let Ok(img) = Imagen::decodificar(&std::fs::read(&archivo).unwrap()) else {
            continue;
        };
        let regiones = ParametrosVectorizacion {
            colores,
            omitir_fondo: false,
            ..ParametrosVectorizacion::por_modo(Modo::Regiones)
        };
        let t = Instant::now();
        let figuras = vectorizar(&img, &regiones).unwrap_or_default();
        let ms_regiones = t.elapsed().as_millis();
        let t = Instant::now();
        let trazos = vectorizar(&img, &ParametrosVectorizacion::por_modo(Modo::Linea)).unwrap_or_default();
        let ms_linea = t.elapsed().as_millis();

        let fuente = original(&img);
        let relleno = rellenar(&figuras, img.ancho, img.alto);
        let lineas = trazar(&trazos, img.ancho, img.alto);
        let contornos: usize = figuras.iter().map(|f| f.contornos.len()).sum();
        let puntos: usize = figuras.iter().flat_map(|f| &f.contornos).map(|c| c.puntos.len()).sum();
        println!(
            "| {nombre} | {}x{} | {ms_regiones} | {} | {contornos} | {puntos} | {:.1} | {ms_linea} | {} |",
            img.ancho,
            img.alto,
            figuras.len(),
            error_medio(&fuente, &relleno),
            trazos.len()
        );
        lamina(&[&fuente, &relleno, &lineas])
            .save_png(salida.join(format!("{nombre}.png")))
            .unwrap();
    }
}
