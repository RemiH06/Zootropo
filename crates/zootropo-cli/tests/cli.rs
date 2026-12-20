//! Pruebas del binario `zootropo` de punta a punta.
//!
//! La prueba de video a 1080p tarda unos 20 s y necesita ffmpeg, así que va con
//! `#[ignore]`: `cargo test --release -- --ignored`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn zootropo(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_zootropo"))
        .args(args)
        .output()
        .unwrap()
}

fn texto(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

/// Carpeta temporal propia de cada prueba, con una copia de la figura.
fn carpeta(nombre: &str) -> PathBuf {
    let c = std::env::temp_dir().join(format!("zootropo-cli-{nombre}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&c);
    std::fs::create_dir_all(&c).unwrap();
    let muestras = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../muestras");
    for archivo in [
        "corazon.svg",
        "estrella.svg",
        "trebol.svg",
        "dresscat.png",
        "ilustracion.png",
    ] {
        std::fs::copy(muestras.join(archivo), c.join(archivo)).unwrap();
    }
    c
}

fn hash(o: &Output) -> String {
    let salida = String::from_utf8_lossy(&o.stdout);
    salida
        .lines()
        .find_map(|l| l.strip_prefix("sha256 "))
        .expect("el render imprime el hash")
        .to_string()
}

fn crear_proyecto(c: &Path) -> String {
    let svg = c.join("corazon.svg");
    let o = zootropo(&["nuevo", svg.to_str().unwrap()]);
    assert!(o.status.success(), "{}", texto(&o));
    c.join("corazon.zoo.json").to_str().unwrap().to_string()
}

/// RF-13 y RNF-01: dos renders sin interfaz del mismo proyecto dan el mismo hash.
#[test]
fn nuevo_y_render_determinista() {
    let c = carpeta("determinista");
    let proyecto = crear_proyecto(&c);
    let args = ["render", &proyecto, "--resolucion", "320x180", "--fps", "6"];
    let (a, b) = (zootropo(&args), zootropo(&args));
    assert!(a.status.success(), "{}", texto(&a));
    assert!(texto(&a).contains("60 cuadros"), "{}", texto(&a));
    assert_eq!(hash(&a), hash(&b));
    std::fs::remove_dir_all(&c).unwrap();
}

/// RF-01 y RF-04: un PNG se vuelve proyecto con sus parámetros de vectorización
/// guardados, y se renderiza igual dos veces.
#[test]
fn nuevo_desde_png_y_render_determinista() {
    let c = carpeta("png-nuevo");
    let png = c.join("dresscat.png");
    let o = zootropo(&[
        "nuevo",
        png.to_str().unwrap(),
        "--modo",
        "linea",
        "--umbral",
        "0.4",
        "--duracion",
        "2",
    ]);
    assert!(o.status.success(), "{}", texto(&o));
    assert!(texto(&o).contains("figuras"), "{}", texto(&o));
    let proyecto = c.join("dresscat.zoo.json");
    let json = std::fs::read_to_string(&proyecto).unwrap();
    for esperado in ["\"modo\": \"linea\"", "\"umbral\": 0.4", "\"orden\": \"secuencial\""] {
        assert!(
            json.contains(esperado),
            "falta {esperado} en:
{json}"
        );
    }
    let args = [
        "render",
        proyecto.to_str().unwrap(),
        "--resolucion",
        "320x180",
        "--fps",
        "6",
    ];
    let (a, b) = (zootropo(&args), zootropo(&args));
    assert!(a.status.success(), "{}", texto(&a));
    assert_eq!(hash(&a), hash(&b));
    std::fs::remove_dir_all(&c).unwrap();
}

/// RF-07: varias figuras dan una capa morph que se renderiza igual dos veces; una
/// figura repetida (ir y volver) se guarda como un solo asset.
#[test]
fn nuevo_con_varias_figuras_hace_morph() {
    let c = carpeta("morph");
    let figura = |n: &str| c.join(n).to_str().unwrap().to_string();
    let proyecto = c.join("morph.zoo.json");
    let o = zootropo(&[
        "nuevo",
        &figura("corazon.svg"),
        &figura("estrella.svg"),
        &figura("trebol.svg"),
        &figura("corazon.svg"),
        "-o",
        proyecto.to_str().unwrap(),
        "--duracion",
        "3",
    ]);
    assert!(o.status.success(), "{}", texto(&o));
    let json = std::fs::read_to_string(&proyecto).unwrap();
    for esperado in [
        "\"tipo\": \"morph\"",
        "\"parametro\": \"forma\"",
        "\"colores_originales\": true",
    ] {
        assert!(
            json.contains(esperado),
            "falta {esperado} en:
{json}"
        );
    }
    assert_eq!(json.matches("\"ruta\"").count(), 3, "{json}");
    let destinos: String = json
        .split("\"destinos\": [")
        .nth(1)
        .unwrap()
        .split(']')
        .next()
        .unwrap()
        .split_whitespace()
        .collect();
    assert_eq!(destinos, "\"estrella\",\"trebol\",\"corazon\"");

    let args = [
        "render",
        proyecto.to_str().unwrap(),
        "--resolucion",
        "320x180",
        "--fps",
        "6",
    ];
    let (a, b) = (zootropo(&args), zootropo(&args));
    assert!(a.status.success(), "{}", texto(&a));
    assert!(texto(&a).contains("18 cuadros"), "{}", texto(&a));
    assert_eq!(hash(&a), hash(&b));

    // Una imagen raster en la mezcla lleva sus parámetros de vectorización.
    let o = zootropo(&[
        "nuevo",
        &figura("ilustracion.png"),
        &figura("corazon.svg"),
        "-o",
        c.join("mixto.zoo.json").to_str().unwrap(),
        "--colores",
        "4",
    ]);
    assert!(o.status.success(), "{}", texto(&o));
    let o = zootropo(&[
        "render",
        c.join("mixto.zoo.json").to_str().unwrap(),
        "--resolucion",
        "160x90",
        "--fps",
        "2",
    ]);
    assert!(o.status.success(), "{}", texto(&o));
    std::fs::remove_dir_all(&c).unwrap();
}

#[test]
fn vectorizar_a_svg() {
    let c = carpeta("vectorizar");
    let svg = c.join("casa.svg");
    let o = zootropo(&[
        "vectorizar",
        c.join("ilustracion.png").to_str().unwrap(),
        "--colores",
        "6",
        "-o",
        svg.to_str().unwrap(),
    ]);
    assert!(o.status.success(), "{}", texto(&o));
    let contenido = std::fs::read_to_string(&svg).unwrap();
    assert_eq!(contenido.matches("<path").count(), 6, "{contenido}");
    assert!(contenido.contains("fill=\"#e76f51\""), "{contenido}");
    // Con la imagen como proyecto, el cielo omitido pasa a ser el fondo del lienzo.
    let o = zootropo(&["nuevo", c.join("ilustracion.png").to_str().unwrap(), "--colores", "6"]);
    assert!(o.status.success(), "{}", texto(&o));
    let json = std::fs::read_to_string(c.join("ilustracion.zoo.json")).unwrap();
    assert!(json.contains("\"fondo\": \"#8ecae6\""), "{json}");
    // El SVG que sale se puede usar como figura de un proyecto.
    let o = zootropo(&["nuevo", svg.to_str().unwrap()]);
    assert!(o.status.success(), "{}", texto(&o));
    std::fs::remove_dir_all(&c).unwrap();
}

#[test]
fn guarda_cuadros_png() {
    let c = carpeta("png");
    let proyecto = crear_proyecto(&c);
    let cuadros = c.join("cuadros");
    let o = zootropo(&[
        "render",
        &proyecto,
        "--resolucion",
        "160x90",
        "--fps",
        "2",
        "--cuadros",
        cuadros.to_str().unwrap(),
    ]);
    assert!(o.status.success(), "{}", texto(&o));
    assert_eq!(std::fs::read_dir(&cuadros).unwrap().count(), 20);
    assert!(cuadros.join("000019.png").exists());
    std::fs::remove_dir_all(&c).unwrap();
}

#[test]
fn errores_claros() {
    let c = carpeta("errores");
    let proyecto = crear_proyecto(&c);

    let o = zootropo(&["nuevo", c.join("corazon.svg").to_str().unwrap()]);
    assert!(!o.status.success() && texto(&o).contains("ya existe"), "{}", texto(&o));

    let o = zootropo(&["render", &proyecto, "--toma", "nada"]);
    assert!(
        !o.status.success() && texto(&o).contains("no existe la toma"),
        "{}",
        texto(&o)
    );

    let o = zootropo(&["render", &proyecto, "--resolucion", "321x180"]);
    assert!(!o.status.success() && texto(&o).contains("par"), "{}", texto(&o));

    let o = zootropo(&["render", &proyecto, "--salida", "video.avi"]);
    assert!(
        !o.status.success() && texto(&o).contains(".webm o .mov"),
        "{}",
        texto(&o)
    );

    let o = zootropo(&[
        "nuevo",
        c.join("corazon.svg").to_str().unwrap(),
        "-o",
        "x.zoo.json",
        "--colores",
        "4",
    ]);
    assert!(
        !o.status.success() && texto(&o).contains("solo aplican a PNG y JPG"),
        "{}",
        texto(&o)
    );

    let o = zootropo(&[
        "vectorizar",
        c.join("ilustracion.png").to_str().unwrap(),
        "--colores",
        "40",
    ]);
    assert!(!o.status.success() && texto(&o).contains("2 a 16"), "{}", texto(&o));

    let o = zootropo(&[
        "vectorizar",
        c.join("ilustracion.png").to_str().unwrap(),
        "--modo",
        "manchas",
    ]);
    assert!(
        !o.status.success() && texto(&o).contains("regiones o linea"),
        "{}",
        texto(&o)
    );

    let o = zootropo(&["render", &proyecto, "--transparente", "--salida", "video.mp4"]);
    assert!(
        !o.status.success() && texto(&o).contains("no guarda transparencia"),
        "{}",
        texto(&o)
    );

    let o = zootropo(&["render", &proyecto, "--cosa", "1"]);
    assert!(
        !o.status.success() && texto(&o).contains("opción desconocida"),
        "{}",
        texto(&o)
    );

    // Si la figura cambia después de crear el proyecto, el render se niega.
    std::fs::write(
        c.join("corazon.svg"),
        "<svg xmlns='http://www.w3.org/2000/svg'><rect width='5' height='5'/></svg>",
    )
    .unwrap();
    let o = zootropo(&["render", &proyecto]);
    assert!(!o.status.success() && texto(&o).contains("cambió"), "{}", texto(&o));

    std::fs::remove_dir_all(&c).unwrap();
}

/// Alfa de cada pixel de un PNG RGBA.
fn alfas_png(ruta: &Path) -> Vec<u8> {
    let decodificador = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(ruta).unwrap()));
    let mut lector = decodificador.read_info().unwrap();
    let mut datos = vec![0; lector.output_buffer_size().unwrap()];
    let info = lector.next_frame(&mut datos).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgba, "el PNG debe llevar alfa");
    datos[..info.buffer_size()].chunks_exact(4).map(|p| p[3]).collect()
}

