//! Eje central de un dibujo de línea: de una máscara de tinta a trazos abiertos.
//!
//! 1. Adelgazar la tinta a un esqueleto de 1 px (Guo y Hall, 1989).
//! 2. Leer el esqueleto como grafo: los nodos son extremos (1 vecino) y cruces
//!    (3 o más); las aristas, los caminos de pixeles entre ellos.
//! 3. Podar espolones: ramas cortas entre un extremo y un cruce, que salen de las
//!    puntas redondas y los grosores irregulares de la línea.
//! 4. En cada cruce, unir las ramas que siguen la misma dirección: una línea que
//!    pasa por encima de otra sigue siendo un solo trazo.
//!
//! La vecindad es la mixta (m-vecindad): un vecino en diagonal cuenta solo si no hay
//! un camino por los lados. Así una escalera de pixeles no parece un cruce.

use super::simplificar;
use crate::contorno::{Contorno, Punto};

/// Dos ramas que llegan a un cruce forman un solo trazo si el ángulo entre ellas se
/// desvía de 180° en menos de 60° (coseno 0.5).
const RECTITUD_MINIMA: f64 = 0.5;

/// Adelgaza `tinta` en su lugar hasta dejar un esqueleto conexo de 1 px de ancho.
///
/// Guo-Hall, algoritmo A1: en cada subiteración se marcan a la vez todos los pixeles
/// del borde que se pueden quitar sin romper la conexión ni acortar un extremo, y luego
/// se quitan. A diferencia de Zhang-Suen, no borra por completo las líneas diagonales
/// de 2 px de grosor.
///
/// Solo se revisa la frontera (tinta con algún vecino de papel): un pixel rodeado de
/// tinta nunca se borra. Al borrar uno, sus vecinos entran a la frontera. Así una
/// mancha grande no se recorre entera en cada pasada.
pub fn adelgazar(tinta: &mut [bool], ancho: usize, alto: usize) {
    let tablas = [tabla(0), tabla(1)];
    let mut en_frontera = vec![false; tinta.len()];
    let mut frontera: Vec<usize> = Vec::new();
    for i in 0..tinta.len() {
        if tinta[i] && codigo(tinta, ancho, alto, i) != u8::MAX {
            en_frontera[i] = true;
            frontera.push(i);
        }
    }
    let mut marcados = Vec::new();
    loop {
        let mut cambio = false;
        for tabla in &tablas {
            marcados.clear();
            marcados.extend(
                frontera
                    .iter()
                    .copied()
                    .filter(|&i| tabla[codigo(tinta, ancho, alto, i) as usize]),
            );
            for &i in &marcados {
                tinta[i] = false;
            }
            cambio |= !marcados.is_empty();
            frontera.retain(|&i| tinta[i]);
            for &i in &marcados {
                en_frontera[i] = false;
                let (x, y) = ((i % ancho) as isize, (i / ancho) as isize);
                for (dx, dy) in [(0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1)] {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= ancho as isize || ny >= alto as isize {
                        continue;
                    }
                    let j = ny as usize * ancho + nx as usize;
                    if tinta[j] && !en_frontera[j] {
                        en_frontera[j] = true;
                        frontera.push(j);
                    }
                }
            }
        }
        if !cambio {
            break;
        }
    }
}

/// Los 8 vecinos de `i` como bits, empezando arriba y en sentido horario:
/// bit 0 = N, 1 = NE, 2 = E, 3 = SE, 4 = S, 5 = SO, 6 = O, 7 = NO. Fuera de la imagen es papel.
fn codigo(tinta: &[bool], ancho: usize, alto: usize, i: usize) -> u8 {
    const DESPL: [(isize, isize); 8] = [(0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1)];
    let (x, y) = ((i % ancho) as isize, (i / ancho) as isize);
    let mut c = 0;
    for (b, (dx, dy)) in DESPL.iter().enumerate() {
        let (nx, ny) = (x + dx, y + dy);
        if nx >= 0 && ny >= 0 && nx < ancho as isize && ny < alto as isize && tinta[ny as usize * ancho + nx as usize] {
            c |= 1 << b;
        }
    }
    c
}

