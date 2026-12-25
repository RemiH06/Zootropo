//! Capas `volumen` (v2, iteración V2.1): formato 5, determinismo y opciones de estilo.
//!
//! La fuente es un disco en PNG con fondo transparente, generado aquí.

use std::collections::BTreeMap;
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};
use zootropo_core::capas::volumen::{Acabado, ParametrosVolumen, Perfil, PiezaVolumen, PuntoRelieve, Rayado};
use zootropo_core::proyecto::Proyecto;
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
    {{ "id": "c", "tipo": "volumen", "volumen": {volumen}, "pistas": [{pistas}] }}
  ] }}] }}]
}}"##,
        zootropo_core::sha256(&png)
    );
    let p = Proyecto::desde_json(&json).unwrap();
    (p, BTreeMap::from([("disco".to_string(), png)]))
}

fn volumen_json(v: &ParametrosVolumen) -> String {
    let mut v = v.clone();
    if v.piezas.is_empty() {
        v.piezas.push(PiezaVolumen::nueva("disco", "disco"));
    }
    serde_json::to_string(&v).unwrap()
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
    assert!(sin_bloque.unwrap_err().0.contains("falta la fuente"));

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

    // `radio` solo con bisel o lamina, y positivo.
    let con_radio = |perfil: Perfil, radio: f64| {
        let (mut p, _) = proyecto(&volumen_json(&ParametrosVolumen::default()), "");
        let pieza = &mut p.escenas[0].tomas[0].capas[0].volumen.as_mut().unwrap().piezas[0];
        pieza.perfil = perfil;
        pieza.radio = Some(radio);
        p.validar()
    };
    assert!(con_radio(Perfil::Globo, 10.0).unwrap_err().0.contains("solo aplica"));
    assert!(con_radio(Perfil::Bisel, 0.0).unwrap_err().0.contains("fuera de"));
    assert!(con_radio(Perfil::Lamina, 6.0).is_ok());

    // `piel` pide un padre.
    let (mut sin_padre, _) = proyecto(&volumen_json(&ParametrosVolumen::default()), "");
    sin_padre.escenas[0].tomas[0].capas[0].volumen.as_mut().unwrap().piezas[0].piel = true;
    assert!(sin_padre.validar().unwrap_err().0.contains("«piel»"));

    // Una pista por pieza: la pieza existe y solo anima giro, inclinacion o rotacion.
    let con_pista = |parametro: &str, pieza: &str| {
        let pista = format!(
            r#"{{ "parametro": "{parametro}", "pieza": "{pieza}", "keyframes": [ {{ "t": 0.0, "valor": 10.0, "curva": "lineal" }} ] }}"#
        );
        let (mut p, _) = proyecto(&volumen_json(&ParametrosVolumen::default()), "");
        p.escenas[0].tomas[0].capas[0].pistas = serde_json::from_str(&format!("[{pista}]")).unwrap();
        p.validar()
    };
    assert!(con_pista("rotacion", "disco").is_ok());
    assert!(con_pista("rotacion", "nadie").unwrap_err().0.contains("no existe"));
    assert!(con_pista("escala", "disco").unwrap_err().0.contains("solo anima"));
}

/// Un punto de altura cambia el cuadro; fuera de la pieza, el error lo dice.
#[test]
fn relieve_en_el_proyecto() {
    let con = |x: f64, altura: f64| {
        let mut pieza = PiezaVolumen::nueva("disco", "disco");
        pieza.relieve = vec![PuntoRelieve {
            x,
            y: 64.0,
            altura,
            radio: None,
        }];
        let v = ParametrosVolumen {
            piezas: vec![pieza],
            ..Default::default()
        };
        let (p, assets) = proyecto(&volumen_json(&v), "");
        Renderizador::preparar(&p, "t", &assets, AJUSTES).map(|mut r| zootropo_core::sha256(r.dibujar(0).data()))
    };
    let plano = hashes(
        &proyecto(&volumen_json(&ParametrosVolumen::default()), "").0,
        &proyecto(&volumen_json(&ParametrosVolumen::default()), "").1,
        &[0],
    )[0]
    .clone();
    assert_ne!(con(64.0, 25.0).unwrap(), plano);
    assert_eq!(con(64.0, 25.0).unwrap(), con(64.0, 25.0).unwrap());
    assert!(con(2.0, 25.0).unwrap_err().0.contains("fuera de la pieza"));
}

/// Cambiar piezas con las mismas imágenes se retoca (sin triangular) y da los mismos
/// bytes que preparar de cero; si el cambio no sirve, el renderizador queda como estaba.
#[test]
fn retocar_un_muneco_igual_que_preparar() {
    retocar_igual_que_preparar(ParametrosVolumen::default());
    // Las pinceladas se guardan con la imagen: retocar no debe dejar las viejas.
    retocar_igual_que_preparar(ParametrosVolumen {
        acabado: Acabado::Pintado,
        pinceladas: 1.0,
        ..Default::default()
    });
}

