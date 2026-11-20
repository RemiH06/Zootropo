//! CLI de Zootropo: crea proyectos y renderiza tomas sin interfaz (RF-13).

mod video;

use sha2::{Digest, Sha256};
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;
use zootropo_core::color::Rgba;
use zootropo_core::contorno::Figura;
use zootropo_core::pistas::{Curva, Keyframe, Parametro, Pista};
use zootropo_core::proyecto::{Asset, Orden, ParametrosFourier, Proyecto, TipoCapa};
use zootropo_core::raster::{Formato, Imagen};
use zootropo_core::render::{Ajustes, Renderizador};
use zootropo_core::vectorizar::{self, Modo, ParametrosVectorizacion};
use zootropo_core::{Result, error};

const AYUDA: &str = "\
zootropo: imagen y animación con algoritmos clásicos

USO
  zootropo nuevo <figura.svg|imagen.png|imagen.jpg> [más figuras...]
                 [-o proyecto.zoo.json] [--duracion SEG] [opciones de vectorización]
      Crea un proyecto de una toma que dibuja la figura con epiciclos.
      Por omisión el proyecto queda junto a la primera figura y dura 10 s. Una
      imagen PNG o JPG se vectoriza al renderizar con los parámetros que quedan
      en el proyecto; sus trazos se dibujan uno tras otro y, en modo regiones,
      con el color y el relleno de cada región.
      Con varias figuras, dibuja la primera y la transforma en cada una de las
      siguientes, en orden (morphing), con su color y relleno. Una figura puede
      repetirse para regresar a ella.

  zootropo vectorizar <imagen.png|imagen.jpg> [-o salida.svg] [opciones de vectorización]
      Vectoriza la imagen y guarda las figuras en SVG para revisarlas. Por
      omisión el SVG queda junto a la imagen.

  Opciones de vectorización
      --modo regiones|linea   regiones: borde de cada región de color (por omisión).
                              linea: eje central de un dibujo de línea.
      --colores N             regiones: colores de la paleta, de 2 a 16 (8).
      --umbral U              linea: luminancia de 0 a 1 bajo la cual es tinta (0.5).
      --tolerancia PX         distancia máxima al borde exacto al simplificar (1; 0.8 en linea).
      --area-minima PX        manchas más chicas se absorben en su vecina (16).
      --con-fondo             regiones: traza también el color del borde de la imagen.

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
        Some("vectorizar") => vectorizar_cmd(&args[1..]),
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
            if BANDERAS.contains(&a.as_str()) && permitidas.contains(&a.as_str()) {
                opciones.push((a.clone(), String::new()));
                i += 1;
            } else if a.starts_with('-') {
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

    fn numero<T: std::str::FromStr>(&self, nombre: &str) -> Result<Option<T>> {
        self.opcion(nombre)
            .map(|v| v.parse().map_err(|_| error!("{nombre} no es un número válido: «{v}»")))
            .transpose()
    }

    fn unico_posicional(&self, que: &str) -> Result<&str> {
        match self.posicionales.as_slice() {
            [uno] => Ok(uno),
            [] => Err(error!("falta {que}")),
            _ => Err(error!("sobran argumentos: {}", self.posicionales[1..].join(" "))),
        }
    }
}

/// Opciones que no llevan valor.
const BANDERAS: [&str; 1] = ["--con-fondo"];
const OPCIONES_VECTORIZACION: [&str; 6] = [
    "--modo",
    "--colores",
    "--umbral",
    "--tolerancia",
    "--area-minima",
    "--con-fondo",
];

