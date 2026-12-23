//! Dibujo de cuadros con tiny-skia, en CPU.
//!
//! Es el único código que pinta: el CLI lo usa para el render final y el editor lo
//! usará compilado a WASM para la vista previa, así que solo cambia la resolución
//! (RNF-03). Cada cuadro depende solo de su número, no de los anteriores: se puede
//! renderizar en cualquier orden o repartir en lotes, y la memoria no crece con la
//! duración (RNF-10).

use crate::capas::{self, Contexto, Cuadro, Preparada};
use crate::cine::{self, ParametrosCine};
use crate::color::Rgba;
use crate::proyecto::{Proyecto, validar_resolucion};
use crate::{Result, error};
use std::collections::BTreeMap;
use tiny_skia::Pixmap;

/// Alto de referencia: los grosores del proyecto están en pixeles a esta altura.
const ALTO_REFERENCIA: f64 = 1080.0;

/// Resolución y cuadros por segundo del render, que pueden diferir del proyecto
/// (vista previa a menor tamaño, prueba rápida).
#[derive(Debug, Clone, Copy)]
pub struct Ajustes {
    pub resolucion: [u32; 2],
    pub fps: u32,
}

pub struct Renderizador {
    ajustes: Ajustes,
    cuadros: u64,
    fondo: Rgba,
    transparente: bool,
    capas: Vec<Box<dyn Preparada>>,
    pixmap: Pixmap,
    cine: Option<ParametrosCine>,
}

impl Renderizador {
    /// Prepara una toma: saca las figuras de los assets (bytes ya leídos y
    /// verificados), vectorizando si hace falta, y calcula su DFT una sola vez.
    pub fn preparar(
        proyecto: &Proyecto,
        toma_id: &str,
        assets: &BTreeMap<String, Vec<u8>>,
        ajustes: Ajustes,
    ) -> Result<Self> {
        validar_ajustes(ajustes)?;
        let toma = proyecto.toma(toma_id)?;
        let contexto = Contexto {
            toma,
            semilla: proyecto.semilla,
            resolucion: ajustes.resolucion,
            fps: ajustes.fps,
        };
        let capas = toma
            .capas
            .iter()
            .map(|capa| capas::preparar(capa, &contexto, assets))
            .collect::<Result<_>>()?;
        let [ancho, alto] = ajustes.resolucion;
        Ok(Renderizador {
            ajustes,
            cuadros: (toma.duracion * ajustes.fps as f64).round() as u64,
            fondo: Rgba::desde_hex(&proyecto.fondo)?,
            transparente: false,
            capas,
            pixmap: Pixmap::new(ancho, alto).expect("resolución validada"),
            cine: toma.cine.clone(),
        })
    }

    /// Actualiza la toma sin volver a vectorizar ni calcular la DFT, si su geometría no
    /// cambió: así la vista previa del editor responde al mover un keyframe o un valor.
    ///
    /// Devuelve `false` y no toca nada si cambió algo que pide preparar de nuevo (las
    /// capas, su tipo, sus assets, las muestras o la vectorización); entonces hay que
    /// llamar a `preparar`. En una capa `volumen` con las mismas imágenes, rearma el
    /// muñeco con las mallas que ya tiene. Con `true`, los cuadros son los mismos que daría `preparar`.
    pub fn retocar(&mut self, proyecto: &Proyecto, toma_id: &str, ajustes: Ajustes) -> Result<bool> {
        validar_ajustes(ajustes)?;
        // Validado, ningún color falla a la mitad y el renderizador no queda a medias.
        proyecto.validar()?;
        let toma = proyecto.toma(toma_id)?;
        if toma.capas.len() != self.capas.len() {
            return Ok(false);
        }
        // Todas se revisan antes de tocar la primera: si una falla (un punto de altura fuera
        // de su pieza), el renderizador sigue como estaba.
        for (capa, preparada) in toma.capas.iter().zip(&mut self.capas) {
            if !preparada.revisar(capa)? {
                return Ok(false);
            }
        }
        let fondo = Rgba::desde_hex(&proyecto.fondo)?;
        let contexto = Contexto {
            toma,
            semilla: proyecto.semilla,
            resolucion: ajustes.resolucion,
            fps: ajustes.fps,
        };
        for (capa, preparada) in toma.capas.iter().zip(&mut self.capas) {
            preparada.retocar(capa, &contexto)?;
        }
        if ajustes.resolucion != self.ajustes.resolucion {
            let [ancho, alto] = ajustes.resolucion;
            self.pixmap = Pixmap::new(ancho, alto).expect("resolución validada");
        }
        self.ajustes = ajustes;
        self.cuadros = (toma.duracion * ajustes.fps as f64).round() as u64;
        self.fondo = fondo;
        self.cine = toma.cine.clone();
        Ok(true)
    }

