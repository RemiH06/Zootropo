//! Capas `volumen` (v2, iteración V2.1): formato 5, determinismo y opciones de estilo.
//!
//! La fuente es un disco en PNG con fondo transparente, generado aquí.

use std::collections::BTreeMap;
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};
use zootropo_core::proyecto::{ParametrosVolumen, Proyecto};
use zootropo_core::render::{Ajustes, Renderizador};

const AJUSTES: Ajustes = Ajustes {
    resolucion: [160, 90],
    fps: 4,
};

fn disco_png() -> Vec<u8> {
    let mut px = Pixmap::new(128, 128).unwrap();
    let mut paint = Paint::default();
    paint.set_color_rgba8(200, 60, 40, 255);
    let circulo = PathBuilder::from_circle(64.0, 64.0, 50.0).unwrap();
    px.fill_path(&circulo, &paint, FillRule::Winding, Transform::identity(), None);
    px.encode_png().unwrap()
}

fn proyecto(volumen: &str, pistas: &str) -> (Proyecto, BTreeMap<String, Vec<u8>>) {
    let png = disco_png();
    let json = format!(
        r##"{{
  "version": 5,
  "fps": 4,
  "resolucion": [160, 90],
  "semilla": 0,
  "fondo": "#16141c",
  "assets": [{{ "id": "disco", "ruta": "disco.png", "hash": "{}" }}],
  "escenas": [{{ "id": "e", "nombre": "E", "tomas": [{{ "id": "t", "duracion": 2.0, "capas": [
    {{ "id": "c", "tipo": "volumen", "fuente": "disco", "volumen": {volumen}, "pistas": [{pistas}] }}
  ] }}] }}]
}}"##,
        zootropo_core::sha256(&png)
    );
    let p = Proyecto::desde_json(&json).unwrap();
    (p, BTreeMap::from([("disco".to_string(), png)]))
}

fn volumen_json(v: &ParametrosVolumen) -> String {
    serde_json::to_string(v).unwrap()
}

const GIRO: &str = r#"{ "parametro": "giro", "keyframes": [
    { "t": 0.0, "valor": -30.0, "curva": "lineal" }, { "t": 2.0, "valor": 30.0, "curva": "lineal" } ] }"#;

fn hashes(p: &Proyecto, assets: &BTreeMap<String, Vec<u8>>, orden: &[u64]) -> Vec<String> {
    let mut r = Renderizador::preparar(p, "t", assets, AJUSTES).unwrap();
    orden
        .iter()
        .map(|&i| zootropo_core::sha256(r.dibujar(i).data()))
        .collect()
}

#[test]
fn formato_5_ida_y_vuelta() {
    let (p, _) = proyecto(&volumen_json(&ParametrosVolumen::default()), GIRO);
    let texto = p.a_json();
    assert_eq!(Proyecto::desde_json(&texto).unwrap().a_json(), texto);
    assert!(texto.contains("\"tipo\": \"volumen\"") && texto.contains("\"parametro\": \"giro\""));
}

/// RF-V2-07 y RNF-V2-01: mismo hash en dos renders y en cualquier orden de cuadros.
#[test]
fn deterministico_y_sin_depender_del_orden() {
    let (p, assets) = proyecto(&volumen_json(&ParametrosVolumen::default()), GIRO);
    let en_orden = hashes(&p, &assets, &[0, 1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(en_orden, hashes(&p, &assets, &[0, 1, 2, 3, 4, 5, 6, 7]));
    let desorden = hashes(&p, &assets, &[7, 2, 5, 0]);
    assert_eq!(desorden, [7, 2, 5, 0].map(|i| en_orden[i].clone()));
    // El giro animado mueve algo entre cuadros (la luz es fija y el disco no es una
    // esfera perfecta en la orilla, así que sí cambia).
    assert_ne!(en_orden[0], en_orden[4]);
}

/// RF-V2-08: cada opción cambia el cuadro al activarla y lo regresa al quitarla.
#[test]
fn cada_opcion_cambia_el_hash_y_vuelve() {
    let base = ParametrosVolumen::default();
    let cuadro = |v: &ParametrosVolumen| {
        let (p, assets) = proyecto(&volumen_json(v), "");
        hashes(&p, &assets, &[0])[0].clone()
    };
    let h0 = cuadro(&base);
    let variantes = [
        (
            "bandas",
            ParametrosVolumen {
                bandas: 0,
                ..base.clone()
            },
        ),
        (
            "más bandas",
            ParametrosVolumen {
                bandas: 6,
                ..base.clone()
            },
        ),
        (
            "brillo",
            ParametrosVolumen {
                brillo: false,
                ..base.clone()
            },
        ),
        (
            "borde",
            ParametrosVolumen {
                borde: false,
                ..base.clone()
            },
        ),
        (
            "contorno",
            ParametrosVolumen {
                contorno: 0.0,
                ..base.clone()
            },
        ),
        (
            "grosor",
            ParametrosVolumen {
                grosor: 0.5,
                ..base.clone()
            },
        ),
    ];
    for (nombre, v) in variantes {
        assert_ne!(cuadro(&v), h0, "{nombre} no cambió el cuadro");
    }
    assert_eq!(cuadro(&base.clone()), h0);
}

/// Sin el bloque `volumen`, o con pistas que no le tocan, no abre.
#[test]
fn validacion() {
    let (p, _) = proyecto(&volumen_json(&ParametrosVolumen::default()), "");
    let texto = p.a_json();
    let sin_bloque = Proyecto::desde_json(&texto.replacen("\"tipo\": \"volumen\"", "\"tipo\": \"fourier\"", 1));
    assert!(sin_bloque.unwrap_err().0.contains("solo aplica a capas volumen"));

    let mut sin_volumen = p.clone();
    sin_volumen.escenas[0].tomas[0].capas[0].volumen = None;
    assert!(sin_volumen.validar().unwrap_err().0.contains("necesita el bloque"));

    let terminos = r#"{ "parametro": "terminos", "keyframes": [ { "t": 0.0, "valor": 4.0, "curva": "lineal" } ] }"#;
    let (mut con_terminos, _) = proyecto(&volumen_json(&ParametrosVolumen::default()), "");
    con_terminos.escenas[0].tomas[0].capas[0].pistas = serde_json::from_str(&format!("[{terminos}]")).unwrap();
    assert!(
        con_terminos
            .validar()
            .unwrap_err()
            .0
            .contains("no aplica a una capa volumen")
    );

    let bandas = ParametrosVolumen {
        bandas: 1,
        ..Default::default()
    };
    let (mut p1, _) = proyecto(&volumen_json(&ParametrosVolumen::default()), "");
    p1.escenas[0].tomas[0].capas[0].volumen = Some(bandas);
    assert!(p1.validar().unwrap_err().0.contains("bandas"));
}

/// Una pieza que no es PNG ni JPG se rechaza al preparar, con mensaje claro.
#[test]
fn un_svg_no_es_fuente_de_volumen() {
    let (p, mut assets) = proyecto(&volumen_json(&ParametrosVolumen::default()), "");
    assets.insert("disco".into(), br#"<svg xmlns="http://www.w3.org/2000/svg"/>"#.to_vec());
    let e = Renderizador::preparar(&p, "t", &assets, AJUSTES).err().unwrap();
    assert!(e.0.contains("PNG o JPG"), "{e}");
}
