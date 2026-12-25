//! La tinta del estilo de manga: el contorno con `linea_tinta`, el papel del rayado cuando
//! casi todo el muñeco conserva su color y lo que tiene luz propia.

use serde_json::{Value, json};
use std::collections::BTreeMap;
use tiny_skia::{Color, Pixmap};
use zootropo_core::proyecto::Proyecto;
use zootropo_core::render::{Ajustes, Renderizador};

const LADO: u32 = 120;
const FONDO: [u8; 3] = [0, 255, 0];

/// Un cilindro parado de radio `r` y 100 de alto, de un color y sobre verde. `mas`: lo que
/// cambia del bloque `volumen`.
fn cilindro(r: f64, rgb: [u8; 3], mas: Value) -> Vec<[u8; 3]> {
    let mut px = Pixmap::new(LADO, LADO).unwrap();
    px.fill(Color::from_rgba8(rgb[0], rgb[1], rgb[2], 255));
    let png = px.encode_png().unwrap();
    const N: usize = 24;
    let mut v: Vec<[f64; 3]> = Vec::new();
    for y in [10.0, 110.0] {
        for i in 0..N {
            let (s, c) = (i as f64 / N as f64 * std::f64::consts::TAU).sin_cos();
            v.push([60.0 + r * c, y, r * s]);
        }
    }
    v.extend([[60.0, 10.0, 0.0], [60.0, 110.0, 0.0]]);
    let mut t: Vec<[usize; 3]> = Vec::new();
    for i in 0..N {
        let j = (i + 1) % N;
        t.extend([[i, i + N, j], [j, i + N, j + N], [2 * N, i, j], [2 * N + 1, j + N, i + N]]);
    }
    let malla = json!({ "vertices": v, "triangulos": t }).to_string().into_bytes();
    let mut volumen = json!({ "grosor": 1.0, "luz_azimut": 35.0, "luz_altura": 35.0, "bandas": 4, "brillo": false, "borde": false,
        "contorno": 4.0, "sombra": "#a19eaa", "tinta": "#101014", "acabado": "pintado", "linea_tinta": true,
        "piezas": [{ "id": "p", "fuente": "color", "completa": true, "malla": "forma" }] });
    volumen.as_object_mut().unwrap().extend(mas.as_object().unwrap().clone());
    let proyecto = json!({ "version": 13, "fps": 1, "resolucion": [LADO, LADO], "semilla": 0, "fondo": "#00ff00",
        "assets": [{ "id": "color", "ruta": "c.png", "hash": zootropo_core::sha256(&png) },
            { "id": "forma", "ruta": "f.json", "hash": zootropo_core::sha256(&malla) }],
        "escenas": [{ "id": "e", "nombre": "E", "tomas": [{ "id": "t", "duracion": 1.0,
            "capas": [{ "id": "c", "tipo": "volumen", "volumen": volumen, "pistas": [] }] }] }] });
    let mut p = Proyecto::desde_json(&proyecto.to_string()).unwrap();
    p.escenas[0].tomas[0].capas[0].parametros.colores_originales = true;
    p.escenas[0].tomas[0].capas[0].parametros.escala = 100.0 / LADO as f64;
    let assets = BTreeMap::from([("color".into(), png), ("forma".into(), malla)]);
    let ajustes = Ajustes { resolucion: [LADO, LADO], fps: 1 };
    let mut r = Renderizador::preparar(&p, "t", &assets, ajustes).unwrap();
    r.dibujar(0).pixels().iter().map(|p| [p.red(), p.green(), p.blue()]).collect()
}

/// Algo delgado (un mechón, una garra) frente a una línea gruesa: la línea sale entera a los
/// dos lados y entre ella y la forma no asoma el fondo.
#[test]
fn la_linea_de_tinta_sale_entera_en_lo_delgado() {
    let im = cilindro(4.0, [200, 60, 40], json!({ "contorno": 36.0 }));
    let n = LADO as usize;
    // 36 de referencia son 4 pixeles en este cuadro.
    for y in 30..90 {
        let fila = &im[y * n..(y + 1) * n];
        let dentro: Vec<usize> = (0..n).filter(|&x| fila[x] != FONDO).collect();
        let (a, b) = (dentro[0], dentro[dentro.len() - 1]);
        assert!(b - a >= 12, "renglón {y}: {a} a {b}");
        assert_eq!(dentro.len(), b - a + 1, "se ve el fondo entre la línea y la forma, renglón {y}");
    }
}

