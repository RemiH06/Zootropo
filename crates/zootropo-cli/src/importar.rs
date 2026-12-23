//! Importar un personaje por capas (RF-V2-01): de un `.ora` de Krita o de varios PNG a
//! assets y piezas de una capa `volumen`; y cambiar el dibujo de un muñeco que ya está
//! en el proyecto sin perder sus ajustes. Lo usan el CLI y el editor.

use crate::ruta_relativa;
use std::path::{Path, PathBuf};
use zootropo_core::capas::volumen::PiezaVolumen;
use zootropo_core::ora::{self, CapaOra};
use zootropo_core::proyecto::{Asset, Proyecto};
use zootropo_core::raster::Imagen;
use zootropo_core::volumen::malla::silueta;
use zootropo_core::{Result, error};

/// De abajo a arriba, un asset por pieza con su mismo id.
pub struct Importado {
    pub assets: Vec<Asset>,
    pub piezas: Vec<PiezaVolumen>,
    /// La imagen de cada pieza, ya decodificada.
    pub imagenes: Vec<Imagen>,
}

fn leer(ruta: &Path) -> Result<Vec<u8>> {
    std::fs::read(ruta).map_err(|e| error!("no se pudo leer {}: {e}", ruta.display()))
}

/// Los PNG de una carpeta.
pub fn pngs_de(carpeta: &Path) -> Result<Vec<PathBuf>> {
    let pngs: Vec<PathBuf> = std::fs::read_dir(carpeta)
        .map_err(|e| error!("no se pudo leer {}: {e}", carpeta.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| es(p, "png"))
        .collect();
    if pngs.is_empty() {
        return Err(error!("{} no tiene PNG", carpeta.display()));
    }
    Ok(pngs)
}

fn es(ruta: &Path, extension: &str) -> bool {
    ruta.extension().is_some_and(|x| x.eq_ignore_ascii_case(extension))
}

/// `archivos`: un solo `.ora`, o uno o más PNG (en orden de nombre, el primero es la
/// pieza de abajo). Se usan donde están, sin copiar nada: los assets de un `.ora` apuntan
/// a él y dicen qué capa es cada uno.
pub fn importar(archivos: &[PathBuf], proyecto: &Path) -> Result<Importado> {
    let carpeta_proyecto = proyecto
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let de_ora = matches!(archivos, [uno] if es(uno, "ora"));
    // Capas de arriba a abajo y el archivo de cada una.
    let (capas, rutas) = match archivos {
        [uno] if de_ora => {
            let (capas, _) = ora::leer(&leer(uno)?).map_err(|e| error!("{}: {e}", uno.display()))?;
            let rutas = vec![uno.clone(); capas.len()];
            (capas, rutas)
        }
        _ => {
            if let Some(otro) = archivos.iter().find(|a| !es(a, "png")) {
                return Err(error!("{}: elige un solo .ora o uno o más PNG", otro.display()));
            }
            let mut rutas = archivos.to_vec();
            rutas.sort();
            rutas.reverse();
            let mut capas = Vec::new();
            for ruta in &rutas {
                capas.push(CapaOra {
                    nombre: ruta.file_stem().and_then(|s| s.to_str()).unwrap_or("pieza").to_string(),
                    x: 0,
                    y: 0,
                    visible: true,
                    png: leer(ruta)?,
                });
            }
            (capas, rutas)
        }
    };
    let ids = ora::ids(&capas);
    let mut piezas = ora::piezas(&capas, &ids)?;
    let mut assets = Vec::new();
    let mut imagenes = Vec::new();
    // De abajo a arriba, como las piezas.
    for (c, (id, ruta)) in capas.iter().zip(ids.iter().zip(&rutas)).rev() {
        if c.visible {
            assets.push(Asset {
                id: id.clone(),
                ruta: ruta_relativa(ruta, carpeta_proyecto)?,
                capa: de_ora.then(|| id.clone()),
                hash: zootropo_core::sha256(&c.png),
            });
            imagenes.push(Imagen::decodificar(&c.png).map_err(|e| error!("capa «{}»: {e}", c.nombre))?);
        }
    }
    // Una capa de Krita sin nada de transparencia es toda dibujo (un cielo), no un dibujo
    // sobre papel.
    if de_ora {
        for (q, img) in piezas.iter_mut().zip(&imagenes) {
            q.completa = !q.detalle && img.pixeles.iter().all(|p| p[3] == 255);
        }
    }
    ora::proponer_padres(&mut piezas, &imagenes);
    Ok(Importado {
        assets,
        piezas,
        imagenes,
    })
}

/// Qué cambió al actualizar el dibujo de un muñeco.
#[derive(Debug, Default, PartialEq)]
pub struct Cambios {
    pub nuevas: Vec<String>,
    pub quitadas: Vec<String>,
    /// Piezas con puntos de altura que quedaron fuera del dibujo nuevo y se movieron.
    pub con_puntos_movidos: Vec<String>,
}

/// Cambia el dibujo del muñeco `capa` por el de `nuevo` (de `importar`). Una pieza es la
/// misma si su id es el mismo: conserva padre, perfil, grosor, profundidad, pivote,
/// puntos de altura y pistas, y toma la imagen, el origen y el lugar del dibujo nuevo.
/// Las que no estaban entran como al importar. Las que ya no están se van con sus
/// pistas, y sus hijas pasan a colgar de su padre.
pub fn actualizar(proyecto: &mut Proyecto, toma: &str, capa: &str, nuevo: Importado) -> Result<Cambios> {
    let mut p = proyecto.clone();
    let mut cambios = Cambios::default();
    let donde = |p: &Proyecto| {
        p.escenas.iter().enumerate().find_map(|(e, escena)| {
            escena
                .tomas
                .iter()
                .enumerate()
                .find(|(_, t)| t.id == toma)
                .and_then(|(t, tm)| {
                    let c = tm.capas.iter().position(|c| c.id == capa && c.volumen.is_some())?;
                    Some((e, t, c))
                })
        })
    };
    let (e, t, c) = donde(&p).ok_or_else(|| error!("la toma {toma} no tiene un muñeco «{capa}»"))?;
    let viejas = p.escenas[e].tomas[t].capas[c].volumen.as_ref().unwrap().piezas.clone();

    let mut piezas = Vec::with_capacity(nuevo.piezas.len());
    for (n, (asset, imagen)) in nuevo.piezas.iter().zip(nuevo.assets.iter().zip(&nuevo.imagenes)) {
        let vieja = viejas.iter().find(|v| v.id == n.id);
        let mut q = vieja.cloned().unwrap_or_else(|| {
            cambios.nuevas.push(n.id.clone());
            n.clone()
        });
        q.origen = n.origen;
        q.completa = n.completa && !q.detalle;
        let fuente = vieja.map_or(n.fuente.as_str(), |v| v.fuente.as_str());
        q.fuente = poner_asset(&mut p, fuente, asset, (e, t, c));
        let mascara = if q.completa {
            vec![true; imagen.pixeles.len()]
        } else {
            silueta(imagen)
        };
        let mut movidos = false;
        for punto in &mut q.relieve {
            movidos |= al_dibujo(&mut punto.x, &mut punto.y, q.origen, imagen, &mascara);
        }
        if movidos {
            cambios.con_puntos_movidos.push(q.id.clone());
        }
        piezas.push(q);
    }
    // Padres: los que ya no están ceden su lugar al suyo; si la cadena se acaba, vale lo
    // que propone el dibujo nuevo.
    let esta = |id: &str| piezas.iter().any(|q| q.id == id && !q.detalle);
    let padres: Vec<Option<String>> = piezas
        .iter()
        .zip(&nuevo.piezas)
        .map(|(q, n)| {
            let mut padre = q.padre.clone();
            let suelta = padre.is_none();
            for _ in 0..=viejas.len() {
                match &padre {
                    Some(id) if !esta(id) => {
                        padre = viejas.iter().find(|v| v.id == *id).and_then(|v| v.padre.clone());
                    }
                    _ => break,
                }
            }
            if padre.is_none() && !suelta {
                padre = n.padre.clone().filter(|id| esta(id));
            }
            padre
        })
        .collect();
    for (q, padre) in piezas.iter_mut().zip(padres) {
        q.padre = padre;
    }
    // Un recorte necesita a su otro detalle, y en la misma pieza.
    let detalles: Vec<(String, Option<String>)> = piezas
        .iter()
        .filter(|q| q.detalle)
        .map(|q| (q.id.clone(), q.padre.clone()))
        .collect();
    for q in &mut piezas {
        let padre = q.padre.clone();
        q.recorte = q
            .recorte
            .take()
            .filter(|r| detalles.iter().any(|(id, p)| id == r && *p == padre));
    }
    for v in &viejas {
        if !piezas.iter().any(|q| q.id == v.id) {
            cambios.quitadas.push(v.id.clone());
        }
    }
    let capa = &mut p.escenas[e].tomas[t].capas[c];
    capa.pistas
        .retain(|x| x.pieza.as_ref().is_none_or(|id| !cambios.quitadas.contains(id)));
    capa.volumen.as_mut().unwrap().piezas = piezas;

    // Los assets del dibujo viejo que ya nadie usa.
    let usados: Vec<String> = p.tomas().flat_map(|t| &t.capas).flat_map(fuentes).collect();
    p.assets
        .retain(|a| usados.contains(&a.id) || !viejas.iter().any(|v| v.fuente == a.id));
    p.validar()?;
    *proyecto = p;
    Ok(cambios)
}

fn fuentes(c: &zootropo_core::capas::Capa) -> Vec<String> {
    let piezas = c.volumen.iter().flat_map(|v| &v.piezas).flat_map(|q| std::iter::once(&q.fuente).chain(&q.malla));
    std::iter::once(&c.fuente)
        .chain(&c.destinos)
        .chain(piezas)
        .cloned()
        .collect()
}

/// Deja `asset` en el proyecto y devuelve su id: el de `id` si solo lo usaba este muñeco
/// (`aqui`: escena, toma y capa) o está libre; si no, uno nuevo.
fn poner_asset(p: &mut Proyecto, id: &str, asset: &Asset, aqui: (usize, usize, usize)) -> String {
    let igual = |a: &&Asset| (&a.ruta, &a.capa, &a.hash) == (&asset.ruta, &asset.capa, &asset.hash);
    if let Some(a) = p.assets.iter().find(igual) {
        return a.id.clone();
    }
    let ajeno = p.escenas.iter().enumerate().any(|(e, escena)| {
        escena.tomas.iter().enumerate().any(|(t, toma)| {
            toma.capas
                .iter()
                .enumerate()
                .any(|(c, capa)| (e, t, c) != aqui && fuentes(capa).iter().any(|f| f == id))
        })
    });
    let es_suyo = p.escenas[aqui.0].tomas[aqui.1].capas[aqui.2]
        .volumen
        .iter()
        .flat_map(|v| &v.piezas)
        .any(|q| q.fuente == id);
    if let Some(a) = p.assets.iter_mut().find(|a| a.id == id && es_suyo && !ajeno) {
        *a = Asset {
            id: id.to_string(),
            ..asset.clone()
        };
        return id.to_string();
    }
    let libre = (1..)
        .map(|n| {
            if n == 1 {
                asset.id.clone()
            } else {
                format!("{}-{n}", asset.id)
            }
        })
        .find(|id| !p.assets.iter().any(|a| a.id == *id))
        .expect("siempre hay un número libre");
    p.assets.push(Asset {
        id: libre.clone(),
        ..asset.clone()
    });
    libre
}

/// Si el punto cae fuera del dibujo, lo lleva al pixel más cercano. Devuelve si lo movió.
fn al_dibujo(x: &mut f64, y: &mut f64, origen: [f64; 2], img: &Imagen, mascara: &[bool]) -> bool {
    let (ancho, alto) = (img.ancho as i64, img.alto as i64);
    let (px, py) = ((*x - origen[0]).floor() as i64, (*y - origen[1]).floor() as i64);
    if (0..ancho).contains(&px) && (0..alto).contains(&py) && mascara[(py * ancho + px) as usize] {
        return false;
    }
    let cerca = (0..mascara.len() as i64)
        .filter(|&i| mascara[i as usize])
        .min_by_key(|i| (i % ancho - px).pow(2) + (i / ancho - py).pow(2));
    if let Some(i) = cerca {
        // Hacia adentro de la pieza: justo en la orilla puede quedar fuera de la malla.
        let (cx, cy) = hacia_adentro(i % ancho, i / ancho, ancho, alto, mascara);
        *x = cx as f64 + origen[0];
        *y = cy as f64 + origen[1];
    }
    true
}

/// El pixel a 4 o menos de la orilla con más dibujo alrededor.
fn hacia_adentro(x: i64, y: i64, ancho: i64, alto: i64, mascara: &[bool]) -> (i64, i64) {
    let dentro = |x: i64, y: i64| x >= 0 && y >= 0 && x < ancho && y < alto && mascara[(y * ancho + x) as usize];
    let vecinos = |x: i64, y: i64| (-4..=4).flat_map(move |j| (-4..=4).map(move |i| (x + i, y + j)));
    vecinos(x, y)
        .filter(|&(a, b)| dentro(a, b))
        .max_by_key(|&(a, b)| vecinos(a, b).filter(|&(i, j)| dentro(i, j)).count())
        .unwrap_or((x, y))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use zootropo_core::capas::TipoCapa;
    use zootropo_core::capas::volumen::{ParametrosVolumen, PuntoRelieve};
    use zootropo_core::pistas::{Curva, Keyframe, Parametro, Pista};

    /// Un rectángulo opaco en un lienzo de 100 × 100.
    fn rect(x0: u32, y0: u32, x1: u32, y1: u32) -> Imagen {
        let dentro = |i: u32| (x0..x1).contains(&(i % 100)) && (y0..y1).contains(&(i / 100));
        Imagen {
            ancho: 100,
            alto: 100,
            pixeles: (0..10_000)
                .map(|i| if dentro(i) { [9, 9, 9, 255] } else { [0; 4] })
                .collect(),
        }
    }

    fn dibujo(version: char, piezas: &[(&str, Option<&str>, Imagen)]) -> Importado {
        Importado {
            assets: piezas
                .iter()
                .map(|(id, ..)| Asset {
                    id: id.to_string(),
                    ruta: format!("{version}/{id}.png"),
                    capa: None,
                    hash: format!("sha256:{}", version.to_string().repeat(64)),
                })
                .collect(),
            piezas: piezas
                .iter()
                .map(|(id, padre, _)| PiezaVolumen {
                    padre: padre.map(str::to_string),
                    ..PiezaVolumen::nueva(id, id)
                })
                .collect(),
            imagenes: piezas.iter().map(|p| p.2.clone()).collect(),
        }
    }

    fn proyecto() -> Proyecto {
        let d = dibujo(
            '1',
            &[
                ("cuerpo", None, rect(20, 40, 80, 95)),
                ("cuello", Some("cuerpo"), rect(40, 30, 60, 50)),
                ("cabeza", Some("cuello"), rect(25, 5, 75, 35)),
                ("cola", Some("cuerpo"), rect(70, 80, 99, 90)),
            ],
        );
        let giro = |pieza: &str| Pista {
            parametro: Parametro::Rotacion,
            pieza: Some(pieza.into()),
            hueso: None,
            musculo: None,
            keyframes: vec![Keyframe {
                t: 0.0,
                valor: 5.0.into(),
                curva: Curva::Lineal,
            }],
        };
        let pistas = vec![giro("cabeza"), giro("cuello")];
        let mut p = Proyecto::nuevo(d.assets[0].clone(), 2.0, Default::default(), None, pistas);
        p.assets = d.assets;
        let capa = &mut p.escenas[0].tomas[0].capas[0];
        capa.id = "muneco".into();
        capa.tipo = TipoCapa::Volumen;
        capa.fuente = String::new();
        let mut piezas = d.piezas;
        piezas[2].grosor = 0.7;
        piezas[2].pivote = Some([50.0, 30.0]);
        piezas[2].relieve = vec![PuntoRelieve {
            x: 30.0,
            y: 10.0,
            altura: 12.0,
            radio: None,
        }];
        capa.volumen = Some(ParametrosVolumen {
            piezas,
            ..Default::default()
        });
        p.validar().unwrap();
        p
    }

    #[test]
    fn actualizar_conserva_los_ajustes() {
        let mut p = proyecto();
        let toma = p.escenas[0].tomas[0].id.clone();
        // Otra versión: la cabeza es más chica, el cuello se fue, la cola va arriba y hay gorro.
        let nuevo = dibujo(
            '2',
            &[
                ("cuerpo", None, rect(20, 40, 80, 95)),
                ("cabeza", Some("cuerpo"), rect(40, 10, 75, 45)),
                ("cola", Some("cuerpo"), rect(70, 80, 99, 90)),
                ("gorro", Some("cabeza"), rect(40, 2, 70, 14)),
            ],
        );
        let cambios = actualizar(&mut p, &toma, "muneco", nuevo).unwrap();
        assert_eq!(
            cambios,
            Cambios {
                nuevas: vec!["gorro".into()],
                quitadas: vec!["cuello".into()],
                con_puntos_movidos: vec!["cabeza".into()],
            }
        );
        let capa = &p.escenas[0].tomas[0].capas[0];
        let piezas = &capa.volumen.as_ref().unwrap().piezas;
        let ids: Vec<_> = piezas.iter().map(|q| (q.id.as_str(), q.padre.as_deref())).collect();
        assert_eq!(
            ids,
            [
                ("cuerpo", None),
                ("cabeza", Some("cuerpo")), // colgaba del cuello, que colgaba del cuerpo
                ("cola", Some("cuerpo")),
                ("gorro", Some("cabeza")),
            ]
        );
        assert_eq!((piezas[1].grosor, piezas[1].pivote), (0.7, Some([50.0, 30.0])));
        let punto = &piezas[1].relieve[0];
        assert!((40.0..48.0).contains(&punto.x) && (10.0..18.0).contains(&punto.y) && punto.altura == 12.0);
        // Se va la pista del cuello y los assets viejos; los ids de los demás no cambian.
        assert_eq!(capa.pistas.len(), 1);
        let assets: Vec<_> = p.assets.iter().map(|a| (a.id.as_str(), &a.ruta[..1])).collect();
        assert_eq!(
            assets,
            [("cuerpo", "2"), ("cabeza", "2"), ("cola", "2"), ("gorro", "2")]
        );
    }

    #[test]
    fn actualizar_suelta_el_recorte_de_un_detalle_que_se_fue() {
        let mut p = proyecto();
        let toma = p.escenas[0].tomas[0].id.clone();
        let piezas = &mut p.escenas[0].tomas[0].capas[0].volumen.as_mut().unwrap().piezas;
        for q in piezas.iter_mut().filter(|q| q.id != "cuerpo") {
            (q.padre, q.detalle, q.pivote, q.relieve) = (Some("cuerpo".into()), true, None, Vec::new());
        }
        for q in piezas.iter_mut().filter(|q| q.id == "cola" || q.id == "cabeza") {
            q.recorte = Some(if q.id == "cola" { "cuello".into() } else { "cola".into() });
        }
        p.escenas[0].tomas[0].capas[0].pistas.clear();
        p.validar().unwrap();
        let sin_cuello = dibujo(
            '2',
            &[
                ("cuerpo", None, rect(20, 40, 80, 95)),
                ("cabeza", Some("cuerpo"), rect(25, 5, 75, 35)),
                ("cola", Some("cuerpo"), rect(70, 80, 99, 90)),
            ],
        );
        actualizar(&mut p, &toma, "muneco", sin_cuello).unwrap();
        p.validar().unwrap();
        let piezas = &p.escenas[0].tomas[0].capas[0].volumen.as_ref().unwrap().piezas;
        let recorte = |id: &str| piezas.iter().find(|q| q.id == id).unwrap().recorte.clone();
        assert_eq!((recorte("cola"), recorte("cabeza")), (None, Some("cola".into())));
    }

    /// Dos capas iguales de un mismo `.ora` son dos assets: si luego cambia una, la otra
    /// se queda. Y pasar de PNG a `.ora` deja los ids de los assets como estaban.
    #[test]
    fn actualizar_desde_un_ora_con_capas_iguales() {
        let mut p = proyecto();
        let toma = p.escenas[0].tomas[0].id.clone();
        let ora = |hash_cola: char| {
            let mut d = dibujo(
                '2',
                &[
                    ("cuerpo", None, rect(20, 40, 80, 95)),
                    ("cabeza", Some("cuerpo"), rect(25, 5, 75, 35)),
                    ("cola", Some("cuerpo"), rect(25, 5, 75, 35)),
                ],
            );
            for a in &mut d.assets {
                a.ruta = "gato.ora".into();
                a.capa = Some(a.id.clone());
            }
            d.assets[2].hash = format!("sha256:{}", hash_cola.to_string().repeat(64));
            d
        };
        for hash_cola in ['2', '3'] {
            let nuevo = ora(hash_cola);
            let esperados = nuevo.assets.clone();
            actualizar(&mut p, &toma, "muneco", nuevo).unwrap();
            assert_eq!(p.assets, esperados);
        }
        let piezas = &p.escenas[0].tomas[0].capas[0].volumen.as_ref().unwrap().piezas;
        assert!(piezas.iter().all(|q| q.fuente == q.id));
    }

    #[test]
    fn actualizar_no_toca_lo_de_otra_capa() {
        let mut p = proyecto();
        let toma = p.escenas[0].tomas[0].id.clone();
        let mut otra = p.escenas[0].tomas[0].capas[0].clone();
        otra.id = "gemelo".into();
        p.escenas[0].tomas[0].capas.push(otra.clone());
        let nuevo = dibujo('2', &[("cuerpo", None, rect(20, 40, 80, 95))]);
        actualizar(&mut p, &toma, "muneco", nuevo).unwrap();
        assert_eq!(p.escenas[0].tomas[0].capas[1], otra);
        assert_eq!(p.assets.len(), 5);
        assert_eq!(
            p.escenas[0].tomas[0].capas[0].volumen.as_ref().unwrap().piezas[0].fuente,
            "cuerpo-2"
        );
        let antes = p.clone();
        let nuevo = dibujo('3', &[("cuerpo", None, rect(20, 40, 80, 95))]);
        assert!(actualizar(&mut p, &toma, "nadie", nuevo).is_err());
        assert_eq!(p, antes);
    }
}
