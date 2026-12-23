//! CLI de Zootropo: crea proyectos y renderiza tomas sin interfaz (RF-13).

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;
use zootropo::importar::{self, Importado};
use zootropo::lote::{self, Lote, Reporte};
use zootropo::{Salidas, elegir_toma, filtrar, renderizar, ruta_relativa};
use zootropo_core::capas::TipoCapa;
use zootropo_core::capas::trazo::{Orden, ParametrosFourier};
use zootropo_core::capas::volumen::{Acabado, ParametrosVolumen};
use zootropo_core::color::Rgba;
use zootropo_core::contorno::Figura;
use zootropo_core::efectos::{self, Efectos};
use zootropo_core::pistas::{Curva, Keyframe, Parametro, Pista};
use zootropo_core::proyecto::{Asset, Proyecto};
use zootropo_core::raster::{Formato, Imagen};
use zootropo_core::render::Ajustes;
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

  zootropo render <proyecto.zoo.json> [--toma ID] [--salida video.mp4|.webm|.mov]
                  [--cuadros CARPETA] [--resolucion ANCHOxALTO] [--fps N] [--transparente]
      Renderiza una toma. --salida codifica video con ffmpeg (MP4 H.264,
      WebM AV1 o MOV ProRes 4444); --cuadros guarda un PNG por cuadro.
      --transparente deja fuera el fondo del proyecto y guarda el alfa, para
      componer encima de otra cosa: en PNG, MOV (ProRes 4444) o WebM (que
      entonces va en VP9; AV1 con alfa no lo reproducen los navegadores).
      MP4 no guarda alfa. Sin --salida ni --cuadros
      solo calcula el hash. Siempre imprime el SHA-256 de todos los cuadros:
      dos renders del mismo proyecto dan el mismo hash.
      --toma se puede omitir si el proyecto tiene una sola.

  zootropo importar <personaje.ora|carpeta> [-o proyecto.zoo.json] [--duracion SEG]
      Crea un proyecto con un muñeco de piezas con volumen que gira de −30° a
      30° (5 s por omisión). Cada capa visible de un .ora de Krita es una pieza,
      en el orden del archivo; de una carpeta, cada PNG en orden de nombre (el
      primero es la pieza de abajo). Una capa cuyo nombre empieza con «detalle»
      no se infla: se pega en la pieza de debajo (ojos, boca). No copia nada: el
      proyecto apunta al .ora o a los PNG donde estén, así que van en la misma
      unidad de disco. Si guardas cambios en el dibujo, usa «actualizar».

  zootropo actualizar <proyecto.zoo.json> <personaje.ora|carpeta> [--toma ID] [--capa ID]
      Cambia el dibujo de un muñeco por otra versión sin perder sus ajustes: las
      piezas se reconocen por el nombre de su capa. --capa se omite si la toma
      tiene un solo muñeco.

  zootropo lote <lote.json> [--reporte reporte.json] [--empacar CARPETA]
      Renderiza varias tomas en una corrida (RF-15). El lote es JSON:
        { \"version\": 1, \"trabajos\": [
          { \"proyecto\": \"escenas.zoo.json\", \"toma\": \"morph\",
            \"salida\": \"salidas/morph.mp4\" } ] }
      Cada trabajo acepta también \"cuadros\", \"resolucion\" ([ancho, alto]),
      \"fps\", \"transparente\" (true o false) y \"sha256\" (el hash esperado: si sale
      otro, la toma falla); \"toma\" se omite si el proyecto tiene una sola. Las rutas son
      relativas al lote. Si una toma falla, se anota y siguen las demás; al
      final el código de salida dice si alguna falló. --reporte guarda en JSON
      el hash, los cuadros y los segundos de cada toma.
      --empacar copia el lote, sus proyectos y sus assets a CARPETA con la
      misma disposición, sin renderizar, para correrlo en otra máquina, e
      imprime la ruta del lote dentro de CARPETA. Las rutas del lote deben
      ser relativas.

  zootropo filtrar <entrada> <salida> --finish efectos.json [--semilla N]
                   [--crf N] [--preset NOMBRE]
      Aplica efectos a algo que ya existe: de un PNG o JPG sale un PNG; de un
      video, un video (.mp4, .webm o .mov) con su audio. efectos.json es el
      objeto «finish» del contrato (zootropo efectos --json), por ejemplo
      {\"grain\": 0.08, \"vignette\": 0.35}. El grano cambia en cada cuadro y sale
      de --semilla (0). --crf y --preset van al codificador. Imprime el SHA-256
      de los pixeles filtrados: la misma entrada da el mismo hash.

  zootropo efectos --json
      El schema de los efectos que acepta filtrar (los que aún faltan se rechazan).

  zootropo ayuda
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let resultado = match args.first().map(String::as_str) {
        Some("nuevo") => nuevo(&args[1..]),
        Some("importar") => importar_cmd(&args[1..]),
        Some("actualizar") => actualizar_cmd(&args[1..]),
        Some("render") => render(&args[1..]),
        Some("vectorizar") => vectorizar_cmd(&args[1..]),
        Some("lote") => lote_cmd(&args[1..]),
        Some("filtrar") => filtrar_cmd(&args[1..]),
        Some("efectos") => efectos_cmd(&args[1..]),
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
const BANDERAS: [&str; 3] = ["--con-fondo", "--transparente", "--json"];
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

fn filtrar_cmd(args: &[String]) -> Result<()> {
    let args = Argumentos::leer(args, &["--finish", "--semilla", "--crf", "--preset"])?;
    let [entrada, salida] = args.posicionales.as_slice() else {
        return Err(error!("filtrar pide la entrada y la salida"));
    };
    let (entrada, salida) = (Path::new(entrada), Path::new(salida));
    if entrada == salida {
        return Err(error!("la salida no puede ser la misma que la entrada"));
    }
    let finish = args.opcion("--finish").ok_or_else(|| error!("falta --finish efectos.json"))?;
    let texto = std::fs::read_to_string(finish).map_err(|e| error!("no se pudo leer {finish}: {e}"))?;
    let efectos = Efectos::desde_json(&texto)?;
    let semilla: u32 = args.numero("--semilla")?.unwrap_or(0);
    let mut primeros = [0u8; 8];
    let leidos = std::fs::File::open(entrada)
        .and_then(|mut f| std::io::Read::read(&mut f, &mut primeros))
        .map_err(|e| error!("no se pudo leer {}: {e}", entrada.display()))?;
    let inicio = Instant::now();
    let hash = if Formato::de(&primeros[..leidos]) == Formato::Svg {
        let codec: Vec<String> = ["--crf", "--preset"]
            .iter()
            .filter_map(|o| args.opcion(o).map(|v| [o[1..].to_string(), v.to_string()]))
            .flatten()
            .collect();
        let (hash, cuadros) = filtrar::video(entrada, salida, &efectos, semilla, &codec)?;
        let segundos = inicio.elapsed().as_secs_f64();
        eprintln!("{cuadros} cuadros en {segundos:.1} s");
        hash
    } else {
        let datos = std::fs::read(entrada).map_err(|e| error!("no se pudo leer {}: {e}", entrada.display()))?;
        filtrar::imagen(&datos, salida, &efectos, semilla)?
    };
    println!("sha256 {hash}");
    Ok(())
}

fn efectos_cmd(args: &[String]) -> Result<()> {
    let args = Argumentos::leer(args, &["--json"])?;
    if args.opcion("--json").is_none() || !args.posicionales.is_empty() {
        return Err(error!("usa `zootropo efectos --json`"));
    }
    print!("{}", efectos::SCHEMA);
    Ok(())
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
                    capa: None,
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
        pieza: None,
        hueso: None,
        musculo: None,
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
            pieza: None,
            hueso: None,
            musculo: None,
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

fn importar_cmd(args: &[String]) -> Result<()> {
    let args = Argumentos::leer(args, &["-o", "--duracion"])?;
    let entrada = Path::new(args.unico_posicional("el .ora o la carpeta de PNG")?);
    let duracion: f64 = args.numero("--duracion")?.unwrap_or(5.0);
    let salida = match args.opcion("-o") {
        Some(o) => PathBuf::from(o),
        None => entrada.with_extension("zoo.json"),
    };
    if salida.exists() {
        return Err(error!("{} ya existe; no lo sobrescribo", salida.display()));
    }
    let archivos = if entrada.is_dir() {
        importar::pngs_de(entrada)?
    } else {
        vec![entrada.to_path_buf()]
    };
    let carpeta = lote::carpeta(&salida);
    std::fs::create_dir_all(carpeta).map_err(|e| error!("no se pudo crear {}: {e}", carpeta.display()))?;
    let Importado { assets, piezas, .. } = importar::importar(&archivos, &salida)?;
    let giro = Pista {
        parametro: Parametro::Giro,
        pieza: None,
        hueso: None,
        musculo: None,
        keyframes: [(0.0, -30.0, Curva::EaseInOut), (duracion, 30.0, Curva::Lineal)]
            .map(|(t, valor, curva)| Keyframe {
                t,
                valor: valor.into(),
                curva,
            })
            .to_vec(),
    };
    let parametros = ParametrosFourier {
        colores_originales: true,
        ..ParametrosFourier::default()
    };
    let mut proyecto = Proyecto::nuevo(assets[0].clone(), duracion, parametros, None, vec![giro]);
    proyecto.assets = assets;
    let capa = &mut proyecto.escenas[0].tomas[0].capas[0];
    capa.id = "muneco".into();
    capa.tipo = TipoCapa::Volumen;
    capa.fuente = String::new();
    capa.volumen = Some(ParametrosVolumen {
        piezas,
        acabado: Acabado::Pintado,
        pinceladas: 1.0,
        contorno: 2.2,
        sombra: "#7a6a9c".into(),
        tinta: "#20121c".into(),
        ..ParametrosVolumen::default()
    });
    proyecto.validar()?;
    proyecto.guardar(&salida)?;
    println!("{}", salida.display());
    Ok(())
}

fn actualizar_cmd(args: &[String]) -> Result<()> {
    let args = Argumentos::leer(args, &["--toma", "--capa"])?;
    let [ruta, dibujo] = args.posicionales.as_slice() else {
        return Err(error!(
            "uso: zootropo actualizar <proyecto.zoo.json> <personaje.ora|carpeta>"
        ));
    };
    let (ruta, dibujo) = (Path::new(ruta), Path::new(dibujo));
    let mut proyecto = Proyecto::cargar(ruta)?;
    let toma = elegir_toma(&proyecto, args.opcion("--toma"))?;
    let capa = match args.opcion("--capa") {
        Some(c) => c.to_string(),
        None => {
            let capas = &proyecto.toma(&toma)?.capas;
            let munecos: Vec<&str> = capas
                .iter()
                .filter(|c| c.volumen.is_some())
                .map(|c| c.id.as_str())
                .collect();
            match munecos.as_slice() {
                [uno] => uno.to_string(),
                [] => return Err(error!("la toma {toma} no tiene muñecos")),
                _ => {
                    return Err(error!(
                        "la toma {toma} tiene varios muñecos; elige uno con --capa ({})",
                        munecos.join(", ")
                    ));
                }
            }
        }
    };
    let archivos = if dibujo.is_dir() {
        importar::pngs_de(dibujo)?
    } else {
        vec![dibujo.to_path_buf()]
    };
    let nuevo = importar::importar(&archivos, ruta)?;
    let cambios = importar::actualizar(&mut proyecto, &toma, &capa, nuevo)?;
    proyecto.guardar(ruta)?;
    println!("{}", ruta.display());
    for (que, ids) in [
        ("piezas nuevas", &cambios.nuevas),
        ("piezas quitadas", &cambios.quitadas),
        ("puntos de altura movidos al dibujo en", &cambios.con_puntos_movidos),
    ] {
        if !ids.is_empty() {
            println!("{que}: {}", ids.join(", "));
        }
    }
    Ok(())
}

fn render(args: &[String]) -> Result<()> {
    let args = Argumentos::leer(
        args,
        &[
            "--toma",
            "--salida",
            "--cuadros",
            "--resolucion",
            "--fps",
            "--transparente",
        ],
    )?;
    let ruta = Path::new(args.unico_posicional("el proyecto")?);
    let proyecto = Proyecto::cargar(ruta)?;

    let toma = elegir_toma(&proyecto, args.opcion("--toma"))?;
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

    let carpeta = lote::carpeta(ruta);
    let inicio = Instant::now();
    let cuadros = args.opcion("--cuadros").map(PathBuf::from);
    let video = args.opcion("--salida").map(PathBuf::from);
    let salidas = Salidas {
        video: video.as_deref(),
        cuadros: cuadros.as_deref(),
        transparente: args.opcion("--transparente").is_some(),
    };
    let mut total = 0;
    let hex = renderizar(
        &proyecto,
        carpeta,
        &toma,
        Ajustes { resolucion, fps },
        salidas,
        |i, n| {
            total = n;
            if i % 24 == 0 || i == n {
                eprint!("\rcuadro {i}/{n}");
            }
        },
    )?;
    eprintln!();

    let [ancho, alto] = resolucion;
    println!(
        "toma {toma}: {total} cuadros a {ancho}x{alto} y {fps} fps en {:.1} s",
        inicio.elapsed().as_secs_f64()
    );
    println!("sha256 {hex}");
    Ok(())
}

fn lote_cmd(args: &[String]) -> Result<()> {
    let args = Argumentos::leer(args, &["--reporte", "--empacar"])?;
    let ruta = Path::new(args.unico_posicional("el archivo de lote")?);
    let lote = Lote::cargar(ruta)?;
    if let Some(destino) = args.opcion("--empacar") {
        let dentro = lote::empacar(ruta, &lote, Path::new(destino))?;
        // Relativa al paquete y con `/`, para que un script la use en la otra máquina.
        let partes: Vec<String> = dentro.iter().map(|c| c.to_string_lossy().into_owned()).collect();
        println!("{}", partes.join("/"));
        return Ok(());
    }

    let inicio = Instant::now();
    let n = lote.trabajos.len();
    let mut resultados = Vec::with_capacity(n);
    for (i, trabajo) in lote.trabajos.iter().enumerate() {
        let nombre = format!("{} {}", trabajo.proyecto, trabajo.toma.as_deref().unwrap_or(""));
        let r = trabajo.correr(lote::carpeta(ruta), |hechos, total| {
            if hechos % 24 == 0 || hechos == total {
                eprint!("\r[{}/{n}] {nombre}: cuadro {hechos}/{total}", i + 1);
            }
        });
        eprintln!();
        let toma = r.toma.as_deref().unwrap_or("?");
        match (&r.error, &r.sha256) {
            (None, Some(hash)) => println!(
                "ok {toma}: {} cuadros en {:.1} s, sha256 {hash}",
                r.cuadros.unwrap_or(0),
                r.segundos
            ),
            (e, _) => println!("falló {} {toma}: {}", r.proyecto, e.as_deref().unwrap_or("?")),
        }
        resultados.push(r);
    }

    let fallidos = resultados.iter().filter(|r| !r.ok).count();
    let reporte = Reporte {
        version: lote::VERSION,
        fallidos,
        trabajos: resultados,
    };
    if let Some(destino) = args.opcion("--reporte") {
        let texto = serde_json::to_string_pretty(&reporte).expect("un Reporte siempre se serializa") + "\n";
        std::fs::write(destino, texto).map_err(|e| error!("no se pudo escribir {destino}: {e}"))?;
    }
    println!(
        "{} de {n} tomas bien en {:.1} s",
        n - fallidos,
        inicio.elapsed().as_secs_f64()
    );
    if fallidos > 0 {
        return Err(error!("{fallidos} de {n} tomas fallaron; el detalle está arriba"));
    }
    Ok(())
}
