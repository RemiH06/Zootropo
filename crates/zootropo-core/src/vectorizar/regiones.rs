//! Regiones: componentes conexas de pixeles de la misma clase, limpieza de manchas
//! chicas y trazado de sus bordes.
//!
//! El borde se sigue sobre las esquinas de los pixeles (las grietas entre ellos), no
//! sobre sus centros: el polígono resultante encierra exactamente los pixeles de la
//! región, y dos regiones vecinas comparten el mismo borde.

/// Etiqueta de componente por pixel, más la clase y el área de cada componente.
pub struct Etiquetas {
    pub ancho: usize,
    pub alto: usize,
    pub etiqueta: Vec<u32>,
    pub clase: Vec<u8>,
    pub area: Vec<u32>,
}

/// Componentes conexas por clase. `ocho(c)` dice si la clase `c` se conecta también
/// por las diagonales (8-vecindad) o solo por los lados (4-vecindad).
///
/// Las etiquetas salen en orden de primera aparición recorriendo filas de arriba abajo,
/// así que el primer pixel de cada una es su pixel más alto y, en empate, el más a la
/// izquierda.
pub fn etiquetar(clases: &[u8], ancho: usize, alto: usize, ocho: impl Fn(u8) -> bool) -> Etiquetas {
    const SIN: u32 = u32::MAX;
    let mut etiqueta = vec![SIN; clases.len()];
    let (mut clase, mut area) = (Vec::new(), Vec::new());
    let mut pila = Vec::new();
    for inicio in 0..clases.len() {
        if etiqueta[inicio] != SIN {
            continue;
        }
        let id = clase.len() as u32;
        let c = clases[inicio];
        let diagonales = ocho(c);
        let mut cuenta = 0u32;
        etiqueta[inicio] = id;
        pila.push(inicio);
        while let Some(i) = pila.pop() {
            cuenta += 1;
            let (x, y) = ((i % ancho) as isize, (i / ancho) as isize);
            for (dx, dy) in VECINOS_8 {
                if !diagonales && dx != 0 && dy != 0 {
                    continue;
                }
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= ancho as isize || ny >= alto as isize {
                    continue;
                }
                let j = ny as usize * ancho + nx as usize;
                if etiqueta[j] == SIN && clases[j] == c {
                    etiqueta[j] = id;
                    pila.push(j);
                }
            }
        }
        clase.push(c);
        area.push(cuenta);
    }
    Etiquetas {
        ancho,
        alto,
        etiqueta,
        clase,
        area,
    }
}

const VECINOS_8: [(isize, isize); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1)];