fn parametros_vectorizacion(args: &Argumentos) -> Result<ParametrosVectorizacion> {
    let modo = match args.opcion("--modo") {
        None | Some("regiones") => Modo::Regiones,
        Some("linea" | "línea") => Modo::Linea,
        Some(otro) => return Err(error!("--modo «{otro}»: usa regiones o linea")),
    };
    let mut p = ParametrosVectorizacion::por_modo(modo);
    if let Some(v) = args.numero("--colores")? {
        p.colores = v;
    }
    if let Some(v) = args.numero("--umbral")? {
        p.umbral = v;
    }
    if let Some(v) = args.numero("--tolerancia")? {
        p.tolerancia = v;
    }
    if let Some(v) = args.numero("--area-minima")? {
        p.area_minima = v;
    }
    if args.opcion("--con-fondo").is_some() {
        p.omitir_fondo = false;
    }
    p.validar()?;
    Ok(p)
}

/// Vectoriza e informa cuántas figuras y contornos salieron. Devuelve también el
/// color de fondo omitido, si lo hubo.
fn vectorizar_imagen(datos: &[u8], p: &ParametrosVectorizacion) -> Result<(Imagen, Vec<Figura>, Option<Rgba>)> {
    let inicio = Instant::now();
    let imagen = Imagen::decodificar(datos)?;
    let (figuras, fondo) = vectorizar::vectorizar_con_fondo(&imagen, p)?;
    let contornos: usize = figuras.iter().map(|f| f.contornos.len()).sum();
    eprintln!(
        "{}x{}: {} figuras, {contornos} contornos en {:.2} s",
        imagen.ancho,
        imagen.alto,
        figuras.len(),
        inicio.elapsed().as_secs_f64()
    );
    Ok((imagen, figuras, fondo))
}

fn vectorizar_cmd(args: &[String]) -> Result<()> {
    let permitidas: Vec<&str> = ["-o"].into_iter().chain(OPCIONES_VECTORIZACION).collect();
    let args = Argumentos::leer(args, &permitidas)?;
    let entrada = Path::new(args.unico_posicional("la imagen")?);
    let datos = std::fs::read(entrada).map_err(|e| error!("no se pudo leer {}: {e}", entrada.display()))?;
    let (imagen, figuras, _) = vectorizar_imagen(&datos, &parametros_vectorizacion(&args)?)?;
    let salida = args
        .opcion("-o")
        .map_or_else(|| entrada.with_extension("svg"), PathBuf::from);
    if salida == entrada {
        return Err(error!("la salida no puede ser la misma imagen"));
    }
    std::fs::write(&salida, vectorizar::a_svg(&figuras, imagen.ancho, imagen.alto))
        .map_err(|e| error!("no se pudo escribir {}: {e}", salida.display()))?;
    println!("{}", salida.display());
    Ok(())
}

