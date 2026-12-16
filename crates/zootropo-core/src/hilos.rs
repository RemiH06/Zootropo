//! Reparto de un cuadro en franjas de renglones. El resultado no depende de cuántos
//! hilos haya: cada franja escribe solo lo suyo y lee solo lo que ya está terminado. En
//! el navegador todo corre en un hilo.

use std::num::NonZero;
use std::sync::{Mutex, OnceLock};

fn hilos() -> usize {
    static HILOS: OnceLock<usize> = OnceLock::new();
    *HILOS.get_or_init(|| {
        if cfg!(target_family = "wasm") {
            1
        } else {
            // Más de 8 casi no ayuda, y la máquina también se usa en persona.
            std::thread::available_parallelism().map_or(1, NonZero::get).min(8)
        }
    })
}

/// Renglones por franja para `total` renglones: varias por hilo, porque unas traen más
/// trabajo que otras.
pub fn franja(total: usize) -> usize {
    let n = hilos();
    total.div_ceil(if n == 1 { 1 } else { n * 4 }).max(1)
}

/// Corre `f` con cada tarea, en cualquier orden.
pub fn repartir<T: Send>(tareas: Vec<T>, f: impl Fn(T) + Sync) {
    let n = hilos().min(tareas.len());
    if n <= 1 {
        tareas.into_iter().for_each(f);
        return;
    }
    let cola = Mutex::new(tareas.into_iter());
    std::thread::scope(|s| {
        for _ in 0..n {
            s.spawn(|| {
                loop {
                    let tarea = cola.lock().unwrap().next();
                    match tarea {
                        Some(t) => f(t),
                        None => break,
                    }
                }
            });
        }
    });
}