impl Etiquetas {
    /// Une cada componente de menos de `area_minima` pixeles a la vecina con la que
    /// comparte más borde, de la más chica a la más grande. Quita el ruido del umbral y
    /// de la cuantización sin dejar huecos. Vuelve a numerar las etiquetas en orden de
    /// primera aparición.
    pub fn absorber_chicas(&mut self, area_minima: u32) {
        let n = self.area.len();
        let mut chicas: Vec<u32> = (0..n as u32).filter(|&e| self.area[e as usize] < area_minima).collect();
        if chicas.is_empty() {
            return;
        }
        chicas.sort_by_key(|&e| (self.area[e as usize], e));

        // Pixeles de cada etiqueta (solo hacen falta los de las que pueden crecer y absorberse).
        let mut pixeles: Vec<Vec<u32>> = vec![Vec::new(); n];
        for (i, &e) in self.etiqueta.iter().enumerate() {
            if self.area[e as usize] < area_minima {
                pixeles[e as usize].push(i as u32);
            }
        }
        let mut padre: Vec<u32> = (0..n as u32).collect();
        let raiz = |padre: &mut Vec<u32>, mut e: u32| {
            while padre[e as usize] != e {
                let abuelo = padre[padre[e as usize] as usize];
                padre[e as usize] = abuelo;
                e = abuelo;
            }
            e
        };
        let mut vecinas: Vec<(u32, u32)> = Vec::new();
        for e in chicas {
            let r = raiz(&mut padre, e);
            if self.area[r as usize] >= area_minima {
                continue;
            }
            vecinas.clear();
            for &i in &pixeles[r as usize] {
                let (x, y) = (i as usize % self.ancho, i as usize / self.ancho);
                for (dx, dy) in VECINOS_8.iter().take(4) {
                    let (nx, ny) = (x as isize + dx, y as isize + dy);
                    if nx < 0 || ny < 0 || nx >= self.ancho as isize || ny >= self.alto as isize {
                        continue;
                    }
                    let otra = raiz(&mut padre, self.etiqueta[ny as usize * self.ancho + nx as usize]);
                    if otra != r {
                        match vecinas.iter_mut().find(|(v, _)| *v == otra) {
                            Some((_, c)) => *c += 1,
                            None => vecinas.push((otra, 1)),
                        }
                    }
                }
            }
            // Más borde compartido; en empate, la etiqueta menor.
            let Some(&(destino, _)) = vecinas.iter().max_by_key(|(v, c)| (*c, std::cmp::Reverse(*v))) else {
                continue;
            };
            padre[r as usize] = destino;
            self.area[destino as usize] += self.area[r as usize];
            let movidos = std::mem::take(&mut pixeles[r as usize]);
            // Una vecina grande nunca se absorbe: no necesita lista de pixeles.
            if !pixeles[destino as usize].is_empty() {
                pixeles[destino as usize].extend(movidos);
            }
        }

        // Renumerar en orden de primera aparición.
        let mut nueva = vec![u32::MAX; n];
        let (mut clase, mut area) = (Vec::new(), Vec::new());
        for i in 0..self.etiqueta.len() {
            let r = raiz(&mut padre, self.etiqueta[i]) as usize;
            if nueva[r] == u32::MAX {
                nueva[r] = clase.len() as u32;
                clase.push(self.clase[r]);
                area.push(self.area[r]);
            }
            self.etiqueta[i] = nueva[r];
        }
        self.clase = clase;
        self.area = area;
    }

    fn en(&self, x: isize, y: isize) -> Option<u32> {
        if x < 0 || y < 0 || x >= self.ancho as isize || y >= self.alto as isize {
            None
        } else {
            Some(self.etiqueta[y as usize * self.ancho + x as usize])
        }
    }

    /// ¿Hay borde de la etiqueta `e` saliendo de la esquina (x, y) en la dirección `d`?
    /// Se camina con la región a la derecha (en pantalla, con y hacia abajo).
    fn borde(&self, x: isize, y: isize, d: usize, e: u32) -> bool {
        // (pixel a la derecha, pixel a la izquierda) de cada dirección: E, S, O, N.
        let (derecha, izquierda) = match d {
            0 => ((x, y), (x, y - 1)),
            1 => ((x - 1, y), (x, y)),
            2 => ((x - 1, y - 1), (x - 1, y)),
            _ => ((x, y - 1), (x - 1, y - 1)),
        };
        self.en(derecha.0, derecha.1) == Some(e) && self.en(izquierda.0, izquierda.1) != Some(e)
    }

