//! Pruebas del formato de proyecto con archivos fijos de cada versión.
//!
//! `fixtures/v1.zoo.json` a `v4.zoo.json`, `v8.zoo.json` y `v9.zoo.json` no se regeneran: si una
//! versión futura del formato deja de abrirlos, la prueba falla (RNF-08). El de la 8
//! tiene lo que trajeron las versiones 5 a 8 (volumen, humo, dunas y cine); el de la 9, piezas leídas de un `.ora`.

use std::path::Path;
use zootropo_core::capas::TipoCapa;
use zootropo_core::capas::trazo::Orden;
use zootropo_core::pistas::Curva;
use zootropo_core::proyecto::{Asset, Proyecto, VERSION};
use zootropo_core::render::{Ajustes, Renderizador};

const FIJO_V9: &str = include_str!("fixtures/v9.zoo.json");
const FIJO_V8: &str = include_str!("fixtures/v8.zoo.json");
const FIJO: &str = include_str!("fixtures/v4.zoo.json");
const FIJO_V3: &str = include_str!("fixtures/v3.zoo.json");
const FIJO_V2: &str = include_str!("fixtures/v2.zoo.json");
const FIJO_V1: &str = include_str!("fixtures/v1.zoo.json");

fn fijo() -> Proyecto {
    Proyecto::desde_json(FIJO).unwrap()
}