/// Con --transparente el fondo queda fuera: el PNG tiene pixeles transparentes donde
/// no hay figura y opacos en el trazo, y el hash cambia respecto al render opaco.
#[test]
fn transparente_deja_el_fondo_fuera() {
    let c = carpeta("transparente");
    let proyecto = crear_proyecto(&c);
    let cuadros = c.join("cuadros");
    // A 720p el trazo (4 px de referencia a 1080p) mide 2.7 px: su centro es opaco.
    let base = ["render", &proyecto, "--resolucion", "1280x720", "--fps", "1"];
    let opaco = zootropo(&base);
    let mut args = base.to_vec();
    args.extend(["--transparente", "--cuadros", cuadros.to_str().unwrap()]);
    let transparente = zootropo(&args);
    assert!(transparente.status.success(), "{}", texto(&transparente));
    assert_ne!(hash(&opaco), hash(&transparente));

    let alfas = alfas_png(&cuadros.join("000009.png"));
    assert_eq!(alfas[0], 0, "la esquina es fondo: transparente");
    assert!(alfas.contains(&255), "el trazo es opaco");
    let transparentes = alfas.iter().filter(|&&a| a == 0).count();
    assert!(transparentes > alfas.len() / 2, "la mayor parte del cuadro es fondo");
    std::fs::remove_dir_all(&c).unwrap();
}

