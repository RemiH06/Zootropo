//! CLI de Zootropo: crea proyectos y renderiza tomas sin interfaz (RF-13).

mod video;

use sha2::{Digest, Sha256};
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;
use zootropo_core::pistas::{Curva, Keyframe, Parametro, Pista};
use zootropo_core::proyecto::{Asset, ParametrosFourier, Proyecto};
use zootropo_core::render::{Ajustes, Renderizador};
use zootropo_core::{Result, error};

const AYUDA: &str = "\
zootropo: imagen y animación con algoritmos clásicos

USO
  zootropo nuevo <figura.svg> [-o proyecto.zoo.json] [--duracion SEG]
      Crea un proyecto de una toma que dibuja la figura con epiciclos.
      Por omisión el proyecto queda junto a la figura y dura 10 s.

  zootropo render <proyecto.zoo.json> [--toma ID] [--salida video.mp4|video.webm]
                  [--cuadros CARPETA] [--resolucion ANCHOxALTO] [--fps N]
      Renderiza una toma. --salida codifica video con ffmpeg (MP4 H.264 o
      WebM AV1); --cuadros guarda un PNG por cuadro. Sin ninguno de los dos
      solo calcula el hash. Siempre imprime el SHA-256 de todos los cuadros:
      dos renders del mismo proyecto dan el mismo hash.
      --toma se puede omitir si el proyecto tiene una sola.

  zootropo ayuda
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let resultado = match args.first().map(String::as_str) {
        Some("nuevo") => nuevo(&args[1..]),
        Some("render") => render(&args[1..]),
        None | Some("ayuda" | "-h" | "--help") => {
            print!("{AYUDA}");
            Ok(())
        }
        Some(otro) => Err(error!("comando desconocido «{otro}». Usa `zootropo ayuda`.")),
    };
    match resultado {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Separa los argumentos en posicionales y opciones `--nombre valor`.
struct Argumentos {
    posicionales: Vec<String>,
    opciones: Vec<(String, String)>,
}

impl Argumentos {
    fn leer(args: &[String], permitidas: &[&str]) -> Result<Argumentos> {
        let mut posicionales = Vec::new();
        let mut opciones = Vec::new();
        let mut i = 0;
        while i < args.len() {
            let a = &args[i];
            if a.starts_with('-') {
                if !permitidas.contains(&a.as_str()) {
                    return Err(error!("opción desconocida {a}. Usa `zootropo ayuda`."));
                }
                let valor = args.get(i + 1).ok_or_else(|| error!("falta el valor de {a}"))?;
                opciones.push((a.clone(), valor.clone()));
                i += 2;
            } else {
                posicionales.push(a.clone());
                i += 1;
            }
        }
        Ok(Argumentos { posicionales, opciones })
    }

    fn opcion(&self, nombre: &str) -> Option<&str> {
        self.opciones
            .iter()
            .rev()
            .find(|(n, _)| n == nombre)
            .map(|(_, v)| v.as_str())
    }

    fn unico_posicional(&self, que: &str) -> Result<&str> {
        match self.posicionales.as_slice() {
            [uno] => Ok(uno),
            [] => Err(error!("falta {que}")),
            _ => Err(error!("sobran argumentos: {}", self.posicionales[1..].join(" "))),
        }
    }
}

fn nuevo(args: &[String]) -> Result<()> {
    let args = Argumentos::leer(args, &["-o", "--duracion"])?;
    let figura = Path::new(args.unico_posicional("la figura SVG")?);
    let duracion: f64 = match args.opcion("--duracion") {
        Some(v) => v
            .parse()
            .map_err(|_| error!("--duracion debe ser un número de segundos"))?,
        None => 10.0,
    };
    let salida = match args.opcion("-o") {
        Some(o) => PathBuf::from(o),
        None => figura.with_extension("zoo.json"),
    };
    if salida.exists() {
        return Err(error!("{} ya existe; no lo sobrescribo", salida.display()));
    }

    let datos = std::fs::read(figura).map_err(|e| error!("no se pudo leer {}: {e}", figura.display()))?;
    // Falla aquí, y no hasta el render, si el SVG no sirve.
    zootropo_core::contorno::desde_svg(&datos)?;
    let carpeta_proyecto = salida
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let id = figura
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("figura")
        .to_string();
    let asset = Asset {
        id,
        ruta: ruta_relativa(figura, carpeta_proyecto)?,
        hash: zootropo_core::sha256(&datos),
    };

    // Dibuja la figura en el 80 % del tiempo y la deja completa el resto.
    let avance = Pista {
        parametro: Parametro::Avance,
        keyframes: vec![
            Keyframe {
                t: 0.0,
                valor: 0.0,
                curva: Curva::Lineal,
            },
            Keyframe {
                t: duracion * 0.8,
                valor: 1.0,
                curva: Curva::Lineal,
            },
        ],
    };
    let proyecto = Proyecto::nuevo(asset, duracion, ParametrosFourier::default(), vec![avance]);
    proyecto.guardar(&salida)?;
    println!("{}", salida.display());
    Ok(())
}

/// Ruta de `archivo` relativa a `carpeta`, con `/` para que el proyecto abra igual en Linux.
fn ruta_relativa(archivo: &Path, carpeta: &Path) -> Result<String> {
    let absoluta = |p: &Path| {
        p.canonicalize()
            .map_err(|e| error!("no se pudo resolver {}: {e}", p.display()))
    };
    let (archivo, carpeta) = (absoluta(archivo)?, absoluta(carpeta)?);
    let a: Vec<Component> = archivo.components().collect();
    let c: Vec<Component> = carpeta.components().collect();
    let comunes = a.iter().zip(&c).take_while(|(x, y)| x == y).count();
    if comunes == 0 {
        return Err(error!(
            "la figura y el proyecto están en unidades distintas; ponlos en la misma"
        ));
    }
    let mut partes: Vec<String> = vec!["..".into(); c.len() - comunes];
    partes.extend(
        a[comunes..]
            .iter()
            .map(|x| x.as_os_str().to_string_lossy().into_owned()),
    );
    Ok(partes.join("/"))
}

fn render(args: &[String]) -> Result<()> {
    let args = Argumentos::leer(args, &["--toma", "--salida", "--cuadros", "--resolucion", "--fps"])?;
    let ruta = Path::new(args.unico_posicional("el proyecto")?);
    let proyecto = Proyecto::cargar(ruta)?;

    let toma = match args.opcion("--toma") {
        Some(t) => t.to_string(),
        None => {
            let ids: Vec<&str> = proyecto.tomas().map(|t| t.id.as_str()).collect();
            match ids.as_slice() {
                [una] => una.to_string(),
                _ => {
                    return Err(error!(
                        "el proyecto tiene {} tomas; elige una con --toma ({})",
                        ids.len(),
                        ids.join(", ")
                    ));
                }
            }
        }
    };
    let resolucion = match args.opcion("--resolucion") {
        Some(r) => {
            let (a, b) = r
                .split_once(['x', 'X'])
                .ok_or_else(|| error!("--resolucion va como ANCHOxALTO, p. ej. 1920x1080"))?;
            [a.parse(), b.parse()]
                .map(|v: std::result::Result<u32, _>| v.map_err(|_| error!("--resolucion va como ANCHOxALTO")))
                .into_iter()
                .collect::<Result<Vec<u32>>>()?
                .try_into()
                .unwrap()
        }
        None => proyecto.resolucion,
    };
    let fps = match args.opcion("--fps") {
        Some(f) => f.parse().map_err(|_| error!("--fps debe ser un entero"))?,
        None => proyecto.fps,
    };

    let carpeta = ruta
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let assets = proyecto.leer_assets(carpeta)?;
    let inicio = Instant::now();
    let mut renderizador = Renderizador::preparar(&proyecto, &toma, &assets, Ajustes { resolucion, fps })?;
    let total = renderizador.cuadros();

    let cuadros = args.opcion("--cuadros").map(PathBuf::from);
    if let Some(c) = &cuadros {
        std::fs::create_dir_all(c).map_err(|e| error!("no se pudo crear {}: {e}", c.display()))?;
    }
    let mut codificador = args
        .opcion("--salida")
        .map(|s| video::Codificador::abrir(Path::new(s), resolucion, fps))
        .transpose()?;

    let mut hash = Sha256::new();
    for i in 0..total {
        let cuadro = renderizador.dibujar(i);
        hash.update(cuadro.data());
        if let Some(c) = &mut codificador {
            c.escribir(cuadro.data())?;
        }
        if let Some(carpeta) = &cuadros {
            let png = carpeta.join(format!("{i:06}.png"));
            cuadro
                .save_png(&png)
                .map_err(|e| error!("no se pudo guardar {}: {e}", png.display()))?;
        }
        if i % 24 == 23 || i + 1 == total {
            eprint!("\rcuadro {}/{total}", i + 1);
        }
    }
    eprintln!();
    if let Some(c) = codificador {
        c.cerrar()?;
    }

    let hex: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    let [ancho, alto] = resolucion;
    println!(
        "toma {toma}: {total} cuadros a {ancho}x{alto} y {fps} fps en {:.1} s",
        inicio.elapsed().as_secs_f64()
    );
    println!("sha256 {hex}");
    Ok(())
}