/// Tabla de borrado de Guo-Hall para la subiteración `paso` (0 o 1).
fn tabla(paso: usize) -> [bool; 256] {
    let mut t = [false; 256];
    for (codigo, borrar) in t.iter_mut().enumerate() {
        // p2 = N, p3 = NE, p4 = E, p5 = SE, p6 = S, p7 = SO, p8 = O, p9 = NO.
        let p = |k: usize| (codigo >> (k - 2)) & 1 == 1;
        let (p2, p3, p4, p5, p6, p7, p8, p9) = (p(2), p(3), p(4), p(5), p(6), p(7), p(8), p(9));
        let c = (!p2 && (p3 || p4)) as u8
            + (!p4 && (p5 || p6)) as u8
            + (!p6 && (p7 || p8)) as u8
            + (!p8 && (p9 || p2)) as u8;
        let n1 = (p9 || p2) as u8 + (p3 || p4) as u8 + (p5 || p6) as u8 + (p7 || p8) as u8;
        let n2 = (p2 || p3) as u8 + (p4 || p5) as u8 + (p6 || p7) as u8 + (p8 || p9) as u8;
        let n = n1.min(n2);
        let m = if paso == 0 {
            (p6 || p7 || !p9) && p8
        } else {
            (p2 || p3 || !p5) && p4
        };
        *borrar = c == 1 && (2..=3).contains(&n) && !m;
    }
    t
}

struct Grafo<'a> {
    esq: &'a [bool],
    ancho: usize,
    alto: usize,
}

impl Grafo<'_> {
    fn en(&self, x: isize, y: isize) -> bool {
        x >= 0
            && y >= 0
            && x < self.ancho as isize
            && y < self.alto as isize
            && self.esq[y as usize * self.ancho + x as usize]
    }

    /// Vecinos en m-vecindad, en orden fijo.
    fn vecinos(&self, i: usize) -> Vec<usize> {
        let (x, y) = ((i % self.ancho) as isize, (i / self.ancho) as isize);
        let indice = |dx: isize, dy: isize| ((y + dy) as usize) * self.ancho + (x + dx) as usize;
        let mut v = Vec::with_capacity(4);
        for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
            if self.en(x + dx, y + dy) {
                v.push(indice(dx, dy));
            }
        }
        for (dx, dy) in [(1, -1), (1, 1), (-1, 1), (-1, -1)] {
            if self.en(x + dx, y + dy) && !self.en(x + dx, y) && !self.en(x, y + dy) {
                v.push(indice(dx, dy));
            }
        }
        v
    }

    fn punto(&self, i: usize) -> Punto {
        [(i % self.ancho) as f64 + 0.5, (i / self.ancho) as f64 + 0.5]
    }
}

struct Arista {
    pixeles: Vec<usize>,
    /// Nodo en cada extremo; `None` en un lazo sin nodos.
    nodos: [Option<u32>; 2],
}

/// Radio de la tinta en cada pixel: distancia al papel más cercano, en pixeles
/// (chamfer 3-4: pasos de 3 por lado y 4 por diagonal, en enteros, luego entre 3).
/// Fuera de la imagen cuenta como papel. En el papel vale 0.
pub fn radios(tinta: &[bool], ancho: usize, alto: usize) -> Vec<f64> {
    const LEJOS: u32 = u32::MAX / 2;
    let mut d: Vec<u32> = tinta.iter().map(|&t| if t { LEJOS } else { 0 }).collect();
    let en = |d: &[u32], x: isize, y: isize| -> u32 {
        if x < 0 || y < 0 || x >= ancho as isize || y >= alto as isize {
            0
        } else {
            d[y as usize * ancho + x as usize]
        }
    };
    for y in 0..alto as isize {
        for x in 0..ancho as isize {
            let i = y as usize * ancho + x as usize;
            if d[i] > 0 {
                let m = (en(&d, x - 1, y) + 3)
                    .min(en(&d, x, y - 1) + 3)
                    .min(en(&d, x - 1, y - 1) + 4)
                    .min(en(&d, x + 1, y - 1) + 4);
                d[i] = d[i].min(m);
            }
        }
    }
    for y in (0..alto as isize).rev() {
        for x in (0..ancho as isize).rev() {
            let i = y as usize * ancho + x as usize;
            if d[i] > 0 {
                let m = (en(&d, x + 1, y) + 3)
                    .min(en(&d, x, y + 1) + 3)
                    .min(en(&d, x + 1, y + 1) + 4)
                    .min(en(&d, x - 1, y + 1) + 4);
                d[i] = d[i].min(m);
            }
        }
    }
    d.iter().map(|&v| v as f64 / 3.0).collect()
}

/// Largo mínimo de cualquier trazo, en pixeles.
const LARGO_MINIMO: f64 = 3.0;

