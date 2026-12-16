//! Formatos 6 y 7: capas `humo`, detalles que se prenden, se corren y se recortan, y
//! color de la luz.

use std::collections::BTreeMap;
use zootropo_core::proyecto::Proyecto;
use zootropo_core::render::{Ajustes, Renderizador};

const AJUSTES: Ajustes = Ajustes {
    resolucion: [160, 90],
    fps: 4,
};

fn png(rgb: [u8; 3], radio: f32) -> Vec<u8> {
    let mut px = tiny_skia::Pixmap::new(128, 128).unwrap();
    let mut paint = tiny_skia::Paint::default();
    paint.set_color_rgba8(rgb[0], rgb[1], rgb[2], 255);
    let circulo = tiny_skia::PathBuilder::from_circle(64.0, 64.0, radio).unwrap();
    px.fill_path(
        &circulo,
        &paint,
        tiny_skia::FillRule::Winding,
        tiny_skia::Transform::identity(),
        None,
    );
    px.encode_png().unwrap()
}

fn proyecto(capas: &str) -> (Proyecto, BTreeMap<String, Vec<u8>>) {
    let assets = BTreeMap::from([
        ("cara".to_string(), png([200, 60, 40], 60.0)),
        ("ojo".to_string(), png([20, 220, 60], 25.0)),
    ]);
    let lista: Vec<String> = assets
        .iter()
        .map(|(id, d)| {
            format!(
                r#"{{ "id": "{id}", "ruta": "{id}.png", "hash": "{}" }}"#,
                zootropo_core::sha256(d)
            )
        })
        .collect();
    let json = format!(
        r##"{{ "version": 6, "fps": 4, "resolucion": [160, 90], "semilla": 3, "fondo": "#16141c", "assets": [{}],
  "escenas": [{{ "id": "e", "nombre": "E", "tomas": [{{ "id": "t", "duracion": 2.0, "capas": [{capas}] }}] }}] }}"##,
        lista.join(",")
    );
    (Proyecto::desde_json(&json).unwrap_or_else(|e| panic!("{e}")), assets)
}

const HUMO: &str = r##"{ "id": "h", "tipo": "humo", "pistas": [], "humo": { "ritmo": 7.0, "vida": 4.0, "radio": 0.04,
  "crecimiento": 4.0, "ancho": 0.02, "viento": 0.2, "turbulencia": 0.12, "suavidad": 0.35, "opacidad": 0.9, "cadencia": 12,
  "luz_azimut": -40.0, "luz_altura": 35.0, "sombra": "#6f6484", "semilla": 0 } }"##;

fn muneco(volumen: &str, pistas: &str) -> String {
    format!(
        r##"{{ "id": "m", "tipo": "volumen", "parametros": {{ "muestras": 8, "terminos": 8, "avance": 1.0, "grosor": 4.0, "escala": 0.8,
  "color": "#ffffff", "colores_originales": true, "epiciclos": false, "color_epiciclos": "#ffffff" }},
  "volumen": {{ "grosor": 1.0, "luz_azimut": -40.0, "luz_altura": 35.0, "bandas": 3, "brillo": false, "borde": false, "contorno": 0.0,
  "sombra": "#585080", "tinta": "#100e14", "acabado": "pintado", {volumen} "piezas": [ {{ "id": "cara", "fuente": "cara" }},
  {{ "id": "ojo", "fuente": "ojo", "padre": "cara", "detalle": true }} ] }}, "pistas": [{pistas}] }}"##
    )
}

const PARPADEO: &str = r#"{ "parametro": "visible", "pieza": "ojo", "keyframes": [ { "t": 0.0, "valor": 1.0, "curva": "escalon" },
  { "t": 0.5, "valor": 0.0, "curva": "escalon" }, { "t": 1.0, "valor": 1.0, "curva": "escalon" } ] }"#;

