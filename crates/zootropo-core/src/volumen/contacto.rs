//! Contacto entre la carne de dos huesos de una malla (A5): al doblar el codo, la del
//! brazo y la del antebrazo chocan. La piel lineal las deja atravesarse; aquí se aplastan.
//!
//! El plano de contacto pasa por la articulación y por la bisectriz entre los dos huesos
//! (dos masas igual de blandas que se aprietan se tocan en una cara plana a la mitad). Del
//! lado de adentro del doblez, cada vértice que cruzó al lado del otro hueso vuelve al
//! plano. Lo que se hundió no desaparece: sale hacia los lados, a lo largo del eje de la
//! articulación, más cuanto más lejos del centro está el vértice (`radio`), y se reparte
//! entre vecinos (`suaviza`) para que también se abulte la orilla del contacto.
//!
//! Antes, el relleno: la carne de adentro que la piel metió hacia el hueso (en el pliegue,
//! más cerca de su eje que en reposo) vuelve a su grosor, hacia afuera de su propio hueso.
//! Sin él, el pliegue queda como una muesca en vez de cerrarse donde las dos carnes se tocan.

use super::huesos::{Matriz, aplicar};
use serde::Deserialize;

/// Un contacto del asset de la malla, en sus mismas medidas.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Contacto {
    pub id: String,
    pub proximal: String,
    pub distal: String,
    /// La articulación, en el reposo (va con el hueso proximal).
    pub punto: [f64; 3],
    /// Hacia dónde va cada hueso desde la articulación, en el reposo.
    pub hacia_proximal: [f64; 3],
    pub hacia_distal: [f64; 3],
    /// Cuánto de lo que se hunde sale hacia los lados.
    pub ensancha: f64,
    /// A qué distancia del centro, a lo largo del eje de la articulación, sale todo.
    pub radio: f64,
    /// Vueltas de reparto del abultamiento entre vecinos.
    #[serde(default)]
    pub suaviza: u32,
    /// (vértice, lado): 1 si es carne del hueso proximal, -1 si del distal.
    pub lados: Vec<(u32, i8)>,
}

type Vec3 = [f64; 3];

