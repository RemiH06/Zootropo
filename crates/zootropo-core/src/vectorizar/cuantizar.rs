//! Cuantización de color: reduce la imagen a una paleta de N colores como máximo (RF-03).
//!
//! 1. Histograma de 15 bits (5 por canal): 32 768 cubetas, cada una con cuántos
//!    pixeles cayeron y la suma exacta de sus colores.
//! 2. N semillas por maximin ponderado: la cubeta más pesada y luego, una a una, la de
//!    más peso × distancia² a la semilla más cercana.
//! 3. k-means (Lloyd) sobre las cubetas, partiendo de esas semillas.
//!
//! No hay azar ni orden de hash: mismas entradas, misma paleta. Solo usa suma, resta,
//! multiplicación y división de `f64`, que dan los mismos bits en cualquier plataforma.

use crate::raster::Imagen;

/// Índice de los pixeles con alfa < 128: no pertenecen a ningún color.
pub const TRANSPARENTE: u8 = u8::MAX;

/// Iteraciones de k-means como máximo; casi siempre converge antes.
const ITERACIONES: usize = 16;

pub struct Cuantizada {
    pub paleta: Vec<[u8; 3]>,
    /// Índice en `paleta` por pixel, o `TRANSPARENTE`.
    pub indices: Vec<u8>,
}

struct Cubeta {
    /// Índice de 15 bits.
    id: usize,
    /// Promedio exacto de los colores que cayeron aquí.
    color: [f64; 3],
    peso: f64,
}

fn cubeta(p: [u8; 4]) -> usize {
    ((p[0] as usize >> 3) << 10) | ((p[1] as usize >> 3) << 5) | (p[2] as usize >> 3)
}

