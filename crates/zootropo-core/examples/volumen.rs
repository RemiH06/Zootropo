//! Lámina de V2.1: cada imagen inflada como una sola pieza, girando de −90° a 90°
//! (fila 1) y con inclinación de 20° (fila 2), más tiempos de preparar y dibujar.
//!
//! cargo run --release -p zootropo-core --example volumen [imagen.png ...]
//! Sale en salidas/volumen/<nombre>.png.

use std::path::Path;
use std::time::Instant;
use tiny_skia::{IntSize, Pixmap, PixmapPaint, Transform};
use zootropo_core::raster::Imagen;
use zootropo_core::volumen::{Estilo, Lienzo, Pieza, Vista};

const CELDA: u32 = 360;
const GIROS: [f64; 7] = [-90.0, -60.0, -30.0, 0.0, 30.0, 60.0, 90.0];

fn main() {
    let mut rutas: Vec<String> = std::env::args().skip(1).collect();
    if rutas.is_empty() {
        rutas = ["muestras/silueta.png", "muestras/logo.png", "muestras/dresscat.png"]
            .map(String::from)
            .to_vec();
    }
    let salida = Path::new("salidas/volumen");
    std::fs::create_dir_all(salida).unwrap();
    for ruta in &rutas {
        let img = Imagen::decodificar(&std::fs::read(ruta).unwrap()).unwrap();
        let t = Instant::now();
        let pieza = match Pieza::de_imagen(&img) {
            Ok(p) => p,
            Err(e) => {
                println!("{ruta}: {e}");
                continue;
            }
        };
        let preparar = t.elapsed();

        let mut lamina = Pixmap::new(CELDA * GIROS.len() as u32, CELDA * 2).unwrap();
        lamina.fill(tiny_skia::Color::from_rgba8(36, 33, 46, 255));
        let mut lienzo = Lienzo::new(CELDA, CELDA);
        let mut celda = vec![0u8; (CELDA * CELDA * 4) as usize];
        let estilo = Estilo::default();
        let t = Instant::now();
        for (fila, inclinacion) in [0.0, 20.0].into_iter().enumerate() {
            for (col, giro) in GIROS.into_iter().enumerate() {
                let vista = Vista {
                    giro,
                    inclinacion,
                    escala: CELDA as f64 * 0.85 / pieza.lado,
                    centro: [CELDA as f64 / 2.0; 2],
                    grosor: 1.0,
                };
                lienzo.dibujar(&pieza, &vista, &estilo, &mut celda);
                let px = Pixmap::from_vec(celda.clone(), IntSize::from_wh(CELDA, CELDA).unwrap()).unwrap();
                lamina.draw_pixmap(
                    (col as u32 * CELDA) as i32,
                    (fila as u32 * CELDA) as i32,
                    px.as_ref(),
                    &PixmapPaint::default(),
                    Transform::identity(),
                    None,
                );
            }
        }
        let dibujar = t.elapsed() / (2 * GIROS.len() as u32);

        // RNF-V2-02: promedio de 10 cuadros ya calientes, con y sin contorno.
        let medir = |ancho: u32, alto: u32, estilo: &Estilo| {
            let mut lienzo = Lienzo::new(ancho, alto);
            let mut buf = vec![0u8; (ancho * alto * 4) as usize];
            let vista = Vista {
                giro: 30.0,
                inclinacion: 0.0,
                escala: alto as f64 * 0.8 / pieza.lado,
                centro: [ancho as f64 / 2.0, alto as f64 / 2.0],
                grosor: 1.0,
            };
            lienzo.dibujar(&pieza, &vista, estilo, &mut buf);
            let t = Instant::now();
            for _ in 0..10 {
                lienzo.dibujar(&pieza, &vista, estilo, &mut buf);
            }
            t.elapsed().as_secs_f64() * 100.0
        };
        let sin_contorno = Estilo {
            contorno: 0.0,
            ..estilo
        };
        let (previa, hd) = (medir(960, 540, &estilo), medir(1920, 1080, &estilo));
        let (previa_s, hd_s) = (medir(960, 540, &sin_contorno), medir(1920, 1080, &sin_contorno));

        let nombre = Path::new(ruta).file_stem().unwrap().to_string_lossy();
        lamina.save_png(salida.join(format!("{nombre}.png"))).unwrap();
        println!(
            "{nombre}: {} triángulos, preparar {:.0} ms, celda {:.1} ms, 960x540 {previa:.1} ms ({previa_s:.1} sin contorno), 1080p {hd:.1} ms ({hd_s:.1})",
            pieza.triangulos(),
            preparar.as_secs_f64() * 1e3,
            dibujar.as_secs_f64() * 1e3,
        );
    }
}
