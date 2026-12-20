//! El contrato de efectos (`contrato/`, copiado de Proun): cada caso de `casos.json` se
//! cumple o se rechaza (RF-K-02) y el orden es el de `x-orden` (RF-K-03). Los efectos que
//! faltan se listan en `efectos::PENDIENTES` y sus casos se saltan.

use serde_json::{Value, json};
use std::collections::BTreeSet;
use zootropo_core::efectos::{Efectos, ORDEN, PENDIENTES, SCHEMA};
use zootropo_core::raster::Imagen;

fn casos() -> Value {
    serde_json::from_str(include_str!("../../../contrato/casos.json")).unwrap()
}

fn rgb(v: &Value) -> [u8; 3] {
    let h = v.as_str().unwrap().trim_start_matches('#');
    std::array::from_fn(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap())
}

fn numeros(v: &Value) -> Vec<usize> {
    v.as_array().unwrap().iter().map(|n| n.as_u64().unwrap() as usize).collect()
}

/// Las entradas se describen, no se guardan (ver el README del contrato).
fn entrada(e: &Value) -> Imagen {
    let ancho = e["ancho"].as_u64().unwrap() as usize;
    let alto = e["alto"].as_u64().unwrap() as usize;
    let alfa = e["alfa"].as_u64().unwrap_or(255) as u8;
    let pixeles = (0..ancho * alto)
        .map(|i| {
            let (x, y) = (i % ancho, i / ancho);
            let [r, g, b] = match e["tipo"].as_str().unwrap() {
                "degradado" => [(255.0 * x as f64 / (ancho - 1) as f64).round() as u8; 3],
                "rect" => {
                    let dentro = e.get("caja").is_some_and(|c| {
                        let c = numeros(c);
                        (c[0]..c[2]).contains(&x) && (c[1]..c[3]).contains(&y)
                    });
                    rgb(&e[if dentro { "color" } else { "fondo" }])
                }
                "rayas" => {
                    let paso = e["paso"].as_u64().unwrap() as usize;
                    rgb(&e[if x % paso == 0 { "color" } else { "fondo" }])
                }
                otro => panic!("entrada desconocida: {otro}"),
            };
            [r, g, b, alfa]
        })
        .collect();
    Imagen {
        ancho: ancho as u32,
        alto: alto as u32,
        pixeles,
    }
}

fn luma(p: [u8; 4]) -> u8 {
    ((p[0] as u32 * 19595 + p[1] as u32 * 38470 + p[2] as u32 * 7471 + 0x8000) >> 16) as u8
}

/// Los pixeles de una caja `[x0, y0, x1, y1]`, fin excluido.
fn zona(img: &Imagen, caja: &Value) -> Vec<[u8; 4]> {
    let c = numeros(caja);
    (c[1]..c[3])
        .flat_map(|y| (c[0]..c[2]).map(move |x| (x, y)))
        .map(|(x, y)| img.pixeles[y * img.ancho as usize + x])
        .collect()
}

fn media(img: &Imagen, caja: &Value) -> f64 {
    let z = zona(img, caja);
    z.iter().map(|&p| luma(p) as f64).sum::<f64>() / z.len() as f64
}

fn revisar(nombre: &str, original: &Imagen, salida: &Imagen, e: &Value) {
    let pixel = |v: &Value| {
        let c = numeros(v);
        salida.pixeles[c[1] * salida.ancho as usize + c[0]]
    };
    let colores = || -> BTreeSet<[u8; 3]> { salida.pixeles.iter().map(|p| [p[0], p[1], p[2]]).collect() };
    let lista = |v: &Value| -> BTreeSet<[u8; 3]> { v.as_array().unwrap().iter().map(rgb).collect() };
    let tolerancia = e["tolerancia"].as_f64().unwrap_or(0.0);
    let entre = |x: f64| {
        let r = e["entre"].as_array().unwrap();
        (r[0].as_f64().unwrap()..=r[1].as_f64().unwrap()).contains(&x)
    };
    let tiene = |clave: &str| e.get(clave).is_some();
    if tiene("colores") {
        assert_eq!(colores(), lista(&e["colores"]), "{nombre}");
    } else if tiene("contiene") {
        assert!(lista(&e["contiene"]).is_subset(&colores()), "{nombre}");
    } else if tiene("canales_en") {
        for c in colores() {
            for v in c {
                let cerca = e["canales_en"].as_array().unwrap();
                assert!(
                    cerca.iter().any(|n| (v as f64 - n.as_f64().unwrap()).abs() <= tolerancia),
                    "{nombre}: {c:?}"
                );
            }
        }
    } else if tiene("canal") {
        let i = "rgb".find(e["canal"].as_str().unwrap()).unwrap();
        assert_eq!(pixel(&e["en"])[i] as u64, e["valor"].as_u64().unwrap(), "{nombre}: {e}");
    } else if tiene("pixel") {
        let (p, c) = (pixel(&e["pixel"]), rgb(&e["rgb"]));
        for i in 0..3 {
            assert!((p[i] as f64 - c[i] as f64).abs() <= tolerancia, "{nombre}: {p:?}");
        }
    } else if tiene("luma") {
        assert!(entre(luma(pixel(&e["luma"])) as f64), "{nombre}");
    } else if tiene("luma_media") {
        let m = media(salida, &e["luma_media"]);
        assert!((m - e["valor"].as_f64().unwrap()).abs() <= tolerancia, "{nombre}: {m}");
    } else if tiene("fraccion_oscura") {
        let z = zona(salida, &e["fraccion_oscura"]);
        let f = z.iter().filter(|&&p| luma(p) < 128).count() as f64 / z.len() as f64;
        assert!((f - e["valor"].as_f64().unwrap()).abs() <= tolerancia, "{nombre}: {f}");
    } else if tiene("mas_oscura") {
        let (a, b) = (media(salida, &e["mas_oscura"]), media(salida, &e["que"]));
        assert!(a < b, "{nombre}: {a} no es menor que {b}");
    } else if tiene("igual") {
        assert_eq!(zona(salida, &e["igual"]), zona(salida, &e["a"]), "{nombre}");
    } else if tiene("igual_a_entrada") {
        assert_eq!(salida, original, "{nombre}");
    } else if tiene("alfa") {
        let min = salida.pixeles.iter().map(|p| p[3]).min().unwrap();
        let max = salida.pixeles.iter().map(|p| p[3]).max().unwrap();
        assert_eq!(vec![min as usize, max as usize], numeros(&e["alfa"]), "{nombre}");
    } else {
        panic!("{nombre}: propiedad desconocida {e}");
    }
}

