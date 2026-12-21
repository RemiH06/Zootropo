//! Huesos de una malla: cada uno gira en su articulación, con sus límites, y la piel
//! sigue a los suyos según sus pesos (piel lineal). La malla en reposo es la postura
//! con todos los ángulos en 0.

use crate::pistas::Parametro;
use crate::{Result, error};
use serde::Deserialize;
use std::collections::HashSet;

/// Lo que un hueso puede girar, en el orden de `Angulos`.
pub const GIROS: [Parametro; 3] = [Parametro::Flexion, Parametro::Abduccion, Parametro::Torsion];

/// Grados de flexión, abducción y torsión de un hueso.
pub type Angulos = [f64; 3];

/// Un giro que la articulación permite: alrededor de qué eje y de cuánto a cuánto.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Giro {
    eje: [f64; 3],
    /// Grados; sin él, cualquiera.
    #[serde(default)]
    limite: Option<[f64; 2]>,
}

/// Un hueso del asset de la malla, en sus mismas medidas.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Hueso {
    id: String,
    /// Un hueso de antes en la lista; sin él, cuelga de la pieza.
    #[serde(default)]
    padre: Option<String>,
    /// La articulación en la que gira.
    cabeza: [f64; 3],
    /// Los giros que no trae no se pueden animar. Se aplican torsión, flexión y
    /// abducción, en ese orden, con los ejes del reposo.
    #[serde(default)]
    flexion: Option<Giro>,
    #[serde(default)]
    abduccion: Option<Giro>,
    #[serde(default)]
    torsion: Option<Giro>,
    /// (vértice, peso). Lo que a un vértice le falte para 1 sigue a la pieza.
    pesos: Vec<(u32, f64)>,
}

/// Un rango de grados en orden y con el 0 (la pose dibujada) adentro.
pub(crate) fn limite_valido(l: [f64; 2]) -> bool {
    l.iter().all(|v| v.is_finite()) && l[0] <= 0.0 && 0.0 <= l[1]
}

type Matriz = [[f64; 3]; 3];

const IDENTIDAD: Matriz = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

fn por(a: &Matriz, b: &Matriz) -> Matriz {
    [0, 1, 2].map(|i| [0, 1, 2].map(|j| a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j]))
}

fn aplicar(m: &Matriz, v: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|i| m[i][0] * v[0] + m[i][1] * v[1] + m[i][2] * v[2])
}

impl Giro {
    /// Rotación de `grados` alrededor del eje (Rodrigues).
    fn matriz(&self, grados: f64) -> Matriz {
        let [x, y, z] = super::pose::normalizar(self.eje);
        let (s, c) = libm::sincos(grados.to_radians());
        let d = 1.0 - c;
        [
            [c + x * x * d, x * y * d - z * s, x * z * d + y * s],
            [y * x * d + z * s, c + y * y * d, y * z * d - x * s],
            [z * x * d - y * s, z * y * d + x * s, c + z * z * d],
        ]
    }
}

impl Hueso {
    fn giros(&self) -> [&Option<Giro>; 3] {
        [&self.flexion, &self.abduccion, &self.torsion]
    }

    /// Su giro propio: primero torsión, luego flexión y luego abducción.
    fn local(&self, angulos: &Angulos) -> Matriz {
        let [flexion, abduccion, torsion] = [0, 1, 2].map(|k| {
            self.giros()[k]
                .as_ref()
                .map_or(IDENTIDAD, |g| g.matriz(angulos[k]))
        });
        por(&abduccion, &por(&flexion, &torsion))
    }
}

/// Los huesos de una malla, cada padre antes que sus hijos.
#[derive(Debug, Clone, Default)]
pub struct Esqueleto {
    huesos: Vec<Hueso>,
    padres: Vec<Option<usize>>,
    /// Peso de cada vértice que no es de ningún hueso.
    resto: Vec<f64>,
}

impl Esqueleto {
    /// `n`: cuántos vértices tiene la malla.
    pub(super) fn nuevo(mut huesos: Vec<Hueso>, n: usize) -> Result<Esqueleto> {
        let mut ids: HashSet<&str> = HashSet::new();
        let mut padres = Vec::with_capacity(huesos.len());
        let mut suma = vec![0.0; n];
        for h in &huesos {
            let e = |que: &str| error!("hueso «{}»: {que}", h.id);
            padres.push(match &h.padre {
                None => None,
                Some(p) if ids.contains(p.as_str()) => huesos.iter().position(|q| q.id == *p),
                Some(p) => return Err(e(&format!("su padre «{p}» no está antes que él"))),
            });
            if h.id.is_empty() || !ids.insert(&h.id) {
                return Err(e("id vacío o repetido"));
            }
            if !h.cabeza.iter().all(|v| v.is_finite()) {
                return Err(e("la cabeza debe ser de números finitos"));
            }
            for g in h.giros().into_iter().flatten() {
                let largo: f64 = g.eje.iter().map(|v| v * v).sum();
                if !largo.is_finite() || largo < 1e-12 {
                    return Err(e("un eje no puede ser cero"));
                }
                if g.limite.is_some_and(|l| !limite_valido(l)) {
                    return Err(e("un límite va de menor a mayor e incluye el 0, la pose en reposo"));
                }
            }
            for &(v, w) in &h.pesos {
                if v as usize >= n || !(0.0..=1.0).contains(&w) {
                    return Err(e(&format!("peso inválido ({v}, {w})")));
                }
                suma[v as usize] += w;
            }
        }
        for (v, w) in huesos.iter_mut().flat_map(|h| &mut h.pesos) {
            *w /= suma[*v as usize].max(1.0);
        }
        Ok(Esqueleto {
            huesos,
            padres,
            resto: suma.into_iter().map(|s: f64| 1.0 - s.min(1.0)).collect(),
        })
    }

