//! El ruido que comparten las capas por fórmula, la cámara y el acabado pintado. Su
//! aritmética no se toca: cambiarla mueve todos los cuadros.

/// Ruido de valor en [-1, 1], pegado a la superficie por sus coordenadas de textura.
pub fn ruido(u: f64, v: f64, semilla: u32) -> f64 {
    let (iu, iv) = (u.floor(), v.floor());
    let suave = |t: f64| t * t * (3.0 - 2.0 * t);
    let (fu, fv) = (suave(u - iu), suave(v - iv));
    let nodo = |a: i32, b: i32| {
        let mut h = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77) ^ semilla;
        h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
        h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
        (h ^ (h >> 15)) as f64 / u32::MAX as f64 * 2.0 - 1.0
    };
    let (a, b) = (iu as i32, iv as i32);
    let arriba = nodo(a, b) * (1.0 - fu) + nodo(a + 1, b) * fu;
    let abajo = nodo(a, b + 1) * (1.0 - fu) + nodo(a + 1, b + 1) * fu;
    arriba * (1.0 - fv) + abajo * fv
}
