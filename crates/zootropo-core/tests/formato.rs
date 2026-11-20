//! Pruebas del formato de proyecto con archivos fijos de cada versión.
//!
//! `fixtures/v1.zoo.json`, `v2.zoo.json` y `v3.zoo.json` no se regeneran: si una
//! versión futura del formato deja de abrirlos, la prueba falla (RNF-08).

use std::path::Path;
use zootropo_core::proyecto::{Orden, Proyecto, TipoCapa, VERSION};
use zootropo_core::render::{Ajustes, Renderizador};

const FIJO: &str = include_str!("fixtures/v3.zoo.json");
const FIJO_V2: &str = include_str!("fixtures/v2.zoo.json");
const FIJO_V1: &str = include_str!("fixtures/v1.zoo.json");

fn fijo() -> Proyecto {
    Proyecto::desde_json(FIJO).unwrap()
}

fn carpeta_fijos() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// RNF-08: un proyecto de la versión 1 abre, se migra y dibuja lo mismo que antes.
#[test]
fn v1_abre_y_se_migra() {
    let v1 = Proyecto::desde_json(FIJO_V1).unwrap();
    assert_eq!(v1.version, VERSION);
    let capa = &v1.toma("corazon-dibujo").unwrap().capas[0];
    assert_eq!(capa.parametros.orden, Orden::Simultaneo);
    assert_eq!(capa.parametros.relleno, 0.0);
    assert!(!capa.parametros.colores_originales && capa.vectorizacion.is_none());
    // Migrado, es igual a la parte de las versiones siguientes que viene de él.
    assert_eq!(v1.escenas[..2], fijo().escenas[..2]);
}

/// RNF-08: uno de la versión 2 abre y es la versión 3 sin la escena de morphing.
#[test]
fn v2_abre_y_se_migra() {
    let v2 = Proyecto::desde_json(FIJO_V2).unwrap();
    assert_eq!(v2.version, VERSION);
    let v3 = fijo();
    assert_eq!(v2.escenas[..], v3.escenas[..3]);
    assert_eq!(v2.assets[..], v3.assets[..4]);
    // Las capas fourier no escriben los campos nuevos: solo cambia la versión.
    assert_eq!(v2.a_json(), FIJO_V2.replacen("\"version\": 2", "\"version\": 3", 1));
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
    assert_eq!(p.escenas.len(), 4);
    let ids: Vec<&str> = p.tomas().map(|t| t.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "corazon-dibujo",
            "corazon-detalle",
            "trebol-dibujo",
            "ilustracion-regiones",
            "dresscat-linea",
            "corazon-estrella-trebol"
        ]
    );

    let assets = p.leer_assets(&carpeta_fijos()).unwrap();
    let ajustes = Ajustes {
        resolucion: [160, 90],
        fps: 4,
    };
    for (id, cuadros) in [
        ("corazon-dibujo", 40),
        ("corazon-detalle", 16),
        ("trebol-dibujo", 24),
        ("ilustracion-regiones", 20),
        ("dresscat-linea", 20),
        ("corazon-estrella-trebol", 24),
    ] {
        let mut r = Renderizador::preparar(&p, id, &assets, ajustes).unwrap();
        assert_eq!(r.cuadros(), cuadros, "toma {id}");
        r.dibujar(cuadros - 1);
    }
}

#[test]
fn rechaza_version_futura_con_mensaje_claro() {
    let texto = FIJO.replacen("\"version\": 3", "\"version\": 4", 1);
    let e = Proyecto::desde_json(&texto).unwrap_err();
    assert!(e.0.contains("versión 4"), "{e}");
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

    let colores = FIJO.replacen("\"colores\": 6", "\"colores\": 40", 1);
    assert!(Proyecto::desde_json(&colores).unwrap_err().0.contains("colores"));

    let modo = FIJO.replacen("\"modo\": \"linea\"", "\"modo\": \"lineas\"", 1);
    assert!(Proyecto::desde_json(&modo).is_err());
}