/// Trazos del esqueleto. `radio` es el de la tinta original (`radios`), y da la escala
/// local de cada decisión:
/// - Un espolón (rama de un extremo a un cruce) se poda si mide menos de 2 radios del
///   cruce: es lo que sobresale una esquina redondeada, no una rama de verdad.
/// - Un segmento suelto o un lazo se quita si mide menos de 2 veces su radio mayor.
/// - La dirección de cada rama en un cruce se mide a 4 radios de distancia, para
///   salir de la mancha del cruce.
pub fn trazos(esq: &[bool], ancho: usize, alto: usize, radio: &[f64], tolerancia: f64) -> Vec<Contorno> {
    let g = Grafo { esq, ancho, alto };
    let grado: Vec<u8> = (0..esq.len())
        .map(|i| if esq[i] { g.vecinos(i).len() as u8 } else { 0 })
        .collect();

    // Nodos: cada extremo es uno; los pixeles de cruce vecinos entre sí forman uno solo.
    let mut nodo: Vec<Option<u32>> = vec![None; esq.len()];
    let mut nodos = 0u32;
    for i in 0..esq.len() {
        if !esq[i] || grado[i] == 2 || grado[i] == 0 || nodo[i].is_some() {
            continue;
        }
        nodo[i] = Some(nodos);
        if grado[i] >= 3 {
            let mut pila = vec![i];
            while let Some(j) = pila.pop() {
                for v in g.vecinos(j) {
                    if grado[v] >= 3 && nodo[v].is_none() {
                        nodo[v] = Some(nodos);
                        pila.push(v);
                    }
                }
            }
        }
        nodos += 1;
    }

    // Aristas entre nodos.
    let mut aristas = Vec::new();
    let mut visto = vec![false; esq.len()];
    let mut directas = std::collections::HashSet::new();
    for i in 0..esq.len() {
        let Some(n) = nodo[i] else { continue };
        for v in g.vecinos(i) {
            match nodo[v] {
                Some(m) if m == n => continue,
                Some(m) => {
                    if directas.insert((i.min(v), i.max(v))) {
                        aristas.push(Arista {
                            pixeles: vec![i, v],
                            nodos: [Some(n), Some(m)],
                        });
                    }
                    continue;
                }
                None if visto[v] => continue,
                None => {}
            }
            let mut pixeles = vec![i, v];
            visto[v] = true;
            let (mut previo, mut actual) = (i, v);
            let fin = loop {
                let Some(sig) = g.vecinos(actual).into_iter().find(|&w| w != previo) else {
                    break None;
                };
                pixeles.push(sig);
                if nodo[sig].is_some() {
                    break nodo[sig];
                }
                if visto[sig] {
                    break None;
                }
                visto[sig] = true;
                (previo, actual) = (actual, sig);
            };
            aristas.push(Arista {
                pixeles,
                nodos: [Some(n), fin],
            });
        }
    }
    // Lazos cerrados sin nodos (una "o" suelta).
    let mut lazos = Vec::new();
    for i in 0..esq.len() {
        if !esq[i] || grado[i] != 2 || visto[i] || nodo[i].is_some() {
            continue;
        }
        let mut pixeles = vec![i];
        visto[i] = true;
        let (mut previo, mut actual) = (i, g.vecinos(i)[0]);
        while actual != i && !visto[actual] {
            visto[actual] = true;
            pixeles.push(actual);
            let sig = g.vecinos(actual).into_iter().find(|&w| w != previo).unwrap_or(i);
            (previo, actual) = (actual, sig);
        }
        lazos.push(pixeles);
    }

    // Poda: espolones (extremo a cruce) y segmentos sueltos (extremo a extremo) cortos.
    let contar = |aristas: &[Arista]| {
        let mut ext = vec![0u32; nodos as usize];
        for a in aristas {
            for n in a.nodos.iter().flatten() {
                ext[*n as usize] += 1;
            }
        }
        ext
    };
    let ext = contar(&aristas);
    let radio_mayor = |px: &[usize]| px.iter().map(|&i| radio[i]).fold(0.0, f64::max);
    aristas.retain(|a| {
        let largo = a.pixeles.len() as f64 - 1.0;
        let es_extremo = |n: Option<u32>| n.is_some_and(|n| ext[n as usize] == 1);
        let limite = match (es_extremo(a.nodos[0]), es_extremo(a.nodos[1])) {
            (true, true) => 2.0 * radio_mayor(&a.pixeles),
            (true, false) => 2.0 * radio[*a.pixeles.last().unwrap()],
            (false, true) => 2.0 * radio[a.pixeles[0]],
            (false, false) => return true,
        };
        largo >= limite.max(LARGO_MINIMO)
    });
    lazos.retain(|l| l.len() as f64 >= (2.0 * radio_mayor(l)).max(LARGO_MINIMO));

    // Unir ramas en cada nodo: siempre si quedan dos, por rectitud si son más.
    let ext = contar(&aristas);
    let mut por_nodo: Vec<Vec<usize>> = vec![Vec::new(); nodos as usize];
    for (k, a) in aristas.iter().enumerate() {
        for lado in 0..2 {
            if let Some(n) = a.nodos[lado] {
                por_nodo[n as usize].push(k * 2 + lado);
            }
        }
    }
    let direccion = |extremo: usize| -> Punto {
        let a = &aristas[extremo / 2];
        let px = &a.pixeles;
        let cruce = if extremo.is_multiple_of(2) {
            px[0]
        } else {
            px[px.len() - 1]
        };
        let alcance = (4.0 * radio[cruce]).round().clamp(3.0, 24.0) as usize;
        let (origen, destino) = if extremo.is_multiple_of(2) {
            (px[0], px[alcance.min(px.len() - 1)])
        } else {
            (px[px.len() - 1], px[px.len() - 1 - alcance.min(px.len() - 1)])
        };
        let (o, d) = (g.punto(origen), g.punto(destino));
        let (dx, dy) = (d[0] - o[0], d[1] - o[1]);
        let largo = (dx * dx + dy * dy).sqrt();
        if largo > 0.0 {
            [dx / largo, dy / largo]
        } else {
            [0.0, 0.0]
        }
    };
    let mut pareja: Vec<Option<usize>> = vec![None; aristas.len() * 2];
    for (n, extremos) in por_nodo.iter().enumerate() {
        if extremos.len() < 2 {
            continue;
        }
        let dirs: Vec<Punto> = extremos.iter().map(|&e| direccion(e)).collect();
        let mut pares = Vec::new();
        for a in 0..extremos.len() {
            for b in a + 1..extremos.len() {
                let rectitud = -(dirs[a][0] * dirs[b][0] + dirs[a][1] * dirs[b][1]);
                pares.push((rectitud, a, b));
            }
        }
        pares.sort_by(|x, y| y.0.total_cmp(&x.0).then((x.1, x.2).cmp(&(y.1, y.2))));
        for (rectitud, a, b) in pares {
            let (ea, eb) = (extremos[a], extremos[b]);
            if pareja[ea].is_none() && pareja[eb].is_none() && (ext[n] == 2 || rectitud >= RECTITUD_MINIMA) {
                pareja[ea] = Some(eb);
                pareja[eb] = Some(ea);
            }
        }
    }

    // Encadenar aristas por sus parejas: primero desde extremos libres (abiertas),
    // luego lo que queda, que son ciclos.
    let mut usada = vec![false; aristas.len()];
    let mut cadenas: Vec<(Vec<usize>, bool)> = Vec::new();
    for fase in 0..2 {
        for inicio in 0..aristas.len() * 2 {
            if usada[inicio / 2] || (fase == 0 && pareja[inicio].is_some()) {
                continue;
            }
            let mut pixeles: Vec<usize> = Vec::new();
            let mut extremo = inicio;
            loop {
                usada[extremo / 2] = true;
                let px = &aristas[extremo / 2].pixeles;
                let tramo: Box<dyn Iterator<Item = &usize>> = if extremo.is_multiple_of(2) {
                    Box::new(px.iter())
                } else {
                    Box::new(px.iter().rev())
                };
                for &p in tramo {
                    if pixeles.last() != Some(&p) {
                        pixeles.push(p);
                    }
                }
                match pareja[extremo ^ 1] {
                    Some(sig) if !usada[sig / 2] => extremo = sig,
                    _ => break,
                }
            }
            cadenas.push((pixeles, fase == 1));
        }
    }
    cadenas.extend(lazos.into_iter().map(|l| (l, true)));

    cadenas
        .into_iter()
        .filter_map(|(mut pixeles, cerrado)| {
            if cerrado && pixeles.len() > 1 && pixeles.first() == pixeles.last() {
                pixeles.pop();
            }
            let mut puntos: Vec<Punto> = pixeles.iter().map(|&i| g.punto(i)).collect();
            for _ in 0..PASADAS_SUAVIZADO {
                suavizar(&mut puntos, cerrado);
            }
            let puntos = if cerrado {
                simplificar::cerrada(&puntos, tolerancia)
            } else {
                simplificar::abierta(&puntos, tolerancia)
            };
            let cerrado = cerrado && puntos.len() >= 3;
            (puntos.len() >= 2).then_some(Contorno { puntos, cerrado })
        })
        .collect()
}

