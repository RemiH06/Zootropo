//! El cuadro del muñeco: proyecta las piezas, prepara sus normales y su casco, reparte
//! la caja en franjas (`franja`) y promedia las muestras de cada pixel.

use super::franja::{Pasada, franjas};
use super::muneco::{Muneco, Pieza};
use super::pose::{Camara, Mundo, Pose, Vista, mundos, normalizar};
use super::{acabado, pincel, tela};
use crate::capas::volumen::{Acabado, Rayado};
use crate::color::Rgba;
use crate::hilos;
use crate::ruido::ruido;

/// Muestras por lado de cada pixel: 3 × 3 da 10 niveles de cobertura en la orilla.
pub const MUESTREO: usize = 3;
/// El contorno se empuja hacia el fondo esta fracción del lado del muñeco, para que
/// no asome donde la superficie se ve de canto (P1).
const EMPUJE_CONTORNO: f64 = 0.004;
/// El casco solo asoma donde la superficie se ve casi de canto; las caras cuya normal
/// apunta hacia atrás más que esto (componente z) no se dibujan.
const CASCO_OCULTO: f64 = 0.5;
/// Con `rayado.color` lo que se estira puede ser solo tinta o solo claro: lo más oscuro que
/// esto no sale papel ni lo más claro negro lleno.
const MEDIO_TONO: f64 = 0.75;
/// Cajones del histograma con que se estira la oscuridad del rayado con papel.
const CAJONES: usize = 1024;
/// Radio con que se suaviza la altura que dobla el rayado, en lados del muñeco.
const SUAVE_RAYA: f64 = 0.02;
/// Lo más ancha que sale en pantalla una línea del rayado, en veces lo que mide en plano.
const TOPE_RAYA: f64 = 1.4;
/// Largo de una vuelta del temblor de la línea, en lados del muñeco.
const TEMBLOR_PASO: f64 = 0.05;

/// Luz y acabado (RF-V2-08). Los colores van sin premultiplicar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Estilo {
    /// Hacia dónde está la luz, en grados: azimut desde el frente (positivo a la
    /// derecha) y altura sobre el horizonte.
    pub luz: [f64; 2],
    /// 0 apaga las bandas (sombreado plano con el color base); si no, de 2 a 8.
    pub bandas: u32,
    pub brillo: bool,
    pub borde: bool,
    /// Grosor del contorno en pixeles de pantalla; 0 lo apaga.
    pub contorno: f64,
    /// `None`: el color de la imagen en cada punto.
    pub color: Option<Rgba>,
    /// Tinte que multiplica al color en la banda más oscura.
    pub sombra: Rgba,
    pub tinta: Rgba,
    pub acabado: Acabado,
    /// Tamaño de las pinceladas del acabado pintado: 0 sin ellas, 1 el normal.
    pub pinceladas: f64,
    /// Color de la luz del acabado pintado; `None`, un blanco apenas cálido.
    pub color_luz: Option<Rgba>,
    /// Cuánto cambia el grosor del contorno a lo largo de la línea (0 a 1).
    pub temblor: f64,
    /// Número de dibujo: el temblor cambia con él (el hervor de la línea).
    pub dibujo: u32,
    /// Con el acabado pintado, el contorno en tinta y no del color de su pieza.
    pub linea_tinta: bool,
    pub rayado: Option<Rayado>,
}

impl Default for Estilo {
    fn default() -> Self {
        Estilo {
            luz: [-40.0, 35.0],
            bandas: 3,
            brillo: true,
            borde: true,
            contorno: 3.0,
            color: Some(Rgba([242, 234, 216, 255])),
            sombra: Rgba([88, 80, 128, 255]),
            tinta: Rgba([16, 14, 20, 255]),
            acabado: Acabado::Vinilo,
            pinceladas: 0.0,
            color_luz: None,
            temblor: 0.0,
            dibujo: 0,
            linea_tinta: false,
            rayado: None,
        }
    }
}

/// Búferes del rasterizador, reusados entre cuadros.
pub struct Lienzo {
    ancho: usize,
    alto: usize,
    profundidad: Vec<f32>,
    color: Vec<[u8; 4]>,
    /// Solo con el acabado pintado, y solo la caja del muñeco.
    muestras: acabado::Muestras,
    pintura: acabado::Pintura,
    brocha: pincel::Brocha,
}

impl Lienzo {
    pub fn new(ancho: u32, alto: u32) -> Lienzo {
        let (a, h) = (ancho as usize * MUESTREO, alto as usize * MUESTREO);
        Lienzo {
            ancho: ancho as usize,
            alto: alto as usize,
            profundidad: vec![f32::NEG_INFINITY; a * h],
            color: vec![[0; 4]; a * h],
            muestras: acabado::Muestras::default(),
            pintura: acabado::Pintura::default(),
            brocha: pincel::Brocha::default(),
        }
    }