/// Un PNG sin `vectorizacion` o un SVG con ella se rechazan con un mensaje claro.
#[test]
fn vectorizacion_solo_en_raster() {
    let assets = fijo().leer_assets(&carpeta_fijos()).unwrap();
    let ajustes = Ajustes {
        resolucion: [160, 90],
        fps: 4,
    };
    let mut p = fijo();
    p.escenas[2].tomas[0].capas[0].vectorizacion = None;
    let e = Renderizador::preparar(&p, "ilustracion-regiones", &assets, ajustes)
        .err()
        .unwrap();
    assert!(e.0.contains("raster"), "{e}");

    let mut p = fijo();
    p.escenas[0].tomas[0].capas[0].vectorizacion = p.escenas[2].tomas[0].capas[0].vectorizacion.clone();
    let e = Renderizador::preparar(&p, "corazon-dibujo", &assets, ajustes)
        .err()
        .unwrap();
    assert!(e.0.contains("SVG"), "{e}");
}

#[test]
fn detecta_asset_modificado() {
    let mut p = fijo();
    p.assets[0].hash = format!("sha256:{}", "0".repeat(64));
    let e = p.leer_assets(&carpeta_fijos()).unwrap_err();
    assert!(e.0.contains("cambió"), "{e}");
}

/// Una capa morph necesita destinos, y `destinos` y `forma` solo valen en morph.
#[test]
fn valida_capas_morph() {
    let morph = |p: &mut Proyecto| p.escenas[3].tomas[0].capas[0].clone();
    let con_capa = |capa| {
        let mut p = fijo();
        p.escenas[3].tomas[0].capas[0] = capa;
        p.validar()
    };
    let mut p = fijo();
    assert_eq!(morph(&mut p).tipo, TipoCapa::Morph);

    let mut sin_destinos = morph(&mut p);
    sin_destinos.destinos.clear();
    assert!(con_capa(sin_destinos).unwrap_err().0.contains("destino"));

    let mut fourier_con_destinos = morph(&mut p);
    fourier_con_destinos.tipo = TipoCapa::Fourier;
    assert!(con_capa(fourier_con_destinos).unwrap_err().0.contains("destinos"));

    let mut fourier_con_pista = morph(&mut p);
    fourier_con_pista.tipo = TipoCapa::Fourier;
    fourier_con_pista.destinos.clear();
    fourier_con_pista.parametros.forma = 0.0;
    assert!(con_capa(fourier_con_pista).unwrap_err().0.contains("forma"));

    let mut fuera = morph(&mut p);
    fuera.parametros.forma = 2.5;
    assert!(con_capa(fuera).unwrap_err().0.contains("forma"));

    let mut destino_roto = morph(&mut p);
    destino_roto.destinos[1] = "no-existe".into();
    assert!(con_capa(destino_roto).unwrap_err().0.contains("no-existe"));
}

/// El morphing se dibuja igual dos veces, avanza entre cuadros y se queda quieto en
/// las pausas entre formas.
#[test]
fn morph_determinista_y_quieto_en_las_pausas() {
    let p = fijo();
    let assets = p.leer_assets(&carpeta_fijos()).unwrap();
    let ajustes = Ajustes {
        resolucion: [320, 180],
        fps: 4,
    };
    let hashes = || {
        let mut r = Renderizador::preparar(&p, "corazon-estrella-trebol", &assets, ajustes).unwrap();
        (0..r.cuadros())
            .map(|i| zootropo_core::sha256(r.dibujar(i).data()))
            .collect::<Vec<_>>()
    };
    let h = hashes();
    assert_eq!(h, hashes());
    // Pistas: corazón hasta 1 s, estrella de 2.5 a 3.5 s, trébol desde 5 s.
    assert_eq!(h[0], h[4]);
    assert_eq!(h[10], h[14]);
    assert_eq!(h[20], h[23]);
    assert!(h[4..=10].windows(2).all(|par| par[0] != par[1]));
    assert!(h[14..=20].windows(2).all(|par| par[0] != par[1]));
}