fn ffprobe(video: &Path) -> String {
    let o = Command::new("ffprobe")
        .args(["-v", "error", "-count_frames", "-select_streams", "v:0"])
        .args([
            "-show_entries",
            "stream=codec_name,width,height,nb_read_frames",
            "-show_entries",
            "format=duration",
        ])
        .args(["-of", "default=nw=1"])
        .arg(video)
        .output()
        .expect("ffprobe en el PATH");
    String::from_utf8_lossy(&o.stdout).into_owned()
}

/// Criterio de cierre de la iteración 1 y RF-14: un SVG dibujado con epiciclos en un
/// video de 10 s a 1080p y 24 fps (240 cuadros según ffprobe), en MP4 y WebM, y dos
/// renders dan el mismo archivo.
#[test]
#[ignore = "tarda ~20 s y necesita ffmpeg"]
fn video_de_10_segundos_a_1080p() {
    let c = carpeta("video");
    let proyecto = crear_proyecto(&c);
    for (extension, codec) in [("mp4", "h264"), ("webm", "av1")] {
        let a = c.join(format!("a.{extension}"));
        let b = c.join(format!("b.{extension}"));
        for v in [&a, &b] {
            let o = zootropo(&["render", &proyecto, "--salida", v.to_str().unwrap()]);
            assert!(o.status.success(), "{}", texto(&o));
        }
        let info = ffprobe(&a);
        for esperado in [
            &format!("codec_name={codec}"),
            "width=1920",
            "height=1080",
            "nb_read_frames=240",
            "duration=10.000000",
        ] {
            assert!(info.contains(esperado), "falta {esperado} en:\n{info}");
        }
        assert_eq!(
            std::fs::read(&a).unwrap(),
            std::fs::read(&b).unwrap(),
            "dos renders {extension} difieren"
        );
    }
    std::fs::remove_dir_all(&c).unwrap();
}