    /// Dibuja el muñeco y deja el resultado en `salida` (RGBA premultiplicado, ancho ×
    /// alto, lo que no es muñeco transparente).
    /// `poses`: una por pieza (vacío: todas quietas).
    pub fn dibujar(&mut self, muneco: &Muneco, vista: &Vista, poses: &[Pose], estilo: &Estilo, salida: &mut [u8]) {
        let camara = Camara::de(vista, muneco);
        let k = camara.k;
        let mundos = mundos(muneco, poses);
        let telas: Vec<Option<Vec<tela::Deformado>>> = muneco
            .piezas
            .iter()
            .map(|p| p.tela.map(|t| t.deformar(&p.vertices, p.pivote)))
            .collect();
        let pantallas = camara.pantallas(muneco, &mundos, &telas);
        salida.fill(0);
        let Some(caja) = self.caja(&pantallas, estilo) else {
            return;
        };
        let ancho_m = self.ancho * MUESTREO;

        let luz = {
            let (sa, ca) = libm::sincos(estilo.luz[0].to_radians());
            let (se, ce) = libm::sincos(estilo.luz[1].to_radians());
            [sa * ce, -se, ca * ce]
        };
        let medio = normalizar([luz[0], luz[1], luz[2] + 1.0]);
        let pintado = estilo.acabado == Acabado::Pintado;
        let zona = acabado::Zona { caja, ancho_m };
        let n = zona.ancho() * zona.alto() * MUESTREO * MUESTREO;
        if pintado {
            self.muestras.normal.resize(n, [0; 4]);
            self.muestras.id.clear();
            self.muestras.id.resize(n, 0);
        }
        self.muestras.raya.clear();
        if estilo.rayado.is_some() {
            self.muestras.raya.resize(n, [0.0; 4]);
        }
        let Lienzo {
            profundidad,
            color,
            muestras,
            pintura,
            brocha,
            ..
        } = self;
        let puestas = direcciones(muneco, &pantallas, &mundos, &telas, &camara);
        let cascos = if estilo.contorno > 0.0 {
            cascos(muneco, &pantallas, &mundos, &camara, estilo, luz, pintado)
        } else {
            Vec::new()
        };
        let pasada = Pasada {
            puestas: &puestas,
            cascos: &cascos,
            estilo,
            luz,
            medio,
            pintado,
            // Tamaño de las manchas del ruido, en pixeles del dibujo.
            grano: (muneco.lado * 0.035).max(1.0),
            caja,
            ancho_m,
            pieles: std::iter::once((0, 0.0))
                .chain(muneco.piezas.iter().map(|p| (p.piel, (p.sesgo * camara.k) as f32)))
                .collect(),
        };
        let franjas = franjas(profundidad, color, muestras, zona);
        hilos::repartir(franjas, |f| pasada.franja(f));

        if pintado {
            acabado::iluminar(
                muestras,
                zona,
                profundidad,
                color,
                luz,
                muneco.lado * k,
                estilo,
                pintura,
                &muneco.piezas,
            );
            if estilo.pinceladas > 0.0 {
                let trazos: Vec<_> = (0u32..)
                    .zip(&muneco.piezas)
                    .map(|(i, p)| p.trazos(muneco.lado, estilo.pinceladas, i))
                    .collect();
                brocha.pintar(&trazos, &puestas, k, zona, &muestras.id, pintura, color);
            }
            pintura.volcar(zona, color);
        }
        if let Some(r) = estilo.rayado {
            rayar(&r, muestras, zona, color, estilo.tinta.0, pintado, muneco.lado, k);
        }
        self.promedio(caja, salida);
    }

