//! Criterios de aceptación de la vectorización (iteración 2) con las muestras del repo.

use std::collections::BTreeSet;
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};
use zootropo_core::contorno::Figura;
use zootropo_core::raster::Imagen;
use zootropo_core::vectorizar::{Modo, ParametrosVectorizacion, vectorizar};

fn muestra(nombre: &str) -> Imagen {
    let ruta = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../muestras")
        .join(nombre);
    Imagen::decodificar(&std::fs::read(ruta).unwrap()).unwrap()
}

fn regiones(colores: u32) -> ParametrosVectorizacion {
    ParametrosVectorizacion {
        colores,
        ..ParametrosVectorizacion::por_modo(Modo::Regiones)
    }
}

/// Rellena las figuras (par-impar) en un lienzo del tamaño de la imagen y devuelve qué
/// pixeles quedaron cubiertos en más de la mitad.
fn rasterizar(figuras: &[Figura], ancho: u32, alto: u32) -> Vec<bool> {
    let mut lienzo = Pixmap::new(ancho, alto).unwrap();
    let mut paint = Paint::default();
    paint.set_color_rgba8(0, 0, 0, 255);
    paint.anti_alias = true;
    for f in figuras {
        let mut pb = PathBuilder::new();
        for c in &f.contornos {
            pb.move_to(c.puntos[0][0] as f32, c.puntos[0][1] as f32);
            for q in &c.puntos[1..] {
                pb.line_to(q[0] as f32, q[1] as f32);
            }
            pb.close();
        }
        lienzo.fill_path(
            &pb.finish().unwrap(),
            &paint,
            FillRule::EvenOdd,
            Transform::identity(),
            None,
        );
    }
    lienzo.pixels().iter().map(|p| p.alpha() >= 128).collect()
}

fn iou(a: &[bool], b: &[bool]) -> f64 {
    let interseccion = a.iter().zip(b).filter(|(x, y)| **x && **y).count();
    let union = a.iter().zip(b).filter(|(x, y)| **x || **y).count();
    interseccion as f64 / union as f64
}

/// RF-02: la silueta B/N de 1024 px, vectorizada y rasterizada de vuelta, coincide con
/// la original con IoU ≥ 0.98.
#[test]
fn silueta_vuelve_con_iou_de_98() {
    let img = muestra("silueta.png");
    assert_eq!((img.ancho, img.alto), (1024, 1024));
    let original: Vec<bool> = img
        .pixeles
        .iter()
        .map(|p| (p[0] as u32 + p[1] as u32 + p[2] as u32) < 3 * 128)
        .collect();
    let figuras = vectorizar(&img, &regiones(2)).unwrap();
    // Un gato con dos ojos: un borde exterior y dos huecos.
    assert_eq!(figuras.len(), 1);
    assert_eq!(figuras[0].contornos.len(), 3);
    let vuelta = rasterizar(&figuras, img.ancho, img.alto);
    let iou = iou(&original, &vuelta);
    assert!(iou >= 0.98, "IoU = {iou}");
    eprintln!("IoU silueta = {iou:.5}");
}

/// RF-03: con N colores salen como máximo N rellenos, y cada región es su propia figura.
#[test]
fn ilustracion_respeta_n_colores() {
    let img = muestra("ilustracion.png");
    for n in [2, 4, 6, 8] {
        let figuras = vectorizar(&img, &regiones(n)).unwrap();
        let colores: BTreeSet<[u8; 4]> = figuras.iter().map(|f| f.color.unwrap().0).collect();
        // Sin el cielo, que es el fondo.
        assert!(colores.len() < n as usize, "n = {n}: {} colores", colores.len());
    }
    // Con 6, los 6 colores exactos del dibujo: cielo (omitido), sol, cerro, muro, techo y
    // el azul oscuro de la puerta y la ventana, que son dos regiones separadas.
    let figuras = vectorizar(&img, &regiones(6)).unwrap();
    let colores: BTreeSet<[u8; 4]> = figuras.iter().map(|f| f.color.unwrap().0).collect();
    let esperados: BTreeSet<[u8; 4]> = [
        [0xff, 0xb7, 0x03, 255],
        [0x2a, 0x9d, 0x8f, 255],
        [0xe9, 0xc4, 0x6a, 255],
        [0xe7, 0x6f, 0x51, 255],
        [0x26, 0x46, 0x53, 255],
    ]
    .into();
    assert_eq!(colores, esperados);
    assert_eq!(figuras.len(), 6);
    let oscuras = figuras
        .iter()
        .filter(|f| f.color.unwrap().0 == [0x26, 0x46, 0x53, 255])
        .count();
    assert_eq!(oscuras, 2);
}

