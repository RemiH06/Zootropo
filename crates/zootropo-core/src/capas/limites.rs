//! Hasta dónde gira cada articulación de un muñeco: las `limites` de una pieza y los de
//! los huesos de su malla. Una pista que pide más se dibuja en el límite, y se avisa.

use super::Contexto;
use super::volumen::PiezaVolumen;
use crate::pistas::{Parametro, Pista};
use crate::volumen::limite_valido;
use crate::{Result, error};
use serde::{Deserialize, Serialize};

/// Grados, de menor a mayor, que deja girar una pieza sobre su pivote desde como está
/// dibujada. Sin un rango, ese giro es libre.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limites {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub giro: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inclinacion: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotacion: Option<[f64; 2]>,
}

impl Limites {
    pub(super) fn validar(&self) -> Result<()> {
        let todos = [self.giro, self.inclinacion, self.rotacion];
        if todos.into_iter().flatten().all(limite_valido) {
            return Ok(());
        }
        Err(error!(
            "«limites»: cada rango va de menor a mayor e incluye el 0, la pose dibujada"
        ))
    }
}

/// El rango de una pista que gira la pieza entera.
pub(super) fn de_pieza(pieza: &PiezaVolumen, parametro: Parametro) -> Option<[f64; 2]> {
    let l = pieza.limites?;
    match parametro {
        Parametro::Giro => l.giro,
        Parametro::Inclinacion => l.inclinacion,
        Parametro::Rotacion => l.rotacion,
        _ => None,
    }
}

/// El valor de la pista en `t`, sin salirse de `limite`. Se recorta lo ya interpolado:
/// una curva puede rebasar entre dos keyframes que sí caben.
pub(super) fn valor(p: &Pista, limite: Option<[f64; 2]>, t: f64) -> f64 {
    let v = p.valor(t);
    limite.map_or(v, |[a, b]| v.clamp(a, b))
}

/// Qué decir de una pista que en algún cuadro de la toma pasa de `limite`.
pub(super) fn aviso(p: &Pista, limite: [f64; 2], c: &Contexto) -> Option<String> {
    let fps = c.fps as f64;
    let cuadros = (c.toma.duracion * fps).round() as u64;
    let exceso = |v: f64| (limite[0] - v).max(v - limite[1]);
    let fuera: Vec<(f64, f64)> = (0..cuadros)
        .map(|i| i as f64 / fps)
        .map(|t| (t, p.valor(t)))
        .filter(|(_, v)| exceso(*v) > 0.0)
        .collect();
    let (t, v) = fuera
        .iter()
        .copied()
        .reduce(|a, b| if exceso(b.1) > exceso(a.1) { b } else { a })?;
    let hueso = match (&p.hueso, &p.musculo) {
        (Some(h), _) => format!(", hueso «{h}»"),
        (_, Some(m)) => format!(", músculo «{m}»"),
        _ => String::new(),
    };
    let grados = if p.parametro == Parametro::Activacion { "" } else { "°" };
    Some(format!(
        "toma {}: pieza «{}»{hueso}: {} pide {v:.1}{grados} en {t:.2} s y su límite va de {} a {}; se recorta en {} de {cuadros} cuadros",
        c.toma.id,
        p.pieza.as_deref().unwrap_or_default(),
        format!("{:?}", p.parametro).to_lowercase(),
        limite[0],
        limite[1],
        fuera.len(),
    ))
}