fn punto(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unitario(v: Vec3) -> Vec3 {
    let l = punto(v, v).sqrt();
    v.map(|x| x / l)
}

/// Un contacto listo: sus huesos buscados y los vecinos de cada vértice que participa.
#[derive(Debug, Clone)]
pub(super) struct Choque {
    c: Contacto,
    proximal: usize,
    distal: usize,
    /// Por cada vértice de `lados`, los otros de `lados` con los que comparte una arista
    /// (sus posiciones en `lados`, en orden).
    vecinos: Vec<Vec<usize>>,
    /// Por cada vértice de `lados`, su distancia en reposo al eje de su hueso.
    grosor: Vec<f64>,
}

/// Lo de `r` que no va a lo largo de `d` (unitario).
fn de_lado(r: Vec3, d: Vec3) -> Vec3 {
    let k = punto(r, d);
    [0, 1, 2].map(|j| r[j] - k * d[j])
}

/// Lo que hay que mover un punto, a `p` de su eje, para que quede a `g` de él: hacia afuera
/// del eje, nunca hacia adentro.
fn relleno(p: Vec3, g: f64) -> Vec3 {
    let l = punto(p, p).sqrt();
    if l >= g || l < 1e-9 {
        return [0.0; 3];
    }
    p.map(|x| x * (g - l) / l)
}

impl Choque {
    pub fn nuevo(c: Contacto, indice: impl Fn(&str) -> Option<usize>, vertices: &[Vec3], triangulos: &[[u32; 3]]) -> Result<Choque, String> {
        let n = vertices.len();
        let finito = |v: &Vec3| v.iter().all(|x| x.is_finite());
        let no_cero = |v: &Vec3| finito(v) && punto(*v, *v) > 1e-12;
        if !finito(&c.punto) || !no_cero(&c.hacia_proximal) || !no_cero(&c.hacia_distal) {
            return Err("la articulación y las direcciones deben ser finitas, y las direcciones no cero".into());
        }
        if !(0.0..=4.0).contains(&c.ensancha) || !(c.radio > 0.0 && c.radio.is_finite()) || c.suaviza > 100 {
            return Err("ensancha va de 0 a 4, el radio es positivo y suaviza a lo más 100".into());
        }
        let busca = |id: &str| indice(id).ok_or_else(|| format!("no hay el hueso «{id}»"));
        let (proximal, distal) = (busca(&c.proximal)?, busca(&c.distal)?);
        let mut lugar = vec![usize::MAX; n];
        for (k, &(v, lado)) in c.lados.iter().enumerate() {
            if v as usize >= n || lado.abs() != 1 || lugar[v as usize] != usize::MAX {
                return Err(format!("lado inválido o repetido en el vértice {v}"));
            }
            lugar[v as usize] = k;
        }
        let mut vecinos = vec![Vec::new(); c.lados.len()];
        for t in triangulos {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let (a, b) = (lugar[a as usize], lugar[b as usize]);
                if a != usize::MAX && b != usize::MAX {
                    vecinos[a].push(b);
                    vecinos[b].push(a);
                }
            }
        }
        for v in &mut vecinos {
            v.sort_unstable();
            v.dedup();
        }
        let (up, ud) = (unitario(c.hacia_proximal), unitario(c.hacia_distal));
        let grosor = c
            .lados
            .iter()
            .map(|&(v, lado)| {
                let r = [0, 1, 2].map(|j| vertices[v as usize][j] - c.punto[j]);
                let l = de_lado(r, if lado > 0 { up } else { ud });
                punto(l, l).sqrt()
            })
            .collect();
        Ok(Choque { c, proximal, distal, vecinos, grosor })
    }

    /// Aplasta la carne que se cruzó, ya posada, con los huesos en `mundo`.
    pub fn aplicar(&self, puntos: &mut [Vec3], mundo: &[(Matriz, Vec3)]) {
        let (rp, tp) = &mundo[self.proximal];
        let q = aplicar(rp, self.c.punto);
        let centro = [0, 1, 2].map(|k| q[k] + tp[k]);
        let u = unitario(aplicar(rp, self.c.hacia_proximal));
        let v = unitario(aplicar(&mundo[self.distal].0, self.c.hacia_distal));
        let eje = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        if punto(eje, eje) < 1e-12 {
            return; // derecho: no hay doblez
        }
        let eje = unitario(eje);
        let adentro = unitario([0, 1, 2].map(|k| u[k] + v[k]));
        let normal = unitario([0, 1, 2].map(|k| u[k] - v[k]));
        let n = self.c.lados.len();
        let (mut empuje, mut lado_a_lado) = (vec![0.0; n], vec![0.0; n]);
        let mut vuelve = vec![[0.0; 3]; n];
        for (k, &(i, lado)) in self.c.lados.iter().enumerate() {
            let mut r = [0, 1, 2].map(|j| puntos[i as usize][j] - centro[j]);
            if punto(r, adentro) <= 0.0 {
                continue;
            }
            vuelve[k] = relleno(de_lado(r, if lado > 0 { u } else { v }), self.grosor[k]);
            for j in 0..3 {
                r[j] += vuelve[k][j];
            }
            let lado = f64::from(lado);
            let hundido = -punto(r, normal) * lado;
            if hundido > 0.0 {
                empuje[k] = hundido * lado;
                lado_a_lado[k] = self.c.ensancha * hundido * (punto(r, eje) / self.c.radio).clamp(-1.0, 1.0);
            }
        }
        for _ in 0..self.c.suaviza {
            let antes = lado_a_lado.clone();
            for (k, vs) in self.vecinos.iter().enumerate() {
                if !vs.is_empty() {
                    let media = vs.iter().map(|&j| antes[j]).sum::<f64>() / vs.len() as f64;
                    lado_a_lado[k] = 0.5 * antes[k] + 0.5 * media;
                }
            }
        }
        for (k, &(i, _)) in self.c.lados.iter().enumerate() {
            for j in 0..3 {
                puntos[i as usize][j] += vuelve[k][j] + empuje[k] * normal[j] + lado_a_lado[k] * eje[j];
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const IDENTIDAD: Matriz = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

    fn choque(lados: &str) -> Choque {
        let json = format!(
            r#"{{"id": "codo", "proximal": "h", "distal": "a", "punto": [0,0,0], "hacia_proximal": [0,-1,0],
                "hacia_distal": [0,1,0], "ensancha": 1, "radio": 10, "suaviza": 0, "lados": {lados}}}"#
        );
        let c: Contacto = serde_json::from_str(&json).unwrap();
        Choque::nuevo(c, |id| ["h", "a"].iter().position(|h| *h == id), &[[6.0, -2.0, 0.0], [-3.0, -4.0, 0.0], [1.0, 6.0, 0.0], [6.0, -8.0, 0.0]], &[[0, 1, 2]]).unwrap()
    }

    /// El antebrazo doblado 90° hacia +x: la bisectriz mira a (+x, -y). Un vértice del
    /// brazo que cruzó el plano vuelve a él y sale de lado; uno de afuera del doblez, o del
    /// lado que le toca, no se mueve; uno que la piel metió hacia su hueso vuelve a su
    /// grosor. Derecho, nada.
    #[test]
    fn aplasta_lo_que_se_cruza_y_lo_saca_de_lado() {
        let c = choque("[[0, 1], [1, 1], [2, -1], [3, 1]]");
        let dobla: Matriz = [[0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]; // (0,1,0) -> (1,0,0)
        let mundo = [(IDENTIDAD, [0.0; 3]), (dobla, [0.0; 3])];
        // 0: del brazo, adentro y pasado del plano; 1: del brazo, afuera; 2: del antebrazo, en
        // su lado; 3: del brazo, a 2 de su eje cuando en reposo estaba a 6.
        let mut p = [[6.0, -2.0, 5.0], [-3.0, -4.0, 0.0], [6.0, -1.0, 0.0], [2.0, -8.0, 0.0]];
        c.aplicar(&mut p, &mundo);
        let normal = unitario([-1.0, -1.0, 0.0]);
        assert!(punto(p[0], normal).abs() < 1e-12, "{:?} queda en el plano", p[0]);
        let hundido = 4.0 / 2f64.sqrt();
        assert!((p[0][2] - (5.0 + hundido * 0.5)).abs() < 1e-12, "{:?} sale de lado", p[0]);
        assert_eq!(p[1], [-3.0, -4.0, 0.0]);
        assert_eq!(p[2], [6.0, -1.0, 0.0]);
        assert_eq!(p[3], [6.0, -8.0, 0.0]);
        let mut derecho = [[6.0, -2.0, 5.0], [-3.0, -4.0, 0.0], [6.0, -1.0, 0.0], [6.0, -8.0, 0.0]];
        c.aplicar(&mut derecho, &[(IDENTIDAD, [0.0; 3]); 2]);
        assert_eq!(derecho[0], [6.0, -2.0, 5.0]);
    }

    #[test]
    fn rechaza_lo_que_no_sirve() {
        let json = r#"{"id": "codo", "proximal": "h", "distal": "x", "punto": [0,0,0], "hacia_proximal": [0,-1,0],
            "hacia_distal": [0,1,0], "ensancha": 1, "radio": 10, "lados": [[0, 1]]}"#;
        let c: Contacto = serde_json::from_str(json).unwrap();
        let indice = |id: &str| ["h", "a"].iter().position(|h| *h == id);
        let v = [[0.0; 3]];
        assert!(Choque::nuevo(c.clone(), indice, &v, &[]).unwrap_err().contains("«x»"));
        let mut malo = c.clone();
        malo.distal = "a".into();
        malo.lados = vec![(0, 2)];
        assert!(Choque::nuevo(malo, indice, &v, &[]).is_err());
        let mut lejos = c;
        lejos.distal = "a".into();
        lejos.lados = vec![(5, 1)];
        assert!(Choque::nuevo(lejos, indice, &v, &[]).is_err());
    }
}