/// RF-01: PNG con transparencia y JPG se leen y vectorizan.
#[test]
fn png_con_alfa_y_jpg() {
    // Logo sobre transparente: anillo (exterior y hueco) y estrella; lo transparente no se traza.
    let figuras = vectorizar(&muestra("logo.png"), &regiones(4)).unwrap();
    assert_eq!(figuras.len(), 2);
    let contornos: Vec<usize> = figuras.iter().map(|f| f.contornos.len()).collect();
    assert_eq!(contornos.iter().sum::<usize>(), 3, "{contornos:?}");

    // El JPG tiene ruido de compresión; con área mínima suficiente da lo mismo que el PNG.
    let jpg = muestra("ilustracion.jpg");
    let p = ParametrosVectorizacion {
        area_minima: 400,
        ..regiones(6)
    };
    assert_eq!(vectorizar(&jpg, &p).unwrap().len(), 6);
}

/// RF-04: cada parámetro cambia el resultado.
#[test]
fn cada_parametro_cambia_el_resultado() {
    let puntos = |f: &[Figura]| {
        f.iter()
            .flat_map(|f| &f.contornos)
            .map(|c| c.puntos.len())
            .sum::<usize>()
    };
    let ilustracion = muestra("ilustracion.png");
    let base = vectorizar(&ilustracion, &regiones(6)).unwrap();

    let menos_colores = vectorizar(&ilustracion, &regiones(3)).unwrap();
    assert_ne!(menos_colores, base);

    let tolerante = vectorizar(
        &ilustracion,
        &ParametrosVectorizacion {
            tolerancia: 4.0,
            ..regiones(6)
        },
    )
    .unwrap();
    assert!(puntos(&tolerante) < puntos(&base));

    let con_fondo = vectorizar(
        &ilustracion,
        &ParametrosVectorizacion {
            omitir_fondo: false,
            ..regiones(6)
        },
    )
    .unwrap();
    assert_eq!(con_fondo.len(), base.len() + 1);

    let jpg = muestra("ilustracion.jpg");
    let ruidoso = vectorizar(&jpg, &regiones(6)).unwrap();
    let limpio = vectorizar(
        &jpg,
        &ParametrosVectorizacion {
            area_minima: 400,
            ..regiones(6)
        },
    )
    .unwrap();
    assert!(limpio.len() < ruidoso.len());

    let dibujo = muestra("dresscat.png");
    let linea = ParametrosVectorizacion::por_modo(Modo::Linea);
    let a = vectorizar(&dibujo, &linea).unwrap();
    let b = vectorizar(
        &dibujo,
        &ParametrosVectorizacion {
            umbral: 0.15,
            ..linea.clone()
        },
    )
    .unwrap();
    assert_ne!(a, b);
}

/// Modo línea: un dibujo de línea da trazos abiertos por el eje, no dos bordes por línea.
#[test]
fn dibujo_de_linea_da_trazos_por_el_eje() {
    let figuras = vectorizar(
        &muestra("dresscat.png"),
        &ParametrosVectorizacion::por_modo(Modo::Linea),
    )
    .unwrap();
    // El prototipo en Python cortaba en cada cruce y daba 26 tramos; unir por dirección deja menos.
    assert!((10..26).contains(&figuras.len()), "{} trazos", figuras.len());
    assert!(figuras.iter().all(|f| f.color.is_none() && f.contornos.len() == 1));
    // Las regiones de la misma imagen dan bordes cerrados, el doble de largos.
    let regiones = vectorizar(&muestra("dresscat.png"), &regiones(2)).unwrap();
    assert!(regiones.iter().flat_map(|f| &f.contornos).all(|c| c.cerrado));
}

/// Mismas entradas, mismas figuras (la base del determinismo del render).
#[test]
fn vectorizar_es_determinista() {
    let img = muestra("ilustracion.jpg");
    assert_eq!(
        vectorizar(&img, &regiones(8)).unwrap(),
        vectorizar(&img, &regiones(8)).unwrap()
    );
}

/// RNF-05: una imagen de 2048 px con 8 colores se vectoriza en menos de 5 s. Se arma
/// con 4 copias del JPG (ruido incluido) y solo corre en release.
#[test]
#[cfg_attr(debug_assertions, ignore = "el tiempo solo cuenta en release")]
fn vectoriza_2048_px_en_menos_de_5_s() {
    let jpg = muestra("ilustracion.jpg");
    let (w, h) = (jpg.ancho as usize, jpg.alto as usize);
    let lado = 2048;
    let pixeles = (0..lado * lado)
        .map(|i| {
            let (x, y) = (i % lado, i / lado);
            jpg.pixeles[(y % h) * w + x % w]
        })
        .collect();
    let img = Imagen {
        ancho: lado as u32,
        alto: lado as u32,
        pixeles,
    };
    let inicio = std::time::Instant::now();
    let figuras = vectorizar(&img, &regiones(8)).unwrap();
    let segundos = inicio.elapsed().as_secs_f64();
    eprintln!("2048x2048, 8 colores: {} figuras en {segundos:.2} s", figuras.len());
    assert!(segundos < 5.0, "{segundos:.2} s");
}