fn nuevo(args: &[String]) -> Result<()> {
    let permitidas: Vec<&str> = ["-o", "--duracion"].into_iter().chain(OPCIONES_VECTORIZACION).collect();
    let args = Argumentos::leer(args, &permitidas)?;
    let figuras: Vec<&Path> = args.posicionales.iter().map(Path::new).collect();
    let Some(primera) = figuras.first() else {
        return Err(error!("falta la figura (SVG, PNG o JPG)"));
    };
    let morph = figuras.len() > 1;
    let duracion: f64 = args.numero("--duracion")?.unwrap_or(10.0);
    let salida = match args.opcion("-o") {
        Some(o) => PathBuf::from(o),
        None => primera.with_extension("zoo.json"),
    };
    if salida.exists() {
        return Err(error!("{} ya existe; no lo sobrescribo", salida.display()));
    }
    let carpeta_proyecto = salida
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));

    // Falla aquí, y no hasta el render, si una figura no sirve.
    let opciones_vectorizacion = args
        .opciones
        .iter()
        .any(|(n, _)| OPCIONES_VECTORIZACION.contains(&n.as_str()));
    let vectorizacion = parametros_vectorizacion(&args)?;
    let mut hay_raster = false;
    let mut fondo = None;
    let mut assets: Vec<Asset> = Vec::new();
    let mut ids = Vec::new();
    for figura in &figuras {
        let datos = std::fs::read(figura).map_err(|e| error!("no se pudo leer {}: {e}", figura.display()))?;
        if Formato::de(&datos) == Formato::Svg {
            zootropo_core::contorno::desde_svg(&datos).map_err(|e| error!("{}: {e}", figura.display()))?;
        } else {
            hay_raster = true;
            // El papel omitido pasa a ser el lienzo, para que la imagen no quede con huecos.
            let omitido = vectorizar_imagen(&datos, &vectorizacion)?.2;
            fondo = fondo.or(omitido);
        }
        // Un asset repetido (ir y volver a una forma) se guarda una vez.
        let ruta = ruta_relativa(figura, carpeta_proyecto)?;
        let id = match assets.iter().find(|a| a.ruta == ruta) {
            Some(a) => a.id.clone(),
            None => {
                let base = figura.file_stem().and_then(|s| s.to_str()).unwrap_or("figura");
                let mut id = base.to_string();
                let mut i = 2;
                while assets.iter().any(|a| a.id == id) {
                    id = format!("{base}-{i}");
                    i += 1;
                }
                assets.push(Asset {
                    id: id.clone(),
                    ruta,
                    hash: zootropo_core::sha256(&datos),
                });
                id
            }
        };
        ids.push(id);
    }
    if opciones_vectorizacion && !hay_raster {
        return Err(error!("las opciones de vectorización solo aplican a PNG y JPG"));
    }

    let mut parametros = ParametrosFourier::default();
    if hay_raster && !morph {
        // Muchos trazos a la vez saturan: uno tras otro.
        parametros.orden = Orden::Secuencial;
    }
    // Cada región con su color y relleno; en morph, el color también se transforma. Un
    // dibujo de línea no se rellena: sus lazos cerrados no son manchas.
    let regiones = hay_raster && vectorizacion.modo == Modo::Regiones;
    parametros.colores_originales = regiones || morph;
    parametros.relleno = match (regiones, hay_raster, morph) {
        (true, _, _) => 1.0,
        (false, false, true) => 0.5,
        _ => 0.0,
    };
    // Tiempos al milésimo: 0.3 + 0.7·0.8 no da 5.8 exacto en binario.
    let lineal = |t: f64, valor: f64| Keyframe {
        t: (t * 1000.0).round() / 1000.0,
        valor: valor.into(),
        curva: Curva::Lineal,
    };
    let mut pistas = vec![Pista {
        parametro: Parametro::Avance,
        // Sola: dibuja la figura en el 80 % del tiempo y la deja completa el resto. En
        // morph, dibuja la primera en el 30 % y el resto es para transformarla.
        keyframes: vec![lineal(0.0, 0.0), lineal(duracion * if morph { 0.3 } else { 0.8 }, 1.0)],
    }];
    if morph {
        // Cada transición tiene su bloque: 20 % quieta, 60 % transformándose, 20 % quieta.
        let bloque = duracion * 0.7 / (figuras.len() - 1) as f64;
        let keyframes = (0..figuras.len() - 1)
            .flat_map(|i| {
                let inicio = duracion * 0.3 + bloque * i as f64;
                [
                    lineal(inicio + bloque * 0.2, i as f64),
                    lineal(inicio + bloque * 0.8, i as f64 + 1.0),
                ]
            })
            .collect();
        pistas.push(Pista {
            parametro: Parametro::Forma,
            keyframes,
        });
    }

    let primero = assets[0].clone();
    let mut proyecto = Proyecto::nuevo(
        primero,
        duracion,
        parametros,
        hay_raster.then_some(vectorizacion),
        pistas,
    );
    proyecto.assets = assets;
    let capa = &mut proyecto.escenas[0].tomas[0].capas[0];
    capa.fuente = ids[0].clone();
    if morph {
        capa.tipo = TipoCapa::Morph;
        capa.destinos = ids[1..].to_vec();
    }
    if let Some(color) = fondo {
        proyecto.fondo = color.a_hex();
    }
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
