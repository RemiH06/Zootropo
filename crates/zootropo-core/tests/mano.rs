//! RF-A-06: la mano con huesos posada en el núcleo da la silueta de `taller/manos.py`.
//! La fija la escribe `python -m taller.datos.mano_fija`.

use serde_json::{Value, json};
use std::collections::BTreeMap;
use tiny_skia::{Color, Pixmap};
use zootropo_core::proyecto::Proyecto;
use zootropo_core::render::{Ajustes, Renderizador};

/// Los pixeles que la mano tapa en una pose, con el cuadro en las medidas de la malla.
fn silueta(fija: &Value, pose: &str) -> Vec<bool> {
    let n = fija["lado"].as_u64().unwrap() as u32;
    let mut px = Pixmap::new(n, n).unwrap();
    px.fill(Color::from_rgba8(255, 255, 255, 255));
    let png = px.encode_png().unwrap();
    let malla = fija["malla"].to_string().into_bytes();
    // El muñeco se centra y se escala por la caja de su malla en reposo: se deshace.
    let caja = [0, 1].map(|k| {
        let v = fija["malla"]["vertices"].as_array().unwrap();
        v.iter()
            .map(|p| p[k].as_f64().unwrap())
            .fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(x), b.max(x)))
    });
    let [x, y] = caja.map(|(a, b)| (a + b) / 2.0 / n as f64 - 0.5);
    let escala = (caja[0].1 - caja[0].0).max(caja[1].1 - caja[1].0) / n as f64;
    let fija_en = |v: &Value| json!([{ "t": 0.0, "valor": v, "curva": "lineal" }]);
    let lugar = [("x", x), ("y", y), ("escala", escala)].map(|(p, v)| json!({ "parametro": p, "keyframes": fija_en(&json!(v)) }));
    let pistas: Vec<Value> = fija["poses"][pose]["angulos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| json!({ "parametro": a[1], "hueso": a[0], "pieza": "mano", "keyframes": fija_en(&a[2]) }))
        .chain(lugar)
        .collect();
    let proyecto = json!({ "version": 13, "fps": 1, "resolucion": [n, n], "semilla": 0, "fondo": "#000000",
        "assets": [{ "id": "color", "ruta": "c.png", "hash": zootropo_core::sha256(&png) },
            { "id": "forma", "ruta": "f.json", "hash": zootropo_core::sha256(&malla) }],
        "escenas": [{ "id": "e", "nombre": "E", "tomas": [{ "id": "t", "duracion": 1.0, "capas": [{ "id": "c", "tipo": "volumen",
            "volumen": { "grosor": 1.0, "luz_azimut": 0.0, "luz_altura": 45.0, "bandas": 2, "brillo": false, "borde": false,
                "contorno": 0.0, "sombra": "#808080", "tinta": "#808080",
                "piezas": [{ "id": "mano", "fuente": "color", "completa": true, "malla": "forma" }] },
            "pistas": pistas }] }] }] });
    let p = Proyecto::desde_json(&proyecto.to_string()).unwrap();
    let assets = BTreeMap::from([("color".into(), png), ("forma".into(), malla)]);
    let ajustes = Ajustes { resolucion: [n, n], fps: 1 };
    let mut r = Renderizador::preparar(&p, "t", &assets, ajustes).unwrap();
    assert_eq!(r.avisos().count(), 0, "las poses del taller caben en los límites");
    r.dibujar(0).pixels().iter().map(|p| p.red() > 40).collect()
}

fn referencia(fija: &Value, pose: &str) -> Vec<bool> {
    let n = fija["lado"].as_u64().unwrap() as usize;
    let mut m = vec![false; n * n];
    for t in fija["poses"][pose]["silueta"].as_array().unwrap() {
        let [y, x, largo] = [0, 1, 2].map(|k| t[k].as_u64().unwrap() as usize);
        m[y * n + x..y * n + x + largo].fill(true);
    }
    m
}

/// Lo común entre lo que tapa cualquiera de las dos.
fn parecido(a: &[bool], b: &[bool]) -> f64 {
    let cuantos = |f: fn(bool, bool) -> bool| a.iter().zip(b).filter(|(a, b)| f(**a, **b)).count() as f64;
    cuantos(|a, b| a && b) / cuantos(|a, b| a || b)
}

#[test]
fn la_mano_se_posa_igual_que_en_el_taller() {
    let fija: Value = serde_json::from_str(include_str!("fixtures/mano.json")).unwrap();
    let [suelta, agarre] = ["SUELTA", "AGARRE"].map(|p| (silueta(&fija, p), referencia(&fija, p)));
    for (nombre, (nucleo, taller)) in [("SUELTA", &suelta), ("AGARRE", &agarre)] {
        let igual = parecido(nucleo, taller);
        println!("{nombre}: {igual:.4}");
        assert!(igual > 0.99, "{nombre}: {igual}");
    }
    // Contraprueba: la medida distingue una pose de la otra.
    let cruzado = parecido(&suelta.0, &agarre.1);
    println!("cruzado: {cruzado:.4}");
    assert!(cruzado < 0.85, "{cruzado}");
}
