//! Núcleo de Zootropo para la vista previa del editor, compilado a
//! `wasm32-unknown-unknown`.
//!
//! Exporta unas cuantas funciones C en vez de usar wasm-bindgen: el editor las envuelve
//! en TypeScript (`editor/src/nucleo.ts`) y así no hace falta otra herramienta para
//! compilar. Dibuja con el mismo `Renderizador` que el CLI, así que la vista previa y el
//! render final solo difieren en la resolución (RNF-03).
//!
//! Memoria: el editor pide un búfer con `zoo_reservar`, escribe en él y se lo pasa a una
//! función que lo consume (lo libera al terminar). Los cuadros y el último error viven
//! dentro del módulo; el editor los lee sin copiarlos y no debe guardarlos, porque la
//! memoria de WASM puede crecer y moverlos.

// En nativo (pruebas) el cdylib hace que MSVC avise que creó un .lib; no es un error.
#![allow(linker_messages)]

use std::cell::RefCell;
use std::collections::BTreeMap;
use zootropo_core::Result;
use zootropo_core::proyecto::Proyecto;
use zootropo_core::render::{Ajustes, Renderizador};

/// Estado de la vista previa: los assets que mandó el editor y la toma preparada.
#[derive(Default)]
pub struct Vista {
    assets: BTreeMap<String, Vec<u8>>,
    toma: String,
    render: Option<Renderizador>,
    error: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Carga {
    /// Misma geometría: solo se actualizaron parámetros, pistas, duración o resolución.
    Retocada,
    /// Se vectorizó y se calculó la DFT otra vez.
    Preparada,
}

impl Vista {
    /// Guarda (o reemplaza) los bytes de un asset. La siguiente carga prepara de nuevo.
    pub fn asset(&mut self, id: &str, datos: Vec<u8>) {
        self.assets.insert(id.to_string(), datos);
        self.render = None;
    }

    /// Abre el proyecto (validándolo) y deja lista la toma para dibujar. Si es la misma
    /// toma y su geometría no cambió, la retoca en vez de prepararla.
    pub fn cargar(&mut self, json: &str, toma: &str, ajustes: Ajustes) -> Result<Carga> {
        let proyecto = Proyecto::desde_json(json)?;
        if self.toma == toma {
            if let Some(render) = &mut self.render {
                if render.retocar(&proyecto, toma, ajustes)? {
                    return Ok(Carga::Retocada);
                }
            }
        }
        // Si preparar falla no queda una toma vieja que parezca la nueva.
        self.render = None;
        self.render = Some(Renderizador::preparar(&proyecto, toma, &self.assets, ajustes)?);
        self.toma = toma.to_string();
        Ok(Carga::Preparada)
    }

    pub fn cuadros(&self) -> u64 {
        self.render.as_ref().map_or(0, Renderizador::cuadros)
    }

    /// RGBA de 8 bits del cuadro `i`, de ancho × alto × 4 bytes; `None` sin toma cargada.
    pub fn dibujar(&mut self, i: u64) -> Option<&[u8]> {
        self.render.as_mut().map(|r| r.dibujar(i).data())
    }
}

thread_local! {
    static VISTA: RefCell<Vista> = RefCell::default();
}

/// Bytes de un búfer de `zoo_reservar`, ya escrito por el editor; lo consume.
///
/// # Safety
/// `ptr` y `largo` deben venir de una sola llamada a `zoo_reservar(largo)`.
unsafe fn tomar(ptr: *mut u8, largo: usize) -> Vec<u8> {
    unsafe { Vec::from_raw_parts(ptr, largo, largo) }
}

fn con_error<T>(r: Result<T>, si_error: T) -> T {
    r.unwrap_or_else(|e| {
        VISTA.with_borrow_mut(|v| v.error = e.0);
        si_error
    })
}

fn texto(bytes: Vec<u8>) -> Result<String> {
    String::from_utf8(bytes).map_err(|_| zootropo_core::Error("texto que no es UTF-8".into()))
}

/// Reserva `largo` bytes para que el editor escriba un texto o un asset.
#[unsafe(no_mangle)]
pub extern "C" fn zoo_reservar(largo: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(largo);
    let ptr = v.as_mut_ptr();
    std::mem::forget(v);
    ptr
}

/// Guarda un asset. Consume los dos búferes. Devuelve 0, o -1 si el id no es UTF-8.
///
/// # Safety
/// Cada par puntero y largo debe venir de `zoo_reservar` con ese largo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zoo_asset(id: *mut u8, id_largo: usize, datos: *mut u8, datos_largo: usize) -> i32 {
    let (id, datos) = unsafe { (tomar(id, id_largo), tomar(datos, datos_largo)) };
    con_error(
        texto(id).map(|id| {
            VISTA.with_borrow_mut(|v| v.asset(&id, datos));
            0
        }),
        -1,
    )
}

