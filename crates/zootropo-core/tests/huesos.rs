//! Articulaciones (A4): límites de una pieza y huesos de una malla, desde el proyecto.

use std::collections::BTreeMap;
use tiny_skia::{Color, Pixmap};
use zootropo_core::Result;
use zootropo_core::proyecto::Proyecto;
use zootropo_core::render::{Ajustes, Renderizador};

const AJUSTES: Ajustes = Ajustes {
    resolucion: [160, 90],
    fps: 8,
};

/// Una caja larga con un hueso a la mitad que dobla de 0 a 90 grados.
const BARRA: &str = r#"{"vertices": [[10,40,-10],[10,60,-10],[10,60,10],[10,40,10],[60,40,-10],[60,60,-10],[60,60,10],[60,40,10],
      [110,40,-10],[110,60,-10],[110,60,10],[110,40,10]],
    "triangulos": [[0,1,2],[0,2,3],[8,10,9],[8,11,10],
      [0,4,5],[0,5,1],[1,5,6],[1,6,2],[2,6,7],[2,7,3],[3,7,4],[3,4,0],
      [4,8,9],[4,9,5],[5,9,10],[5,10,6],[6,10,11],[6,11,7],[7,11,8],[7,8,4]],
    "huesos": [{"id": "codo", "cabeza": [60,50,0], "flexion": {"eje": [0,0,1], "limite": [0,90]},
      "torsion": {"eje": [1,0,0]}, "pesos": [[4,0.5],[5,0.5],[6,0.5],[7,0.5],[8,1],[9,1],[10,1],[11,1]]}]}"#;

fn pista(parametro: &str, de: &str, valores: [f64; 2], curva: &str) -> String {
    format!(
        r#"{{ "parametro": "{parametro}", "pieza": "barra", {de} "keyframes": [
            {{ "t": 0.0, "valor": {:?}, "curva": {curva} }}, {{ "t": 1.0, "valor": {:?}, "curva": "lineal" }} ] }}"#,
        valores[0], valores[1]
    )
}

/// La barra con un músculo de su mitad al hueso: su huella es el anillo del medio.
fn barra_con_musculo() -> String {
    BARRA.trim_end_matches('}').to_string()
        + r#", "musculos": [{"id": "m", "origen": {"punto": [20,50,0]}, "insercion": {"hueso": "codo", "punto": [100,50,0]},
        "vientre": 0.5, "encoge": 0.3, "huella": [[4,1,[0,-10,-10]],[5,1,[0,10,-10]],[6,1,[0,10,10]],[7,1,[0,-10,10]]]}]}"#
}

/// Un muñeco de una pieza, con `ajustes` de la pieza (JSON) y sus pistas.
fn preparar(ajustes: &str, pistas: &str) -> Result<Renderizador> {
    preparar_con(BARRA, ajustes, pistas)
}

fn preparar_con(forma: &str, ajustes: &str, pistas: &str) -> Result<Renderizador> {
    let mut px = Pixmap::new(120, 100).unwrap();
    px.fill(Color::from_rgba8(200, 60, 40, 255));
    let png = px.encode_png().unwrap();
    let json = format!(
        r##"{{ "version": 13, "fps": 8, "resolucion": [160, 90], "semilla": 0, "fondo": "#16141c",
  "assets": [{{ "id": "color", "ruta": "c.png", "hash": "{}" }}, {{ "id": "forma", "ruta": "f.json", "hash": "{}" }}],
  "escenas": [{{ "id": "e", "nombre": "E", "tomas": [{{ "id": "t", "duracion": 1.0, "capas": [
    {{ "id": "c", "tipo": "volumen", "volumen": {{ "grosor": 1.0, "luz_azimut": -40.0, "luz_altura": 35.0, "bandas": 3, "brillo": true, "borde": true,
        "contorno": 2.0, "sombra": "#585080", "tinta": "#100e14",
        "piezas": [{{ "id": "barra", "fuente": "color", "completa": true {ajustes} }}] }}, "pistas": [{pistas}] }} ] }}] }}] }}"##,
        zootropo_core::sha256(&png),
        zootropo_core::sha256(forma.as_bytes())
    );
    let p = Proyecto::desde_json(&json)?;
    assert_eq!(Proyecto::desde_json(&p.a_json())?, p, "se guarda y se abre igual");
    let assets = BTreeMap::from([("color".into(), png), ("forma".into(), forma.as_bytes().to_vec())]);
    Renderizador::preparar(&p, "t", &assets, AJUSTES)
}

fn cuadros(mut r: Renderizador) -> Vec<String> {
    (0..r.cuadros())
        .map(|i| zootropo_core::sha256(r.dibujar(i).data()))
        .collect()
}

const MALLA: &str = r#", "malla": "forma""#;
const CODO: &str = r#""hueso": "codo","#;