    /// La caja de pixeles que el muñeco (con su contorno) puede tocar, ya limpia; `None`
    /// si queda fuera. Solo ella se limpia y se promedia: lo de afuera no se lee en este
    /// cuadro.
    fn caja(&mut self, pantallas: &[Vec<[f64; 3]>], estilo: &Estilo) -> Option<[usize; 4]> {
        let s = MUESTREO as f64;
        let margen = estilo.contorno.max(0.0) * (1.0 + 0.7 * estilo.temblor) * s + 2.0;
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for p in pantallas.iter().flatten() {
            x0 = x0.min(p[0]);
            y0 = y0.min(p[1]);
            x1 = x1.max(p[0]);
            y1 = y1.max(p[1]);
        }
        let a_pixel = |v: f64, tope: usize| ((v / s).floor().max(0.0) as usize).min(tope);
        let caja = [
            a_pixel(x0 - margen, self.ancho),
            a_pixel(y0 - margen, self.alto),
            a_pixel(x1 + margen + s, self.ancho),
            a_pixel(y1 + margen + s, self.alto),
        ];
        if caja[0] >= caja[2] || caja[1] >= caja[3] {
            return None;
        }
        let ancho_m = self.ancho * MUESTREO;
        for y in caja[1] * MUESTREO..caja[3] * MUESTREO {
            let fila = y * ancho_m;
            self.profundidad[fila + caja[0] * MUESTREO..fila + caja[2] * MUESTREO].fill(f32::NEG_INFINITY);
            self.color[fila + caja[0] * MUESTREO..fila + caja[2] * MUESTREO].fill([0; 4]);
        }
        Some(caja)
    }

    /// Promedio de cada bloque de muestras: cobertura y color premultiplicado.
    fn promedio(&self, caja: [usize; 4], salida: &mut [u8]) {
        let ancho_m = self.ancho * MUESTREO;
        let total = (MUESTREO * MUESTREO) as u32;
        for y in caja[1]..caja[3] {
            for x in caja[0]..caja[2] {
                let mut suma = [0u32; 4];
                for sy in 0..MUESTREO {
                    let fila = (y * MUESTREO + sy) * ancho_m + x * MUESTREO;
                    // Cada muestra es opaca o vacía (ceros): ya está premultiplicada.
                    for c in &self.color[fila..fila + MUESTREO] {
                        for k in 0..4 {
                            suma[k] += c[k] as u32;
                        }
                    }
                }
                let o = (y * self.ancho + x) * 4;
                for k in 0..4 {
                    salida[o + k] = ((suma[k] + total / 2) / total) as u8;
                }
            }
        }
    }
}

