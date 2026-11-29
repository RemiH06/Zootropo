//! OpenRaster (`.ora`), el formato abierto de capas de Krita: un zip con `stack.xml`
//! (lista de capas, de la de arriba a la de abajo) y un PNG por capa.
//!
//! Se lee el zip a mano (directorio central, guardado o deflate con `miniz_oxide`,
//! que ya venía con `png`) y se verifica el CRC de cada archivo. Los PNG salen con
//! sus bytes tal cual: el hash de una pieza no cambia por leerla de aquí.

use crate::proyecto::PiezaVolumen;
use crate::{Result, error};

/// Una capa del archivo, ya con su PNG.
#[derive(Debug, Clone, PartialEq)]
pub struct CapaOra {
    pub nombre: String,
    /// Esquina superior izquierda del PNG en el lienzo.
    pub x: i64,
    pub y: i64,
    pub visible: bool,
    pub png: Vec<u8>,
}

/// Capas de un `.ora`, de la de arriba a la de abajo como en Krita, y el tamaño del lienzo.
pub fn leer(datos: &[u8]) -> Result<(Vec<CapaOra>, [u32; 2])> {
    let archivos = zip(datos)?;
    let archivo = |nombre: &str| {
        archivos
            .iter()
            .find(|(n, _)| n == nombre)
            .map(|(_, d)| d.as_slice())
            .ok_or_else(|| error!("el .ora no trae {nombre}"))
    };
    let xml = std::str::from_utf8(archivo("stack.xml")?).map_err(|_| error!("stack.xml no es UTF-8"))?;
    let imagen = etiquetas(xml, "image")
        .into_iter()
        .next()
        .ok_or_else(|| error!("stack.xml sin <image>"))?;
    let lado = |k: &str| -> Result<u32> {
        atributo(&imagen, k)
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| error!("<image> sin {k} válido"))
    };
    let tamano = [lado("w")?, lado("h")?];
    // shortcut: los grupos (<stack> anidados) se aplanan en orden y sin su corrimiento;
    // Krita los exporta con x = y = 0. Revisar si un archivo real trae grupos movidos.
    let mut capas = Vec::new();
    for attrs in etiquetas(xml, "layer") {
        let src = atributo(&attrs, "src").ok_or_else(|| error!("una capa sin src"))?;
        let entero = |k: &str| atributo(&attrs, k).map_or(Ok(0), |v| v.trim().parse::<i64>()).ok();
        let (Some(x), Some(y)) = (entero("x"), entero("y")) else {
            return Err(error!("capa {src}: x o y no son enteros"));
        };
        capas.push(CapaOra {
            nombre: atributo(&attrs, "name").unwrap_or_default(),
            x,
            y,
            visible: atributo(&attrs, "visibility").is_none_or(|v| v != "hidden"),
            png: archivo(&src)?.to_vec(),
        });
    }
    if capas.is_empty() {
        return Err(error!("el .ora no tiene capas"));
    }
    Ok((capas, tamano))
}

/// Las piezas de un muñeco a partir de las capas visibles (de arriba a abajo, como
/// las da `leer`), de la de abajo a la de arriba (RF-V2-01). Una capa cuyo nombre
/// empieza con «detalle» se pega en la primera pieza que no es detalle debajo de ella.
/// Cada pieza usa como fuente un asset con su mismo id; `ids[i]` es ese id para
/// `capas[i]` (los da `ids`).
pub fn piezas(capas: &[CapaOra], ids: &[String]) -> Result<Vec<PiezaVolumen>> {
    let mut salida: Vec<PiezaVolumen> = Vec::new();
    let mut ultima: Option<String> = None;
    for (c, id) in capas.iter().zip(ids).rev().filter(|(c, _)| c.visible) {
        let mut p = PiezaVolumen::nueva(id, id);
        p.origen = [c.x as f64, c.y as f64];
        if c.nombre.trim().to_lowercase().starts_with("detalle") {
            let Some(padre) = &ultima else {
                return Err(error!(
                    "la capa «{}» es un detalle pero no tiene una pieza debajo",
                    c.nombre
                ));
            };
            p.detalle = true;
            p.padre = Some(padre.clone());
        } else {
            ultima = Some(id.clone());
        }
        salida.push(p);
    }
    if ultima.is_none() {
        return Err(error!("no hay capas visibles que no sean detalle"));
    }
    Ok(salida)
}

/// Un id por capa sacado de su nombre (minúsculas, guiones en vez de espacios y
/// signos), sin repetir.
pub fn ids(capas: &[CapaOra]) -> Vec<String> {
    let mut usados: Vec<String> = Vec::new();
    for c in capas {
        let mut base = String::new();
        for ch in c.nombre.trim().to_lowercase().chars() {
            if ch.is_alphanumeric() {
                base.push(ch);
            } else if !base.ends_with('-') && !base.is_empty() {
                base.push('-');
            }
        }
        let base = base.trim_end_matches('-').to_string();
        let base = if base.is_empty() { "pieza".to_string() } else { base };
        let mut id = base.clone();
        let mut n = 2;
        while usados.contains(&id) {
            id = format!("{base}-{n}");
            n += 1;
        }
        usados.push(id);
    }
    usados
}

