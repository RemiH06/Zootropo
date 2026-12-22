//! Huesos de una malla: cada uno gira en su articulación, con sus límites, y la piel
//! sigue a los suyos según sus pesos (piel lineal). La malla en reposo es la postura
//! con todos los ángulos en 0.

use super::musculos::Musculo;
use crate::pistas::Parametro;
use crate::{Result, error};
use serde::Deserialize;
use std::borrow::Cow;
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

/// Un hueso auxiliar: no se anima, hace `fraccion` de la flexión de otro. En el codo, uno
/// que dobla la mitad reparte el giro entre tres huesos y la piel ya no se pellizca.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sigue {
    hueso: String,
    fraccion: f64,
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
    /// Si lo trae, la flexión de este hueso es la de otro (no se anima: sus pistas se
    /// rechazan).
    #[serde(default)]
    sigue: Option<Sigue>,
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

/// Un músculo con sus extremos ya buscados entre los huesos y su largo en reposo.
#[derive(Debug, Clone)]
struct Puesto {
    musculo: Musculo,
    origen: Option<usize>,
    insercion: Option<usize>,
    via: Option<usize>,
    /// El hueso cuya flexión lo mueve, si es de los que se mueven por ángulo.
    angulo: Option<usize>,
    largo0: f64,
}

impl Puesto {
    /// Su largo con el reposo llevado por `mundo`: la recta, o pasando por `via`.
    fn largo(&self, mundo: &[(Matriz, [f64; 3])]) -> f64 {
        let m = &self.musculo;
        let (Some(origen), Some(insercion)) = (&m.origen, &m.insercion) else {
            return 1.0;
        };
        let (o, i) = (llevado(self.origen, origen.punto, mundo), llevado(self.insercion, insercion.punto, mundo));
        match &m.via {
            None => distancia(o, i),
            Some(v) => {
                let v = llevado(self.via, v.punto, mundo);
                distancia(o, v) + distancia(v, i)
            }
        }
    }
}

/// Un punto del reposo, llevado a donde lo deja su hueso (o a donde está, sin hueso).
fn llevado(hueso: Option<usize>, p: [f64; 3], mundo: &[(Matriz, [f64; 3])]) -> [f64; 3] {
    hueso.map_or(p, |h| {
        let (r, t) = &mundo[h];
        let q = aplicar(r, p);
        [0, 1, 2].map(|k| q[k] + t[k])
    })
}

fn distancia(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|k| (a[k] - b[k]) * (a[k] - b[k])).sum::<f64>().sqrt()
}

/// Los huesos de una malla, cada padre antes que sus hijos.
#[derive(Debug, Clone, Default)]
pub struct Esqueleto {
    huesos: Vec<Hueso>,
    padres: Vec<Option<usize>>,
    /// De cada hueso auxiliar: a cuál sigue y cuánto de su flexión.
    sigue: Vec<Option<(usize, f64)>>,
    musculos: Vec<Puesto>,
    /// Peso de cada vértice que no es de ningún hueso.
    resto: Vec<f64>,
}