fn cuadros(p: &Proyecto, assets: &BTreeMap<String, Vec<u8>>, orden: &[u64]) -> Vec<Vec<u8>> {
    let mut r = Renderizador::preparar(p, "t", assets, AJUSTES).unwrap();
    orden.iter().map(|&i| r.dibujar(i).data().to_vec()).collect()
}

/// [R, G, B] del centro del cuadro.
fn centro(cuadro: &[u8]) -> [u8; 3] {
    let i = (45 * 160 + 80) * 4;
    [cuadro[i], cuadro[i + 1], cuadro[i + 2]]
}

#[test]
fn el_humo_no_depende_del_orden_y_se_retoca() {
    let (p, assets) = proyecto(HUMO);
    assert_eq!(Proyecto::desde_json(&p.a_json()).unwrap(), p);
    let orden = cuadros(&p, &assets, &[0, 1, 2, 3, 4, 5, 6, 7]);
    let salteado = cuadros(&p, &assets, &[5, 0, 7]);
    assert_eq!(salteado, [5, 0, 7].map(|i: usize| orden[i].clone()));
    assert_ne!(orden[0], orden[1]);

    let mut otro = p.clone();
    otro.semilla = 4;
    otro.escenas[0].tomas[0].capas[0].humo.as_mut().unwrap().viento = -0.5;
    let mut r = Renderizador::preparar(&p, "t", &assets, AJUSTES).unwrap();
    r.dibujar(2);
    assert!(r.retocar(&otro, "t", AJUSTES).unwrap());
    let nuevo = cuadros(&otro, &assets, &[2]);
    assert_eq!(r.dibujar(2).data(), &nuevo[0][..]);
    assert_ne!(nuevo[0], orden[2]);
}

#[test]
fn validacion_del_humo() {
    let (p, _) = proyecto(HUMO);
    let con = |f: &dyn Fn(&mut zootropo_core::proyecto::Capa)| {
        let mut q = p.clone();
        f(&mut q.escenas[0].tomas[0].capas[0]);
        q.validar()
    };
    assert!(con(&|_| {}).is_ok());
    assert!(con(&|c| c.humo = None).is_err());
    assert!(con(&|c| c.fuente = "cara".into()).is_err());
    assert!(con(&|c| c.humo.as_mut().unwrap().vida = f64::NAN).is_err());
    let mucho = con(&|c| {
        let h = c.humo.as_mut().unwrap();
        (h.ritmo, h.vida) = (240.0, 100.0);
    });
    assert!(mucho.unwrap_err().0.contains("a la vez"));
}

#[test]
fn un_detalle_se_prende_y_se_apaga() {
    let (p, assets) = proyecto(&muneco("", PARPADEO));
    let f = cuadros(&p, &assets, &[0, 1, 2, 3, 4, 5]);
    let verde = |c: &[u8]| {
        let [r, g, _] = centro(c);
        g > r
    };
    assert_eq!(
        [0, 1, 2, 3, 4, 5].map(|i: usize| verde(&f[i])),
        [true, true, false, false, true, true]
    );
    // Sin la pista, igual que prendido; y en cualquier orden, los mismos bytes.
    let (fijo, _) = proyecto(&muneco("", ""));
    assert_eq!(cuadros(&fijo, &assets, &[0])[0], f[0]);
    assert_eq!(cuadros(&p, &assets, &[3, 4, 2]), [3, 4, 2].map(|i: usize| f[i].clone()));
    // Quitar la pista con el detalle apagado lo regresa.
    let mut r = Renderizador::preparar(&p, "t", &assets, AJUSTES).unwrap();
    r.dibujar(3);
    assert!(r.retocar(&fijo, "t", AJUSTES).unwrap());
    assert_eq!(r.dibujar(3).data(), &f[0][..]);

    let mut mala = p.clone();
    mala.escenas[0].tomas[0].capas[0].pistas[0].pieza = Some("cara".into());
    assert!(mala.validar().unwrap_err().0.contains("no es un detalle"));
    mala.escenas[0].tomas[0].capas[0].pistas[0].pieza = None;
    assert!(mala.validar().is_err());
}