fn carpeta_fijos() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// El texto de un archivo fijo como se guarda hoy: solo cambia su número de versión.
fn al_dia(texto: &str, version: u32) -> String {
    texto.replacen(
        &format!("\"version\": {version}"),
        &format!("\"version\": {VERSION}"),
        1,
    )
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

/// RNF-08: uno de la versión 2 abre y es la versión 4 sin las escenas de morphing y curvas.
#[test]
fn v2_abre_y_se_migra() {
    let v2 = Proyecto::desde_json(FIJO_V2).unwrap();
    assert_eq!(v2.version, VERSION);
    let v4 = fijo();
    assert_eq!(v2.escenas[..], v4.escenas[..3]);
    assert_eq!(v2.assets[..], v4.assets[..4]);
    // Las capas fourier no escriben los campos nuevos: solo cambia la versión.
    assert_eq!(v2.a_json(), al_dia(FIJO_V2, 2));
}

/// RNF-08: uno de la versión 3 abre y es la versión 4 sin la escena de curvas.
#[test]
fn v3_abre_y_se_migra() {
    let v3 = Proyecto::desde_json(FIJO_V3).unwrap();
    assert_eq!(v3.version, VERSION);
    let v4 = fijo();
    assert_eq!(v3.escenas[..], v4.escenas[..4]);
    assert_eq!(v3.assets, v4.assets);
    assert_eq!(v3.a_json(), al_dia(FIJO_V3, 3));
}

/// RNF-08: uno de la versión 8 abre, se guarda igual salvo el número de versión y cada
/// toma se dibuja y se mueve.
#[test]
fn v8_abre_se_guarda_igual_y_se_dibuja() {
    let v8 = Proyecto::desde_json(FIJO_V8).unwrap();
    let assets = v8.leer_assets(&carpeta_fijos()).unwrap();
    let ajustes = Ajustes {
        resolucion: [160, 90],
        fps: 2,
    };
    let cuadros = |toma: &str| {
        let mut r = Renderizador::preparar(&v8, toma, &assets, ajustes).unwrap();
        (0..r.cuadros())
            .map(|i| zootropo_core::sha256(r.dibujar(i).data()))
            .collect::<Vec<_>>()
    };

    assert_eq!(v8.version, VERSION);
    assert_eq!(v8.a_json(), al_dia(FIJO_V8, 8));
    let desierto = cuadros("desierto");
    assert_eq!(desierto.len(), 8);
    assert!(desierto.windows(2).all(|par| par[0] != par[1]));
    assert_eq!(cuadros("vinilo").len(), 4);
}

/// RNF-08: uno de la versión 9, con piezas de un `.ora` y un PNG suelto, abre, se guarda
/// igual y se dibuja.
#[test]
fn v9_abre_se_guarda_igual_y_se_dibuja() {
    let v9 = Proyecto::desde_json(FIJO_V9).unwrap();
    let assets = v9.leer_assets(&carpeta_fijos()).unwrap();
    let ajustes = Ajustes {
        resolucion: [160, 90],
        fps: 2,
    };

    assert_eq!(v9.version, VERSION);
    assert_eq!(v9.a_json(), al_dia(FIJO_V9, 9));
    assert!(v9.assets.iter().any(|a| a.capa.is_none()) && v9.assets.iter().any(|a| a.capa.is_some()));
    let mut r = Renderizador::preparar(&v9, "gato", &assets, ajustes).unwrap();
    let cuadros: Vec<String> = (0..r.cuadros())
        .map(|i| zootropo_core::sha256(r.dibujar(i).data()))
        .collect();
    assert_eq!(cuadros.len(), 4);
    assert!(cuadros.windows(2).all(|par| par[0] != par[1]));
}

/// Lo que puede salir mal con una capa de un `.ora`: cada error dice qué pasó y qué hacer.
#[test]
fn errores_de_una_capa_de_ora() {
    let leer = |cambio: &dyn Fn(&mut Asset)| {
        let mut p = Proyecto::desde_json(FIJO_V9).unwrap();
        let cabeza = p.assets.iter_mut().find(|a| a.id == "cabeza").unwrap();
        cambio(cabeza);
        p.validar()
            .and_then(|()| p.leer_assets(&carpeta_fijos()))
            .unwrap_err()
            .0
    };

    let no_esta = leer(&|a| a.capa = Some("ala".into()));
    assert!(
        no_esta.contains("no tiene la capa «ala»; hay: cabeza") && no_esta.contains("«actualizar»"),
        "{no_esta}"
    );
    let cambio = leer(&|a| a.hash = format!("sha256:{}", "0".repeat(64)));
    assert!(
        cambio.contains("la capa «cabeza»") && cambio.contains("«actualizar»"),
        "{cambio}"
    );
    let no_es_ora = leer(&|a| a.ruta = "../../../../muestras/logo.png".into());
    assert!(
        no_es_ora.contains("logo.png") && no_es_ora.contains("no es un zip"),
        "{no_es_ora}"
    );
    let vacia = leer(&|a| a.capa = Some(String::new()));
    assert!(vacia.contains("asset cabeza") && vacia.contains("vacía"), "{vacia}");
}

/// RF-10 en una toma: las curvas se validan al abrir y una bezier fuera de rango se rechaza.
#[test]
fn curvas_en_el_proyecto() {
    let p = fijo();
    let assets = p.leer_assets(&carpeta_fijos()).unwrap();
    let ajustes = Ajustes {
        resolucion: [320, 180],
        fps: 4,
    };
    let hashes = || {
        let mut r = Renderizador::preparar(&p, "corazon-curvas", &assets, ajustes).unwrap();
        (0..r.cuadros())
            .map(|i| zootropo_core::sha256(r.dibujar(i).data()))
            .collect::<Vec<_>>()
    };
    let h = hashes();
    assert_eq!(h, hashes());
    // La escala tiene escalón a partir de 4 s, pero la toma termina antes: todos cambian.
    assert!(h.windows(2).all(|par| par[0] != par[1]));
    let mut mala = fijo();
    let keyframe = &mut mala.escenas[4].tomas[0].capas[0].pistas[2].keyframes[0];
    assert!(matches!(keyframe.curva, Curva::Bezier(_)));
    keyframe.curva = Curva::Bezier([1.3, -0.4, 0.7, 1.4]);
    assert!(Proyecto::desde_json(&mala.a_json()).unwrap_err().0.contains("bezier"));
}

/// RF-11: abrir y volver a guardar da el mismo archivo byte a byte (en la 5, la
/// versión 4 solo cambia su número).
#[test]
fn ida_y_vuelta_identica() {
    let texto = fijo().a_json();
    assert_eq!(texto, al_dia(FIJO, 4), "el archivo guardado difiere del original");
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
    assert_eq!(p.escenas.len(), 5);
    let ids: Vec<&str> = p.tomas().map(|t| t.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "corazon-dibujo",
            "corazon-detalle",
            "trebol-dibujo",
            "ilustracion-regiones",
            "dresscat-linea",
            "corazon-estrella-trebol",
            "corazon-curvas"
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
        ("corazon-curvas", 16),
    ] {
        let mut r = Renderizador::preparar(&p, id, &assets, ajustes).unwrap();
        assert_eq!(r.cuadros(), cuadros, "toma {id}");
        r.dibujar(cuadros - 1);
    }
}

#[test]
fn rechaza_version_futura_con_mensaje_claro() {
    let futura = VERSION + 1;
    let texto = FIJO.replacen("\"version\": 4", &format!("\"version\": {futura}"), 1);
    let e = Proyecto::desde_json(&texto).unwrap_err();
    assert!(e.0.contains(&format!("versión {futura}")), "{e}");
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