#[test]
fn cada_caso_del_contrato() {
    let todo = casos();
    let (mut cumplidos, mut rechazados, mut saltados) = (0, 0, 0);
    for caso in todo["casos"].as_array().unwrap() {
        let nombre = caso["nombre"].as_str().unwrap();
        let finish = &caso["finish"];
        if caso["invalido"].as_bool() == Some(true) {
            assert!(Efectos::leer(finish).is_err(), "{nombre}: se aceptó {finish}");
            rechazados += 1;
            continue;
        }
        if finish.as_object().unwrap().keys().any(|k| PENDIENTES.contains(&k.as_str())) {
            assert!(Efectos::leer(finish).is_err(), "{nombre}: un pendiente no se ignora");
            saltados += 1;
            continue;
        }
        let efectos = Efectos::leer(finish).unwrap_or_else(|e| panic!("{nombre}: {e}"));
        let original = entrada(&caso["entrada"]);
        let mut salida = original.clone();
        efectos.aplicar(&mut salida, 0, 0);
        for espera in caso["espera"].as_array().unwrap() {
            revisar(nombre, &original, &salida, espera);
        }
        cumplidos += 1;
    }
    println!("{cumplidos} cumplidos, {rechazados} rechazados, {saltados} de efectos pendientes");
    assert!(cumplidos >= 16, "{cumplidos}");
}

/// Las orillas de los rangos que `casos.json` no toca.
#[test]
fn acepta_y_rechaza_en_las_orillas() {
    let bien = [
        json!({}),
        json!({"brightness": 10, "contrast": 0, "saturation": 0}),
        json!({"vignette": 0, "grain": 1}),
        json!({"shift": 0}),
        json!({"shift": {}}),
        json!({"shift": {"amount": 0.05, "angle": -360}}),
        json!({"halftone": 0.002}),
        json!({"halftone": {"cell": 0.1, "shape": "line", "ink": "abc", "paper": [1, 2, 3]}}),
        json!({"halftone": {"mode": "cmyk", "angle": 360}}),
        json!({"dither": 16}),
        json!({"dither": {"levels": 6, "color": true, "mode": "bayer"}}),
    ];
    let mal = [
        json!([]),
        json!({"brightness": 10.1}),
        json!({"contrast": -0.1}),
        json!({"saturation": "1"}),
        json!({"vignette": 1.1}),
        json!({"vignette": false}),
        json!({"grain": -0.1}),
        json!({"shift": {"angle": 361}}),
        json!({"halftone": 0.001}),
        json!({"halftone": {"ink": "#12345"}}),
        json!({"halftone": {"paper": [1, 2]}}),
        json!({"halftone": {"paper": "rojo"}}),
        json!({"dither": 17}),
        json!({"dither": 2.5}),
        json!({"dither": true}),
    ];
    for v in bien {
        assert!(Efectos::leer(&v).is_ok(), "{v}");
    }
    for v in mal {
        assert!(Efectos::leer(&v).is_err(), "{v}");
    }
}

#[test]
fn el_orden_es_el_del_contrato() {
    let schema: Value = serde_json::from_str(SCHEMA).unwrap();
    let del_contrato: Vec<&str> = schema["x-orden"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    let los_mios: Vec<&str> = del_contrato.iter().copied().filter(|k| ORDEN.contains(k)).collect();
    assert_eq!(los_mios, ORDEN);
    // Ninguna clave del contrato se queda sin estar en alguna de las dos listas.
    let mut todas: Vec<&str> = ORDEN.iter().chain(PENDIENTES).copied().collect();
    let mut claves: Vec<&str> = schema["properties"].as_object().unwrap().keys().map(String::as_str).collect();
    todas.sort_unstable();
    claves.sort_unstable();
    assert_eq!(todas, claves);
    let version: Value = casos()["version"].clone();
    assert_eq!(version, schema["x-version"]);
}

/// El grano depende de la semilla y del cuadro, y de nada más (RNF-K-01).
#[test]
fn el_grano_cambia_por_cuadro_y_se_repite() {
    let efectos = Efectos::leer(&json!({"grain": 0.2, "vignette": 0.4})).unwrap();
    let base = entrada(&json!({"tipo": "degradado", "ancho": 61, "alto": 33}));
    let cuadro = |semilla, n| {
        let mut img = base.clone();
        efectos.aplicar(&mut img, semilla, n);
        img
    };
    assert_eq!(cuadro(7, 3), cuadro(7, 3));
    assert_ne!(cuadro(7, 3), cuadro(7, 4));
    assert_ne!(cuadro(7, 3), cuadro(8, 3));
}