/// Un `.ora` mínimo (sin compresión) con estas capas, de arriba a abajo. Krita lo abre.
pub fn escribir(tamano: [u32; 2], capas: &[CapaOra]) -> Vec<u8> {
    let mut xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<image version=\"0.0.3\" w=\"{}\" h=\"{}\">\n <stack>\n",
        tamano[0], tamano[1]
    );
    let mut archivos: Vec<(String, Vec<u8>)> = vec![("mimetype".into(), b"image/openraster".to_vec())];
    for (i, c) in capas.iter().enumerate() {
        let src = format!("data/{i:02}.png");
        xml += &format!(
            "  <layer name=\"{}\" src=\"{src}\" x=\"{}\" y=\"{}\" opacity=\"1.0\" visibility=\"{}\"/>\n",
            escapar(&c.nombre),
            c.x,
            c.y,
            if c.visible { "visible" } else { "hidden" }
        );
        archivos.push((src, c.png.clone()));
    }
    xml += " </stack>\n</image>\n";
    archivos.insert(1, ("stack.xml".into(), xml.into_bytes()));

    let mut zip = Vec::new();
    let mut central = Vec::new();
    for (nombre, datos) in &archivos {
        let crc = crc32(datos);
        let inicio = zip.len() as u32;
        let encabezado = |firma: u32| {
            let mut e = firma.to_le_bytes().to_vec();
            e.extend_from_slice(&20u16.to_le_bytes()); // versión
            e.extend_from_slice(&[0; 4]); // banderas, guardado
            e.extend_from_slice(&[0, 0, 0x21, 0]); // 1980-01-01 00:00
            e.extend_from_slice(&crc.to_le_bytes());
            e.extend_from_slice(&(datos.len() as u32).to_le_bytes());
            e.extend_from_slice(&(datos.len() as u32).to_le_bytes());
            e.extend_from_slice(&(nombre.len() as u16).to_le_bytes());
            e
        };
        zip.extend(encabezado(0x0403_4b50));
        zip.extend_from_slice(&0u16.to_le_bytes()); // sin campo extra
        zip.extend_from_slice(nombre.as_bytes());
        zip.extend_from_slice(datos);

        let e = encabezado(0x0201_4b50);
        central.extend_from_slice(&e[..4]);
        central.extend_from_slice(&20u16.to_le_bytes()); // hecho por
        central.extend_from_slice(&e[4..]);
        central.extend_from_slice(&[0; 12]); // extra, comentario, disco, atributos internos y externos
        central.extend_from_slice(&inicio.to_le_bytes());
        central.extend_from_slice(nombre.as_bytes());
    }
    let inicio_central = zip.len() as u32;
    zip.extend_from_slice(&central);
    zip.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    zip.extend_from_slice(&[0; 4]);
    let n = archivos.len() as u16;
    zip.extend_from_slice(&n.to_le_bytes());
    zip.extend_from_slice(&n.to_le_bytes());
    zip.extend_from_slice(&(central.len() as u32).to_le_bytes());
    zip.extend_from_slice(&inicio_central.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes());
    zip
}

/// Tope por archivo descomprimido: un PNG de 8192² en RGBA cabe de sobra.
const TOPE: usize = 512 << 20;

/// Archivos de un zip por su directorio central: (nombre, contenido).
fn zip(d: &[u8]) -> Result<Vec<(String, Vec<u8>)>> {
    let u16_en = |i: usize| d.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize);
    let u32_en = |i: usize| {
        d.get(i..i + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    };
    let roto = || error!("el .ora no es un zip válido");
    // Fin del directorio central: en los últimos 22 bytes más un comentario de hasta 64 KB.
    let fin = (0..=d.len().saturating_sub(22))
        .rev()
        .take(22 + 65_535)
        .find(|&i| u32_en(i) == Some(0x0605_4b50))
        .ok_or_else(roto)?;
    let n = u16_en(fin + 10).ok_or_else(roto)?;
    let mut p = u32_en(fin + 16).ok_or_else(roto)?;
    let mut salida = Vec::with_capacity(n);
    for _ in 0..n {
        if u32_en(p) != Some(0x0201_4b50) {
            return Err(roto());
        }
        let metodo = u16_en(p + 10).ok_or_else(roto)?;
        let crc = u32_en(p + 16).ok_or_else(roto)? as u32;
        let comprimido = u32_en(p + 20).ok_or_else(roto)?;
        let tamano = u32_en(p + 24).ok_or_else(roto)?;
        let (ln, lx, lc) = (u16_en(p + 28), u16_en(p + 30), u16_en(p + 32));
        let (ln, lx, lc) = (ln.ok_or_else(roto)?, lx.ok_or_else(roto)?, lc.ok_or_else(roto)?);
        let local = u32_en(p + 42).ok_or_else(roto)?;
        let nombre = String::from_utf8_lossy(d.get(p + 46..p + 46 + ln).ok_or_else(roto)?).into_owned();
        p += 46 + ln + lx + lc;

        if u32_en(local) != Some(0x0403_4b50) || tamano > TOPE {
            return Err(error!("{nombre}: encabezado inválido o demasiado grande"));
        }
        let inicio = local + 30 + u16_en(local + 26).ok_or_else(roto)? + u16_en(local + 28).ok_or_else(roto)?;
        let bruto = d.get(inicio..inicio + comprimido).ok_or_else(roto)?;
        let datos = match metodo {
            0 => bruto.to_vec(),
            8 => miniz_oxide::inflate::decompress_to_vec_with_limit(bruto, TOPE)
                .map_err(|_| error!("{nombre}: deflate inválido"))?,
            m => {
                return Err(error!(
                    "{nombre}: compresión {m} no soportada (solo guardado o deflate)"
                ));
            }
        };
        if datos.len() != tamano || crc32(&datos) != crc {
            return Err(error!(
                "{nombre}: el CRC o el tamaño no coinciden; el archivo está dañado"
            ));
        }
        salida.push((nombre, datos));
    }
    Ok(salida)
}

