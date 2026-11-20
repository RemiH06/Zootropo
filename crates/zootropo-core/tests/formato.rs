//! Pruebas del formato de proyecto con un archivo fijo de la versión 1.
//!
//! `fixtures/v1.zoo.json` no se regenera: si una versión futura del formato deja de
//! abrirlo, la prueba falla (RNF-08).

use std::path::Path;
use zootropo_core::proyecto::Proyecto;
use zootropo_core::render::{Ajustes, Renderizador};

const FIJO: &str = include_str!("fixtures/v1.zoo.json");

fn fijo() -> Proyecto {
    Proyecto::desde_json(FIJO).unwrap()
}

/// RF-11: abrir y volver a guardar da el mismo archivo byte a byte.
#[test]
fn ida_y_vuelta_identica() {
    let texto = fijo().a_json();
    assert_eq!(texto, FIJO, "el archivo guardado difiere del original");
    assert_eq!(Proyecto::desde_json(&texto).unwrap().a_json(), texto);
}

/// RF-11 por disco, como lo haría el editor: guardar, cerrar, reabrir y volver a guardar.
#[test]
fn guardar_y_reabrir_en_disco() {
    let carpeta = std::env::temp_dir().join(format!("zootropo-formato-{}", std::process::id()));
    std::fs::create_dir_all(&carpeta).unwrap();
    let (a, b) = (carpeta.join("a.zoo.json"), carpeta.join("b.zoo.json"));
    fijo().guardar(&a).unwrap();
    Proyecto::cargar(&a).unwrap().guardar(&b).unwrap();
    assert_eq!(std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());
    std::fs::remove_dir_all(&carpeta).unwrap();
}

/// RF-12 (base): 2 escenas y 3 tomas se recorren y cada toma se renderiza por separado.
#[test]
fn escenas_y_tomas_se_renderizan_por_separado() {
    let p = fijo();
    assert_eq!(p.escenas.len(), 2);
    let ids: Vec<&str> = p.tomas().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, ["corazon-dibujo", "corazon-detalle", "trebol-dibujo"]);

    let carpeta = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let assets = p.leer_assets(&carpeta).unwrap();
    let ajustes = Ajustes {
        resolucion: [160, 90],
        fps: 4,
    };
    for (id, cuadros) in [("corazon-dibujo", 40), ("corazon-detalle", 16), ("trebol-dibujo", 24)] {
        let mut r = Renderizador::preparar(&p, id, &assets, ajustes).unwrap();
        assert_eq!(r.cuadros(), cuadros, "toma {id}");
        r.dibujar(cuadros - 1);
    }
}

#[test]
fn rechaza_version_futura_con_mensaje_claro() {
    let texto = FIJO.replacen("\"version\": 1", "\"version\": 2", 1);
    let e = Proyecto::desde_json(&texto).unwrap_err();
    assert!(e.0.contains("versión 2"), "{e}");
}

#[test]
fn rechaza_campos_desconocidos_y_referencias_rotas() {
    // Un error de dedo en una llave no debe ignorarse en silencio.
    let typo = FIJO.replacen("\"avance\": 1.0", "\"avanse\": 1.0", 1);
    assert!(Proyecto::desde_json(&typo).is_err());

    let sin_asset = FIJO.replacen("\"fuente\": \"trebol\"", "\"fuente\": \"no-existe\"", 1);
    assert!(Proyecto::desde_json(&sin_asset).unwrap_err().0.contains("no-existe"));

    let toma_repetida = FIJO.replacen("\"id\": \"trebol-dibujo\"", "\"id\": \"corazon-dibujo\"", 1);
    assert!(Proyecto::desde_json(&toma_repetida).is_err());

    let fondo_transparente = FIJO.replacen("\"fondo\": \"#16141c\"", "\"fondo\": \"#16141c00\"", 1);
    assert!(Proyecto::desde_json(&fondo_transparente).is_err());
}

#[test]
fn detecta_asset_modificado() {
    let mut p = fijo();
    p.assets[0].hash = format!("sha256:{}", "0".repeat(64));
    let carpeta = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let e = p.leer_assets(&carpeta).unwrap_err();
    assert!(e.0.contains("cambió"), "{e}");
}
