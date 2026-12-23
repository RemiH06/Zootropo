//! Malla rígida: una pieza que trae su forma en 3D en vez de inflarse (una cabeza
//! sacada de una malla base y ajustada al dibujo). Su imagen sigue dando el color,
//! proyectada de frente, y todo lo demás del muñeco (giro, profundidad, luz, contorno)
//! la trata como a cualquier pieza.

use super::contacto::{Choque, Contacto};
use super::huesos::{Angulos, Esqueleto, Hueso};
use super::musculos::Musculo;
use super::pose::normalizar;
use crate::{Result, error};
use serde::Deserialize;

/// Lo que se lee del asset (JSON): vértices en pixeles del lienzo del personaje (x a la
/// derecha, y hacia abajo, z hacia quien mira, relativa al plano medio de la pieza) y
/// triángulos por índice. `centro`: el punto del que se alejan sus caras, en las mismas
/// medidas; hace falta en una malla abierta (un cascarón sobre una cabeza, una marca en
/// la mejilla), que no rodea a su propio centro. Sin él, el centro de sus vértices.
/// `huesos`: los que la posan (un brazo con su mano); `musculos`, su carne.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Archivo {
    vertices: Vec<[f64; 3]>,
    triangulos: Vec<[u32; 3]>,
    #[serde(default)]
    centro: Option<[f64; 3]>,
    #[serde(default)]
    huesos: Vec<Hueso>,
    /// Los músculos que cambian su carne con la pose (ver `musculos`).
    #[serde(default)]
    musculos: Vec<Musculo>,
    /// Donde la carne de dos huesos choca al doblar (ver `contacto`).
    #[serde(default)]
    contactos: Vec<Contacto>,
}

/// La malla lista: triángulos orientados hacia afuera y normal por vértice.
pub struct MallaRigida {
    pub(super) vertices: Vec<[f64; 3]>,
    pub(super) normales: Vec<[f64; 3]>,
    pub(super) triangulos: Vec<[u32; 3]>,
    pub esqueleto: Esqueleto,
    choques: Vec<Choque>,
}

/// Más que esto no es una pieza, es un error de archivo.
const MAXIMO: usize = 2_000_000;

/// La normal de un triángulo, del doble de su área.
fn cara(vertices: &[[f64; 3]], t: &[u32; 3]) -> [f64; 3] {
    let [a, b, c] = t.map(|i| vertices[i as usize]);
    let (u, v) = ([0, 1, 2].map(|k| b[k] - a[k]), [0, 1, 2].map(|k| c[k] - a[k]));
    [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ]
}

/// La normal de cada vértice: la suma de las de sus caras, pesadas por su área.
fn normales(vertices: &[[f64; 3]], triangulos: &[[u32; 3]]) -> Vec<[f64; 3]> {
    let mut suma = vec![[0.0; 3]; vertices.len()];
    for t in triangulos {
        let c = cara(vertices, t);
        for &i in t {
            for k in 0..3 {
                suma[i as usize][k] += c[k];
            }
        }
    }
    suma.into_iter().map(normalizar).collect()
}

