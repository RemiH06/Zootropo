//! Pistas de animación: keyframes sobre un parámetro de una capa.

use crate::{Result, error};
use serde::{Deserialize, Serialize};

/// Parámetros animables. Posición, rotación y color llegan con el
/// editor (RF-09); agregar una variante no rompe proyectos viejos (RNF-08).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Parametro {
    /// K: número de epiciclos (se redondea al entero más cercano).
    Terminos,
    /// Fracción del recorrido ya dibujada, de 0 a 1.
    Avance,
    /// Grosor del trazo en pixeles de referencia (1 = 1 px a 1080p).
    Grosor,
    /// Lado mayor de la figura como fracción del lado menor del cuadro.
    Escala,
    /// Opacidad del relleno de las figuras cerradas, de 0 a 1.
    Relleno,
    /// Solo en capas `morph`: qué forma se ve. 0 es la fuente, 1 el primer destino, y
    /// 0.5 la mitad del camino entre las dos.
    Forma,
}

/// Cómo se llega del keyframe actual al siguiente. Ease y Bézier editable llegan
/// en la iteración 4 (RF-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Curva {
    Lineal,
    /// Mantiene el valor hasta el siguiente keyframe.
    Escalon,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Keyframe {
    /// Segundos desde el inicio de la toma.
    pub t: f64,
    pub valor: f64,
    pub curva: Curva,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pista {
    pub parametro: Parametro,
    pub keyframes: Vec<Keyframe>,
}

impl Pista {
    pub fn validar(&self) -> Result<()> {
        if self.keyframes.is_empty() {
            return Err(error!("la pista de {:?} no tiene keyframes", self.parametro));
        }
        for k in &self.keyframes {
            if !k.t.is_finite() || !k.valor.is_finite() || k.t < 0.0 {
                return Err(error!(
                    "keyframe inválido en {:?}: t = {}, valor = {}",
                    self.parametro, k.t, k.valor
                ));
            }
        }
        if self.keyframes.windows(2).any(|par| par[0].t >= par[1].t) {
            return Err(error!(
                "los keyframes de {:?} deben ir en orden estricto de tiempo",
                self.parametro
            ));
        }
        Ok(())
    }

    /// Valor en el segundo `t`. Antes del primer keyframe vale el primero y después
    /// del último vale el último.
    pub fn valor(&self, t: f64) -> f64 {
        let ks = &self.keyframes;
        let siguiente = ks.partition_point(|k| k.t <= t);
        if siguiente == 0 {
            return ks[0].valor;
        }
        let a = &ks[siguiente - 1];
        let Some(b) = ks.get(siguiente) else { return a.valor };
        match a.curva {
            Curva::Escalon => a.valor,
            Curva::Lineal => a.valor + (b.valor - a.valor) * (t - a.t) / (b.t - a.t),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn pista(curva: Curva) -> Pista {
        Pista {
            parametro: Parametro::Avance,
            keyframes: vec![
                Keyframe {
                    t: 1.0,
                    valor: 0.0,
                    curva,
                },
                Keyframe {
                    t: 3.0,
                    valor: 1.0,
                    curva,
                },
                Keyframe {
                    t: 4.0,
                    valor: 0.5,
                    curva,
                },
            ],
        }
    }

    #[test]
    fn lineal_en_cinco_puntos() {
        let p = pista(Curva::Lineal);
        let casos = [(0.0, 0.0), (1.0, 0.0), (2.0, 0.5), (3.5, 0.75), (9.0, 0.5)];
        for (t, esperado) in casos {
            assert!((p.valor(t) - esperado).abs() < 1e-12, "t = {t}");
        }
    }

    #[test]
    fn escalon_en_cinco_puntos() {
        let p = pista(Curva::Escalon);
        let casos = [(0.0, 0.0), (2.9, 0.0), (3.0, 1.0), (3.99, 1.0), (4.0, 0.5)];
        for (t, esperado) in casos {
            assert_eq!(p.valor(t), esperado, "t = {t}");
        }
    }

    #[test]
    fn valida_orden_y_vacios() {
        assert!(pista(Curva::Lineal).validar().is_ok());
        let mut p = pista(Curva::Lineal);
        p.keyframes[1].t = 1.0;
        assert!(p.validar().is_err());
        p.keyframes.clear();
        assert!(p.validar().is_err());
    }
}
