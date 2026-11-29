//! Lámina de la v2: la primera capa `volumen` de cada proyecto girando de −90° a 90°
//! (fila 1) y con inclinación de 20° (fila 2), con el mismo render que el CLI, más
//! tiempos de preparar y dibujar (RNF-V2-02 y RNF-V2-03).
//!
//! cargo run --release -p zootropo-core --example volumen [proyecto.zoo.json ...]
//! Sale en salidas/volumen/<nombre>.png.

use std::path::Path;
use std::time::Instant;
use tiny_skia::{Pixmap, PixmapPaint, Transform};
use zootropo_core::proyecto::{ParametrosVolumen, Proyecto, TipoCapa};
use zootropo_core::render::{Ajustes, Renderizador};

const CELDA: u32 = 360;
const GIROS: [f64; 7] = [-90.0, -60.0, -30.0, 0.0, 30.0, 60.0, 90.0];

fn main() {
    let mut rutas: Vec<String> = std::env::args().skip(1).collect();
    if rutas.is_empty() {
        rutas = [
            "ejemplos/volumen.zoo.json",
            "ejemplos/gato-piezas.zoo.json",
            "ejemplos/personaje.zoo.json",
        ]
        .map(String::from)
        .to_vec();
    }
    let salida = Path::new("salidas/volumen");
    std::fs::create_dir_all(salida).unwrap();
    for ruta in &rutas {
        let ruta = Path::new(ruta);
        let mut proyecto = Proyecto::cargar(ruta).unwrap();
        let assets = proyecto.leer_assets(ruta.parent().unwrap()).unwrap();
        // La primera toma con una capa volumen; sin pistas, el giro lo pone la lámina.
        let toma_id = proyecto
            .tomas()
            .find(|t| t.capas.iter().any(|c| c.tipo == TipoCapa::Volumen))
            .expect("el proyecto no tiene capas volumen")
            .id
            .clone();
        for capa in &mut toma(&mut proyecto, &toma_id).capas {
            capa.pistas.clear();
            capa.parametros.escala = 0.85;
        }
        let ajustes = |ancho, alto| Ajustes {
            resolucion: [ancho, alto],
            fps: 24,
        };

        let t = Instant::now();
        let mut r = Renderizador::preparar(&proyecto, &toma_id, &assets, ajustes(CELDA, CELDA)).unwrap();
        let preparar = t.elapsed();

        let mut lamina = Pixmap::new(CELDA * GIROS.len() as u32, CELDA * 2).unwrap();
        let t = Instant::now();
        for (fila, inclinacion) in [0.0, 20.0].into_iter().enumerate() {
            for (col, giro) in GIROS.into_iter().enumerate() {
                let v = volumen(&mut proyecto, &toma_id);
                v.giro = giro;
                v.inclinacion = inclinacion;
                assert!(r.retocar(&proyecto, &toma_id, ajustes(CELDA, CELDA)).unwrap());
                lamina.draw_pixmap(
                    (col as u32 * CELDA) as i32,
                    (fila as u32 * CELDA) as i32,
                    r.dibujar(0).as_ref(),
                    &PixmapPaint::default(),
                    Transform::identity(),
                    None,
                );
            }
        }
        let celda = t.elapsed() / (2 * GIROS.len() as u32);

        // Promedio de 10 cuadros a 30° ya calientes.
        volumen(&mut proyecto, &toma_id).giro = 30.0;
        let mut medir = |ancho: u32, alto: u32| {
            assert!(r.retocar(&proyecto, &toma_id, ajustes(ancho, alto)).unwrap());
            r.dibujar(0);
            let t = Instant::now();
            for _ in 0..10 {
                r.dibujar(0);
            }
            t.elapsed().as_secs_f64() * 100.0
        };
        let (previa, hd) = (medir(960, 540), medir(1920, 1080));

        let nombre = ruta.file_name().unwrap().to_string_lossy().replace(".zoo.json", "");
        lamina.save_png(salida.join(format!("{nombre}.png"))).unwrap();
        println!(
            "{nombre}: preparar {:.0} ms, celda {:.1} ms, 960x540 {previa:.1} ms, 1080p {hd:.1} ms",
            preparar.as_secs_f64() * 1e3,
            celda.as_secs_f64() * 1e3,
        );
    }
}

fn toma<'a>(p: &'a mut Proyecto, id: &str) -> &'a mut zootropo_core::proyecto::Toma {
    p.escenas
        .iter_mut()
        .flat_map(|e| &mut e.tomas)
        .find(|t| t.id == id)
        .unwrap()
}

fn volumen<'a>(p: &'a mut Proyecto, id: &str) -> &'a mut ParametrosVolumen {
    toma(p, id).capas.iter_mut().find_map(|c| c.volumen.as_mut()).unwrap()
}