/// Pasadas del filtro [1 2 1]/4 sobre la cadena de pixeles antes de simplificar.
/// Quitan la escalera de pixel del esqueleto sin mover las curvas de verdad: dos
/// pasadas equivalen a un promedio de 5 puntos con pesos 1 4 6 4 1.
const PASADAS_SUAVIZADO: usize = 2;

/// Promedia cada punto con sus vecinos ([1 2 1]/4). En una cadena abierta los
/// extremos no se mueven.
fn suavizar(puntos: &mut [Punto], cerrado: bool) {
    let n = puntos.len();
    if n < 3 {
        return;
    }
    let original = puntos.to_vec();
    let rango = if cerrado { 0..n } else { 1..n - 1 };
    for i in rango {
        let (a, b, c) = (original[(i + n - 1) % n], original[i], original[(i + 1) % n]);
        puntos[i] = [(a[0] + 2.0 * b[0] + c[0]) / 4.0, (a[1] + 2.0 * b[1] + c[1]) / 4.0];
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn mascara(filas: &[&str]) -> (Vec<bool>, usize, usize) {
        let ancho = filas[0].len();
        (
            filas.iter().flat_map(|f| f.bytes().map(|b| b == b'#')).collect(),
            ancho,
            filas.len(),
        )
    }

    #[test]
    fn barra_gruesa_queda_en_una_linea() {
        let (mut m, w, h) = mascara(&[
            "............",
            ".##########.",
            ".##########.",
            ".##########.",
            "............",
        ]);
        adelgazar(&mut m, w, h);
        let filas: Vec<usize> = (0..h).filter(|y| (0..w).any(|x| m[y * w + x])).collect();
        assert_eq!(filas, [2]);
        let t = trazos(&m, w, h, &radios(&m, w, h), 0.5);
        assert_eq!(t.len(), 1);
        assert!(!t[0].cerrado);
        assert_eq!(t[0].puntos.len(), 2);
    }

    #[test]
    fn diagonal_de_dos_px_no_desaparece() {
        let filas: Vec<String> = (0..12)
            .map(|y| (0..12).map(|x| if x == y || x == y + 1 { '#' } else { '.' }).collect())
            .collect();
        let filas: Vec<&str> = filas.iter().map(String::as_str).collect();
        let (mut m, w, h) = mascara(&filas);
        adelgazar(&mut m, w, h);
        assert!(m.iter().filter(|&&b| b).count() >= 10);
    }

    #[test]
    fn cruz_da_dos_trazos_rectos() {
        let filas: Vec<String> = (0..21)
            .map(|y| (0..21).map(|x| if x == 10 || y == 10 { '#' } else { '.' }).collect())
            .collect();
        let filas: Vec<&str> = filas.iter().map(String::as_str).collect();
        let (m, w, h) = mascara(&filas);
        let t = trazos(&m, w, h, &radios(&m, w, h), 0.5);
        assert_eq!(t.len(), 2, "{t:?}");
        for c in &t {
            assert_eq!(c.puntos.len(), 2);
            let (a, b) = (c.puntos[0], c.puntos[1]);
            assert!(a[0] == b[0] || a[1] == b[1], "{c:?}");
        }
    }

    #[test]
    fn anillo_es_un_trazo_cerrado() {
        let (m, w, h) = mascara(&[".....", ".###.", ".#.#.", ".###.", "....."]);
        let t = trazos(&m, w, h, &radios(&m, w, h), 0.0);
        assert_eq!(t.len(), 1);
        assert!(t[0].cerrado);
    }

    #[test]
    fn radio_es_la_distancia_al_papel() {
        let (m, w, h) = mascara(&[".......", ".#####.", ".#####.", ".#####.", "......."]);
        let r = radios(&m, w, h);
        assert_eq!(r[0], 0.0);
        assert_eq!(r[w + 1], 1.0);
        assert_eq!(r[2 * w + 3], 2.0);
    }

    #[test]
    fn espolon_corto_se_poda() {
        // Una línea larga con una rama de 2 px hacia arriba.
        let (m, w, h) = mascara(&["..........", ".....#....", ".....#....", "##########"]);
        let t = trazos(&m, w, h, &radios(&m, w, h), 0.5);
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(t[0].puntos, [[0.5, 3.5], [9.5, 3.5]]);
    }
}
