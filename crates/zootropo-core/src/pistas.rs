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

/// Cómo se llega del keyframe actual al siguiente (RF-10).
///
/// Los ease son las curvas de CSS con el mismo nombre; `bezier` es la cúbica
/// editable, con los dos puntos de control como en `cubic-bezier(x1, y1, x2, y2)`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Curva {
    Lineal,
    /// Mantiene el valor hasta el siguiente keyframe.
    Escalon,
    /// Arranca lento y llega rápido.
    #[serde(rename = "ease-in")]
    EaseIn,
    /// Arranca rápido y llega lento.
    #[serde(rename = "ease-out")]
    EaseOut,
    /// Lento en los dos extremos.
    #[serde(rename = "ease-in-out")]
    EaseInOut,
    /// [x1, y1, x2, y2], con x1 y x2 en [0, 1]. Las y pueden salirse de [0, 1]
    /// para rebasar el valor y regresar; el render acota cada parámetro.
    Bezier([f64; 4]),
}

impl Curva {
    /// Puntos de control de la cúbica equivalente; `None` en lineal y escalón.
    pub fn control(self) -> Option<[f64; 4]> {
        match self {
            Curva::Lineal | Curva::Escalon => None,
            Curva::EaseIn => Some([0.42, 0.0, 1.0, 1.0]),
            Curva::EaseOut => Some([0.0, 0.0, 0.58, 1.0]),
            Curva::EaseInOut => Some([0.42, 0.0, 0.58, 1.0]),
            Curva::Bezier(p) => Some(p),
        }
    }
}

