//! Músculos de una malla: masas que cambian la forma con la pose (A5).
//!
//! Un músculo va de un origen a una inserción, cada uno atado a un hueso (o a la pieza).
//! Con la pose, el largo entre los dos cambia: `ρ = largo / largo en reposo`. El vientre
//! absorbe ese cambio (`vientre` es la fracción del largo que es carne; el resto es
//! tendón) y, como la carne no cambia de volumen, su sección crece cuando se acorta:
//!
//! ```text
//! ρ_vientre = 1 + (ρ - 1) / vientre        área · largo = constante
//! radio × 1 / √ρ_vientre
//! ```
//!
//! Los vértices de su `huella` se corren en el reposo, antes de la piel, a lo largo de su
//! vector radial (del eje del miembro al vértice), así que la carne se mueve con el hueso
//! que la lleva. En reposo `ρ = 1` y no se corre nada: el dibujo queda como está.
//!
//! Tenso (`activacion` de 0 a 1, una pista del formato 13), el músculo no cambia de largo
//! pero sus fibras se acortan contra el tendón, que se estira: el vientre se acorta
//! `encoge × activacion` de su largo y, con el mismo volumen, su radio crece
//! `1 / √(1 - encoge × activacion)`. Eso va aparte del tope: es otra cosa que pasa.

use serde::Deserialize;

/// Un extremo del músculo: un punto del reposo y el hueso que lo lleva (sin hueso, la
/// pieza: lo que no se mueve con la malla, como el tronco para un brazo).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Anclaje {
    #[serde(default)]
    pub hueso: Option<String>,
    pub punto: [f64; 3],
}

fn tope_por_omision() -> f64 {
    0.25
}

fn encoge_por_omision() -> f64 {
    0.15
}

/// Un músculo del asset de la malla.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Musculo {
    pub id: String,
    pub origen: Anclaje,
    pub insercion: Anclaje,
    /// Un punto por donde rodea una articulación, entre el origen y la inserción: sin él
    /// el largo es la recta, que cruza por dentro del codo.
    #[serde(default)]
    pub via: Option<Anclaje>,
    /// Fracción de su largo que es carne, en (0, 1].
    pub vientre: f64,
    /// Lo más que cambia su radio, en fracción (0.25 es un cuarto): ni aunque el largo
    /// diga más.
    #[serde(default = "tope_por_omision")]
    pub tope: f64,
    /// Lo que se acorta el vientre, en fracción de su largo, cuando está lo más tenso.
    #[serde(default = "encoge_por_omision")]
    pub encoge: f64,
    /// (vértice, peso, vector radial): cuánto lo mueve este músculo y hacia dónde, por
    /// cada unidad de cambio de radio.
    pub huella: Vec<(u32, f64, [f64; 3])>,
}

impl Musculo {
    /// Si algo de su asset no sirve, dice qué.
    pub fn revisar(&self, vertices: usize) -> Result<(), String> {
        let finito = |p: &[f64; 3]| p.iter().all(|v| v.is_finite());
        if self.id.is_empty() {
            return Err("id vacío".into());
        }
        if !finito(&self.origen.punto) || !finito(&self.insercion.punto) || self.via.as_ref().is_some_and(|v| !finito(&v.punto)) {
            return Err("sus extremos deben ser números finitos".into());
        }
        if !(self.vientre > 0.0 && self.vientre <= 1.0) {
            return Err("el vientre va de 0 (sin incluir) a 1".into());
        }
        if !(0.0..1.0).contains(&self.tope) {
            return Err("el tope va de 0 a 1".into());
        }
        if !(0.0..=0.5).contains(&self.encoge) {
            return Err("lo que encoge va de 0 a 0.5".into());
        }
        for (i, w, r) in &self.huella {
            if *i as usize >= vertices || !(0.0..=1.0).contains(w) || !finito(r) {
                return Err(format!("huella inválida en el vértice {i}"));
            }
        }
        Ok(())
    }

    /// Cuánto cambia su radio (en fracción del radio) cuando su largo pasa a `rho` veces
    /// el de reposo y está tenso `activacion` (de 0 a 1): positivo, engorda.
    pub fn cambio(&self, rho: f64, activacion: f64) -> f64 {
        let largo = if rho == 1.0 {
            0.0
        } else {
            let vientre = (1.0 + (rho - 1.0) / self.vientre).max(0.25);
            (1.0 / vientre.sqrt() - 1.0).clamp(-self.tope, self.tope)
        };
        if activacion == 0.0 {
            return largo;
        }
        (1.0 + largo) / (1.0 - self.encoge * activacion.clamp(0.0, 1.0)).sqrt() - 1.0
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn uno(vientre: f64, tope: f64) -> Musculo {
        let json = format!(
            r#"{{"id": "m", "origen": {{"punto": [0,0,0]}}, "insercion": {{"hueso": "a", "punto": [0,10,0]}},
                "vientre": {vientre}, "tope": {tope}, "huella": [[0, 1, [1,0,0]]]}}"#
        );
        serde_json::from_str(&json).unwrap()
    }

    /// En reposo no cambia nada; acortado engorda y estirado adelgaza.
    #[test]
    fn engorda_al_acortarse_y_adelgaza_al_estirarse() {
        let m = uno(0.5, 0.9);
        assert_eq!(m.cambio(1.0, 0.0), 0.0);
        assert!(m.cambio(0.8, 0.0) > 0.0 && m.cambio(1.2, 0.0) < 0.0);
    }

    /// Tenso engorda sin cambiar de largo, con el mismo volumen, y encima del tope.
    #[test]
    fn tenso_engorda_con_el_mismo_volumen() {
        let m = uno(0.5, 0.2);
        assert_eq!(m.cambio(1.0, 0.0), 0.0);
        let r = 1.0 + m.cambio(1.0, 1.0);
        assert!((r * r * (1.0 - 0.15) - 1.0).abs() < 1e-12);
        assert!(m.cambio(0.5, 1.0) > 0.2 + 1e-3);
        assert!((m.cambio(1.0, 2.0) - m.cambio(1.0, 1.0)).abs() < 1e-12);
    }

    /// El vientre conserva su volumen: sección por largo no cambia (antes del tope).
    #[test]
    fn conserva_el_volumen() {
        for (vientre, rho) in [(0.5, 0.85), (0.35, 0.9), (1.0, 1.1), (0.6, 1.2)] {
            let m = uno(vientre, 0.99);
            let largo = 1.0 + (rho - 1.0) / vientre;
            let seccion = (1.0 + m.cambio(rho, 0.0)).powi(2);
            assert!((seccion * largo - 1.0).abs() < 1e-12, "{vientre} {rho}");
        }
    }

    /// El tope manda sobre lo que diga el largo (contraprueba: sin él, esto engordaba 41 %).
    #[test]
    fn el_tope_manda() {
        assert!((uno(0.4, 0.2).cambio(0.5, 0.0) - 0.2).abs() < 1e-12);
        assert!(uno(0.4, 0.99).cambio(0.5, 0.0) > 0.4);
        assert!((uno(0.4, 0.2).cambio(3.0, 0.0) + 0.2).abs() < 1e-12);
    }

    #[test]
    fn rechaza_lo_que_no_sirve() {
        assert!(uno(0.0, 0.2).revisar(1).is_err());
        assert!(uno(0.5, 1.0).revisar(1).is_err());
        assert!(uno(0.5, 0.2).revisar(0).is_err());
        assert!(uno(0.5, 0.2).revisar(1).is_ok());
    }
}
