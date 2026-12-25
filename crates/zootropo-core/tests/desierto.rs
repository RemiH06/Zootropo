//! Formato 8: capas `dunas`, piezas con `onda` y el acabado `cine`.

use std::collections::BTreeMap;
use zootropo_core::proyecto::Proyecto;
use zootropo_core::render::{Ajustes, Renderizador};

const AJUSTES: Ajustes = Ajustes {
    resolucion: [160, 90],
    fps: 4,
};

fn barra() -> Vec<u8> {
    let mut px = tiny_skia::Pixmap::new(60, 200).unwrap();
    let mut paint = tiny_skia::Paint::default();
    paint.set_color_rgba8(200, 60, 40, 255);
    let caja = tiny_skia::Rect::from_xywh(15.0, 10.0, 30.0, 180.0).unwrap();
    px.fill_rect(caja, &paint, tiny_skia::Transform::identity(), None);
    px.encode_png().unwrap()
}

/// Una figura de pie en un llano, con el sol detrás.
fn proyecto(
    dunas: &str,
    pieza: &str,
    pistas: &str,
    cine: &str,
) -> Result<(Proyecto, BTreeMap<String, Vec<u8>>), String> {
    let d = barra();
    // Llano y sin polvo, salvo que la prueba pida otra cosa (una llave repetida es error).
    let mut dunas = dunas.to_string();
    for llave in ["polvo", "alto", "ondas"] {
        if !dunas.contains(&format!("\"{llave}\"")) {
            dunas += &format!(", \"{llave}\": 0.0");
        }
    }
    let parametros = r##""parametros": { "muestras": 8, "terminos": 8, "avance": 1.0, "grosor": 4.0, "color": "#ffffff",
      "colores_originales": true, "epiciclos": false, "color_epiciclos": "#ffffff""##;
    let json = format!(
        r##"{{ "version": 8, "fps": 4, "resolucion": [160, 90], "semilla": 3, "fondo": "#16141c",
  "assets": [{{ "id": "barra", "ruta": "barra.png", "hash": "{}" }}],
  "escenas": [{{ "id": "e", "nombre": "E", "tomas": [{{ "id": "t", "duracion": 2.0 {cine}, "capas": [
    {{ "id": "d", "tipo": "dunas", {parametros}, "y": 1.2, "escala": 1.4 }}, "pistas": [],
      "dunas": {{ "horizonte": 0.4, "sol_azimut": 20.0, "sol_altura": 25.0 {dunas} }} }},
    {{ "id": "m", "tipo": "volumen", {parametros}, "escala": 0.5, "y": 0.0 }}, "pistas": [{pistas}],
      "volumen": {{ "grosor": 0.5, "luz_azimut": -40.0, "luz_altura": 35.0, "bandas": 3, "brillo": false, "borde": false, "contorno": 0.0,
        "sombra": "#585080", "tinta": "#100e14", "acabado": "pintado", "piezas": [ {{ "id": "barra", "fuente": "barra", "pivote": [30, 10] {pieza} }} ] }} }}
  ] }}] }}] }}"##,
        zootropo_core::sha256(&d)
    );
    let p = Proyecto::desde_json(&json).map_err(|e| e.0)?;
    Ok((p, BTreeMap::from([("barra".to_string(), d)])))
}

fn cuadros(p: &(Proyecto, BTreeMap<String, Vec<u8>>), cuales: &[u64]) -> Vec<Vec<u8>> {
    let mut r = Renderizador::preparar(&p.0, "t", &p.1, AJUSTES).unwrap();
    cuales.iter().map(|&i| r.dibujar(i).data().to_vec()).collect()
}

const FIGURA: &str = r#", "figura": "m", "distancia": 5.0"#;
const ONDA: &str = r#", "onda": { "direccion": 90.0, "amplitud": 14.0, "largo": 120.0, "velocidad": 1.0 }"#;