fn distancia2(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

/// Índice del centro más cercano; en empate gana el menor.
fn mas_cercano(color: [f64; 3], centros: &[[f64; 3]]) -> usize {
    let mut mejor = 0;
    for (i, c) in centros.iter().enumerate().skip(1) {
        if distancia2(color, *c) < distancia2(color, centros[mejor]) {
            mejor = i;
        }
    }
    mejor
}

fn promedio(cubetas: &[&Cubeta]) -> [f64; 3] {
    let mut suma = [0.0; 3];
    let mut peso = 0.0;
    for c in cubetas {
        for (s, v) in suma.iter_mut().zip(c.color) {
            *s += v * c.peso;
        }
        peso += c.peso;
    }
    suma.map(|s| s / peso)
}

pub fn cuantizar(img: &Imagen, n: usize) -> Cuantizada {
    assert!((1..TRANSPARENTE as usize).contains(&n));
    let mut cuenta = vec![0u64; 1 << 15];
    let mut sumas = vec![[0u64; 3]; 1 << 15];
    for p in &img.pixeles {
        if p[3] >= 128 {
            let i = cubeta(*p);
            cuenta[i] += 1;
            for k in 0..3 {
                sumas[i][k] += p[k] as u64;
            }
        }
    }
    let cubetas: Vec<Cubeta> = (0..1 << 15)
        .filter(|&i| cuenta[i] > 0)
        .map(|i| Cubeta {
            id: i,
            color: sumas[i].map(|s| s as f64 / cuenta[i] as f64),
            peso: cuenta[i] as f64,
        })
        .collect();
    if cubetas.is_empty() {
        return Cuantizada {
            paleta: Vec::new(),
            indices: vec![TRANSPARENTE; img.pixeles.len()],
        };
    }

    let mut centros = semillas(&cubetas, n);

    // k-means: asignar cada cubeta a su centro y mover cada centro al promedio.
    let mut asignacion = vec![usize::MAX; cubetas.len()];
    for _ in 0..ITERACIONES {
        let mut cambio = false;
        for (a, c) in asignacion.iter_mut().zip(&cubetas) {
            let nuevo = mas_cercano(c.color, &centros);
            cambio |= *a != nuevo;
            *a = nuevo;
        }
        if !cambio {
            break;
        }
        for (k, centro) in centros.iter_mut().enumerate() {
            let miembros: Vec<&Cubeta> = cubetas
                .iter()
                .zip(&asignacion)
                .filter(|(_, a)| **a == k)
                .map(|(c, _)| c)
                .collect();
            // Un centro sin cubetas se queda donde estaba.
            if !miembros.is_empty() {
                *centro = promedio(&miembros);
            }
        }
    }
    for (a, c) in asignacion.iter_mut().zip(&cubetas) {
        *a = mas_cercano(c.color, &centros);
    }

    // Paleta final sin centros vacíos, en el orden de los centros.
    let mut usado = vec![false; centros.len()];
    for a in &asignacion {
        usado[*a] = true;
    }
    let mut nuevo_indice = vec![TRANSPARENTE; centros.len()];
    let mut paleta = Vec::new();
    for (k, c) in centros.iter().enumerate() {
        if usado[k] {
            nuevo_indice[k] = paleta.len() as u8;
            paleta.push(c.map(|v| v.round().clamp(0.0, 255.0) as u8));
        }
    }
    let mut de_cubeta = vec![TRANSPARENTE; 1 << 15];
    for (a, c) in asignacion.iter().zip(&cubetas) {
        de_cubeta[c.id] = nuevo_indice[*a];
    }
    let indices = img
        .pixeles
        .iter()
        .map(|p| {
            if p[3] >= 128 {
                de_cubeta[cubeta(*p)]
            } else {
                TRANSPARENTE
            }
        })
        .collect();
    Cuantizada { paleta, indices }
}

/// Centros iniciales por maximin ponderado (k-means++ sin azar): primero la cubeta
/// más pesada; después, la que tenga más peso × distancia² a su centro más cercano.
/// Las mezclas del antialias pesan poco y quedan cerca de dos colores, así que no
/// ganan lugar en la paleta frente a una región de color propio.
fn semillas(cubetas: &[Cubeta], n: usize) -> Vec<[f64; 3]> {
    let mut primera = 0;
    for (i, c) in cubetas.iter().enumerate() {
        if c.peso > cubetas[primera].peso {
            primera = i;
        }
    }
    let mut centros = vec![cubetas[primera].color];
    let mut cercania: Vec<f64> = cubetas.iter().map(|c| distancia2(c.color, centros[0])).collect();
    while centros.len() < n {
        let mut mejor = (0, 0.0);
        for (i, c) in cubetas.iter().enumerate() {
            if c.peso * cercania[i] > mejor.1 {
                mejor = (i, c.peso * cercania[i]);
            }
        }
        if mejor.1 == 0.0 {
            break;
        }
        let nuevo = cubetas[mejor.0].color;
        centros.push(nuevo);
        for (d, c) in cercania.iter_mut().zip(cubetas) {
            *d = d.min(distancia2(c.color, nuevo));
        }
    }
    centros
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn imagen(colores: &[[u8; 4]], repeticiones: usize) -> Imagen {
        let pixeles: Vec<[u8; 4]> = colores
            .iter()
            .flat_map(|c| std::iter::repeat_n(*c, repeticiones))
            .collect();
        Imagen {
            ancho: pixeles.len() as u32,
            alto: 1,
            pixeles,
        }
    }

    #[test]
    fn colores_exactos_cuando_caben() {
        let img = imagen(&[[255, 0, 0, 255], [0, 0, 255, 255], [250, 250, 250, 255]], 10);
        let q = cuantizar(&img, 4);
        assert_eq!(q.paleta.len(), 3);
        let mut paleta = q.paleta.clone();
        paleta.sort();
        assert_eq!(paleta, [[0, 0, 255], [250, 250, 250], [255, 0, 0]]);
        assert_eq!(q.indices[0], q.indices[9]);
        assert_ne!(q.indices[0], q.indices[10]);
    }

    #[test]
    fn nunca_mas_de_n_colores() {
        // Degradado de 256 grises.
        let colores: Vec<[u8; 4]> = (0..=255).map(|g| [g, g, g, 255]).collect();
        let img = imagen(&colores, 1);
        for n in [2, 4, 7, 16] {
            let q = cuantizar(&img, n);
            assert!(q.paleta.len() <= n, "n = {n}: {}", q.paleta.len());
            assert!(q.paleta.len() >= n - 1, "n = {n}: {}", q.paleta.len());
        }
    }

    #[test]
    fn transparentes_quedan_fuera() {
        let img = imagen(&[[0, 0, 0, 0], [10, 20, 30, 255]], 3);
        let q = cuantizar(&img, 2);
        assert_eq!(q.paleta, [[10, 20, 30]]);
        assert_eq!(&q.indices[..3], [TRANSPARENTE; 3]);
        assert_eq!(&q.indices[3..], [0; 3]);
    }
}