/// RF-A-05 en un hueso: lo que se pasa se dibuja en el límite y se avisa; lo que cabe,
/// ni se toca ni se avisa.
#[test]
fn un_hueso_no_pasa_de_su_limite() {
    let con = |valores| preparar(MALLA, &pista("flexion", CODO, valores, r#""lineal""#)).unwrap();
    let pasada = con([130.0, 130.0]);
    let avisos: Vec<String> = pasada.avisos().map(String::from).collect();
    assert_eq!(avisos.len(), 1);
    for parte in ["«barra»", "«codo»", "flexion", "130.0", "0 a 90", "8 de 8"] {
        assert!(avisos[0].contains(parte), "falta {parte}: {}", avisos[0]);
    }
    let justa = con([90.0, 90.0]);
    assert_eq!(justa.avisos().count(), 0);
    let justa = cuadros(justa);
    assert_eq!(cuadros(pasada), justa);
    // Contraprueba: el hueso sí mueve la malla.
    assert_ne!(cuadros(con([45.0, 45.0])), justa);
    assert_eq!(cuadros(con([-20.0, -20.0])), cuadros(con([0.0, 0.0])));
    // La torsión de este hueso no tiene límite.
    let libre = preparar(MALLA, &pista("torsion", CODO, [400.0, 400.0], r#""lineal""#)).unwrap();
    assert_eq!(libre.avisos().count(), 0);
}

/// RF-A-05 en una pieza inflada, con una curva que rebasa entre dos valores que caben.
#[test]
fn una_pieza_no_pasa_de_su_limite_ni_entre_keyframes() {
    let limites = r#", "limites": { "rotacion": [-10.0, 20.0] }"#;
    let rebasa = pista("rotacion", "", [0.0, 20.0], r#"{ "bezier": [0.3, 0.0, 0.4, 2.0] }"#);
    let con = preparar(limites, &rebasa).unwrap();
    let avisos: Vec<&str> = con.avisos().collect();
    assert_eq!(avisos.len(), 1);
    assert!(avisos[0].contains("rotacion") && avisos[0].contains("-10 a 20"), "{}", avisos[0]);
    let sin = preparar("", &rebasa).unwrap();
    assert_eq!(sin.avisos().count(), 0);
    let (con, sin) = (cuadros(con), cuadros(sin));
    assert_eq!(con[0], sin[0], "lo que cabe sale igual");
    assert!((1..8).any(|i| con[i] != sin[i]));
}

#[test]
fn rechaza_pistas_de_huesos_que_no_hay() {
    let falla = |ajustes: &str, p: String| preparar(ajustes, &p).err().unwrap().0;
    let lineal = r#""lineal""#;
    let otro = falla(MALLA, pista("flexion", r#""hueso": "rodilla","#, [0.0; 2], lineal));
    assert!(otro.contains("«rodilla»") && otro.contains("codo"), "{otro}");
    let eje = falla(MALLA, pista("abduccion", CODO, [0.0; 2], lineal));
    assert!(eje.contains("Abduccion"), "{eje}");
    assert!(falla("", pista("flexion", CODO, [0.0; 2], lineal)).contains("no tiene malla"));
    assert!(falla(MALLA, pista("flexion", "", [0.0; 2], lineal)).contains("«hueso»"));
    assert!(falla(MALLA, pista("giro", CODO, [0.0; 2], lineal)).contains("«hueso»"));
    let al_reves = r#", "limites": { "giro": [10.0, 20.0] }"#;
    assert!(falla(al_reves, String::new()).contains("incluye el 0"));
}

/// A5, la activación (formato 13): tenso, el músculo engorda sin moverse el hueso; suelto
/// es como sin pista; lo que pasa de 1 se recorta y se avisa.
#[test]
fn un_musculo_tenso_engorda() {
    let forma = barra_con_musculo();
    let m = r#""musculo": "m","#;
    let con = |valores| preparar_con(&forma, MALLA, &pista("activacion", m, valores, r#""lineal""#)).unwrap();
    let sin = cuadros(preparar_con(&forma, MALLA, "").unwrap());
    assert_eq!(cuadros(con([0.0, 0.0])), sin);
    let tenso = cuadros(con([1.0, 1.0]));
    assert_ne!(tenso, sin);
    let pasada = con([1.5, 1.5]);
    let avisos: Vec<String> = pasada.avisos().map(String::from).collect();
    assert_eq!(avisos.len(), 1);
    assert!(avisos[0].contains("músculo «m»") && avisos[0].contains("0 a 1"), "{}", avisos[0]);
    assert_eq!(cuadros(pasada), tenso);
}

#[test]
fn rechaza_pistas_de_musculos_que_no_hay() {
    let forma = barra_con_musculo();
    let falla = |p: String| preparar_con(&forma, MALLA, &p).err().unwrap().0;
    let lineal = r#""lineal""#;
    let otro = falla(pista("activacion", r#""musculo": "biceps","#, [0.0; 2], lineal));
    assert!(otro.contains("«biceps»") && otro.contains("hay: m"), "{otro}");
    assert!(falla(pista("activacion", "", [0.0; 2], lineal)).contains("«musculo»"));
    assert!(falla(pista("flexion", r#""hueso": "codo", "musculo": "m","#, [0.0; 2], lineal)).contains("«musculo»"));
}