    pub fn vacio(&self) -> bool {
        self.huesos.is_empty()
    }

    pub fn cuantos(&self) -> usize {
        self.huesos.len()
    }

    pub fn indice(&self, id: &str) -> Option<usize> {
        self.huesos.iter().position(|h| h.id == id)
    }

    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.huesos.iter().map(|h| h.id.as_str())
    }

    /// Si el hueso `i` gira así, y hasta dónde: `None`, no gira; `Some(None)`, sin límite.
    pub fn giro(&self, i: usize, parametro: Parametro) -> Option<Option<[f64; 2]>> {
        let k = GIROS.iter().position(|g| *g == parametro)?;
        self.huesos[i].giros()[k].as_ref().map(|g| g.limite)
    }

    /// Los vértices con cada hueso en sus `angulos` (uno por hueso, ya recortados).
    pub(super) fn posar(&self, vertices: &[[f64; 3]], angulos: &[Angulos]) -> Vec<[f64; 3]> {
        let mut mundo: Vec<(Matriz, [f64; 3])> = Vec::with_capacity(self.huesos.len());
        for ((h, padre), a) in self.huesos.iter().zip(&self.padres).zip(angulos) {
            let r = h.local(a);
            let rc = aplicar(&r, h.cabeza);
            let t = [0, 1, 2].map(|k| h.cabeza[k] - rc[k]);
            mundo.push(match padre {
                None => (r, t),
                Some(p) => {
                    let (rp, tp) = &mundo[*p];
                    let q = aplicar(rp, t);
                    (por(rp, &r), [0, 1, 2].map(|k| q[k] + tp[k]))
                }
            });
        }
        let mut salida: Vec<[f64; 3]> = vertices
            .iter()
            .zip(&self.resto)
            .map(|(v, w)| v.map(|x| x * w))
            .collect();
        for (h, (r, t)) in self.huesos.iter().zip(&mundo) {
            for &(i, w) in &h.pesos {
                let q = aplicar(r, vertices[i as usize]);
                for k in 0..3 {
                    salida[i as usize][k] += w * (q[k] + t[k]);
                }
            }
        }
        salida
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn dos(limite: &str) -> Result<Esqueleto> {
        let json = format!(
            r#"[{{"id": "a", "cabeza": [0,0,0], "flexion": {{"eje": [0,0,1], "limite": {limite}}}, "pesos": [[0,1],[1,1],[2,0.5]]}},
                {{"id": "b", "padre": "a", "cabeza": [10,0,0], "flexion": {{"eje": [0,0,2]}}, "pesos": [[2,0.5],[3,1]]}}]"#
        );
        Esqueleto::nuevo(serde_json::from_str(&json).unwrap(), 5)
    }

    const PUNTOS: [[f64; 3]; 5] = [[0.0; 3], [5.0, 0.0, 0.0], [10.0, 1.0, 0.0], [20.0, 0.0, 0.0], [3.0, 3.0, 3.0]];

    /// El hijo gira sobre su articulación y luego con su padre; lo que no pesa en ningún
    /// hueso no se mueve, y lo compartido queda a la mitad del camino.
    #[test]
    fn el_hijo_sigue_al_padre() {
        let e = dos("[0, 150]").unwrap();
        let v = e.posar(&PUNTOS, &[[90.0, 0.0, 0.0], [90.0, 0.0, 0.0]]);
        let esperado = [[0.0, 0.0, 0.0], [0.0, 5.0, 0.0], [-0.5, 9.5, 0.0], [-10.0, 10.0, 0.0], [3.0, 3.0, 3.0]];
        for (a, b) in v.iter().zip(esperado) {
            assert!((0..3).all(|k| (a[k] - b[k]).abs() < 1e-9), "{a:?}, se esperaba {b:?}");
        }
        let quieta = e.posar(&PUNTOS, &[[0.0; 3]; 2]);
        assert_eq!(quieta, PUNTOS);
    }

    #[test]
    fn rechaza_limites_y_padres_malos() {
        assert!(dos("[10, 150]").unwrap_err().0.contains("incluye el 0"));
        assert!(dos("[5, -5]").is_err());
        let huerfano = r#"[{"id": "b", "padre": "a", "cabeza": [0,0,0], "pesos": []}]"#;
        let e = Esqueleto::nuevo(serde_json::from_str(huerfano).unwrap(), 1).unwrap_err();
        assert!(e.0.contains("no está antes"), "{e}");
        let lejos = r#"[{"id": "a", "cabeza": [0,0,0], "pesos": [[7, 1.0]]}]"#;
        assert!(Esqueleto::nuevo(serde_json::from_str(lejos).unwrap(), 1).is_err());
    }
}