fn retocar_igual_que_preparar(base: ParametrosVolumen) {
    let dos = |f: &dyn Fn(&mut Vec<PiezaVolumen>)| {
        let mut piezas = vec![
            PiezaVolumen::nueva("abajo", "disco"),
            PiezaVolumen::nueva("arriba", "disco"),
        ];
        piezas[1].origen = [30.0, -20.0];
        f(&mut piezas);
        let v = ParametrosVolumen { piezas, ..base.clone() };
        proyecto(&volumen_json(&v), GIRO)
    };
    let (p, assets) = dos(&|_| {});
    let mut r = Renderizador::preparar(&p, "t", &assets, AJUSTES).unwrap();
    r.dibujar(0);
    let (q, _) = dos(&|piezas| {
        piezas[1].padre = Some("abajo".into());
        piezas[1].perfil = Perfil::Bisel;
        piezas[0].pivote = Some([64.0, 90.0]);
        piezas[0].relieve = vec![PuntoRelieve {
            x: 64.0,
            y: 64.0,
            altura: 20.0,
            radio: Some(30.0),
        }];
    });
    assert!(r.retocar(&q, "t", AJUSTES).unwrap());
    let mut nuevo = Renderizador::preparar(&q, "t", &assets, AJUSTES).unwrap();
    for i in [0, 3, 7] {
        assert_eq!(r.dibujar(i).data(), nuevo.dibujar(i).data(), "cuadro {i}");
    }
    let (fuera, _) = dos(&|piezas| {
        piezas[0].relieve = vec![PuntoRelieve {
            x: 1.0,
            y: 1.0,
            altura: 20.0,
            radio: None,
        }];
    });
    assert!(r.retocar(&fuera, "t", AJUSTES).is_err());
    assert_eq!(r.dibujar(3).data(), nuevo.dibujar(3).data());
}

/// Todas las capas se revisan antes de tocar la primera: si la última falla, o pide
/// preparar de nuevo, la primera tampoco cambia.
#[test]
fn si_una_capa_no_se_retoca_ninguna_cambia() {
    let (mut p, assets) = proyecto(&volumen_json(&ParametrosVolumen::default()), GIRO);
    let capas = &mut p.escenas[0].tomas[0].capas;
    let mut otra = capas[0].clone();
    otra.id = "otra".into();
    capas.push(otra);
    let mut r = Renderizador::preparar(&p, "t", &assets, AJUSTES).unwrap();
    let antes = r.dibujar(3).data().to_vec();

    let mut falla = p.clone();
    let capas = &mut falla.escenas[0].tomas[0].capas;
    capas[0].parametros.escala = 0.3;
    capas[0].volumen.as_mut().unwrap().grosor = 0.5;
    let mut pide = falla.clone();
    falla.escenas[0].tomas[0].capas[1].volumen.as_mut().unwrap().piezas[0].relieve = vec![PuntoRelieve {
        x: 1.0,
        y: 1.0,
        altura: 20.0,
        radio: None,
    }];
    pide.escenas[0].tomas[0].capas[1].volumen.as_mut().unwrap().piezas[0].completa = true;

    assert!(r.retocar(&falla, "t", AJUSTES).is_err());
    assert_eq!(r.dibujar(3).data(), antes);
    assert!(!r.retocar(&pide, "t", AJUSTES).unwrap());
    assert_eq!(r.dibujar(3).data(), antes);
    // Lo que se alcanzó a revisar no se cuela en el siguiente retoque.
    assert!(r.retocar(&p, "t", AJUSTES).unwrap());
    assert_eq!(r.dibujar(3).data(), antes);
}

/// Una figura más grande que el cuadro lo llena hasta la última columna, y donde el
/// cuadro la corta no hay luz de borde.
#[test]
fn una_figura_cortada_llega_a_la_orilla() {
    let v = ParametrosVolumen {
        acabado: Acabado::Pintado,
        contorno: 0.0,
        ..Default::default()
    };
    let (mut p, assets) = proyecto(&volumen_json(&v), "");
    let capa = &mut p.escenas[0].tomas[0].capas[0];
    capa.parametros.escala = 6.0;
    let con_borde = |p: &Proyecto| {
        let mut r = Renderizador::preparar(p, "t", &assets, AJUSTES).unwrap();
        r.transparente(true);
        r.dibujar(0).data().to_vec()
    };
    let a = con_borde(&p);
    assert!(a.chunks(4).all(|q| q[3] == 255), "quedan muestras vacías en la orilla");
    p.escenas[0].tomas[0].capas[0].volumen.as_mut().unwrap().borde = false;
    assert_eq!(a, con_borde(&p));
}

/// Una imagen opaca con `completa` es toda pieza (un cielo); sin eso, es un dibujo sobre
/// papel del color de la esquina.
#[test]
fn una_capa_opaca_puede_ser_toda_pieza() {
    let mut px = Pixmap::new(64, 64).unwrap();
    px.fill(tiny_skia::Color::from_rgba8(60, 90, 160, 255));
    let mut paint = Paint::default();
    paint.set_color_rgba8(250, 240, 200, 255);
    let mitad = tiny_skia::Rect::from_xywh(0.0, 32.0, 64.0, 32.0).unwrap();
    px.fill_rect(mitad, &paint, Transform::identity(), None);
    let png = px.encode_png().unwrap();
    let cubiertos = |completa: bool| {
        let mut pieza = PiezaVolumen::nueva("cielo", "disco");
        pieza.completa = completa;
        pieza.perfil = Perfil::Lamina;
        let v = ParametrosVolumen {
            piezas: vec![pieza],
            contorno: 0.0,
            ..Default::default()
        };
        let (p, _) = proyecto(&volumen_json(&v), "");
        let assets = BTreeMap::from([("disco".to_string(), png.clone())]);
        let mut r = Renderizador::preparar(&p, "t", &assets, AJUSTES).unwrap();
        r.transparente(true);
        let px = r.dibujar(0);
        let (w, h) = (px.width() as usize, px.height() as usize);
        let fila = |y: usize| px.data()[(y * w + w / 2) * 4 + 3];
        (0..h).filter(|&y| fila(y) == 255).count()
    };
    let (entera, papel) = (cubiertos(true), cubiertos(false));
    assert!(entera > 60, "{entera}");
    // La mitad de abajo, más ancha que alta, se escala a lo ancho.
    assert!(papel < entera * 3 / 4, "{papel} contra {entera}");
}