#[test]
fn la_figura_le_hace_sombra_a_la_arena_hacia_la_camara() {
    // Con la figura fuera de cuadro no hay sombra; lo demás queda igual.
    let lejos = r#"{ "parametro": "x", "keyframes": [{ "t": 0.0, "valor": -5.0, "curva": "lineal" }] }"#;
    let con = &cuadros(&proyecto(FIGURA, "", "", "").unwrap(), &[0])[0];
    let sin = &cuadros(&proyecto(FIGURA, "", lejos, "").unwrap(), &[0])[0];
    let mut oscurecidos = 0;
    for (i, (a, b)) in con.chunks(4).zip(sin.chunks(4)).enumerate() {
        let (x, y) = (i % 160, i / 160);
        let es_figura = (70..90).contains(&x) && y < 70;
        if a == b || es_figura {
            continue;
        }
        // Con el sol atrás, la sombra solo cae del pie hacia la cámara.
        assert!(y > 60, "cambió el pixel {x},{y}");
        assert!(a[0] <= b[0]);
        oscurecidos += 1;
    }
    assert!(oscurecidos > 40, "{oscurecidos}");
}

#[test]
fn cada_cuadro_sale_de_su_numero() {
    let p = proyecto(
        r#", "polvo": 1.0, "alto": 9.0, "llano": 8.0, "ondas": 1.0, "huellas": [[0.0, 3.0, 0.5]]"#,
        ONDA,
        "",
        r#", "cine": {}"#,
    )
    .unwrap();
    let orden = cuadros(&p, &[0, 1, 2, 3]);
    let salteados = cuadros(&p, &[3, 1]);
    assert_eq!(orden[3], salteados[0]);
    assert_eq!(orden[1], salteados[1]);
    assert_ne!(orden[0], orden[1]);
}

#[test]
fn la_onda_se_apaga_con_su_pista_y_la_dobla_mueve_la_punta() {
    let pista = |p: &str, v: f64| {
        format!(
            r#"{{ "parametro": "{p}", "pieza": "barra", "keyframes": [{{ "t": 0.0, "valor": {v:?}, "curva": "lineal" }}] }}"#
        )
    };
    let rigida = cuadros(&proyecto("", "", "", "").unwrap(), &[1]);
    let quieta = cuadros(&proyecto("", ONDA, &pista("onda", 0.0), "").unwrap(), &[1]);
    assert_eq!(rigida, quieta);
    assert_ne!(rigida, cuadros(&proyecto("", ONDA, "", "").unwrap(), &[1]));
    let doblada = cuadros(
        &proyecto(
            "",
            ONDA,
            &format!("{}, {}", pista("onda", 0.0), pista("dobla", 60.0)),
            "",
        )
        .unwrap(),
        &[1],
    );
    assert_ne!(rigida, doblada);
    // Sin `onda` no hay tela que doblar.
    assert!(
        proyecto("", "", &pista("dobla", 60.0), "")
            .unwrap_err()
            .contains("onda")
    );
}

#[test]
fn el_cine_no_toca_un_cuadro_transparente() {
    let dibujar = |cine: &str, transparente: bool| {
        let (p, assets) = proyecto("", "", "", cine).unwrap();
        let mut r = Renderizador::preparar(&p, "t", &assets, AJUSTES).unwrap();
        r.transparente(transparente);
        r.dibujar(0).data().to_vec()
    };
    let cine = r#", "cine": { "vineta": 0.8 }"#;
    assert_ne!(dibujar(cine, false), dibujar("", false));
    assert_eq!(dibujar(cine, true), dibujar("", true));
}