    /// Bordes de cada etiqueta como lazos cerrados de esquinas de pixel. Por etiqueta,
    /// el primer lazo es el exterior (horario en pantalla) y los demás son huecos.
    ///
    /// En una esquina donde la región se toca solo en diagonal se gira a la derecha:
    /// cada lazo rodea una región conexa por los lados, igual que en `etiquetar` con
    /// 4-vecindad.
    pub fn bordes(&self) -> Vec<Vec<Vec<[i32; 2]>>> {
        const PASO: [(isize, isize); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
        let ancho_v = self.ancho + 1;
        // Un bit por dirección por esquina: arista ya recorrida.
        let mut visto = vec![0u8; ancho_v * (self.alto + 1)];
        let mut lazos: Vec<Vec<Vec<[i32; 2]>>> = vec![Vec::new(); self.area.len()];
        for y in 0..self.alto as isize {
            for x in 0..self.ancho as isize {
                let e = self.etiqueta[y as usize * self.ancho + x as usize];
                // Todo lazo tiene alguna arista hacia el este: el borde superior de un pixel.
                if visto[y as usize * ancho_v + x as usize] & 1 != 0 || !self.borde(x, y, 0, e) {
                    continue;
                }
                let mut lazo = Vec::new();
                let (mut vx, mut vy, mut d) = (x, y, 0usize);
                loop {
                    visto[vy as usize * ancho_v + vx as usize] |= 1 << d;
                    lazo.push([vx as i32, vy as i32]);
                    vx += PASO[d].0;
                    vy += PASO[d].1;
                    // Derecha, recto, izquierda; nunca de regreso.
                    d = [(d + 1) % 4, d, (d + 3) % 4]
                        .into_iter()
                        .find(|&nd| self.borde(vx, vy, nd, e))
                        .expect("un borde de región siempre continúa");
                    if (vx, vy, d) == (x, y, 0) {
                        break;
                    }
                }
                lazos[e as usize].push(lazo);
            }
        }
        lazos
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn de_texto(filas: &[&str]) -> (Vec<u8>, usize, usize) {
        let ancho = filas[0].len();
        let clases = filas.iter().flat_map(|f| f.bytes().map(|b| b - b'0')).collect();
        (clases, ancho, filas.len())
    }

    /// Área encerrada por un lazo (fórmula del zapato); positiva si es horario en pantalla.
    fn area(lazo: &[[i32; 2]]) -> i64 {
        let n = lazo.len();
        (0..n)
            .map(|i| {
                let (a, b) = (lazo[i], lazo[(i + 1) % n]);
                a[0] as i64 * b[1] as i64 - b[0] as i64 * a[1] as i64
            })
            .sum::<i64>()
            / 2
    }

    #[test]
    fn anillo_tiene_exterior_y_hueco() {
        let (c, w, h) = de_texto(&["00000", "01110", "01010", "01110", "00000"]);
        let et = etiquetar(&c, w, h, |_| false);
        assert_eq!(et.area.len(), 3); // fondo, anillo, centro
        let bordes = et.bordes();
        let anillo = &bordes[1];
        assert_eq!(anillo.len(), 2);
        assert_eq!(area(&anillo[0]), 9);
        assert_eq!(area(&anillo[1]), -1);
        // El centro tiene un solo lazo que recorre el hueco al revés.
        assert_eq!(area(&bordes[2][0]), 1);
    }

    #[test]
    fn diagonal_no_conecta_en_cuatro() {
        let (c, w, h) = de_texto(&["10", "01"]);
        let et = etiquetar(&c, w, h, |_| false);
        assert_eq!(et.area.len(), 4);
        let et8 = etiquetar(&c, w, h, |k| k == 1);
        assert_eq!(et8.area, [2, 1, 1]);
        // Cada pixel suelto tiene su propio lazo de área 1.
        for lazos in et.bordes() {
            assert_eq!(lazos.len(), 1);
            assert_eq!(area(&lazos[0]), 1);
        }
    }

    #[test]
    fn manchas_chicas_se_absorben() {
        let (c, w, h) = de_texto(&["000000", "020000", "000110", "000110", "000000"]);
        let mut et = etiquetar(&c, w, h, |_| false);
        assert_eq!(et.area.len(), 3);
        et.absorber_chicas(2);
        assert_eq!(et.area, [26, 4]);
        assert_eq!(et.clase, [0, 1]);
        assert_eq!(et.etiqueta[w + 1], 0);
    }

    #[test]
    fn absorcion_en_cadena() {
        // El centro (2) cae en el anillo (3), que crece a 9; el fondo (6) cae en él.
        let (c, w, h) = de_texto(&["03330", "03230", "03330"]);
        let mut et = etiquetar(&c, w, h, |_| false);
        et.absorber_chicas(10);
        assert_eq!(et.area, [15]);
        assert_eq!(et.clase, [3]);
    }
}