impl MallaRigida {
    pub fn de_json(datos: &[u8]) -> Result<MallaRigida> {
        let a: Archivo = serde_json::from_slice(datos).map_err(|e| error!("malla inválida: {e}"))?;
        let n = a.vertices.len();
        if a.triangulos.is_empty() || n > MAXIMO || a.triangulos.len() > MAXIMO {
            return Err(error!("malla: {} vértices y {} triángulos", n, a.triangulos.len()));
        }
        if !a.vertices.iter().chain(&a.centro).flatten().all(|v| v.is_finite()) {
            return Err(error!("malla: los vértices deben ser números finitos"));
        }
        if let Some(t) = a.triangulos.iter().find(|t| t.iter().any(|&i| i as usize >= n)) {
            return Err(error!("malla: el triángulo {t:?} usa un vértice que no existe"));
        }
        let esqueleto = Esqueleto::nuevo(a.huesos, a.musculos, n).map_err(|e| error!("malla: {e}"))?;
        let choques = a
            .contactos
            .into_iter()
            .map(|c| {
                let id = c.id.clone();
                Choque::nuevo(c, |h| esqueleto.indice(h), &a.vertices, &a.triangulos).map_err(|e| error!("malla: contacto «{id}»: {e}"))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(MallaRigida {
            esqueleto,
            choques,
            ..MallaRigida::nueva(a.vertices, a.triangulos, a.centro)
        })
    }

    /// Lo que mide de fondo (en z).
    pub(super) fn fondo(&self) -> f64 {
        let z = |f: fn(f64, f64) -> f64, i| self.vertices.iter().map(|v| v[2]).fold(i, f);
        z(f64::max, f64::MIN) - z(f64::min, f64::MAX)
    }

    /// Orienta los triángulos hacia afuera: con y hacia abajo, la cara que mira a quien
    /// ve tiene área positiva en pantalla, como el frente de una pieza inflada.
    fn nueva(vertices: Vec<[f64; 3]>, mut triangulos: Vec<[u32; 3]>, centro: Option<[f64; 3]>) -> MallaRigida {
        let cara = |t: &[u32; 3]| cara(&vertices, t);
        let n = vertices.len() as f64;
        let centro = centro.unwrap_or_else(|| [0, 1, 2].map(|k| vertices.iter().map(|v| v[k]).sum::<f64>() / n));
        // Hacia afuera en conjunto: las normales se alejan del centro.
        let afuera: f64 = triangulos
            .iter()
            .map(|t| {
                let c = cara(t);
                let m = [0, 1, 2].map(|k| t.iter().map(|&i| vertices[i as usize][k]).sum::<f64>() / 3.0 - centro[k]);
                c[0] * m[0] + c[1] * m[1] + c[2] * m[2]
            })
            .sum();
        if afuera < 0.0 {
            for t in &mut triangulos {
                t.swap(1, 2);
            }
        }
        MallaRigida {
            normales: normales(&vertices, &triangulos),
            vertices,
            triangulos,
            esqueleto: Esqueleto::default(),
            choques: Vec::new(),
        }
    }

    /// Lugar y normal de cada vértice con los huesos en `angulos`.
    pub(super) fn posar(&self, angulos: &[Angulos], activos: &[f64]) -> (Vec<[f64; 3]>, Vec<[f64; 3]>) {
        let (mut v, mundo) = self.esqueleto.posar_con_mundo(&self.vertices, angulos, activos);
        for c in &self.choques {
            c.aplicar(&mut v, &mundo);
        }
        let n = normales(&v, &self.triangulos);
        (v, n)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Un tetraedro con todas sus caras hacia adentro: se voltean.
    #[test]
    fn orienta_hacia_afuera() {
        let json = br#"{"vertices": [[0,0,0],[10,0,0],[0,10,0],[0,0,10]],
                         "triangulos": [[0,1,2],[0,3,1],[0,2,3],[1,3,2]]}"#;
        let m = MallaRigida::de_json(json).unwrap();
        let centro = [2.5, 2.5, 2.5];
        for (v, n) in m.vertices.iter().zip(&m.normales) {
            let d: f64 = (0..3).map(|k| (v[k] - centro[k]) * n[k]).sum();
            assert!(d > 0.0, "{v:?} {n:?}");
        }
    }

    /// Un parche plano no rodea a su centro: con `centro` detrás, mira hacia quien ve.
    #[test]
    fn un_parche_mira_lejos_del_centro() {
        for t in ["[[0,1,2],[1,3,2]]", "[[0,2,1],[1,2,3]]"] {
            let json = format!(r#"{{"vertices": [[0,0,5],[10,0,5],[0,10,5],[10,10,5]], "triangulos": {t}, "centro": [5,5,-20]}}"#);
            let m = MallaRigida::de_json(json.as_bytes()).unwrap();
            assert!(m.normales.iter().all(|n| n[2] > 0.99), "{t}");
        }
    }

    /// RF-A-06 del brazo con su carne: el núcleo posa la malla con huesos, auxiliar del codo
    /// y músculos igual que `taller/brazo3d.py`. La fija: `python -m taller.datos.brazo_fijo`.
    #[test]
    fn el_brazo_se_posa_igual_que_en_el_taller() {
        use serde_json::{Value, json};
        let fija: Value = serde_json::from_str(include_str!("../../tests/fixtures/brazo.json")).unwrap();
        let malla = |con_carne: bool| {
            let mut a = fija["malla"].clone();
            if !con_carne {
                a["musculos"] = json!([]);
            }
            MallaRigida::de_json(a.to_string().as_bytes()).unwrap()
        };
        let (con, sin) = (malla(true), malla(false));
        for (nombre, pose) in fija["poses"].as_object().unwrap() {
            let esperado: Vec<[f64; 3]> = serde_json::from_value(pose["vertices"].clone()).unwrap();
            // El mayor desvío, en pixeles, de lo que posa `m` contra lo que posó el taller.
            let desvio = |m: &MallaRigida| {
                let mut angulos = vec![[0.0; 3]; m.esqueleto.cuantos()];
                for q in pose["angulos"].as_array().unwrap() {
                    let i = m.esqueleto.indice(q[0].as_str().unwrap()).unwrap();
                    let k = ["flexion", "abduccion", "torsion"].iter().position(|g| *g == q[1].as_str().unwrap()).unwrap();
                    angulos[i][k] = q[2].as_f64().unwrap();
                }
                let (v, _) = m.posar(&angulos, &[]);
                let d = |(a, b): (&[f64; 3], &[f64; 3])| (0..3).map(|k| (a[k] - b[k]).abs()).fold(0.0, f64::max);
                v.iter().zip(&esperado).map(d).fold(0.0, f64::max)
            };
            let (igual, sin_carne) = (desvio(&con), desvio(&sin));
            println!("{nombre}: {igual:.5} px; sin músculos {sin_carne:.2} px");
            assert!(igual < 2e-3, "{nombre}: {igual}");
            // Contraprueba: sin sus músculos, el mismo brazo no coincide (salvo en reposo).
            assert_eq!(sin_carne > 1.0, nombre != "reposo", "{nombre}: {sin_carne}");
        }
    }

    #[test]
    fn rechaza_indices_fuera() {
        assert!(MallaRigida::de_json(br#"{"vertices": [[0,0,0]], "triangulos": [[0,0,1]]}"#).is_err());
        assert!(MallaRigida::de_json(br#"{"vertices": [], "triangulos": []}"#).is_err());
    }
}