impl Esqueleto {
    /// `n`: cuántos vértices tiene la malla.
    pub(super) fn nuevo(mut huesos: Vec<Hueso>, musculos: Vec<Musculo>, n: usize) -> Result<Esqueleto> {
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
            if h.sigue.as_ref().is_some_and(|s| h.flexion.is_none() || !s.fraccion.is_finite() || s.fraccion.abs() > 1.0 || s.hueso == h.id) {
                return Err(e("sigue a otro hueso con una fracción de -1 a 1 y necesita su flexión"));
            }
        }
        let sigue = huesos
            .iter()
            .map(|h| match &h.sigue {
                None => Ok(None),
                Some(s) => huesos
                    .iter()
                    .position(|q| q.id == s.hueso)
                    .map(|j| Some((j, s.fraccion)))
                    .ok_or_else(|| error!("hueso «{}»: sigue a «{}», que no existe", h.id, s.hueso)),
            })
            .collect::<Result<Vec<_>>>()?;
        let mut puestos = Vec::with_capacity(musculos.len());
        for m in musculos {
            let e = |que: &str| error!("músculo «{}»: {que}", m.id);
            m.revisar(n).map_err(|que| e(&que))?;
            let busca = |a: &super::musculos::Anclaje| match &a.hueso {
                None => Ok(None),
                Some(id) => huesos
                    .iter()
                    .position(|h| h.id == *id)
                    .map(Some)
                    .ok_or_else(|| e(&format!("no hay el hueso «{id}»"))),
            };
            let (origen, insercion) = match (&m.origen, &m.insercion) {
                (Some(o), Some(i)) => (busca(o)?, busca(i)?),
                _ => (None, None),
            };
            let via = m.via.as_ref().map_or(Ok(None), busca)?;
            let angulo = match &m.por_angulo {
                None => None,
                Some(a) => Some(
                    huesos
                        .iter()
                        .position(|h| h.id == a.hueso && h.flexion.is_some())
                        .ok_or_else(|| e(&format!("no hay el hueso «{}» con flexión", a.hueso)))?,
                ),
            };
            let largo0 = match (&m.origen, &m.insercion, &m.via) {
                (Some(o), Some(i), None) => distancia(o.punto, i.punto),
                (Some(o), Some(i), Some(v)) => distancia(o.punto, v.punto) + distancia(v.punto, i.punto),
                _ => 1.0,
            };
            if m.por_angulo.is_none() && largo0 < 1e-6 {
                return Err(e("el origen y la inserción están en el mismo punto"));
            }
            puestos.push(Puesto { musculo: m, origen, insercion, via, angulo, largo0 });
        }
        for (v, w) in huesos.iter_mut().flat_map(|h| &mut h.pesos) {
            *w /= suma[*v as usize].max(1.0);
        }
        Ok(Esqueleto {
            huesos,
            padres,
            sigue,
            musculos: puestos,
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
        if self.sigue[i].is_some() {
            return None;
        }
        let k = GIROS.iter().position(|g| *g == parametro)?;
        self.huesos[i].giros()[k].as_ref().map(|g| g.limite)
    }

    /// Los vértices con cada hueso en sus `angulos` (uno por hueso, ya recortados).
    pub(super) fn posar(&self, vertices: &[[f64; 3]], angulos: &[Angulos]) -> Vec<[f64; 3]> {
        // Los auxiliares hacen su fracción de la flexión que ya trae el hueso al que siguen.
        let angulos: Cow<[Angulos]> = if self.sigue.iter().any(Option::is_some) {
            let mut a = angulos.to_vec();
            for (i, s) in self.sigue.iter().enumerate() {
                if let Some((j, f)) = s {
                    a[i][0] = f * angulos[*j][0];
                }
            }
            Cow::Owned(a)
        } else {
            Cow::Borrowed(angulos)
        };
        let mut mundo: Vec<(Matriz, [f64; 3])> = Vec::with_capacity(self.huesos.len());
        for ((h, padre), a) in self.huesos.iter().zip(&self.padres).zip(angulos.iter()) {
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
        // La carne cambia en el reposo y luego la piel la lleva con su hueso.
        let vertices: Cow<[[f64; 3]]> = if self.musculos.is_empty() {
            Cow::Borrowed(vertices)
        } else {
            let mut base = vertices.to_vec();
            for p in &self.musculos {
                let m = &p.musculo;
                let cambio = match p.angulo {
                    Some(i) => m.por_flexion(angulos[i][0]),
                    None => m.cambio(p.largo(&mundo) / p.largo0),
                };
                if cambio != 0.0 {
                    for &(i, w, r) in &m.huella {
                        for k in 0..3 {
                            base[i as usize][k] += w * cambio * r[k];
                        }
                    }
                }
            }
            Cow::Owned(base)
        };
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
        Esqueleto::nuevo(serde_json::from_str(&json).unwrap(), vec![], 5)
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

    /// Un brazo de dos huesos (codo en x = 10) con un auxiliar que dobla la mitad y un
    /// bíceps de la pieza (hombro) al antebrazo, por delante de la articulación.
    fn brazo(musculo: bool) -> Esqueleto {
        let huesos = r#"[
            {"id": "h", "cabeza": [0,0,0], "pesos": [[0,1],[1,0.5]]},
            {"id": "a", "padre": "h", "cabeza": [10,0,0], "flexion": {"eje": [0,0,1], "limite": [0, 150]}, "pesos": [[2,1],[1,0.25]]},
            {"id": "aux", "padre": "h", "cabeza": [10,0,0], "flexion": {"eje": [0,0,1]}, "sigue": {"hueso": "a", "fraccion": 0.5}, "pesos": [[1,0.25],[3,1]]}]"#;
        let musculos = r#"[{"id": "b", "origen": {"punto": [0,0,-3]}, "insercion": {"hueso": "a", "punto": [12,0,-3]},
            "vientre": 0.5, "huella": [[0, 1, [0,0,-1]], [3, 0.5, [0,0,-2]]]}]"#;
        let m = if musculo { serde_json::from_str(musculos).unwrap() } else { vec![] };
        Esqueleto::nuevo(serde_json::from_str(huesos).unwrap(), m, 4).unwrap()
    }