/// CRC-32 de zip (polinomio 0xEDB88320), bit por bit: los .ora son chicos.
fn crc32(datos: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in datos {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
        }
    }
    !c
}

/// Atributos de cada `<nombre ...>` del XML, en orden de aparición.
fn etiquetas(xml: &str, nombre: &str) -> Vec<String> {
    let abre = format!("<{nombre}");
    let mut salida = Vec::new();
    let mut resto = xml;
    while let Some(i) = resto.find(&abre) {
        let tras = &resto[i + abre.len()..];
        // `<layers` no es `<layer`.
        if tras.starts_with(|c: char| c.is_whitespace() || c == '>' || c == '/') {
            let fin = tras.find('>').unwrap_or(tras.len());
            salida.push(tras[..fin].to_string());
        }
        resto = tras;
    }
    salida
}

fn atributo(attrs: &str, clave: &str) -> Option<String> {
    let mut resto = attrs;
    while let Some(i) = resto.find(clave) {
        let antes_ok = i == 0 || resto[..i].ends_with(char::is_whitespace);
        let tras = resto[i + clave.len()..].trim_start();
        if antes_ok && let Some(t) = tras.strip_prefix('=') {
            let t = t.trim_start();
            let comilla = t.chars().next()?;
            if comilla == '"' || comilla == '\'' {
                let fin = t[1..].find(comilla)?;
                return Some(desescapar(&t[1..1 + fin]));
            }
        }
        resto = &resto[i + clave.len()..];
    }
    None
}

fn escapar(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn desescapar(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn crc_conocido() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn ida_y_vuelta() {
        let capas = vec![
            CapaOra {
                nombre: "detalle \"ojos\" & más".into(),
                x: 3,
                y: -4,
                visible: true,
                png: vec![1, 2, 3],
            },
            CapaOra {
                nombre: "cuerpo".into(),
                x: 0,
                y: 0,
                visible: false,
                png: vec![9; 1000],
            },
        ];
        let (leidas, tamano) = leer(&escribir([64, 32], &capas)).unwrap();
        assert_eq!(tamano, [64, 32]);
        assert_eq!(leidas, capas);
    }

    fn capa(nombre: &str) -> CapaOra {
        CapaOra {
            nombre: nombre.into(),
            x: 1,
            y: 2,
            visible: true,
            png: Vec::new(),
        }
    }

    #[test]
    fn piezas_en_orden_y_detalles_con_padre() {
        let capas = [
            capa("Detalle ojos"),
            capa("detalle boca"),
            capa("Cabeza"),
            capa("cuerpo"),
            capa("cola"),
        ];
        let ids = ids(&capas);
        assert_eq!(ids, ["detalle-ojos", "detalle-boca", "cabeza", "cuerpo", "cola"]);
        let p = piezas(&capas, &ids).unwrap();
        let resumen: Vec<_> = p
            .iter()
            .map(|p| (p.id.as_str(), p.detalle, p.padre.as_deref()))
            .collect();
        assert_eq!(
            resumen,
            [
                ("cola", false, None),
                ("cuerpo", false, None),
                ("cabeza", false, None),
                ("detalle-boca", true, Some("cabeza")),
                ("detalle-ojos", true, Some("cabeza")),
            ]
        );
        assert_eq!(p[0].origen, [1.0, 2.0]);
        assert!(piezas(&[capa("detalle solo")], &ids[..1]).is_err());
    }

    #[test]
    fn rechaza_un_zip_danado() {
        let mut d = escribir(
            [8, 8],
            &[CapaOra {
                nombre: "a".into(),
                x: 0,
                y: 0,
                visible: true,
                png: vec![7; 50],
            }],
        );
        let i = d.windows(3).position(|w| w == [7, 7, 7]).unwrap();
        d[i] = 8;
        assert!(leer(&d).unwrap_err().0.contains("CRC"));
        assert!(leer(b"no es un zip").is_err());
    }
}