/// Rayado a pluma sobre el muñeco ya iluminado (`Rayado`): donde el color quedó más
/// oscuro que el del dibujo, líneas de tinta en las coordenadas del dibujo de su pieza, así
/// siguen a la pieza al moverse. Cada línea es el corte de la pieza con un plano inclinado
/// `curva` hacia la cámara: se dobla con lo que la pieza se abulta (el sombreado de
/// contorno cruzado). La línea cubre más de su espacio hacia lo negro y, con `cruzado`,
/// entra otra familia a 90° en la mitad más oscura. `lado`: del muñeco, en pixeles de su
/// dibujo; `k`: muestras por cada uno.
#[allow(clippy::too_many_arguments)]
fn rayar(r: &Rayado, m: &acabado::Muestras, zona: acabado::Zona, color: &mut [[u8; 4]], tinta: [u8; 4], pintado: bool, lado: f64, k: f64) {
    let (seno, coseno) = libm::sincos(r.angulo.to_radians());
    let (inclina, plano) = libm::sincos(r.curva.to_radians());
    let medio = r.umbral + (1.0 - r.umbral) * 0.5;
    let ancho_z = zona.ancho() * MUESTREO;
    // La altura suavizada, pesada por lo que es muñeco: las líneas siguen la forma grande,
    // no cada pliegue ni el relieve (con la altura tal cual salían vetas de madera).
    let mut altura: Vec<[f32; 2]> = m
        .raya
        .iter()
        .map(|&[_, _, z, claro]| if claro > 0.0 { [z, 1.0] } else { [0.0; 2] })
        .collect();
    let radio = (lado * k * SUAVE_RAYA).round().max(0.0) as usize;
    acabado::difuminar(&mut altura, ancho_z, m.raya.len() / ancho_z.max(1), radio, 3);
    // Qué fracción del espacio cubre la línea: de 0 en `desde` a 0.7 en lo negro.
    let cubre = |o: f64, desde: f64| ((o - desde) / (1.0 - desde)).clamp(0.0, 1.0) * 0.7;
    // En qué línea a lo largo de (c, s) va la muestra, contando con fracción.
    let corte = |l: usize, c: f64, s: f64| {
        let ([x, y, _, _], [suma, peso]) = (m.raya[l], altura[l]);
        ((y as f64 * c - x as f64 * s) * plano + (suma / peso.max(1e-6)) as f64 * inclina) / r.espacio
    };
    // Cuánto cambia el corte de una muestra a la siguiente; de los dos lados, el menor: así
    // no cuenta el salto a otra pieza.
    let cambia = |l: usize, d: f64, c: f64, s: f64| {
        let hacia = |hay: bool, a: usize| (hay && m.raya[a][3] > 0.0).then(|| (corte(a, c, s) - d).abs());
        let eje = |antes: Option<f64>, despues: Option<f64>| antes.into_iter().chain(despues).reduce(f64::min).unwrap_or(f64::MAX);
        let x = eje(hacia(!l.is_multiple_of(ancho_z), l.wrapping_sub(1)), hacia(!(l + 1).is_multiple_of(ancho_z), l + 1));
        let y = eje(hacia(l >= ancho_z, l.wrapping_sub(ancho_z)), hacia(l + ancho_z < m.raya.len(), l + ancho_z));
        libm::hypot(x, y)
    };
    // Si la muestra cae en una línea a lo largo de (c, s) que cubre `ancho` de su espacio.
    // Donde la pieza queda casi paralela a los planos (la punta de un codo, una frente) una
    // sola línea la cubriría entera: ahí se afina hasta desaparecer, como quien levanta la
    // pluma. Con el cuadrado, su ancho en pantalla llega a `TOPE_RAYA` y de ahí baja a 0.
    let en_plano = plano / (r.espacio * k);
    let en_linea = |l: usize, c: f64, s: f64, ancho: f64| {
        let d = corte(l, c, s);
        let lejos = (d - d.floor() - 0.5).abs() * 2.0;
        lejos < ancho && lejos < ancho * (TOPE_RAYA * cambia(l, d, c, s) / en_plano).powi(2)
    };
    // Primera pasada: la oscuridad de cada muestra (negativa: no es muñeco) y el papel.
    let mut oscuro = vec![-1.0f32; m.raya.len()];
    let mut cuenta = [0u32; CAJONES];
    for (l, &[_, _, _, claro]) in m.raya.iter().enumerate() {
        if claro <= 0.0 || (pintado && m.id[l] == acabado::TINTA) {
            continue;
        }
        let g = zona.global(l % ancho_z, l / ancho_z);
        let c = color[g];
        let luz = (0.3 * c[0] as f32 + 0.59 * c[1] as f32 + 0.11 * c[2] as f32) / 255.0;
        let baja = (1.0 - luz / claro) as f64;
        // Con papel, la oscuridad es la del tono entero (1 − luz) y el color se aclara.
        let o = (baja + (1.0 - luz as f64 - baja) * r.papel).clamp(0.0, 1.0);
        if r.papel > 0.0 {
            let aclara = |v: u8| (v as f64 + (255.0 - v as f64) * r.papel).round() as u8;
            color[g] = [aclara(c[0]), aclara(c[1]), aclara(c[2]), c[3]];
        }
        oscuro[l] = o as f32;
        cuenta[((o * (CAJONES - 1) as f64).round() as usize).min(CAJONES - 1)] += 1;
    }
    // Con papel se estira del 5 % más claro al 5 % más oscuro, mezclado según el papel.
    let total: u32 = cuenta.iter().sum();
    let cuantil = |q: f64| {
        let meta = (total as f64 * q) as u32;
        let mut suma = 0;
        cuenta.iter().position(|&n| { suma += n; suma > meta }).unwrap_or(CAJONES - 1) as f64 / (CAJONES - 1) as f64
    };
    let (mut bajo, mut alto) = (cuantil(0.05), cuantil(0.95));
    if r.color > 0.0 {
        (bajo, alto) = (bajo.min(MEDIO_TONO), alto.max(MEDIO_TONO));
    }
    let estira = |o: f64| {
        let e = if alto > bajo { ((o - bajo) / (alto - bajo)).clamp(0.0, 1.0) } else { o };
        o + (e - o) * r.papel
    };
    let negro = [tinta[0], tinta[1], tinta[2], 255];
    for (l, &tono) in oscuro.iter().enumerate() {
        if tono < 0.0 {
            continue;
        }
        let o = estira(tono as f64);
        let g = zona.global(l % ancho_z, l / ancho_z);
        if r.negro > 0.0 && o >= r.negro {
            color[g] = negro;
            continue;
        }
        if o <= r.umbral {
            continue;
        }
        let cruza = r.cruzado && o > medio && en_linea(l, -seno, coseno, cubre(o, medio));
        if en_linea(l, coseno, seno, cubre(o, r.umbral)) || cruza {
            color[g] = negro;
        }
    }
}