/// Una cara plana no se enciende entera al quedar frente al reflejo.
#[test]
fn el_brillo_no_llena_una_cara_plana() {
    // Luz de frente: el reflejo apunta justo a la normal de la cara.
    let blancos = |perfil: Perfil| {
        let mut pieza = PiezaVolumen::nueva("disco", "disco");
        pieza.perfil = perfil;
        let v = ParametrosVolumen {
            piezas: vec![pieza],
            luz_azimut: 0.0,
            luz_altura: 0.0,
            ..Default::default()
        };
        let (p, assets) = proyecto(&volumen_json(&v), "");
        let mut r = Renderizador::preparar(&p, "t", &assets, AJUSTES).unwrap();
        r.dibujar(0).data().chunks(4).filter(|p| p[..3] == [255; 3]).count()
    };
    assert_eq!(blancos(Perfil::Lamina), 0);
    assert!(blancos(Perfil::Globo) > 20);
}

/// Una pieza que no es PNG ni JPG se rechaza al preparar, con mensaje claro.
/// La cara de un bisel no cambia de banda completa de un cuadro a otro: el corte la
/// cruza. Con una sola normal por cara, en algún paso cambiaba casi todo.
#[test]
fn una_cara_plana_no_cambia_de_luz_de_golpe() {
    for acabado in [Acabado::Vinilo, Acabado::Pintado] {
        let mut pieza = PiezaVolumen::nueva("disco", "disco");
        pieza.perfil = Perfil::Bisel;
        pieza.radio = Some(8.0);
        let v = ParametrosVolumen {
            piezas: vec![pieza],
            contorno: 0.0,
            acabado,
            ..Default::default()
        };
        let (p, assets) = proyecto(&volumen_json(&v), GIRO);
        let ajustes = Ajustes { fps: 24, ..AJUSTES };
        let mut r = Renderizador::preparar(&p, "t", &assets, ajustes).unwrap();
        let cuadros: Vec<Vec<u8>> = (0..48).map(|i| r.dibujar(i).data().to_vec()).collect();
        let fondo = cuadros[0][..4].to_vec();
        let mut peor = 0.0f64;
        for par in cuadros.windows(2) {
            let (mut cara, mut cambian) = (0, 0);
            for (a, b) in par[0].chunks(4).zip(par[1].chunks(4)) {
                if a != fondo && b != fondo {
                    cara += 1;
                    cambian += a.iter().zip(b).any(|(x, y)| x.abs_diff(*y) > 12) as usize;
                }
            }
            peor = peor.max(cambian as f64 / cara as f64);
        }
        assert!(
            peor > 0.0 && peor < 0.25,
            "{acabado:?}: cambia {:.0} % en un cuadro",
            peor * 100.0
        );
    }
}

/// El acabado pintado es determinista, no depende del orden de los cuadros y deja igual
/// la silueta (solo cambia la luz).
#[test]
fn el_acabado_pintado_es_determinista() {
    let v = |acabado| ParametrosVolumen {
        contorno: 0.0,
        acabado,
        ..Default::default()
    };
    let (p, assets) = proyecto(&volumen_json(&v(Acabado::Pintado)), GIRO);
    let a = hashes(&p, &assets, &[0, 3, 7]);
    let b = hashes(&p, &assets, &[7, 0, 3]);
    assert_eq!([&a[0], &a[1], &a[2]], [&b[1], &b[2], &b[0]]);
    let (q, _) = proyecto(&volumen_json(&v(Acabado::Vinilo)), GIRO);
    let silueta = |p: &Proyecto| -> Vec<bool> {
        let mut r = Renderizador::preparar(p, "t", &assets, AJUSTES).unwrap();
        r.transparente(true);
        r.dibujar(3).data().chunks(4).map(|c| c[3] > 0).collect()
    };
    assert_eq!(silueta(&p), silueta(&q));
}

/// Las pinceladas son deterministas, no se salen de la silueta, no hierven al girar (se
/// mueven con la superficie) y el campo se omite en 0.
#[test]
fn las_pinceladas_van_pegadas_a_la_superficie() {
    let v = |pinceladas| ParametrosVolumen {
        contorno: 0.0,
        acabado: Acabado::Pintado,
        pinceladas,
        ..Default::default()
    };
    assert!(!volumen_json(&v(0.0)).contains("pinceladas"));
    let (sin, assets) = proyecto(&volumen_json(&v(0.0)), GIRO);
    let (con, _) = proyecto(&volumen_json(&v(1.0)), GIRO);
    let a = hashes(&con, &assets, &[0, 3, 7]);
    let b = hashes(&con, &assets, &[7, 0, 3]);
    assert_eq!([&a[0], &a[1], &a[2]], [&b[1], &b[2], &b[0]]);
    assert_ne!(a, hashes(&sin, &assets, &[0, 3, 7]));
    let cuadros = |p: &Proyecto| -> Vec<Vec<u8>> {
        let mut r = Renderizador::preparar(p, "t", &assets, AJUSTES).unwrap();
        r.transparente(true);
        (0..8).map(|i| r.dibujar(i).data().to_vec()).collect()
    };
    let (con, sin) = (cuadros(&con), cuadros(&sin));
    let alfa = |c: &Vec<u8>| c.chunks(4).map(|c| c[3]).collect::<Vec<_>>();
    let cambio = |c: &[Vec<u8>]| -> f64 {
        c.windows(2)
            .flat_map(|w| w[0].iter().zip(&w[1]))
            .map(|(a, b)| a.abs_diff(*b) as f64)
            .sum()
    };
    for (c, s) in con.iter().zip(&sin) {
        assert_eq!(alfa(c), alfa(s));
    }
    let razon = cambio(&con) / cambio(&sin);
    assert!(
        razon < 1.5,
        "las pinceladas hierven: cambian {razon:.2} veces lo que la luz sola"
    );
    for malo in [0.1, 5.0, f64::NAN, -1.0] {
        assert!(v(malo).validar().is_err());
    }
}