/// `ejemplos/escenas.zoo.json` (2 escenas, 3 tomas) con sus assets en una carpeta
/// temporal, con la misma disposición que en el repo.
fn carpeta_escenas(nombre: &str) -> PathBuf {
    let c = std::env::temp_dir().join(format!("zootropo-cli-{nombre}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&c);
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for archivo in [
        "ejemplos/escenas.zoo.json",
        "muestras/ilustracion.png",
        "muestras/dresscat.png",
        "muestras/corazon.svg",
        "muestras/estrella.svg",
        "muestras/trebol.svg",
    ] {
        let destino = c.join(archivo);
        std::fs::create_dir_all(destino.parent().unwrap()).unwrap();
        std::fs::copy(raiz.join(archivo), destino).unwrap();
    }
    c
}

/// Lote con las 3 tomas de `escenas.zoo.json` a baja resolución y una cuarta que no existe.
const LOTE: &str = r#"{
  "version": 1,
  "trabajos": [
    { "proyecto": "escenas.zoo.json", "toma": "ilustracion", "resolucion": [160, 90], "fps": 2 },
    { "proyecto": "escenas.zoo.json", "toma": "nada" },
    { "proyecto": "escenas.zoo.json", "toma": "dresscat", "resolucion": [160, 90], "fps": 2,
      "cuadros": "../salidas/dresscat" },
    { "proyecto": "escenas.zoo.json", "toma": "morph", "resolucion": [160, 90], "fps": 2 }
  ]
}
"#;

/// Hashes del reporte por toma; el error de la que falló.
fn leer_reporte(ruta: &Path) -> (Vec<(String, String)>, Vec<String>) {
    let reporte: zootropo::lote::Reporte = serde_json::from_str(&std::fs::read_to_string(ruta).unwrap()).unwrap();
    let mut hashes = Vec::new();
    let mut errores = Vec::new();
    for r in reporte.trabajos {
        match r.sha256 {
            Some(h) => {
                assert_eq!(r.cuadros, Some(20), "10 s a 2 fps");
                hashes.push((r.toma.unwrap(), h));
            }
            None => errores.push(r.error.unwrap()),
        }
    }
    assert_eq!(reporte.fallidos, errores.len());
    (hashes, errores)
}

/// RF-12 y RF-15: un proyecto de 2 escenas y 3 tomas se renderiza toma por toma en
/// un lote; la toma que falla queda en el reporte sin detener las demás, y cada hash
/// es el mismo que da `zootropo render` con esa toma.
#[test]
fn lote_de_escenas_reporta_la_que_falla() {
    let c = carpeta_escenas("lote");
    let lote = c.join("ejemplos/escenas.lote.json");
    std::fs::write(&lote, LOTE).unwrap();
    let reporte = c.join("reporte.json");
    let o = zootropo(&["lote", lote.to_str().unwrap(), "--reporte", reporte.to_str().unwrap()]);
    assert!(!o.status.success(), "una toma falló: el lote debe salir con error");
    assert!(texto(&o).contains("3 de 4 tomas bien"), "{}", texto(&o));

    let (hashes, errores) = leer_reporte(&reporte);
    let tomas: Vec<&str> = hashes.iter().map(|(t, _)| t.as_str()).collect();
    assert_eq!(tomas, ["ilustracion", "dresscat", "morph"]);
    assert_eq!(errores.len(), 1);
    assert!(errores[0].contains("no existe la toma «nada»"), "{}", errores[0]);
    assert_eq!(std::fs::read_dir(c.join("salidas/dresscat")).unwrap().count(), 20);

    let proyecto = c.join("ejemplos/escenas.zoo.json");
    for (toma, h) in &hashes {
        let args = [
            "render",
            proyecto.to_str().unwrap(),
            "--toma",
            toma,
            "--resolucion",
            "160x90",
            "--fps",
            "2",
        ];
        let o = zootropo(&args);
        assert!(o.status.success(), "{}", texto(&o));
        assert_eq!(&hash(&o), h, "toma {toma}");
    }
    let distintos: std::collections::HashSet<_> = hashes.iter().map(|(_, h)| h).collect();
    assert_eq!(distintos.len(), 3, "cada toma dibuja otra cosa");
    std::fs::remove_dir_all(&c).unwrap();
}

/// Con `sha256` en el trabajo, una toma que dibuja otra cosa falla y dice los dos hashes.
#[test]
fn lote_compara_con_el_hash_esperado() {
    let c = carpeta_escenas("esperado");
    let lote = c.join("ejemplos/escenas.lote.json");
    let correr = |sha256: &str| {
        let trabajo = format!(
            r#"{{ "proyecto": "escenas.zoo.json", "toma": "morph", "resolucion": [160, 90], "fps": 2{sha256} }}"#
        );
        std::fs::write(&lote, format!(r#"{{ "version": 1, "trabajos": [{trabajo}] }}"#)).unwrap();
        zootropo(&["lote", lote.to_str().unwrap()])
    };
    let sin_esperado = texto(&correr(""));
    let bueno = sin_esperado.split("sha256 ").nth(1).unwrap()[..64].to_string();
    let otro = "0".repeat(64);

    let o = correr(&format!(r#", "sha256": "{bueno}""#));
    assert!(o.status.success(), "{}", texto(&o));

    let o = correr(&format!(r#", "sha256": "{otro}""#));
    assert!(!o.status.success());
    for dice in ["falló escenas.zoo.json morph", &otro, &bueno] {
        assert!(texto(&o).contains(dice), "falta {dice} en:\n{}", texto(&o));
    }
    std::fs::remove_dir_all(&c).unwrap();
}

/// RNF-02 en una sola máquina: el paquete de `--empacar` se corre en otra carpeta y
/// da los mismos hashes que el original.
#[test]
fn lote_empacado_da_los_mismos_hashes() {
    let c = carpeta_escenas("empacar");
    let lote = c.join("ejemplos/escenas.lote.json");
    std::fs::write(&lote, LOTE).unwrap();
    let reporte = c.join("reporte.json");
    zootropo(&["lote", lote.to_str().unwrap(), "--reporte", reporte.to_str().unwrap()]);
    let (originales, _) = leer_reporte(&reporte);
    let paquete = c.join("paquete");
    let o = zootropo(&["lote", lote.to_str().unwrap(), "--empacar", paquete.to_str().unwrap()]);
    assert!(o.status.success(), "{}", texto(&o));
    assert_eq!(String::from_utf8_lossy(&o.stdout).trim(), "ejemplos/escenas.lote.json");
    let lote_empacado = paquete.join("ejemplos/escenas.lote.json");
    for archivo in [
        "ejemplos/escenas.zoo.json",
        "muestras/dresscat.png",
        "muestras/trebol.svg",
    ] {
        assert!(paquete.join(archivo).exists(), "falta {archivo} en el paquete");
    }

    // Sin el original: si el paquete leyera algo de afuera, fallaría.
    std::fs::remove_dir_all(c.join("muestras")).unwrap();
    zootropo(&[
        "lote",
        lote_empacado.to_str().unwrap(),
        "--reporte",
        reporte.to_str().unwrap(),
    ]);
    let (empacados, _) = leer_reporte(&reporte);
    assert_eq!(empacados.len(), 3);
    assert_eq!(empacados, originales);
    assert!(paquete.join("salidas/dresscat/000019.png").exists());

    let o = zootropo(&["lote", lote.to_str().unwrap(), "--empacar", paquete.to_str().unwrap()]);
    assert!(
        !o.status.success() && texto(&o).contains("no los sobrescribo"),
        "{}",
        texto(&o)
    );
    std::fs::remove_dir_all(&c).unwrap();
}

/// Video con alfa: MOV en ProRes 4444 y WebM en VP9, los dos con canal alfa.
#[test]
#[ignore = "necesita ffmpeg con prores_ks y libvpx-vp9"]
fn video_con_alfa() {
    let c = carpeta("video-alfa");
    let proyecto = crear_proyecto(&c);
    for (archivo, esperado) in [("a.mov", "pix_fmt=yuva444p"), ("a.webm", "TAG:alpha_mode=1")] {
        let video = c.join(archivo);
        let o = zootropo(&[
            "render",
            &proyecto,
            "--resolucion",
            "320x180",
            "--fps",
            "6",
            "--transparente",
            "--salida",
            video.to_str().unwrap(),
        ]);
        assert!(o.status.success(), "{}", texto(&o));
        let info = Command::new("ffprobe")
            .args(["-v", "error", "-select_streams", "v:0"])
            .args(["-show_entries", "stream=codec_name,pix_fmt:stream_tags=alpha_mode"])
            .args(["-of", "default=nw=1"])
            .arg(&video)
            .output()
            .expect("ffprobe en el PATH");
        let info = String::from_utf8_lossy(&info.stdout);
        assert!(info.contains(esperado), "falta {esperado} en {archivo}:\n{info}");
    }
    std::fs::remove_dir_all(&c).unwrap();
}

/// El PNG de una capa de un `.ora`.
fn png_de(ora: &Path, id: &str) -> Vec<u8> {
    zootropo_core::ora::png_de(&std::fs::read(ora).unwrap(), id).unwrap()
}

/// Lo que hay en una carpeta, en orden.
fn archivos_de(c: &Path) -> Vec<String> {
    let mut nombres: Vec<String> = std::fs::read_dir(c)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    nombres.sort();
    nombres
}

/// Formato 9: el mismo muñeco da los mismos cuadros si sus piezas se leen del `.ora` o de
/// PNG sueltos, como las guardaba el formato 8. `actualizar` pasa el viejo al `.ora`.
#[test]
fn piezas_del_ora_o_de_png_dan_el_mismo_hash() {
    let c = carpeta("ora-o-png");
    let muestras = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../muestras");
    let ora = c.join("gato.ora");
    std::fs::copy(muestras.join("gato-piezas.ora"), &ora).unwrap();
    let del_ora = c.join("gato.zoo.json");
    let o = zootropo(&["importar", ora.to_str().unwrap()]);
    assert!(o.status.success(), "{}", texto(&o));
    let mut p: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&del_ora).unwrap()).unwrap();
    p["version"] = 8.into();
    std::fs::create_dir_all(c.join("gato.piezas")).unwrap();
    for a in p["assets"].as_array_mut().unwrap() {
        let id = a["id"].as_str().unwrap().to_string();
        std::fs::write(c.join(format!("gato.piezas/{id}.png")), png_de(&ora, &id)).unwrap();
        a["ruta"] = format!("gato.piezas/{id}.png").into();
        a.as_object_mut().unwrap().remove("capa");
    }
    let de_png = c.join("gato-8.zoo.json");
    std::fs::write(&de_png, p.to_string()).unwrap();
    let render = |p: &Path| {
        let o = zootropo(&["render", p.to_str().unwrap(), "--resolucion", "320x180", "--fps", "2"]);
        assert!(o.status.success(), "{}", texto(&o));
        hash(&o)
    };

    let esperado = render(&del_ora);
    assert_eq!(render(&de_png), esperado);

    let o = zootropo(&["actualizar", de_png.to_str().unwrap(), ora.to_str().unwrap()]);
    assert!(o.status.success(), "{}", texto(&o));
    assert_eq!(std::fs::read(&de_png).unwrap(), std::fs::read(&del_ora).unwrap());
    std::fs::remove_dir_all(c.join("gato.piezas")).unwrap();
    assert_eq!(render(&de_png), esperado);
    std::fs::remove_dir_all(&c).unwrap();
}

/// Guardar en Krita cambia el `.ora` en su lugar: el render se detiene y dice que se use
/// `actualizar`; con varias tomas, una vez en cada una.
#[test]
fn un_ora_guardado_otra_vez_pide_actualizar() {
    let c = carpeta("ora-guardado");
    let muestras = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../muestras");
    let ora = c.join("gato.ora");
    std::fs::copy(muestras.join("gato-piezas.ora"), &ora).unwrap();
    let ruta = c.join("gato.zoo.json");
    assert!(zootropo(&["importar", ora.to_str().unwrap()]).status.success());
    let mut p = zootropo_core::proyecto::Proyecto::cargar(&ruta).unwrap();
    let mut otra = p.escenas[0].tomas[0].clone();
    otra.id = "toma-2".into();
    p.escenas[0].tomas.push(otra);
    p.guardar(&ruta).unwrap();
    let render = || {
        let args = ["--toma", "toma-2", "--resolucion", "160x90", "--fps", "1"];
        zootropo(&[&["render", ruta.to_str().unwrap()], &args[..]].concat())
    };
    let antes = hash(&render());

    let (mut capas, tamano) = zootropo_core::ora::leer(&std::fs::read(&ora).unwrap()).unwrap();
    let cuerpo = capas.iter().find(|x| x.nombre == "cuerpo").unwrap().png.clone();
    capas.iter_mut().find(|x| x.nombre == "cabeza").unwrap().png = cuerpo;
    std::fs::write(&ora, zootropo_core::ora::escribir(tamano, &capas)).unwrap();

    for toma in ["toma-1", "toma-2"] {
        let o = render();
        assert!(!o.status.success());
        assert!(
            texto(&o).contains("la capa «cabeza»") && texto(&o).contains("«actualizar»"),
            "{}",
            texto(&o)
        );
        let o = zootropo(&[
            "actualizar",
            ruta.to_str().unwrap(),
            ora.to_str().unwrap(),
            "--toma",
            toma,
        ]);
        assert!(o.status.success(), "{}", texto(&o));
    }
    let o = render();
    assert!(o.status.success(), "{}", texto(&o));
    assert_ne!(hash(&o), antes);
    let p = zootropo_core::proyecto::Proyecto::cargar(&ruta).unwrap();
    assert_eq!(p.assets.len(), 6, "los assets del dibujo viejo se van");
    std::fs::remove_dir_all(&c).unwrap();
}

/// `--empacar` lleva el `.ora` una vez, y el paquete da el mismo hash sin el original.
#[test]
fn lote_empaca_el_ora() {
    let c = carpeta("empacar-ora");
    let muestras = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../muestras");
    let (dibujos, clips) = (c.join("dibujos"), c.join("clips"));
    std::fs::create_dir_all(&dibujos).unwrap();
    let ora = dibujos.join("gato.ora");
    std::fs::copy(muestras.join("gato-piezas.ora"), &ora).unwrap();
    // `importar` crea la carpeta del proyecto si no existe.
    let o = zootropo(&[
        "importar",
        ora.to_str().unwrap(),
        "-o",
        clips.join("gato.zoo.json").to_str().unwrap(),
    ]);
    assert!(o.status.success(), "{}", texto(&o));
    let lote = clips.join("gato.lote.json");
    let trabajo = r#"{ "proyecto": "gato.zoo.json", "resolucion": [160, 90], "fps": 1 }"#;
    std::fs::write(&lote, format!(r#"{{ "version": 1, "trabajos": [{trabajo}] }}"#)).unwrap();
    let correr = |lote: &Path| {
        let o = zootropo(&["lote", lote.to_str().unwrap()]);
        assert!(o.status.success(), "{}", texto(&o));
        texto(&o).split("sha256 ").nth(1).unwrap()[..64].to_string()
    };
    let original = correr(&lote);

    let paquete = c.join("paquete");
    let o = zootropo(&["lote", lote.to_str().unwrap(), "--empacar", paquete.to_str().unwrap()]);
    assert!(o.status.success(), "{}", texto(&o));
    assert_eq!(archivos_de(&paquete.join("dibujos")), ["gato.ora"]);
    assert_eq!(archivos_de(&paquete.join("clips")), ["gato.lote.json", "gato.zoo.json"]);
    std::fs::remove_dir_all(&dibujos).unwrap();
    assert_eq!(correr(&paquete.join("clips/gato.lote.json")), original);
    std::fs::remove_dir_all(&c).unwrap();
}

/// RF-V2-01: `importar` de un .ora hecho por código crea un muñeco con una pieza por
/// capa, en el orden del archivo y con los detalles pegados a la pieza de abajo; de una
/// carpeta de PNG, en orden de nombre. El render es determinista.
#[test]
fn importar_ora_y_carpeta() {
    let c = carpeta("importar");
    let muestras = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../muestras");
    let ora = c.join("gato.ora");
    std::fs::copy(muestras.join("gato-piezas.ora"), &ora).unwrap();
    let carpetas = || {
        archivos_de(&c)
            .into_iter()
            .filter(|n| c.join(n).is_dir())
            .collect::<Vec<_>>()
    };
    let o = zootropo(&["importar", ora.to_str().unwrap()]);
    assert!(o.status.success(), "{}", texto(&o));
    let ruta = c.join("gato.zoo.json");
    let proyecto: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&ruta).unwrap()).unwrap();
    let capa = &proyecto["escenas"][0]["tomas"][0]["capas"][0];
    assert_eq!(capa["tipo"], "volumen");
    let piezas: Vec<(String, bool)> = capa["volumen"]["piezas"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["id"].as_str().unwrap().to_string(), p["detalle"] == true))
        .collect();
    let esperadas = [
        "cola",
        "cuerpo",
        "oreja-izquierda",
        "oreja-derecha",
        "cabeza",
        "detalle-ojos",
    ];
    assert_eq!(piezas.iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), esperadas);
    assert_eq!(piezas.iter().filter(|p| p.1).count(), 1);
    assert_eq!(capa["volumen"]["piezas"][5]["padre"], "cabeza");
    // Padres propuestos por lo que comparten: todo cuelga del cuerpo, las orejas de la cabeza.
    let padres: Vec<Option<&str>> = (0..5).map(|i| capa["volumen"]["piezas"][i]["padre"].as_str()).collect();
    assert_eq!(
        padres,
        [Some("cuerpo"), None, Some("cabeza"), Some("cabeza"), Some("cuerpo")]
    );
    // Cada asset es su capa del .ora, sin copiar los PNG a ningún lado.
    let assets = proyecto["assets"].as_array().unwrap();
    assert_eq!(assets.len(), esperadas.len());
    for (a, id) in assets.iter().zip(esperadas) {
        assert_eq!(
            (&a["id"], &a["capa"], &a["ruta"]),
            (&id.into(), &id.into(), &"gato.ora".into())
        );
        assert_eq!(a["hash"], zootropo_core::sha256(&png_de(&ora, id)));
    }
    assert!(carpetas().is_empty(), "{:?}", carpetas());
    // No pisa lo que ya existe.
    let otra = zootropo(&["importar", c.join("gato.ora").to_str().unwrap()]);
    assert!(!otra.status.success() && texto(&otra).contains("ya existe"));

    // Actualizar con el mismo dibujo no cambia nada; con otro, dice qué cambió.
    let antes = std::fs::read_to_string(&ruta).unwrap();
    let o = zootropo(&[
        "actualizar",
        ruta.to_str().unwrap(),
        c.join("gato.ora").to_str().unwrap(),
    ]);
    assert!(o.status.success(), "{}", texto(&o));
    assert_eq!(std::fs::read_to_string(&ruta).unwrap(), antes);
    std::fs::copy(muestras.join("remi/personaje.ora"), c.join("otro.ora")).unwrap();
    std::fs::copy(&ruta, c.join("gato-otro.zoo.json")).unwrap();
    let o = zootropo(&[
        "actualizar",
        c.join("gato-otro.zoo.json").to_str().unwrap(),
        c.join("otro.ora").to_str().unwrap(),
    ]);
    assert!(o.status.success(), "{}", texto(&o));
    assert!(texto(&o).contains("piezas nuevas: ") && texto(&o).contains("zapato-izquierdo"));
    assert!(carpetas().is_empty(), "actualizar tampoco copia: {:?}", carpetas());

    let render = |p: &Path| {
        let o = zootropo(&["render", p.to_str().unwrap(), "--resolucion", "160x90", "--fps", "2"]);
        assert!(o.status.success(), "{}", texto(&o));
        hash(&o)
    };
    assert_eq!(render(&ruta), render(&ruta));

    // Carpeta: el primer PNG por nombre es la pieza de abajo.
    let pngs = c.join("pngs");
    std::fs::create_dir_all(&pngs).unwrap();
    std::fs::write(pngs.join("1-cuerpo.png"), png_de(&ora, "cuerpo")).unwrap();
    std::fs::write(pngs.join("2-cabeza.png"), png_de(&ora, "cabeza")).unwrap();
    std::fs::write(pngs.join("3-detalle ojos.png"), png_de(&ora, "detalle-ojos")).unwrap();
    let o = zootropo(&[
        "importar",
        pngs.to_str().unwrap(),
        "-o",
        c.join("pngs.zoo.json").to_str().unwrap(),
    ]);
    assert!(o.status.success(), "{}", texto(&o));
    let texto_proyecto = std::fs::read_to_string(c.join("pngs.zoo.json")).unwrap();
    let orden: Vec<usize> = ["\"1-cuerpo\"", "\"2-cabeza\"", "\"3-detalle-ojos\""]
        .iter()
        .map(|id| texto_proyecto.rfind(&format!("\"id\": {id}")).expect(id))
        .collect();
    assert!(orden.windows(2).all(|w| w[0] < w[1]), "{orden:?}");
    assert!(texto_proyecto.contains("\"pngs/1-cuerpo.png\"") && !texto_proyecto.contains("\"capa\""));
    render(&c.join("pngs.zoo.json"));
}

/// RF-K-01 sobre imagen: mismo hash en dos corridas y el PNG sale con su tamaño.
#[test]
fn filtrar_una_imagen_es_determinista() {
    let c = carpeta("filtrar");
    let finish = c.join("efectos.json");
    std::fs::write(&finish, r#"{"grain": 0.1, "vignette": 0.4}"#).unwrap();
    let filtrar = |salida: &str, semilla: &str| {
        let o = zootropo(&[
            "filtrar",
            c.join("dresscat.png").to_str().unwrap(),
            c.join(salida).to_str().unwrap(),
            "--finish",
            finish.to_str().unwrap(),
            "--semilla",
            semilla,
        ]);
        assert!(o.status.success(), "{}", texto(&o));
        hash(&o)
    };
    let uno = filtrar("a.png", "1");
    assert_eq!(uno, filtrar("b.png", "1"));
    assert_ne!(uno, filtrar("c.png", "2"));
    assert_eq!(std::fs::read(c.join("a.png")).unwrap(), std::fs::read(c.join("b.png")).unwrap());

    std::fs::write(&finish, r#"{"sepia": 1}"#).unwrap();
    let o = zootropo(&[
        "filtrar",
        c.join("dresscat.png").to_str().unwrap(),
        c.join("d.png").to_str().unwrap(),
        "--finish",
        finish.to_str().unwrap(),
    ]);
    assert!(!o.status.success() && texto(&o).contains("sepia"), "{}", texto(&o));
}

/// RF-K-01 sobre video: un MP4 generado por código, con audio, sale filtrado, con los mismos
/// cuadros y el mismo archivo en dos corridas.
#[test]
#[ignore = "necesita ffmpeg"]
fn filtrar_un_video_es_determinista() {
    let c = carpeta("filtrar-video");
    let entrada = c.join("entrada.mp4");
    let ok = Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-f", "lavfi", "-i", "testsrc2=size=180x320:rate=30:duration=1"])
        .args(["-f", "lavfi", "-i", "sine=duration=1", "-pix_fmt", "yuv420p", "-shortest"])
        .arg(&entrada)
        .status()
        .unwrap();
    assert!(ok.success());
    let finish = c.join("efectos.json");
    std::fs::write(&finish, r#"{"grain": 0.1, "vignette": 0.4}"#).unwrap();
    let filtrar = |salida: &str| {
        let ruta = c.join(salida);
        let o = zootropo(&[
            "filtrar",
            entrada.to_str().unwrap(),
            ruta.to_str().unwrap(),
            "--finish",
            finish.to_str().unwrap(),
            "--crf",
            "12",
        ]);
        assert!(o.status.success() && texto(&o).contains("30 cuadros"), "{}", texto(&o));
        (hash(&o), std::fs::read(ruta).unwrap())
    };
    assert_eq!(filtrar("a.mp4"), filtrar("b.mp4"));
    let o = Command::new("ffprobe")
        .args(["-v", "error", "-show_entries", "stream=codec_type", "-of", "csv=p=0"])
        .arg(c.join("a.mp4"))
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&o.stdout).contains("audio"));
}