#[test]
fn el_color_de_la_luz_tine_lo_iluminado() {
    let (p, assets) = proyecto(&muneco("", ""));
    let (q, _) = proyecto(&muneco(r##""color_luz": "#ff8040","##, ""));
    let (a, b) = (
        centro(&cuadros(&p, &assets, &[0])[0]),
        centro(&cuadros(&q, &assets, &[0])[0]),
    );
    assert!(b[1] < a[1], "{a:?} {b:?}");
}

/// Un ojo chico que se corre hasta la orilla de la cara, entero o recortado por un
/// detalle del centro.
#[test]
fn un_detalle_se_corre_y_se_recorta() {
    let corre = r#"{ "parametro": "mueve_x", "pieza": "ojo", "keyframes": [ { "t": 0.0, "valor": 0.0, "curva": "escalon" },
      { "t": 0.5, "valor": 34.0, "curva": "escalon" }, { "t": 1.0, "valor": 0.3, "curva": "escalon" } ] }"#;
    let (p, assets) = proyecto(&muneco("", corre));
    let verdes = |c: &[u8]| c.chunks(4).filter(|p| p[1] > p[0]).count();
    let f = cuadros(&p, &assets, &[0, 2, 4]);
    let verde_en = |c: &[u8], x: usize| c[(45 * 160 + x) * 4 + 1] > c[(45 * 160 + x) * 4];
    assert!(verde_en(&f[0], 80) && !verde_en(&f[0], 99));
    assert!(!verde_en(&f[1], 80) && verde_en(&f[1], 99));
    // Menos de un pixel no lo mueve.
    assert_eq!(f[0], f[2]);

    // Recortado por otro igual que se queda en el centro, solo queda el traslape.
    let mut q = p.clone();
    let piezas = &mut q.escenas[0].tomas[0].capas[0].volumen.as_mut().unwrap().piezas;
    let mut blanco = piezas[1].clone();
    blanco.id = "blanco".into();
    blanco.fuente = "cara".into();
    piezas[1].recorte = Some("ojo2".into());
    let mut ojo2 = piezas[1].clone();
    (ojo2.id, ojo2.recorte) = ("ojo2".into(), None);
    piezas.insert(1, ojo2);
    piezas.insert(2, blanco); // tapa a ojo2: solo se ve el recortado
    q.validar().unwrap();
    let g = cuadros(&q, &assets, &[0, 2]);
    assert!(verdes(&g[0]) > 0 && verdes(&g[1]) > 0);
    assert!(
        verdes(&g[1]) * 2 < verdes(&f[1]),
        "{} y {}",
        verdes(&g[1]),
        verdes(&f[1])
    );
    assert!(!verde_en(&g[1], 99));
    assert_eq!(Proyecto::desde_json(&q.a_json()).unwrap(), q);

    // Retocar las pistas de un renderizador ya movido da lo mismo que preparar.
    let mut quieto = q.clone();
    quieto.escenas[0].tomas[0].capas[0].pistas.clear();
    let mut r = Renderizador::preparar(&q, "t", &assets, AJUSTES).unwrap();
    r.dibujar(2);
    assert!(r.retocar(&quieto, "t", AJUSTES).unwrap());
    assert_eq!(r.dibujar(2).data(), &g[0][..]);

    for malo in ["ojo", "cara", "nadie"] {
        let mut m = p.clone();
        m.escenas[0].tomas[0].capas[0].volumen.as_mut().unwrap().piezas[1].recorte = Some(malo.into());
        assert!(m.validar().is_err(), "recorte con {malo}");
    }
    let mut m = p.clone();
    m.escenas[0].tomas[0].capas[0].pistas[0].pieza = None;
    assert!(m.validar().is_err());
}
