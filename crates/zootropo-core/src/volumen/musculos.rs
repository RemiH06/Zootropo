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
//! Otra forma de mover la carne: la que aprieta (el pliegue del codo) crece con la flexión
//! de un hueso, de `desde` a `hasta` grados, y no con un largo (`por_angulo`).
//!
//! Los vértices de su `huella` se corren en el reposo, antes de la piel, a lo largo de su
//! vector radial (del eje del miembro al vértice), así que la carne se mueve con el hueso
//! que la lleva. En reposo `ρ = 1` y no se corre nada: el dibujo queda como está.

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

/// Una masa que cambia con la flexión de un hueso, no con un largo: cero hasta `desde`,
/// todo su `tope` desde `hasta`, y suave entre los dos.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PorAngulo {
    pub hueso: String,
    pub desde: f64,
    pub hasta: f64,
}

/// Un músculo del asset de la malla.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Musculo {
    pub id: String,
    /// Los extremos; sin ellos tiene que traer `por_angulo`.
    #[serde(default)]
    pub origen: Option<Anclaje>,
    #[serde(default)]
    pub insercion: Option<Anclaje>,
    #[serde(default)]
    pub por_angulo: Option<PorAngulo>,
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
        match (&self.origen, &self.insercion, &self.por_angulo) {
            (Some(o), Some(i), None) if finito(&o.punto) && finito(&i.punto) => {}
            (None, None, Some(a)) if a.desde.is_finite() && a.hasta.is_finite() && a.desde < a.hasta => {}
            _ => return Err("lleva origen e inserción finitos, o `por_angulo` de menor a mayor, pero no los dos".into()),
        }
        if self.via.as_ref().is_some_and(|v| !finito(&v.punto)) {
            return Err("su punto intermedio debe ser de números finitos".into());
        }
        if !(self.vientre > 0.0 && self.vientre <= 1.0) {
            return Err("el vientre va de 0 (sin incluir) a 1".into());
        }
        if !(0.0..1.0).contains(&self.tope) {
            return Err("el tope va de 0 a 1".into());
        }
        for (i, w, r) in &self.huella {
            if *i as usize >= vertices || !(0.0..=1.0).contains(w) || !finito(r) {
                return Err(format!("huella inválida en el vértice {i}"));
            }
        }
        Ok(())
    }

    /// Lo que cambia su radio con la flexión del hueso a `grados`: de 0 a `tope`, con
    /// pendiente cero en los dos extremos. Sin `por_angulo`, 0.
    pub fn por_flexion(&self, grados: f64) -> f64 {
        self.por_angulo.as_ref().map_or(0.0, |a| {
            let t = ((grados - a.desde) / (a.hasta - a.desde)).clamp(0.0, 1.0);
            self.tope * t * t * (3.0 - 2.0 * t)
        })
    }

    /// Cuánto cambia su radio (en fracción del radio) cuando su largo pasa a `rho` veces
    /// el de reposo: positivo, engorda.
    pub fn cambio(&self, rho: f64) -> f64 {
        if rho == 1.0 {
            return 0.0;
        }
        let vientre = (1.0 + (rho - 1.0) / self.vientre).max(0.25);
        (1.0 / vientre.sqrt() - 1.0).clamp(-self.tope, self.tope)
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
        assert_eq!(m.cambio(1.0), 0.0);
        assert!(m.cambio(0.8) > 0.0 && m.cambio(1.2) < 0.0);
    }

    /// El vientre conserva su volumen: sección por largo no cambia (antes del tope).
    #[test]
    fn conserva_el_volumen() {
        for (vientre, rho) in [(0.5, 0.85), (0.35, 0.9), (1.0, 1.1), (0.6, 1.2)] {
            let m = uno(vientre, 0.99);
            let largo = 1.0 + (rho - 1.0) / vientre;
            let seccion = (1.0 + m.cambio(rho)).powi(2);
            assert!((seccion * largo - 1.0).abs() < 1e-12, "{vientre} {rho}");
        }
    }

    /// El tope manda sobre lo que diga el largo (contraprueba: sin él, esto engordaba 41 %).
    #[test]
    fn el_tope_manda() {
        assert!((uno(0.4, 0.2).cambio(0.5) - 0.2).abs() < 1e-12);
        assert!(uno(0.4, 0.99).cambio(0.5) > 0.4);
        assert!((uno(0.4, 0.2).cambio(3.0) + 0.2).abs() < 1e-12);
    }

    /// Lo que aprieta crece con la flexión: nada antes de `desde`, el tope desde `hasta`.
    #[test]
    fn el_pliegue_crece_con_la_flexion() {
        let json = r#"{"id": "p", "por_angulo": {"hueso": "a", "desde": 60, "hasta": 150}, "vientre": 1, "tope": 0.25,
            "huella": [[0, 1, [1,0,0]]]}"#;
        let m: Musculo = serde_json::from_str(json).unwrap();
        assert!(m.revisar(1).is_ok());
        assert_eq!((m.por_flexion(0.0), m.por_flexion(60.0)), (0.0, 0.0));
        assert!((m.por_flexion(150.0) - 0.25).abs() < 1e-12 && (m.por_flexion(170.0) - 0.25).abs() < 1e-12);
        let (a, b, c) = (m.por_flexion(90.0), m.por_flexion(105.0), m.por_flexion(120.0));
        assert!(0.0 < a && a < b && b < c && c < 0.25);
        assert!((b - 0.125).abs() < 1e-12, "a media subida, la mitad");
        // Con extremos y ángulo a la vez, o sin ninguno de los dos, no sirve.
        let los_dos = json.replace(r#""por_angulo""#, r#""origen": {"punto": [0,0,0]}, "insercion": {"punto": [1,0,0]}, "por_angulo""#);
        assert!(serde_json::from_str::<Musculo>(&los_dos).unwrap().revisar(1).is_err());
        assert!(serde_json::from_str::<Musculo>(&json.replace(r#""por_angulo": {"hueso": "a", "desde": 60, "hasta": 150},"#, "")).unwrap().revisar(1).is_err());
        assert!(serde_json::from_str::<Musculo>(&json.replace("60", "150")).unwrap().revisar(1).is_err());
    }

    #[test]
    fn rechaza_lo_que_no_sirve() {
        assert!(uno(0.0, 0.2).revisar(1).is_err());
        assert!(uno(0.5, 1.0).revisar(1).is_err());
        assert!(uno(0.5, 0.2).revisar(0).is_err());
        assert!(uno(0.5, 0.2).revisar(1).is_ok());
    }
}