    const BRAZO: [[f64; 3]; 4] = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [20.0, 0.0, 0.0], [10.0, 5.0, 0.0]];

    /// El auxiliar hace la mitad de la flexión del antebrazo, y no se deja animar.
    #[test]
    fn el_auxiliar_dobla_la_mitad() {
        let e = brazo(false);
        let v = e.posar(&BRAZO, &[[0.0; 3], [90.0, 0.0, 0.0], [0.0; 3]]);
        // El vértice 3 solo pesa en el auxiliar: gira 45° sobre el codo (10, 0).
        let (s, c) = (45f64.to_radians().sin(), 45f64.to_radians().cos());
        let esperado = [10.0 - 5.0 * s, 5.0 * c];
        assert!((v[3][0] - esperado[0]).abs() < 1e-9 && (v[3][1] - esperado[1]).abs() < 1e-9, "{:?}", v[3]);
        assert_eq!(e.giro(2, Parametro::Flexion), None);
        assert!(e.giro(1, Parametro::Flexion).is_some());
    }

    /// En reposo la carne no cambia; doblado, el bíceps (que se acorta) corre su huella.
    #[test]
    fn el_musculo_cambia_con_la_pose_y_no_en_reposo() {
        let con = brazo(true);
        let quieto = [[0.0; 3]; 3];
        assert_eq!(con.posar(&BRAZO, &quieto), brazo(false).posar(&BRAZO, &quieto));
        let doblado = [[0.0; 3], [90.0, 0.0, 0.0], [0.0; 3]];
        let (con, sin) = (con.posar(&BRAZO, &doblado), brazo(false).posar(&BRAZO, &doblado));
        // El vértice 0 pesa en el hueso raíz: solo lo corre el músculo, hacia -z (engorda).
        assert!(con[0][2] < sin[0][2] - 0.01, "{:?} {:?}", con[0], sin[0]);
        assert_eq!(con[0][0], sin[0][0]);
    }

    #[test]
    fn rechaza_limites_y_padres_malos() {
        assert!(dos("[10, 150]").unwrap_err().0.contains("incluye el 0"));
        assert!(dos("[5, -5]").is_err());
        let huerfano = r#"[{"id": "b", "padre": "a", "cabeza": [0,0,0], "pesos": []}]"#;
        let e = Esqueleto::nuevo(serde_json::from_str(huerfano).unwrap(), vec![], 1).unwrap_err();
        assert!(e.0.contains("no está antes"), "{e}");
        let lejos = r#"[{"id": "a", "cabeza": [0,0,0], "pesos": [[7, 1.0]]}]"#;
        assert!(Esqueleto::nuevo(serde_json::from_str(lejos).unwrap(), vec![], 1).is_err());
    }
}