/// Lo de cada pieza que no cambia de una franja a otra: sus normales, ya giradas con
/// su pose y la vista.
fn direcciones<'a>(
    muneco: &'a Muneco,
    pantallas: &'a [Vec<[f64; 3]>],
    mundos: &[Mundo],
    telas: &[Option<Vec<tela::Deformado>>],
    camara: &Camara,
) -> Vec<Puesta<'a>> {
    let girar = |w: &Mundo, d: [f64; 3]| camara.girar(w, d);
    muneco
        .piezas
        .iter()
        .zip(pantallas)
        .zip(mundos)
        .zip(telas)
        .enumerate()
        .map(|(i, (((pieza, pantalla), w), tela))| Puesta {
            pieza,
            pantalla,
            id: i as u16 + 1,
            eje_z: girar(w, [0.0, 0.0, 1.0]),
            horizontal: pieza
                .vertices
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    // Una malla trae la normal entera: va toda aquí, sin altura ni comba.
                    // Si ondea, gira en su plano con la tela.
                    if pieza.rigida {
                        let [x, y, z] = v.n;
                        return match tela {
                            Some(d) => {
                                let (s, c) = d[i].giro;
                                girar(w, [x * c - y * s, x * s + y * c, z])
                            }
                            None => girar(w, v.n),
                        };
                    }
                    let (x, y) = (-v.g[0], -v.g[1]);
                    match tela {
                        Some(d) => {
                            let (s, c) = d[i].giro;
                            girar(w, [x * c - y * s, x * s + y * c, 0.0])
                        }
                        None => girar(w, [x, y, 0.0]),
                    }
                })
                .collect(),
            comba: pieza
                .vertices
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    // Los pliegues, en la escala de la normal de este punto.
                    let alto = (2.0 * v.u.max(0.0)).sqrt();
                    let f = tela.as_ref().map_or([0.0; 2], |d| d[i].pliegue);
                    girar(w, [v.comba[0] + f[0] * alto, v.comba[1] + f[1] * alto, 0.0])
                })
                .collect(),
        })
        .collect()
}

/// Casco invertido: la superficie inflada por sus normales, solo las caras de atrás, en
/// tinta y empujada hacia el fondo. Por vértice: su lugar y si mira muy hacia atrás.
fn cascos(
    muneco: &Muneco,
    pantallas: &[Vec<[f64; 3]>],
    mundos: &[Mundo],
    camara: &Camara,
    estilo: &Estilo,
    luz: [f64; 3],
    pintado: bool,
) -> Vec<Vec<([f64; 3], bool)>> {
    let ancho = estilo.contorno * MUESTREO as f64;
    let empuje = EMPUJE_CONTORNO * muneco.lado * camara.k;
    // En lo más delgado que unas seis líneas (un mechón, una garra) también asoman las caras
    // que miran atrás: sin ellas la línea sale cortada. Solo con la línea en tinta, para no
    // mover los cuadros de antes.
    let oculto = if estilo.linea_tinta { 1.0 } else { CASCO_OCULTO };
    // Una vuelta del temblor cada tanto del lado del muñeco: unas 20 a lo largo de él.
    let paso = (muneco.lado * TEMBLOR_PASO).max(1.0);
    (0u32..)
        .zip(&muneco.piezas)
        .zip(pantallas)
        .zip(mundos)
        .map(|(((i, pieza), pantalla), w)| {
            let semilla = estilo.dibujo.wrapping_mul(0x2545_F491) ^ i.wrapping_mul(0x9E37_79B1) ^ 0x7e3b;
            pantalla
                .iter()
                .zip(&pieza.vertices)
                .map(|(p, v)| {
                    let n = camara.girar(w, v.n);
                    // Del lado de la luz, la línea se adelgaza.
                    let ancho = if pintado {
                        ancho * (0.95 - 0.6 * (n[0] * luz[0] + n[1] * luz[1]).clamp(-0.2, 1.0))
                    } else {
                        ancho
                    };
                    // La pluma aprieta y suelta según el lugar del dibujo, no de la pantalla.
                    let ancho = if estilo.temblor > 0.0 {
                        let r = ruido((v.p[0] + 0.7 * v.p[2]) / paso, v.p[1] / paso, semilla);
                        ancho * (1.0 + 0.7 * estilo.temblor * r)
                    } else {
                        ancho
                    };
                    let q = [p[0] + n[0] * ancho, p[1] + n[1] * ancho, p[2] + n[2] * ancho - empuje];
                    (q, n[2] < -oculto)
                })
                .collect()
        })
        .collect()
}

/// Una pieza en este cuadro, lista para dibujarse.
pub(super) struct Puesta<'a> {
    pub(super) pieza: &'a Pieza,
    /// Sus vértices en muestras de pantalla.
    pub(super) pantalla: &'a [[f64; 3]],
    pub(super) id: u16,
    pub(super) eje_z: [f64; 3],
    /// Parte horizontal de la normal (−g·∇u) y la comba, ya giradas.
    pub(super) horizontal: Vec<[f64; 3]>,
    pub(super) comba: Vec<[f64; 3]>,
}