/// Un ojo que brilla: del color de su dibujo en toda su superficie, con cualquier acabado y
/// aunque no llegue a la saturación que `rayado.color` conserva.
#[test]
fn lo_que_tiene_luz_propia_ni_se_sombrea_ni_se_raya() {
    let ojo = [255, 226, 170];
    let n = LADO as usize;
    let distintos = |acabado: &str, luz_propia: bool| {
        let im = cilindro(20.0, ojo, json!({ "contorno": 0.0, "acabado": acabado,
            "rayado": { "espacio": 6.0, "angulo": 35.0, "umbral": 0.3, "cruzado": true, "curva": 0.0, "papel": 1.0, "negro": 0.85, "color": 0.6 },
            "piezas": [{ "id": "p", "fuente": "color", "completa": true, "malla": "forma", "luz_propia": luz_propia }] }));
        (30..90).flat_map(|y| (42..79).map(move |x| y * n + x)).filter(|&i| im[i] != ojo).count()
    };
    for acabado in ["vinilo", "pintado"] {
        assert_eq!(distintos(acabado, true), 0, "{acabado}");
        assert!(distintos(acabado, false) > 100, "{acabado}");
    }
}

/// `rayado.color` deja fuera del estirado lo que conserva su color. Si lo que queda es solo
/// tinta, no se vuelve papel; si es solo claro (un hueso), su sombra no es negro lleno.
#[test]
fn con_color_ni_la_tinta_sale_papel_ni_el_papel_tinta() {
    let rayado = json!({ "contorno": 0.0, "rayado": { "espacio": 6.0, "angulo": 35.0, "umbral": 0.3, "cruzado": true, "curva": 0.0,
        "papel": 1.0, "negro": 0.85, "color": 0.6 } });
    let luma = |c: &[u8; 3]| (0.3 * c[0] as f64 + 0.59 * c[1] as f64 + 0.11 * c[2] as f64) / 255.0;
    // Solo por dentro: en la orilla el verde del fondo se mezcla.
    let dentro = |im: Vec<[u8; 3]>| -> Vec<f64> {
        let n = LADO as usize;
        (30..90).flat_map(|y| (55..66).map(move |x| y * n + x)).map(|i| luma(&im[i])).collect()
    };
    let tinta = dentro(cilindro(7.0, [18, 16, 20], rayado.clone()));
    assert!(tinta.iter().all(|&l| l < 0.2), "la tinta más clara: {:?}", tinta.iter().cloned().fold(0.0, f64::max));
    let hueso = dentro(cilindro(7.0, [240, 235, 224], rayado));
    let negros = hueso.iter().filter(|&&l| l < 0.2).count();
    assert!(negros * 2 < hueso.len(), "{negros} de {} en negro", hueso.len());
}

/// Donde la pieza queda paralela a los planos del rayado, una sola línea la cubriría entera
/// (la mancha en la punta de un codo o en una frente): se afina antes de llegar.
#[test]
fn el_rayado_no_deja_manchas_en_las_cimas() {
    let rayado = json!({ "contorno": 0.0, "rayado": { "espacio": 6.0, "angulo": 90.0, "umbral": 0.0, "cruzado": false, "curva": 45.0,
        "papel": 1.0, "negro": 0.0, "color": 0.0 } });
    let n = LADO as usize;
    let mut ancha = 0;
    // Según el radio, la cima cae dentro de una línea o entre dos.
    for r in 0..12 {
        let im = cilindro(36.0 + 0.5 * r as f64, [200, 200, 200], rayado.clone());
        let fila = &im[60 * n + 26..60 * n + 94];
        ancha = ancha.max(fila.split(|c| c[0] > 90).map(|t| t.len()).max().unwrap());
    }
    // Lo más que cubre una línea: 0.7 de su espacio, que en plano mide 6 / cos(45°).
    let en_plano = 0.7 * 6.0 / 45f64.to_radians().cos();
    assert!(ancha as f64 <= 1.4 * en_plano + 1.0, "{ancha} contra {en_plano}");
    assert!(ancha > 2, "sin líneas");
}