#[test]
fn un_svg_no_es_fuente_de_volumen() {
    let (p, mut assets) = proyecto(&volumen_json(&ParametrosVolumen::default()), "");
    assets.insert("disco".into(), br#"<svg xmlns="http://www.w3.org/2000/svg"/>"#.to_vec());
    let e = Renderizador::preparar(&p, "t", &assets, AJUSTES).err().unwrap();
    assert!(e.0.contains("PNG o JPG"), "{e}");
}

mod piezas {
    use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Rect, Transform};
    use zootropo_core::color::Rgba;
    use zootropo_core::raster::Imagen;
    use std::sync::Arc;
    use zootropo_core::volumen::{Base, Detalle, EntradaPieza, Estilo, Lienzo, MallaRigida, Muneco, Pose, Vista};

    const LADO: u32 = 512;

    fn ovalo(cx: f32, cy: f32, rx: f32, ry: f32, rgb: u32) -> Imagen {
        let mut px = Pixmap::new(LADO, LADO).unwrap();
        let mut paint = Paint::default();
        paint.set_color_rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255);
        let mut pb = PathBuilder::new();
        pb.push_oval(Rect::from_ltrb(cx - rx, cy - ry, cx + rx, cy + ry).unwrap());
        px.fill_path(
            &pb.finish().unwrap(),
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
        Imagen::decodificar(&px.encode_png().unwrap()).unwrap()
    }

    /// Cuerpo, cola debajo, cabeza encima y unos ojos como detalle de la cabeza.
    fn capas() -> (Vec<Imagen>, Imagen) {
        let piezas = vec![
            ovalo(370.0, 380.0, 110.0, 30.0, 0xc98060),  // cola
            ovalo(256.0, 330.0, 110.0, 150.0, 0x7a97c9), // cuerpo
            ovalo(256.0, 160.0, 100.0, 90.0, 0xeda97a),  // cabeza
        ];
        (piezas, ovalo(256.0, 150.0, 40.0, 12.0, 0x2a2030))
    }

    fn muneco() -> Muneco {
        muneco_con(false)
    }

    /// Con `cosido`, la cola y la cabeza van cosidas al cuerpo.
    fn muneco_con(cosido: bool) -> Muneco {
        muneco_de(cosido, false)
    }

    /// Con `piel`, además, la cabeza es la misma piel que el cuerpo.
    fn muneco_de(cosido: bool, piel: bool) -> Muneco {
        let (piezas, ojos) = capas();
        let entradas = piezas
            .into_iter()
            .enumerate()
            .map(|(i, imagen)| EntradaPieza {
                imagen: Base::nueva(imagen, false),
                origen: [0.0, 0.0],
                grosor: 1.0,
                profundidad: None,
                bisel: None,
                relieve: Vec::new(),
                padre: (cosido && i != 1).then_some(1),
                piel: piel && i == 2,
                pivote: None,
                malla: None,
                suelta: false,
                luz_propia: false,
                detalles: if i == 2 {
                    vec![Detalle {
                        imagen: Base::nueva(ojos.clone(), false),
                        origen: [0.0, 0.0],
                        recorte: None,
                    }]
                } else {
                    Vec::new()
                },
            })
            .collect();
        Muneco::nuevo(entradas).unwrap()
    }

    fn dibujar(m: &Muneco, giro: f64) -> Vec<u8> {
        dibujar_con(m, giro, &[])
    }

    fn dibujar_con(m: &Muneco, giro: f64, poses: &[Pose]) -> Vec<u8> {
        let mut lienzo = Lienzo::new(LADO, LADO);
        let mut salida = vec![0u8; (LADO * LADO * 4) as usize];
        let vista = Vista {
            giro,
            inclinacion: 0.0,
            escala: 1.0,
            // Escala 1 y el centro del muñeco en su lugar: el lienzo cae pixel con pixel.
            centro: [m.centro[0], m.centro[1]],
        };
        let plano = Estilo {
            bandas: 0,
            brillo: false,
            borde: false,
            contorno: 0.0,
            color: None,
            ..Estilo::default()
        };
        lienzo.dibujar(m, &vista, poses, &plano, &mut salida);
        salida
    }

    /// RF-V2-06: de frente y con luz plana, el muñeco es el dibujo compuesto: menos de 2
    /// niveles por canal en el 99 % de los pixeles (difieren las orillas suavizadas).
    #[test]
    fn de_frente_reproduce_el_dibujo() {
        let (piezas, ojos) = capas();
        let mut compuesto = vec![[0u8; 4]; (LADO * LADO) as usize];
        for capa in piezas.iter().chain([&ojos]) {
            for (d, s) in compuesto.iter_mut().zip(&capa.pixeles) {
                let a = s[3] as u32;
                for k in 0..3 {
                    d[k] = ((s[k] as u32 * a + d[k] as u32 * (255 - a) + 127) / 255) as u8;
                }
                d[3] = (a + d[3] as u32 * (255 - a) / 255) as u8;
            }
        }
        let cosido = dibujar(&muneco_con(true), 0.0);
        let render = dibujar(&muneco(), 0.0);
        // Cosidas, el sesgo hace lo que antes hacía la profundidad: de frente, lo mismo.
        assert!(cosido.iter().zip(&render).filter(|(a, b)| a.abs_diff(**b) > 1).count() < render.len() / 1000);
        let mut iguales = 0;
        for (i, c) in compuesto.iter().enumerate() {
            // A premultiplicado, como sale del render.
            let premul = [0, 1, 2]
                .map(|k| (c[k] as u32 * c[3] as u32 + 127) / 255)
                .map(|v| v as u8);
            let r = &render[i * 4..i * 4 + 4];
            let cerca = (0..3).all(|k| r[k].abs_diff(premul[k]) < 2) && r[3].abs_diff(c[3]) < 2;
            iguales += cerca as usize;
        }
        let fraccion = iguales as f64 / compuesto.len() as f64;
        assert!(
            fraccion >= 0.99,
            "solo el {:.2} % de los pixeles coincide",
            fraccion * 100.0
        );
    }

    /// La profundidad automática respeta el orden del dibujo (la cola detrás del cuerpo,
    /// la cabeza delante) y a 30° se ven las piezas. Que la cola quede detrás al girar
    /// se juzga en la lámina (`--example volumen`).
    #[test]
    fn la_pieza_de_abajo_queda_detras_al_girar() {
        let m = muneco();
        assert!(m.piezas[1].profundidad >= m.piezas[0].profundidad);
        assert!(m.piezas[2].profundidad > m.piezas[1].profundidad);
        let render = dibujar(&m, 30.0);
        let (cola, cuerpo) = (Rgba([0xc9, 0x80, 0x60, 255]), Rgba([0x7a, 0x97, 0xc9, 255]));
        let cuenta = |c: Rgba| render.chunks(4).filter(|p| p[..3] == c.0[..3]).count();
        assert!(cuenta(cuerpo) > 0 && cuenta(cola) > 0);
    }

    /// Cosida, una pieza comparte el plano medio de su padre (no flota al girar) y
    /// gana de frente por el sesgo.
    #[test]
    fn cosida_no_se_despega_del_padre() {
        let m = muneco_con(true);
        assert_eq!(m.piezas[2].profundidad, m.piezas[1].profundidad);
        assert_eq!(m.piezas[0].profundidad, m.piezas[1].profundidad);
        assert!(m.piezas[2].sesgo > 0.0 && m.piezas[0].sesgo <= 0.0);
    }

    /// Con `piel`, la cabeza no le gana al cuerpo donde se tapan (su sesgo no cuenta
    /// contra él): se unen por profundidad. Cerca de la orilla de abajo de la cabeza el cuerpo es más grueso y
    /// se ve él; en el centro de la cabeza, ella. Sin `piel`, ahí gana la cabeza.
    #[test]
    fn la_piel_se_une_sin_ganarle_al_padre() {
        let (cosida, piel) = (muneco_con(true), muneco_de(true, true));
        assert_eq!((piel.piezas[2].piel, cosida.piezas[2].piel), (1, 2));
        assert_eq!(piel.piezas[2].sesgo, cosida.piezas[2].sesgo);
        let color = |r: &[u8], x: usize, y: usize| r[(y * LADO as usize + x) * 4..][..3].to_vec();
        let (cuerpo, cabeza) = (vec![0x7a, 0x97, 0xc9], vec![0xed, 0xa9, 0x7a]);
        let (a, b) = (dibujar(&cosida, 0.0), dibujar(&piel, 0.0));
        assert_eq!(color(&a, 256, 246), cabeza);
        assert_eq!(color(&b, 256, 246), cuerpo);
        assert_eq!(color(&b, 256, 190), cabeza);  // bajo los ojos, que son un detalle
        // La silueta es la misma: la piel no quita ni pone pixeles.
        let alfa = |r: &[u8]| r.chunks(4).map(|p| p[3] > 0).collect::<Vec<_>>();
        assert_eq!(alfa(&a), alfa(&b));
    }

    /// RF-V2-04: la cabeza ladeada 20° sobre su pivote, con el muñeco a −30°, 0° y 30°,
    /// no deja rendija en la unión: ningún pixel transparente cerca del pivote.
    #[test]
    fn la_cabeza_gira_sin_rendija() {
        let m = muneco_con(true);
        let p = m.piezas[2].pivote;
        for giro in [-30.0, 0.0, 30.0] {
            for ladeo in [-20.0, 20.0] {
                let mut poses = vec![[0.0; 5]; 3];
                poses[2] = [0.0, 0.0, ladeo, 0.0, 0.0];
                let render = dibujar_con(&m, giro, &poses);
                // Dónde cae el pivote en pantalla (cámara ortográfica, escala 1).
                let (sg, cg) = libm::sincos(f64::to_radians(giro));
                let (dx, dz) = (p[0] - m.centro[0], p[2] - m.centro[2]);
                let x = m.centro[0] + dx * cg + dz * sg;
                let y = p[1];
                for oy in -12i64..=12 {
                    for ox in -12i64..=12 {
                        if ox * ox + oy * oy > 144 {
                            continue;
                        }
                        let (px, py) = (x as i64 + ox, y as i64 + oy);
                        let alfa = render[((py * LADO as i64 + px) * 4 + 3) as usize];
                        assert_eq!(alfa, 255, "rendija en ({px}, {py}) con giro {giro} y ladeo {ladeo}");
                    }
                }
            }
        }
    }

    /// RF-V2-07: con poses por pieza, el mismo cuadro da los mismos bytes, y sin poses,
    /// los de siempre.
    #[test]
    fn poses_deterministas() {
        let m = muneco_con(true);
        let poses = [[5.0, -3.0, 12.0, 0.0, 0.0], [0.0; 5], [0.0, 10.0, -8.0, 0.0, 0.0]];
        assert_eq!(dibujar_con(&m, 20.0, &poses), dibujar_con(&m, 20.0, &poses));
        assert_ne!(dibujar_con(&m, 20.0, &poses), dibujar_con(&m, 20.0, &[]));
        assert_eq!(dibujar_con(&m, 20.0, &[[0.0; 5]; 3]), dibujar_con(&m, 20.0, &[]));
    }

    /// Correr una pieza un número entero de pixeles corre sus pixeles, y la cosida la
    /// sigue: correr la raíz es correr el dibujo entero.
    #[test]
    fn una_pieza_se_corre_con_sus_hijas() {
        let m = muneco_con(true);
        let quieto = dibujar(&m, 0.0);
        let mut poses = [[0.0; 5]; 3];
        poses[1] = [0.0, 0.0, 0.0, 3.0, -2.0];
        let corrido = dibujar_con(&m, 0.0, &poses);
        let lado = LADO as usize;
        let distintos = (2..lado - 4)
            .flat_map(|y| (4..lado - 4).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let (a, b) = (((y + 2) * lado + x - 3) * 4, (y * lado + x) * 4);
                (0..4).any(|k| quieto[a + k].abs_diff(corrido[b + k]) > 2)
            })
            .count();
        assert!(
            distintos < lado * lado / 1000,
            "{distintos} pixeles no siguieron a la pieza"
        );
    }

    /// Una pieza con malla trae su forma: una caja de 100 de ancho y 200 de fondo se ve
    /// de 100 de frente y de 200 de lado; inflado, el mismo dibujo (un disco de 100) de
    /// lado no pasa de su ancho.
    #[test]
    fn una_malla_tiene_su_fondo() {
        let (x0, x1, y0, y1, z) = (206.0, 306.0, 206.0, 306.0, 100.0);
        let v: Vec<String> = (0..8)
            .map(|i| {
                let x = if i & 1 == 0 { x0 } else { x1 };
                let y = if i & 2 == 0 { y0 } else { y1 };
                let w = if i & 4 == 0 { -z } else { z };
                format!("[{x},{y},{w}]")
            })
            .collect();
        // Las caras de la caja, en cualquier sentido: el núcleo las orienta.
        let caras = [[0, 1, 3, 2], [4, 6, 7, 5], [0, 4, 5, 1], [2, 3, 7, 6], [0, 2, 6, 4], [1, 5, 7, 3]];
        let t: Vec<String> = caras
            .iter()
            .flat_map(|c| [format!("[{},{},{}]", c[0], c[1], c[2]), format!("[{},{},{}]", c[0], c[2], c[3])])
            .collect();
        let json = format!(r#"{{"vertices":[{}],"triangulos":[{}]}}"#, v.join(","), t.join(","));
        let caja = Arc::new(MallaRigida::de_json(json.as_bytes()).unwrap());
        let armar = |malla: Option<Arc<MallaRigida>>| {
            Muneco::nuevo(vec![EntradaPieza {
                imagen: Base::nueva(ovalo(256.0, 256.0, 50.0, 50.0, 0xc98060), false),
                origen: [0.0, 0.0],
                grosor: 1.0,
                profundidad: None,
                bisel: None,
                relieve: Vec::new(),
                padre: None,
                piel: false,
                pivote: None,
                malla,
                suelta: false,
                luz_propia: false,
                detalles: Vec::new(),
            }])
            .unwrap()
        };
        let ancho = |m: &Muneco, giro: f64| {
            let im = dibujar(m, giro);
            let fila = 256 * LADO as usize * 4;
            (0..LADO as usize).filter(|x| im[fila + x * 4 + 3] > 127).count()
        };
        let malla = armar(Some(caja));
        assert!((ancho(&malla, 0.0) as i64 - 100).abs() <= 2, "de frente: {}", ancho(&malla, 0.0));
        assert!((ancho(&malla, 90.0) as i64 - 200).abs() <= 3, "de lado: {}", ancho(&malla, 90.0));
        assert!(ancho(&armar(None), 90.0) <= 110, "inflada de lado: {}", ancho(&armar(None), 90.0));
        assert_eq!(dibujar(&malla, 37.0), dibujar(&malla, 37.0));
    }

    /// Un mechón de malla cosido a una cabeza de malla: hundido un poco en ella (como al
    /// doblarse) sigue a la vista si ondea, y si no, lo tapa; por la espalda no se ve
    /// nunca, aunque el dibujo lo ponga encima.
    #[test]
    fn un_mechon_no_se_ve_a_traves_de_la_cabeza() {
        let caja = |r: f64, z0: f64, z1: f64| {
            let v: Vec<String> = (0..8)
                .map(|i| {
                    let lado = |bit: i32| if i & bit == 0 { 256.0 - r } else { 256.0 + r };
                    format!("[{},{},{}]", lado(1), lado(2), if i & 4 == 0 { z0 } else { z1 })
                })
                .collect();
            let caras = "[0,1,3],[0,3,2],[4,6,7],[4,7,5],[0,4,5],[0,5,1],[2,3,7],[2,7,6],[0,2,6],[0,6,4],[1,5,7],[1,7,3]";
            let json = format!(r#"{{"vertices":[{}],"triangulos":[{caras}]}}"#, v.join(","));
            Some(Arc::new(MallaRigida::de_json(json.as_bytes()).unwrap()))
        };
        let azules = |suelta: bool, giro: f64| {
            let pieza = |r: f64, color: u32, malla, padre, suelta| EntradaPieza {
                imagen: Base::nueva(ovalo(256.0, 256.0, r as f32, r as f32, color), false),
                origen: [0.0, 0.0],
                grosor: 1.0,
                profundidad: None,
                bisel: None,
                relieve: Vec::new(),
                padre,
                piel: false,
                pivote: None,
                malla,
                suelta,
                luz_propia: false,
                detalles: Vec::new(),
            };
            let m = Muneco::nuevo(vec![
                pieza(80.0, 0xd02010, caja(50.0, -100.0, 100.0), None, false),
                pieza(30.0, 0x1020d0, caja(15.0, 60.0, 80.0), Some(0), suelta),
            ])
            .unwrap();
            dibujar(&m, giro).chunks(4).filter(|p| p[3] > 127 && p[2] > p[0]).count()
        };
        assert!(azules(true, 0.0) > 400, "de frente: {}", azules(true, 0.0));
        assert_eq!(azules(false, 0.0), 0);
        assert_eq!(azules(true, 180.0), 0);
    }
}

/// Hueco 2 de `docs/estilo.md`: la línea viva. El temblor cambia el grosor del contorno a lo
/// largo de la línea; el hervor lo redibuja tantas veces por segundo; en cero, nada cambia.
#[test]
fn el_temblor_de_la_linea_y_su_hervor() {
    let base = ParametrosVolumen {
        contorno: 4.0,
        ..ParametrosVolumen::default()
    };
    let cuadros = |v: &ParametrosVolumen, orden: &[u64]| {
        let (p, assets) = proyecto(&volumen_json(v), "");
        hashes(&p, &assets, orden)
    };
    let quieta = cuadros(&base, &[0, 1, 2]);
    let tiembla = ParametrosVolumen { temblor: 1.0, ..base.clone() };
    let fija = cuadros(&tiembla, &[0, 1, 2]);
    // Cambia el cuadro, pero sin hervor es el mismo dibujo en cada cuadro (nada se mueve).
    assert_ne!(fija[0], quieta[0]);
    assert!(fija.iter().all(|h| *h == fija[0]) && quieta.iter().all(|h| *h == quieta[0]));
    // Con hervor 2 en un video de 4 fps: un dibujo cada dos cuadros.
    let hierve = cuadros(&ParametrosVolumen { hervor: 2.0, ..tiembla.clone() }, &[0, 1, 2, 3]);
    assert_eq!(hierve[0], hierve[1]);
    assert_ne!(hierve[1], hierve[2]);
    assert_eq!(hierve[2], hierve[3]);
    // El hervor sin temblor no hace nada.
    assert_eq!(cuadros(&ParametrosVolumen { hervor: 2.0, ..base.clone() }, &[0, 2]), [quieta[0].clone(), quieta[0].clone()]);
    // El JSON solo los lleva si no son cero.
    assert!(!volumen_json(&base).contains("temblor") && !volumen_json(&base).contains("hervor"));
    for (v, dice) in [
        (ParametrosVolumen { temblor: 1.5, ..base.clone() }, "temblor"),
        (ParametrosVolumen { hervor: 100.0, ..base.clone() }, "hervor"),
    ] {
        let mut v = v;
        v.piezas.push(PiezaVolumen::nueva("disco", "disco"));
        assert!(v.validar().unwrap_err().0.contains(dice));
    }
}

/// La línea de tinta en el acabado pintado: cambia el pintado y no toca el vinilo, que ya
/// la tiene en tinta.
#[test]
fn la_linea_de_tinta_es_opcion_del_pintado() {
    let cuadro = |v: &ParametrosVolumen| {
        let (p, assets) = proyecto(&volumen_json(v), "");
        hashes(&p, &assets, &[0])[0].clone()
    };
    let pintado = ParametrosVolumen { acabado: Acabado::Pintado, ..ParametrosVolumen::default() };
    let tinta = ParametrosVolumen { linea_tinta: true, ..pintado.clone() };
    assert_ne!(cuadro(&pintado), cuadro(&tinta));
    let vinilo = ParametrosVolumen::default();
    assert_eq!(cuadro(&vinilo), cuadro(&ParametrosVolumen { linea_tinta: true, ..vinilo.clone() }));
    assert!(!volumen_json(&pintado).contains("linea_tinta"));
}

/// El rayado: solo oscurece, solo donde la luz bajó, y con un umbral que nada alcanza no
/// cambia el cuadro; en los dos acabados.
#[test]
fn el_rayado_solo_oscurece_la_sombra() {
    let dibujo = |v: &ParametrosVolumen| {
        let (p, assets) = proyecto(&volumen_json(v), "");
        let mut r = Renderizador::preparar(&p, "t", &assets, AJUSTES).unwrap();
        r.dibujar(0).data().to_vec()
    };
    let luma = |c: &[u8]| 0.3 * c[0] as f64 + 0.59 * c[1] as f64 + 0.11 * c[2] as f64;
    for acabado in [Acabado::Vinilo, Acabado::Pintado] {
        let base = ParametrosVolumen { acabado, ..ParametrosVolumen::default() };
        let sin = dibujo(&base);
        let con = dibujo(&ParametrosVolumen { rayado: Some(Rayado { espacio: 4.0, ..Rayado::default() }), ..base.clone() });
        let mut cambian = 0;
        for (a, b) in sin.chunks(4).zip(con.chunks(4)) {
            if a != b {
                cambian += 1;
                assert!(luma(b) <= luma(a) + 1.0, "{acabado:?}: {a:?} -> {b:?}");
            }
        }
        assert!(cambian > 20, "{acabado:?}: {cambian}");
        // Un umbral que ninguna sombra alcanza deja el cuadro igual.
        let nada = Rayado { umbral: 0.999, ..Rayado::default() };
        assert_eq!(dibujo(&ParametrosVolumen { rayado: Some(nada), ..base.clone() }), sin, "{acabado:?}");
        // Con curva las líneas se doblan con el disco inflado; sin ella son rectas.
        let recta = Rayado { espacio: 4.0, curva: 0.0, ..Rayado::default() };
        assert_ne!(dibujo(&ParametrosVolumen { rayado: Some(recta), ..base.clone() }), con, "{acabado:?}");
        // Con papel la pieza se aclara en promedio; lo más oscuro (estirado a 1, en el
        // vinilo la banda oscura entera) se raya igual.
        let papel = Rayado { papel: 1.0, umbral: 0.999, ..Rayado::default() };
        let claro = dibujo(&ParametrosVolumen { rayado: Some(papel), ..base.clone() });
        let (mut antes, mut despues, mut cambian) = (0.0, 0.0, 0);
        for (a, b) in sin.chunks(4).zip(claro.chunks(4)).filter(|(a, b)| a != b) {
            (antes, despues, cambian) = (antes + luma(a), despues + luma(b), cambian + 1);
        }
        assert!(cambian > 20 && despues > antes, "{acabado:?}: {cambian} {antes} {despues}");
        // El negro lleno solo pone tinta, y más con un umbral más bajo.
        let tinta = |n: f64| {
            let r = Rayado { papel: 1.0, umbral: 0.999, negro: n, ..Rayado::default() };
            let d = dibujo(&ParametrosVolumen { rayado: Some(r), ..base.clone() });
            claro.chunks(4).zip(d.chunks(4)).filter(|(a, b)| a != b).inspect(|(a, b)| assert!(luma(b) <= luma(a), "{acabado:?}")).count()
        };
        let (poco, mucho) = (tinta(0.95), tinta(0.6));
        assert!(poco > 0 && mucho >= poco, "{acabado:?}: {poco} {mucho}");
    }
    let mut mal = ParametrosVolumen { rayado: Some(Rayado { espacio: 0.5, ..Rayado::default() }), ..ParametrosVolumen::default() };
    mal.piezas.push(PiezaVolumen::nueva("disco", "disco"));
    assert!(mal.validar().unwrap_err().0.contains("rayado.espacio"));
    mal.rayado = Some(Rayado { curva: 70.0, ..Rayado::default() });
    assert!(mal.validar().unwrap_err().0.contains("rayado.curva"));
    mal.rayado = Some(Rayado { papel: 1.5, ..Rayado::default() });
    assert!(mal.validar().unwrap_err().0.contains("rayado.papel"));
    mal.rayado = Some(Rayado { negro: -0.1, ..Rayado::default() });
    assert!(mal.validar().unwrap_err().0.contains("rayado.negro"));
    mal.rayado = Some(Rayado { color: 1.5, ..Rayado::default() });
    assert!(mal.validar().unwrap_err().0.contains("rayado.color"));
}

/// `rayado.color`: en papel, un color con esa saturación sale igual que sin rayado, y uno
/// con menos se vuelve papel. El disco (200, 60, 40) tiene 0.8.
#[test]
fn el_rayado_conserva_el_color_saturado() {
    let dibujo = |rayado: Option<Rayado>| {
        let (mut p, assets) = proyecto(&volumen_json(&ParametrosVolumen { rayado, ..ParametrosVolumen::default() }), "");
        p.escenas[0].tomas[0].capas[0].parametros.colores_originales = true;
        Renderizador::preparar(&p, "t", &assets, AJUSTES).unwrap().dibujar(0).data().to_vec()
    };
    let con = |color: f64| dibujo(Some(Rayado { papel: 1.0, negro: 0.85, color, ..Rayado::default() }));
    let distintos = |a: &[u8], b: &[u8]| a.chunks(4).zip(b.chunks(4)).filter(|(a, b)| a != b).count();
    let normal = dibujo(None);
    assert_eq!(distintos(&con(0.5), &normal), 0);
    assert_eq!(distintos(&con(0.85), &con(0.0)), 0);
    assert!(distintos(&con(0.0), &normal) > 100);
    let sin = serde_json::to_string(&Rayado::default()).unwrap();
    assert!(!sin.contains("color"), "{sin}");
}
