//! Control: las tomas de `ejemplos/control.lote.json` dan los cuadros de siempre.
//!
//! Si un cambio mueve pixeles a propósito, los hashes del lote se actualizan en el mismo
//! commit; si no, la falla dice en qué toma se notó.

use std::path::Path;
use zootropo::lote::{Lote, carpeta};

#[test]
#[cfg_attr(debug_assertions, ignore = "sin optimizar tarda minutos")]
fn las_tomas_de_control_no_cambian() {
    let ruta = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ejemplos/control.lote.json");
    let lote = Lote::cargar(&ruta).unwrap();

    let mut fallas = Vec::new();
    for t in &lote.trabajos {
        let toma = format!("{} {}", t.proyecto, t.toma.as_deref().unwrap_or(""));
        assert!(t.sha256.is_some(), "{toma}: falta el sha256 esperado");
        if let Some(e) = t.correr(carpeta(&ruta), |_, _| {}).error {
            fallas.push(format!("{toma}: {e}"));
        }
    }

    assert!(
        fallas.is_empty(),
        "{} de {} tomas cambiaron:\n{}",
        fallas.len(),
        lote.trabajos.len(),
        fallas.join("\n")
    );
}
