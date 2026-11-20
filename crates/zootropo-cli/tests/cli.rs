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
        !o.status.success() && texto(&o).contains(".mp4 o .webm"),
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