    /// Las pistas que pasan del límite de su articulación: se dibujan recortadas a él.
    pub fn avisos(&self) -> impl Iterator<Item = &str> {
        self.capas.iter().flat_map(|c| c.avisos()).map(String::as_str)
    }

    pub fn cuadros(&self) -> u64 {
        self.cuadros
    }

    pub fn ajustes(&self) -> Ajustes {
        self.ajustes
    }

    /// Sin el fondo del proyecto: lo que no es figura queda transparente, para componer
    /// el render sobre otra cosa (video con alfa o PNG). Las figuras dibujan igual.
    pub fn transparente(&mut self, si: bool) {
        self.transparente = si;
    }

    /// Dibuja el cuadro `i` (desde 0). Los pixeles quedan en RGBA de 8 bits
    /// premultiplicado; con el fondo opaco del proyecto coincide con el directo y se
    /// puede mandar tal cual a ffmpeg. Con `transparente`, hay que pasarlo a directo.
    pub fn dibujar(&mut self, i: u64) -> &Pixmap {
        let t = i as f64 / self.ajustes.fps as f64;
        let unidad = self.ajustes.resolucion[1] as f64 / ALTO_REFERENCIA;
        if self.transparente {
            self.pixmap.fill(tiny_skia::Color::TRANSPARENT);
        } else {
            self.pixmap.fill(self.fondo.a_skia());
        }

        let cuadro = Cuadro {
            t,
            resolucion: self.ajustes.resolucion,
            unidad,
            figura: None,
        };
        // Lo que otra capa necesita va antes que nada: la silueta que da sombra.
        for capa in &mut self.capas {
            capa.adelantar(&cuadro);
        }
        for n in 0..self.capas.len() {
            if let Some(i) = self.capas[n].figura() {
                let [capa, otra] = self.capas.get_disjoint_mut([n, i]).expect("una capa y otra");
                let cuadro = Cuadro {
                    figura: otra.silueta(),
                    ..cuadro
                };
                capa.dibujar(&cuadro, &mut self.pixmap);
            } else {
                self.capas[n].dibujar(&cuadro, &mut self.pixmap);
            }
        }
        if let Some(c) = self.cine.as_ref().filter(|_| !self.transparente) {
            let tam = self.ajustes.resolucion.map(|v| v as usize);
            cine::aplicar(c, i, tam, self.pixmap.data_mut());
        }
        &self.pixmap
    }
}