/// Carga el proyecto (JSON) y prepara o retoca la toma. Consume los dos búferes.
/// Devuelve 0 si retocó, 1 si preparó y -1 si hubo error (ver `zoo_error`).
///
/// # Safety
/// Cada par puntero y largo debe venir de `zoo_reservar` con ese largo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zoo_cargar(
    json: *mut u8,
    json_largo: usize,
    toma: *mut u8,
    toma_largo: usize,
    ancho: u32,
    alto: u32,
    fps: u32,
) -> i32 {
    let (json, toma) = unsafe { (tomar(json, json_largo), tomar(toma, toma_largo)) };
    let carga = texto(json).and_then(|json| {
        let toma = texto(toma)?;
        let ajustes = Ajustes {
            resolucion: [ancho, alto],
            fps,
        };
        VISTA.with_borrow_mut(|v| v.cargar(&json, &toma, ajustes))
    });
    con_error(
        carga.map(|c| match c {
            Carga::Retocada => 0,
            Carga::Preparada => 1,
        }),
        -1,
    )
}

/// Valida un proyecto sin cargarlo (el editor revisa cada cambio antes de aplicarlo).
/// Consume el búfer. Devuelve 0 si es válido y -1 si no (ver `zoo_error`).
///
/// # Safety
/// `json` y `json_largo` deben venir de `zoo_reservar` con ese largo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zoo_validar(json: *mut u8, json_largo: usize) -> i32 {
    let json = unsafe { tomar(json, json_largo) };
    con_error(texto(json).and_then(|j| Proyecto::desde_json(&j)).map(|_| 0), -1)
}

/// Número de cuadros de la toma cargada (0 si no hay).
#[unsafe(no_mangle)]
pub extern "C" fn zoo_cuadros() -> u32 {
    VISTA.with_borrow(|v| u32::try_from(v.cuadros()).unwrap_or(u32::MAX))
}

/// Dibuja el cuadro `i` y devuelve dónde quedaron sus pixeles (nulo sin toma). Son
/// válidos hasta la siguiente llamada al módulo.
#[unsafe(no_mangle)]
pub extern "C" fn zoo_dibujar(i: u32) -> *const u8 {
    VISTA.with_borrow_mut(|v| v.dibujar(i as u64).map_or(std::ptr::null(), <[u8]>::as_ptr))
}

/// Mensaje del último error, en UTF-8; su largo lo da `zoo_error_largo`.
#[unsafe(no_mangle)]
pub extern "C" fn zoo_error() -> *const u8 {
    VISTA.with_borrow(|v| v.error.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn zoo_error_largo() -> usize {
    VISTA.with_borrow(|v| v.error.len())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::path::Path;

    const FIJO: &str = include_str!("../../zootropo-core/tests/fixtures/v4.zoo.json");
    const AJUSTES: Ajustes = Ajustes {
        resolucion: [160, 90],
        fps: 4,
    };

    fn vista() -> (Vista, Proyecto, BTreeMap<String, Vec<u8>>) {
        let p = Proyecto::desde_json(FIJO).unwrap();
        let carpeta = Path::new(env!("CARGO_MANIFEST_DIR")).join("../zootropo-core/tests/fixtures");
        let assets = p.leer_assets(&carpeta).unwrap();
        let mut v = Vista::default();
        for (id, datos) in &assets {
            v.asset(id, datos.clone());
        }
        (v, p, assets)
    }

    /// La vista da los mismos cuadros que el renderizador del CLI, y al mover un
    /// keyframe retoca en vez de preparar.
    #[test]
    fn misma_imagen_que_el_render_y_retoca() {
        let (mut v, p, assets) = vista();
        assert_eq!(v.cargar(FIJO, "corazon-curvas", AJUSTES).unwrap(), Carga::Preparada);
        let mut r = Renderizador::preparar(&p, "corazon-curvas", &assets, AJUSTES).unwrap();
        assert_eq!(v.cuadros(), r.cuadros());
        assert_eq!(v.dibujar(5).unwrap(), r.dibujar(5).data());

        let mut q = p.clone();
        q.escenas[4].tomas[0].capas[0].pistas[0].keyframes[1].t = 2.0;
        assert_eq!(
            v.cargar(&q.a_json(), "corazon-curvas", AJUSTES).unwrap(),
            Carga::Retocada
        );
        let mut r = Renderizador::preparar(&q, "corazon-curvas", &assets, AJUSTES).unwrap();
        assert_eq!(v.dibujar(5).unwrap(), r.dibujar(5).data());

        assert_eq!(v.cargar(FIJO, "corazon-dibujo", AJUSTES).unwrap(), Carga::Preparada);
    }

    #[test]
    fn errores_sin_toma_vieja() {
        let (mut v, ..) = vista();
        v.cargar(FIJO, "corazon-curvas", AJUSTES).unwrap();
        assert!(v.cargar(FIJO, "no-existe", AJUSTES).is_err());
        assert!(v.cargar("{", "corazon-curvas", AJUSTES).is_err());
        // Un asset que falta: la toma vieja ya no se dibuja.
        let mut v = Vista::default();
        assert!(
            v.cargar(FIJO, "corazon-curvas", AJUSTES)
                .unwrap_err()
                .0
                .contains("falta")
        );
        assert!(v.dibujar(0).is_none());
    }
}