/// y de la cúbica que va de (0, 0) a (1, 1) en la x = `u`, con `u` en [0, 1].
///
/// Busca el parámetro s de la curva por bisección: con x1 y x2 en [0, 1] x(s) crece,
/// y 60 pasos dan precisión de f64 solo con sumas y productos (mismo resultado en WASM).
fn bezier([x1, y1, x2, y2]: [f64; 4], u: f64) -> f64 {
    // 3(1 − s)²s·p1 + 3(1 − s)s²·p2 + s³
    let b = |s: f64, p1: f64, p2: f64| s * (3.0 * (1.0 - s) * ((1.0 - s) * p1 + s * p2) + s * s);
    let (mut bajo, mut alto) = (0.0, 1.0);
    for _ in 0..60 {
        let medio = 0.5 * (bajo + alto);
        if b(medio, x1, x2) < u {
            bajo = medio;
        } else {
            alto = medio;
        }
    }
    b(0.5 * (bajo + alto), y1, y2)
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
        for k in &self.keyframes {
            let Curva::Bezier(p) = k.curva else { continue };
            if !p.iter().all(|v| v.is_finite()) || !(0.0..=1.0).contains(&p[0]) || !(0.0..=1.0).contains(&p[2]) {
                return Err(error!(
                    "curva bezier inválida en {:?} (t = {}): x1 y x2 van de 0 a 1 y todo debe ser finito; vino {:?}",
                    self.parametro, k.t, p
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
            curva => {
                let p = curva.control().expect("todas las curvas salvo lineal y escalón tienen control");
                a.valor + (b.valor - a.valor) * bezier(p, (t - a.t) / (b.t - a.t))
            }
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

    /// RF-10: cada curva en 5 puntos contra valores calculados aparte (raíces de la
    /// cúbica con numpy), con error < 1e-6.
    #[test]
    fn curvas_en_cinco_puntos() {
        let casos: [(Curva, [(f64, f64); 5]); 5] = [
            (
                Curva::EaseIn,
                [
                    (0.1, 0.017026609651562948),
                    (0.25, 0.09346465071882486),
                    (0.5, 0.31535681257253945),
                    (0.75, 0.6218618691748905),
                    (0.9, 0.839427845762467),
                ],
            ),
            (
                Curva::EaseOut,
                [
                    (0.1, 0.16057215423753363),
                    (0.25, 0.3781381308251095),
                    (0.5, 0.6846431874274607),
                    (0.75, 0.9065353492811752),
                    (0.9, 0.982973390348437),
                ],
            ),
            (
                Curva::EaseInOut,
                [
                    (0.1, 0.019722453548311206),
                    (0.25, 0.12916193104731982),
                    (0.5, 0.5),
                    (0.75, 0.8708380689526802),
                    (0.9, 0.9802775464516889),
                ],
            ),
            // `ease` de CSS: a la mitad da 0.8024, el valor conocido.
            (
                Curva::Bezier([0.25, 0.1, 0.25, 1.0]),
                [
                    (0.1, 0.09479630571604325),
                    (0.25, 0.4085105913553962),
                    (0.5, 0.8024033875848566),
                    (0.75, 0.9604589783489741),
                    (0.9, 0.9943164774845562),
                ],
            ),
            // Rebasa por abajo y por arriba.
            (
                Curva::Bezier([0.3, -0.4, 0.7, 1.4]),
                [
                    (0.1, -0.05819265859652671),
                    (0.25, 0.05581828328230304),
                    (0.5, 0.5),
                    (0.75, 0.9441817167176968),
                    (0.9, 1.0581926585965262),
                ],
            ),
        ];
        for (curva, puntos) in casos {
            let p = curva.control().unwrap();
            for (u, esperado) in puntos {
                let y = bezier(p, u);
                assert!((y - esperado).abs() < 1e-6, "{curva:?} en {u}: {y}, se esperaba {esperado}");
            }
            assert!(bezier(p, 0.0).abs() < 1e-12 && (bezier(p, 1.0) - 1.0).abs() < 1e-12);
        }
    }

    /// La curva va en el keyframe de salida y escala al tramo entre los dos valores.
    #[test]
    fn la_curva_se_aplica_entre_valores() {
        let mut p = pista(Curva::EaseInOut);
        p.keyframes[1].curva = Curva::Lineal;
        // Tramo 1 s → 3 s, de 0 a 1, con ease-in-out: a la mitad vale 0.5 y a 1/4 menos.
        assert!((p.valor(2.0) - 0.5).abs() < 1e-12);
        assert!((p.valor(1.5) - 0.12916193104731982).abs() < 1e-6);
        // Tramo 3 s → 4 s, lineal de 1 a 0.5.
        assert!((p.valor(3.5) - 0.75).abs() < 1e-12);
        // La recta escrita como Bézier coincide con lineal.
        let mut recta = pista(Curva::Bezier([1.0 / 3.0, 1.0 / 3.0, 2.0 / 3.0, 2.0 / 3.0]));
        recta.keyframes[0].valor = 2.0;
        let mut lineal = recta.clone();
        lineal.keyframes.iter_mut().for_each(|k| k.curva = Curva::Lineal);
        for t in [1.2, 2.0, 2.7, 3.3] {
            assert!((recta.valor(t) - lineal.valor(t)).abs() < 1e-12, "t = {t}");
        }
    }

    #[test]
    fn valida_bezier() {
        for mala in [[1.5, 0.0, 0.5, 1.0], [0.2, 0.0, -0.1, 1.0], [0.2, f64::NAN, 0.5, 1.0]] {
            let e = pista(Curva::Bezier(mala)).validar().unwrap_err();
            assert!(e.0.contains("bezier"), "{e}");
        }
        assert!(pista(Curva::Bezier([0.0, -2.0, 1.0, 3.0])).validar().is_ok());
    }

    #[test]
    fn curvas_en_json() {
        let texto = |c: Curva| serde_json::to_string(&c).unwrap();
        assert_eq!(texto(Curva::EaseInOut), r#""ease-in-out""#);
        assert_eq!(texto(Curva::Bezier([0.25, 0.1, 0.25, 1.0])), r#"{"bezier":[0.25,0.1,0.25,1.0]}"#);
        let leida: Curva = serde_json::from_str(r#"{"bezier":[0.25,0.1,0.25,1.0]}"#).unwrap();
        assert_eq!(leida, Curva::Bezier([0.25, 0.1, 0.25, 1.0]));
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