fn validar_ajustes(ajustes: Ajustes) -> Result<()> {
    validar_resolucion(ajustes.resolucion)?;
    if !(1..=240).contains(&ajustes.fps) {
        return Err(error!("fps = {} fuera de 1 a 240", ajustes.fps));
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::pistas::{Curva, Keyframe, Parametro, Pista};
    use crate::proyecto::Asset;

    fn proyecto() -> (Proyecto, BTreeMap<String, Vec<u8>>) {
        let svg = include_bytes!("../../../muestras/trebol.svg").to_vec();
        let asset = Asset {
            id: "trebol".into(),
            ruta: "trebol.svg".into(),
            capa: None,
            hash: crate::sha256(&svg),
        };
        let pistas = vec![Pista {
            parametro: Parametro::Avance,
            pieza: None,
            hueso: None,
            musculo: None,
            keyframes: vec![
                Keyframe {
                    t: 0.0,
                    valor: 0.0.into(),
                    curva: Curva::Lineal,
                },
                Keyframe {
                    t: 1.0,
                    valor: 1.0.into(),
                    curva: Curva::Lineal,
                },
            ],
        }];
        let mut p = Proyecto::nuevo(asset, 1.0, Default::default(), None, pistas);
        let parametros = &mut p.escenas[0].tomas[0].capas[0].parametros;
        (parametros.muestras, parametros.terminos) = (256, 256);
        (p, BTreeMap::from([("trebol".to_string(), svg)]))
    }

    fn hashes(ajustes: Ajustes) -> Vec<String> {
        let (p, assets) = proyecto();
        let mut r = Renderizador::preparar(&p, "toma-1", &assets, ajustes).unwrap();
        (0..r.cuadros()).map(|i| crate::sha256(r.dibujar(i).data())).collect()
    }

    /// RNF-01: dos renders del mismo proyecto dan cuadros idénticos.
    #[test]
    fn dos_renders_dan_los_mismos_cuadros() {
        let ajustes = Ajustes {
            resolucion: [320, 180],
            fps: 12,
        };
        let a = hashes(ajustes);
        assert_eq!(a.len(), 12);
        assert_eq!(a, hashes(ajustes));
        // Y el dibujo sí avanza: no hay dos cuadros seguidos iguales.
        assert!(a.windows(2).all(|par| par[0] != par[1]));
    }

    /// El orden en que se piden los cuadros no cambia el resultado (lotes, saltos en la vista previa).
    #[test]
    fn cada_cuadro_no_depende_de_los_anteriores() {
        let ajustes = Ajustes {
            resolucion: [320, 180],
            fps: 12,
        };
        let (p, assets) = proyecto();
        let mut r = Renderizador::preparar(&p, "toma-1", &assets, ajustes).unwrap();
        let en_orden = hashes(ajustes);
        for i in [7, 2, 11, 0] {
            assert_eq!(crate::sha256(r.dibujar(i).data()), en_orden[i as usize]);
        }
    }

    #[test]
    fn rechaza_resolucion_impar_y_toma_inexistente() {
        let (p, assets) = proyecto();
        assert!(
            Renderizador::preparar(
                &p,
                "toma-1",
                &assets,
                Ajustes {
                    resolucion: [321, 180],
                    fps: 12
                }
            )
            .is_err()
        );
        assert!(
            Renderizador::preparar(
                &p,
                "otra",
                &assets,
                Ajustes {
                    resolucion: [320, 180],
                    fps: 12
                }
            )
            .is_err()
        );
    }

    const AJUSTES: Ajustes = Ajustes {
        resolucion: [320, 320],
        fps: 4,
    };

    /// `retocar` da los mismos cuadros que preparar de nuevo, y se niega si cambió la geometría.
    #[test]
    fn retocar_igual_que_preparar() {
        let (p, assets) = proyecto();
        let mut r = Renderizador::preparar(&p, "toma-1", &assets, AJUSTES).unwrap();
        r.dibujar(1);

        let mut q = p.clone();
        let capa = &mut q.escenas[0].tomas[0].capas[0];
        capa.parametros.color = "#ff8800".into();
        capa.parametros.rotacion = 30.0;
        capa.parametros.relleno = 0.5;
        capa.pistas[0].keyframes[1].t = 0.5;
        q.escenas[0].tomas[0].duracion = 2.0;
        q.fondo = "#203040".into();
        let otros = Ajustes {
            resolucion: [160, 90],
            fps: 6,
        };
        assert!(r.retocar(&q, "toma-1", otros).unwrap());
        let mut nuevo = Renderizador::preparar(&q, "toma-1", &assets, otros).unwrap();
        assert_eq!(r.cuadros(), 12);
        for i in [0, 2, 5, 11] {
            assert_eq!(r.dibujar(i).data(), nuevo.dibujar(i).data(), "cuadro {i}");
        }

        let mut geometria = q.clone();
        geometria.escenas[0].tomas[0].capas[0].parametros.muestras = 128;
        geometria.escenas[0].tomas[0].capas[0].parametros.terminos = 128;
        assert!(!r.retocar(&geometria, "toma-1", otros).unwrap());
        // No tocó nada: sigue dibujando lo de `q`.
        assert_eq!(r.dibujar(5).data(), nuevo.dibujar(5).data());

        let mut invalido = q.clone();
        invalido.escenas[0].tomas[0].capas[0].parametros.color = "naranja".into();
        assert!(r.retocar(&invalido, "toma-1", otros).is_err());
    }
}