/// `cine.color`: brilla la barra roja (saturación 0.8) y no lo gris, y el halo tiñe hacia
/// ella en vez de aclarar parejo. Con una saturación que nada alcanza no cambia nada.
#[test]
fn el_resplandor_por_color_solo_sale_de_lo_saturado() {
    let cuadro = |resplandor: f64, color: f64| {
        let cine = format!(
            r#", "cine": {{ "resplandor": {resplandor:?}, "umbral": 0.3, "color": {color:?}, "vineta": 0.0, "grano": 0.0, "contraste": 0.0 }}"#
        );
        cuadros(&proyecto("", "", "", &cine).unwrap(), &[0]).remove(0)
    };
    let apagado = cuadro(0.0, 0.7);
    assert_eq!(cuadro(3.0, 0.95), apagado);
    let brilla = cuadro(3.0, 0.7);
    let mut cambian = 0;
    let gris = |c: &[u8]| zootropo_core::color::saturacion([c[0], c[1], c[2], c[3]]) < 0.7;
    for (a, b) in apagado.chunks(4).zip(brilla.chunks(4)).filter(|(a, b)| a != b && gris(a)) {
        cambian += 1;
        // El rojo le saca al azul por lo menos lo de antes: se tiñe.
        assert!(b[0] as i32 - b[2] as i32 >= a[0] as i32 - a[2] as i32 - 1, "{a:?} -> {b:?}");
    }
    assert!(cambian > 100, "{cambian}");
    assert!(proyecto("", "", "", r#", "cine": { "color": 1.2 }"#).unwrap_err().contains("color"));
}

/// La cámara en cero y un efecto de imprenta encima: la página de manga de `docs/estilo.md`.
fn impreso(efectos: &str) -> String {
    format!(r#", "cine": {{ "resplandor": 0.0, "vineta": 0.0, "grano": 0.0, "contraste": 0.0, "efectos": {efectos} }}"#)
}

#[test]
fn el_semitono_del_cine_deja_solo_tinta_y_papel() {
    let semitono = impreso(r##"{ "halftone": { "cell": 0.05, "ink": "#101010", "paper": "#f0e8d8" } }"##);
    let p = proyecto("", "", "", &semitono).unwrap();
    let cuadro = &cuadros(&p, &[0])[0];
    let mut tinta = 0;
    for c in cuadro.chunks(4) {
        assert!(c[..3] == [0x10; 3] || c[..3] == [0xf0, 0xe8, 0xd8], "{c:?}");
        tinta += usize::from(c[0] == 0x10);
    }
    assert!(tinta > 0 && tinta < cuadro.len() / 4, "{tinta}");
    // Contraprueba: sin el semitono hay más de dos colores.
    let sin = &cuadros(&proyecto("", "", "", &impreso("{}")).unwrap(), &[0])[0];
    let mut colores: Vec<&[u8]> = sin.chunks(4).collect();
    colores.sort();
    colores.dedup();
    assert!(colores.len() > 2, "{}", colores.len());
}

#[test]
fn el_tramado_del_cine_es_gris_de_dos_niveles_y_fijo() {
    let p = proyecto("", "", "", &impreso(r#"{ "dither": { "levels": 2, "mode": "bayer" } }"#)).unwrap();
    let [a, b] = <[_; 2]>::try_from(cuadros(&p, &[1, 1])).unwrap();
    assert_eq!(a, b);
    assert!(a.chunks(4).all(|c| (c[0] == 0 || c[0] == 255) && c[0] == c[1] && c[1] == c[2]));
    assert!(a.chunks(4).any(|c| c[0] == 255));
}

#[test]
fn el_cine_rechaza_efectos_que_no_estan() {
    for (efectos, dice) in [
        (r#"{ "kuwahara": 3 }"#, "todavía no está"),
        (r#"{ "semitono": 0.01 }"#, "desconocido"),
        (r#"{ "dither": 40 }"#, "dither"),
    ] {
        let Err(e) = proyecto("", "", "", &impreso(efectos)) else { panic!("aceptó {efectos}") };
        assert!(e.contains("cine.efectos") && e.contains(dice), "{e}");
    }
}

#[test]
fn validacion_de_las_dunas() {
    for (mala, dice) in [
        (r#", "figura": "nadie", "distancia": 5.0"#, "figura"),
        (r#", "figura": "m""#, "distancia"),
        (r#", "cresta": [[1.0, 2.0, 3.0], [0.0, 2.0, 3.0]]"#, "cresta"),
        (r#", "niebla": 0.0"#, "niebla"),
        (r#", "arena": "rojo""#, "dunas"),
    ] {
        let e = proyecto(mala, "", "", "").unwrap_err();
        assert!(e.contains(dice), "{e}");
    }
}
