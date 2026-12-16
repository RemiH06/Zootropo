//! Piezas con profundidad (v2): cada pieza de un muñeco es una silueta inflada por
//! Poisson sobre una malla que sigue su contorno; el muñeco se dibuja con un
//! rasterizador propio en CPU, con z-buffer, bandas de luz, brillo, luz de borde y
//! contorno de casco invertido. Los detalles (ojos, boca) no se inflan: se pegan como
//! calcomanía en la textura de su pieza, así que siguen su superficie al girar.
//!
//! Todo en `f64` con sumas en orden fijo y senos de `libm`: el mismo cuadro da los
//! mismos bytes en nativo y en WASM (RNF-V2-01). La cámara es ortográfica.

pub mod acabado;
pub mod malla;
pub mod pincel;
pub mod relieve;
mod tela;

pub use tela::Tela;

use crate::color::Rgba;
use crate::contorno::Punto;
use crate::proyecto::{Acabado, PuntoRelieve};
use crate::raster::Imagen;
use crate::{Result, error, hilos};
use malla::Malla;
use std::cell::OnceCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Muestras por lado de cada pixel: 3 × 3 da 10 niveles de cobertura en la orilla.
pub const MUESTREO: usize = 3;
/// Umbral del brillo especular sobre N·H (el de P1).
const BRILLO_UMBRAL: f64 = 0.985;
/// Luz de borde donde la normal se aleja de la vista: 1 − n_z por encima de esto.
const BORDE_UMBRAL: f64 = 0.72;
/// El contorno se empuja hacia el fondo esta fracción del lado del muñeco, para que
/// no asome donde la superficie se ve de canto (P1).
const EMPUJE_CONTORNO: f64 = 0.004;
/// El casco solo asoma donde la superficie se ve casi de canto; las caras cuya normal
/// apunta hacia atrás más que esto (componente z) no se dibujan.
const CASCO_OCULTO: f64 = 0.5;
/// Pendiente (tangente) hasta la que un bisel cuenta como su cara plana.
const CARA_LISA: f64 = 0.12;
/// Pasadas de promedio con los vecinos sobre la pendiente de un bisel.
const PASADAS_BISEL: usize = 8;
/// Con profundidad automática, cada pieza queda al menos esto (pixeles del lienzo)
/// delante de las de abajo donde se tapan: sin margen, sus superficies se pelean.
const MARGEN_PROFUNDIDAD: f64 = 1.0;

/// Cuánto se inclina la normal en la orilla de una cara plana al iluminarla, como si
/// fuera apenas convexa. Con una sola normal, toda la cara cambiaba de banda en el mismo
/// cuadro; así el corte la cruza al girar. La geometría no cambia.
const COMBA: f64 = 0.5;

/// Vértice del muñeco: posición en pixeles del lienzo del personaje, x a la derecha,
/// y hacia abajo y z hacia quien mira (con giro 0); el grosor y la profundidad ya
/// van aplicados.
#[derive(Debug, Clone, Copy)]
struct Vertice {
    p: [f64; 3],
    n: [f64; 3],
    /// Pixel de la imagen de la pieza del que sale su color.
    uv: [f64; 2],
    /// q y g·a del perfil (`Inflado`; g: grosor): la normal de cada muestra se arma con
    /// ellos interpolados, (−g·a, ±sqrt(2q)). En un globo con forma de disco a = ∇u es
    /// lineal y sale exacta; con la normal interpolada, el corte de las bandas quedaba
    /// en facetas.
    u: f64,
    g: [f64; 2],
    /// Comba de una cara plana, solo para la luz (`COMBA`).
    comba: [f64; 2],
}

/// Una pieza inflada: frente, espalda en espejo y la costura compartida en su plano medio.
pub struct Pieza {
    vertices: Vec<Vertice>,
    /// Frente y espalda, con el área proyectada positiva cuando se ven de frente.
    triangulos: Vec<[u32; 3]>,
    /// Los primeros `frente` triángulos son del frente; los demás, de la espalda.
    frente: usize,
    textura: Imagen,
    /// Bisel o lámina: tiene una cara plana.
    con_cara: bool,
    /// Un fondo que llena su imagen (un cielo): las demás no le hacen sombra.
    fondo: bool,
    /// z del plano medio, en pixeles del lienzo.
    pub profundidad: f64,
    /// Ventaja en la prueba de profundidad, en la dirección de la vista: cuánto más
    /// adelante "cuenta" la pieza sin moverse. Una pieza cosida a su padre se queda en
    /// su plano y gana con esto donde el dibujo la pone encima; como no se desplaza,
    /// al girar no flota (paralaje).
    pub sesgo: f64,
    /// Punto sobre el que gira, en pixeles del lienzo (z: su plano medio).
    pub pivote: [f64; 3],
    pub padre: Option<usize>,
    /// Cómo ondea en el cuadro que sigue; `None`, rígida.
    pub tela: Option<Tela>,
    /// Las pinceladas ya hechas: las suyas no cambian de un cuadro a otro, y las de su
    /// imagen se comparten (ver `Base`).
    trazos: Mutex<Option<TrazosHechos>>,
    hechos: Arc<Mutex<Vec<TrazosHechos>>>,
    /// Los detalles pegados en su textura: id de su imagen y lugar.
    detalles: Vec<ClaveDetalle>,
}

/// Una imagen del muñeco con lo caro ya hecho: su malla y su textura no dependen de
/// los parámetros de la pieza, así que se calculan una vez y se reusan al retocar
/// (mover un punto de altura en el editor no vuelve a triangular).
pub struct Base {
    pub imagen: Imagen,
    /// Toda la imagen es la pieza, aunque no tenga transparencia (un cielo).
    completa: bool,
    solida: OnceCell<(Malla, Imagen)>,
    id: u64,
    /// Las últimas pinceladas sobre esta imagen, para no rehacerlas al retocar.
    trazos: Arc<Mutex<Vec<TrazosHechos>>>,
}

/// Imagen y lugar de un detalle, y los de aquel que lo recorta.
type ClaveDetalle = (u64, [f64; 2], Option<(u64, [f64; 2])>);

/// Todo de lo que dependen las pinceladas de una pieza, además de su imagen.
#[derive(Clone, PartialEq)]
struct ClaveTrazos {
    lado: f64,
    tamano: f64,
    semilla: u32,
    detalles: Vec<ClaveDetalle>,
}

impl Base {
    pub fn nueva(imagen: Imagen, completa: bool) -> Rc<Base> {
        static SIGUIENTE: AtomicU64 = AtomicU64::new(0);
        Rc::new(Base {
            imagen,
            completa,
            solida: OnceCell::new(),
            id: SIGUIENTE.fetch_add(1, Ordering::Relaxed),
            trazos: Arc::default(),
        })
    }

    /// Malla y textura extendida. Un detalle no las necesita: se calculan al pedirlas.
    fn solida(&self) -> Result<&(Malla, Imagen)> {
        if let Some(s) = self.solida.get() {
            return Ok(s);
        }
        let malla = Malla::de_imagen(&self.imagen, self.completa)?;
        Ok(self.solida.get_or_init(|| {
            (
                malla,
                if self.completa {
                    self.imagen.clone()
                } else {
                    textura_extendida(&self.imagen)
                },
            )
        }))
    }
}

/// Un dibujo que se pega en la textura de una pieza.
#[derive(Clone)]
pub struct Detalle {
    pub imagen: Rc<Base>,
    /// Su esquina superior izquierda en el lienzo del personaje.
    pub origen: [f64; 2],
    /// Solo se ve donde hay tinta en esta otra imagen, con su propio origen (un iris
    /// dentro de su ojo).
    pub recorte: Option<(Rc<Base>, [f64; 2])>,
}

type TrazosHechos = (ClaveTrazos, Arc<pincel::Trazos>);

/// Lo que hace falta para armar una pieza del muñeco.
pub struct EntradaPieza {
    pub imagen: Rc<Base>,
    /// Esquina superior izquierda de la imagen en el lienzo del personaje.
    pub origen: [f64; 2],
    pub grosor: f64,
    /// `None`: la automática (delante de las de abajo donde se tapan).
    pub profundidad: Option<f64>,
    /// `None`: globo (Poisson). `Some(r)`: cara plana con orilla redonda de radio r.
    pub bisel: Option<f64>,
    /// Puntos de altura puestos a mano, en pixeles del lienzo.
    pub relieve: Vec<PuntoRelieve>,
    /// Lo que se pega en esta pieza, de abajo a arriba.
    pub detalles: Vec<Detalle>,
    /// Índice (en estas entradas) de la pieza a la que va cosida: comparte su plano
    /// medio y gira con ella.
    pub padre: Option<usize>,
    /// Sin él: el centro de lo que la pieza comparte con su padre, o el de su caja.
    pub pivote: Option<[f64; 2]>,
}

/// Un muñeco: sus piezas de abajo a arriba, girando sobre el centro de su caja.
pub struct Muneco {
    pub piezas: Vec<Pieza>,
    pub centro: [f64; 3],
    /// Lado mayor de la caja en x e y, en pixeles del lienzo.
    pub lado: f64,
}

/// Cómo se ve el muñeco en un cuadro.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vista {
    /// Grados alrededor del eje vertical; positivo, la cara gira hacia la derecha de
    /// quien mira.
    pub giro: f64,
    /// Grados alrededor del eje horizontal; positivo, la cara mira hacia arriba.
    pub inclinacion: f64,
    /// Pixeles de pantalla por pixel del lienzo del personaje.
    pub escala: f64,
    /// Dónde cae el centro del muñeco en pantalla, en pixeles.
    pub centro: [f64; 2],
}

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
        }
    }
}

impl Muneco {
    /// Una sola pieza con todo por omisión.
    pub fn de_imagen(img: &Imagen) -> Result<Muneco> {
        Muneco::nuevo(vec![EntradaPieza {
            imagen: Base::nueva(img.clone(), false),
            origen: [0.0, 0.0],
            grosor: 1.0,
            profundidad: None,
            bisel: None,
            relieve: Vec::new(),
            detalles: Vec::new(),
            padre: None,
            pivote: None,
        }])
    }

    /// Infla cada pieza, pega sus detalles y, si no la trae, le da la menor
    /// profundidad que la deja delante de las de abajo donde se tapan: así, de frente,
    /// el muñeco se ve como el dibujo (RF-V2-06).
    pub fn nuevo(entradas: Vec<EntradaPieza>) -> Result<Muneco> {
        let n = entradas.len();
        if let Some(i) = (0..n).find(|&i| entradas[i].padre.is_some_and(|p| p >= n || p == i)) {
            return Err(error!("pieza {}: padre inválido", i + 1));
        }
        // Primero lo de cada pieza y la profundidad que se ve de frente («de prueba»):
        // la menor que la deja delante de las de abajo donde se tapan.
        let mut preparadas = Vec::with_capacity(n);
        let mut alturas: Vec<Alturas> = Vec::with_capacity(n);
        let mut prueba: Vec<f64> = Vec::with_capacity(n);
        for (i, e) in entradas.iter().enumerate() {
            let (malla, textura) = e.imagen.solida().map_err(|err| error!("pieza {}: {err}", i + 1))?;
            let locales: Vec<PuntoRelieve> = e
                .relieve
                .iter()
                .map(|p| PuntoRelieve {
                    x: p.x - e.origen[0],
                    y: p.y - e.origen[1],
                    ..p.clone()
                })
                .collect();
            let mut inflado = Inflado::de(malla, e.bisel);
            inflado.extra = relieve::relieve(malla, &locales).map_err(|err| error!("pieza {}: {err}", i + 1))?;
            let h = Alturas::de(malla, &inflado, &e.imagen.imagen, e.origen, e.grosor);
            let t = e.profundidad.unwrap_or_else(|| {
                (0..i)
                    .filter_map(|j| h.encima_de(&alturas[j]).map(|dh| prueba[j] + dh + MARGEN_PROFUNDIDAD))
                    .fold(0.0, f64::max)
            });
            prueba.push(t);
            alturas.push(h);
            preparadas.push((malla, inflado, textura.clone()));
        }
        // La profundidad de verdad: la de prueba, o la del padre si va cosida (sin
        // profundidad propia). Se sube por los padres; sin ciclos, porque cada paso
        // cuenta y hay n piezas.
        let geometrica = |i: usize| -> Result<f64> {
            let mut j = i;
            for _ in 0..=n {
                match (entradas[j].profundidad, entradas[j].padre) {
                    (None, Some(p)) => j = p,
                    _ => return Ok(prueba[j]),
                }
            }
            Err(error!("pieza {}: los padres forman un ciclo", i + 1))
        };
        let mut piezas: Vec<Pieza> = Vec::with_capacity(n);
        for (i, ((malla, inflado, textura), e)) in preparadas.into_iter().zip(&entradas).enumerate() {
            let d = geometrica(i)?;
            let mut pieza = Pieza::nueva(malla, &inflado, textura, e.origen, e.grosor, d);
            // Un fondo que llena la imagen sí es plano.
            if e.imagen.completa {
                pieza.fondo = true;
                for v in &mut pieza.vertices {
                    v.comba = [0.0, 0.0];
                }
            }
            pieza.sesgo = prueba[i] - d;
            pieza.padre = e.padre;
            pieza.hechos = e.imagen.trazos.clone();
            pieza.pegar(e.origen, &e.detalles);
            let centro = match (e.pivote, e.padre) {
                (Some(p), _) => p,
                (None, Some(p)) => alturas[i]
                    .centro_comun(&alturas[p])
                    .unwrap_or_else(|| alturas[i].centro()),
                (None, None) => alturas[i].centro(),
            };
            pieza.pivote = [centro[0], centro[1], d];
            piezas.push(pieza);
        }
        let (mut a, mut b) = ([f64::MAX; 3], [f64::MIN; 3]);
        for v in piezas.iter().flat_map(|p| &p.vertices) {
            for k in 0..3 {
                a[k] = a[k].min(v.p[k]);
                b[k] = b[k].max(v.p[k]);
            }
        }
        Ok(Muneco {
            centro: [0, 1, 2].map(|k| (a[k] + b[k]) / 2.0),
            lado: (b[0] - a[0]).max(b[1] - a[1]),
            piezas,
        })
    }

    /// Cambia los detalles de la pieza `i` sin volver a inflarla. `imagen` y `origen`:
    /// los mismos con que se armó.
    pub fn vestir(&mut self, i: usize, imagen: &Base, origen: [f64; 2], detalles: &[Detalle]) -> Result<()> {
        self.piezas[i].textura = imagen.solida()?.1.clone();
        self.piezas[i].pegar(origen, detalles);
        Ok(())
    }

    pub fn triangulos(&self) -> usize {
        self.piezas.iter().map(|p| p.triangulos.len()).sum()
    }
}

impl Pieza {
    /// Pega los detalles en la textura, que viene sin ninguno.
    fn pegar(&mut self, origen: [f64; 2], detalles: &[Detalle]) {
        let local = |o: [f64; 2]| [(o[0] - origen[0]).round() as i64, (o[1] - origen[1]).round() as i64];
        for d in detalles {
            let recorte = d.recorte.as_ref().map(|(b, o)| (&b.imagen, local(*o)));
            pegar(&mut self.textura, &d.imagen.imagen, local(d.origen), recorte);
        }
        self.detalles = detalles
            .iter()
            .map(|d| (d.imagen.id, d.origen, d.recorte.as_ref().map(|(b, o)| (b.id, *o))))
            .collect();
    }

    fn trazos(&self, lado: f64, tamano: f64, semilla: u32) -> Arc<pincel::Trazos> {
        let clave = ClaveTrazos {
            lado,
            tamano,
            semilla,
            detalles: self.detalles.clone(),
        };
        let mut propios = self.trazos.lock().unwrap();
        if let Some((c, trazos)) = &*propios
            && *c == clave
        {
            return trazos.clone();
        }
        let mut hechos = self.hechos.lock().unwrap();
        let trazos = match hechos.iter().find(|(c, _)| *c == clave) {
            Some((_, t)) => t.clone(),
            None => {
                let t = Arc::new(pincel::Trazos::de(self, lado, tamano, semilla));
                // Varias piezas pueden usar la misma imagen (dos manos), y un parpadeo o
                // una boca que habla vuelven a los mismos dibujos.
                if hechos.len() >= 8 {
                    hechos.remove(0);
                }
                hechos.push((clave.clone(), t.clone()));
                t
            }
        };
        *propios = Some((clave, trazos.clone()));
        trazos
    }

    fn nueva(m: &Malla, f: &Inflado, textura: Imagen, origen: [f64; 2], grosor: f64, profundidad: f64) -> Pieza {
        let n = m.puntos.len();
        // Frente: índices 0..n. Espalda: n..2n, salvo el borde, que es el mismo vértice.
        let mut vertices = Vec::with_capacity(2 * n);
        let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
        for p in &m.puntos {
            for k in 0..2 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        let radio = ((hi[0] - lo[0]).max(hi[1] - lo[1]) / 2.0).max(1.0);
        let comba = |p: Punto, raiz: f64| {
            if f.con_cara {
                [0, 1].map(|k| COMBA * raiz * (p[k] - (lo[k] + hi[k]) / 2.0) / radio)
            } else {
                [0.0, 0.0]
            }
        };
        let mut espalda = vec![0u32; n];
        for i in 0..n {
            let raiz = if m.en_borde[i] { 0.0 } else { (2.0 * f.q[i]).sqrt() };
            // Con relieve Δ, la altura es la del perfil más Δ y la normal suma ∇Δ·sqrt(2q)
            // a la parte horizontal (la misma cuenta que el perfil).
            let (extra, g) = f.frente(i, grosor, raiz);
            let [x, y] = m.puntos[i];
            vertices.push(Vertice {
                p: [
                    origen[0] + x,
                    origen[1] + y,
                    profundidad + grosor * f.escala * raiz + extra,
                ],
                // Proporcional a (−g·a, sqrt(2q)) (ver `Inflado`). En el borde queda
                // horizontal y sin dividir entre cero.
                n: normalizar([-g[0], -g[1], raiz]),
                uv: [x, y],
                u: f.q[i],
                g,
                comba: comba(m.puntos[i], raiz),
            });
        }
        for i in 0..n {
            if m.en_borde[i] {
                espalda[i] = i as u32;
            } else {
                espalda[i] = vertices.len() as u32;
                // El espejo del perfil, sin relieve: una nariz no abulta la nuca.
                let v: Vertice = vertices[i];
                let raiz = (2.0 * f.q[i]).sqrt();
                let g = [grosor * f.a[i][0], grosor * f.a[i][1]];
                let n = normalizar([-g[0], -g[1], raiz]);
                vertices.push(Vertice {
                    p: [
                        v.p[0],
                        v.p[1],
                        2.0 * profundidad - (profundidad + grosor * f.escala * raiz),
                    ],
                    n: [n[0], n[1], -n[2]],
                    g,
                    ..v
                });
            }
        }
        let mut triangulos = m.triangulos.clone();
        let frente = triangulos.len();
        // La espalda, al revés: vista de frente queda de espaldas.
        triangulos.extend(
            m.triangulos
                .iter()
                .map(|t| [espalda[t[0] as usize], espalda[t[2] as usize], espalda[t[1] as usize]]),
        );
        Pieza {
            vertices,
            triangulos,
            frente,
            textura,
            con_cara: f.con_cara,
            fondo: false,
            profundidad,
            sesgo: 0.0,
            pivote: [0.0, 0.0, profundidad],
            padre: None,
            tela: None,
            trazos: Mutex::new(None),
            hechos: Arc::default(),
            detalles: Vec::new(),
        }
    }
}

/// El perfil de una pieza como dos campos por vértice: la altura es
/// g·escala·sqrt(2q) y su normal, proporcional a (−g·a, sqrt(2q)). Las dos formas
/// caben en la misma cuenta, así que el rasterizador no sabe cuál dibuja.
struct Inflado {
    q: Vec<f64>,
    a: Vec<Punto>,
    escala: f64,
    con_cara: bool,
    /// Altura extra de los puntos puestos a mano, ya en pixeles (no la escala el grosor).
    extra: Option<relieve::Relieve>,
}

impl Inflado {
    /// Altura extra del relieve en el vértice `i` y la parte horizontal de la normal del
    /// frente, g·a + ∇Δ·sqrt(2q). Un relieve que hundiría más del 90 % del perfil se
    /// topa ahí (Δ = −0.9·h, la misma cuenta): así no atraviesa la espalda.
    fn frente(&self, i: usize, grosor: f64, raiz: f64) -> (f64, Punto) {
        let g = [grosor * self.a[i][0], grosor * self.a[i][1]];
        let Some(r) = &self.extra else { return (0.0, g) };
        let tope = -0.9 * grosor * self.escala * raiz;
        if r.extra[i] < tope {
            return (tope, [0.1 * g[0], 0.1 * g[1]]);
        }
        let d = r.gradiente[i];
        (r.extra[i], [g[0] + d[0] * raiz, g[1] + d[1] * raiz])
    }

    fn de(m: &Malla, bisel: Option<f64>) -> Inflado {
        match bisel {
            // Globo: q = u (Poisson) y a = ∇u.
            None => Inflado {
                q: m.u.clone(),
                a: m.gradiente.clone(),
                escala: 1.0,
                con_cara: false,
                extra: None,
            },
            // Bisel de radio R: con s = min(d/R, 1), la altura R·sqrt(2s − s²) es un
            // cuarto de círculo que llega plano a la distancia R del borde; su pendiente
            // por sqrt(2s − s²) es (1 − s) en la dirección hacia adentro.
            Some(r) => {
                let (mut q, mut a) = (Vec::new(), Vec::new());
                let mut plana = Vec::new();
                for (d, dir) in m.distancias(r) {
                    let s = (d / r).min(1.0);
                    q.push((2.0 * s - s * s) / 2.0);
                    a.push([(1.0 - s) * dir[0], (1.0 - s) * dir[1]]);
                    plana.push(s >= 1.0);
                }
                // La escalera de pixeles que le queda al contorno tuerce un poco la
                // dirección al borde, y en un radio ancho eso se abre en rayos: un peine
                // en las bandas. La cara plana se queda exactamente plana.
                malla::suavizar(&mut a, &m.triangulos, PASADAS_BISEL);
                for (a, plana) in a.iter_mut().zip(plana) {
                    if plana {
                        *a = [0.0, 0.0];
                    }
                }
                Inflado {
                    q,
                    a,
                    escala: r,
                    con_cara: true,
                    extra: None,
                }
            }
        }
    }
}

/// Altura del frente de una pieza en cada pixel del lienzo que cubre, para la
/// profundidad automática.
struct Alturas {
    /// Caja en pixeles enteros del lienzo: x0, y0, ancho, alto.
    caja: [i64; 4],
    /// Altura en el centro de cada pixel; negativa fuera de la silueta.
    h: Vec<f64>,
}

impl Alturas {
    fn de(m: &Malla, f: &Inflado, img: &Imagen, origen: [f64; 2], grosor: f64) -> Alturas {
        // Solo la caja de la malla: una pieza chica en un lienzo grande es casi vacío.
        let (mut a, mut b) = ([f64::MAX; 2], [f64::MIN; 2]);
        for p in &m.puntos {
            for k in 0..2 {
                a[k] = a[k].min(p[k]);
                b[k] = b[k].max(p[k]);
            }
        }
        let (cx, cy) = (a[0].floor().max(0.0) as usize, a[1].floor().max(0.0) as usize);
        let w = (b[0].ceil().max(0.0) as usize).min(img.ancho as usize);
        let alto = (b[1].ceil().max(0.0) as usize).min(img.alto as usize);
        let ancho = w - cx;
        let mut h = vec![-1.0; ancho * (alto - cy)];
        for t in &m.triangulos {
            let p = t.map(|i| m.puntos[i as usize]);
            let u = t.map(|i| f.q[i as usize]);
            let ex = t.map(|i| f.frente(i as usize, grosor, (2.0 * f.q[i as usize]).sqrt()).0);
            let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
            if area <= 0.0 {
                continue;
            }
            let x0 = p.iter().map(|q| q[0]).fold(f64::MAX, f64::min).floor().max(0.0) as usize;
            let x1 = (p.iter().map(|q| q[0]).fold(f64::MIN, f64::max).ceil().max(0.0) as usize).min(w);
            let y0 = p.iter().map(|q| q[1]).fold(f64::MAX, f64::min).floor().max(0.0) as usize;
            let y1 = (p.iter().map(|q| q[1]).fold(f64::MIN, f64::max).ceil().max(0.0) as usize).min(alto);
            for y in y0..y1 {
                for x in x0..x1 {
                    let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                    let e = [(1usize, 2usize), (2, 0), (0, 1)]
                        .map(|(a, b)| (p[b][0] - p[a][0]) * (py - p[a][1]) - (p[b][1] - p[a][1]) * (px - p[a][0]));
                    if e.iter().all(|&v| v >= 0.0) {
                        let uu = (e[0] * u[0] + e[1] * u[1] + e[2] * u[2]) / area;
                        let extra = (e[0] * ex[0] + e[1] * ex[1] + e[2] * ex[2]) / area;
                        h[(y - cy) * ancho + x - cx] = grosor * f.escala * (2.0 * uu.max(0.0)).sqrt() + extra;
                    }
                }
            }
        }
        Alturas {
            caja: [
                origen[0].floor() as i64 + cx as i64,
                origen[1].floor() as i64 + cy as i64,
                ancho as i64,
                (alto - cy) as i64,
            ],
            h,
        }
    }

    /// Centro de los pixeles que cubre, en pixeles del lienzo.
    fn centro(&self) -> [f64; 2] {
        self.centro_comun(self).unwrap_or([
            self.caja[0] as f64 + self.caja[2] as f64 / 2.0,
            self.caja[1] as f64 + self.caja[3] as f64 / 2.0,
        ])
    }

    /// Centro de los pixeles que cubren las dos piezas.
    fn centro_comun(&self, otra: &Alturas) -> Option<[f64; 2]> {
        let [ax, ay, aw, ah] = self.caja;
        let [bx, by, bw, bh] = otra.caja;
        let (mut sx, mut sy, mut n) = (0.0, 0.0, 0u64);
        for y in ay.max(by)..(ay + ah).min(by + bh) {
            for x in ax.max(bx)..(ax + aw).min(bx + bw) {
                if self.h[((y - ay) * aw + (x - ax)) as usize] >= 0.0
                    && otra.h[((y - by) * bw + (x - bx)) as usize] >= 0.0
                {
                    sx += x as f64 + 0.5;
                    sy += y as f64 + 0.5;
                    n += 1;
                }
            }
        }
        (n > 0).then(|| [sx / n as f64, sy / n as f64])
    }

    /// Cuánto tiene que subir esta pieza para quedar delante de `abajo` donde las dos
    /// cubren el mismo pixel: el máximo de h_abajo − h_esta. `None` si no se tapan.
    fn encima_de(&self, abajo: &Alturas) -> Option<f64> {
        let [ax, ay, aw, ah] = self.caja;
        let [bx, by, bw, bh] = abajo.caja;
        let (x0, x1) = (ax.max(bx), (ax + aw).min(bx + bw));
        let (y0, y1) = (ay.max(by), (ay + ah).min(by + bh));
        let mut maximo: Option<f64> = None;
        for y in y0..y1 {
            for x in x0..x1 {
                let a = self.h[((y - ay) * aw + (x - ax)) as usize];
                let b = abajo.h[((y - by) * bw + (x - bx)) as usize];
                if a >= 0.0 && b >= 0.0 {
                    maximo = Some(maximo.map_or(b - a, |m| m.max(b - a)));
                }
            }
        }
        maximo
    }
}

/// Pega `detalle` sobre `textura` con su alfa, con su esquina en `origen` (pixeles de
/// la textura). Lo que cae fuera se pierde. `recorte`: su alfa multiplica a la del
/// detalle; fuera de esa imagen no se ve nada.
fn pegar(textura: &mut Imagen, detalle: &Imagen, [ox, oy]: [i64; 2], recorte: Option<(&Imagen, [i64; 2])>) {
    let (tw, th) = (textura.ancho as i64, textura.alto as i64);
    for y in 0..detalle.alto as i64 {
        for x in 0..detalle.ancho as i64 {
            let (tx, ty) = (x + ox, y + oy);
            if tx < 0 || ty < 0 || tx >= tw || ty >= th {
                continue;
            }
            let s = detalle.pixeles[(y * detalle.ancho as i64 + x) as usize];
            let mut a = s[3] as u32;
            if let Some((r, [rx, ry])) = recorte {
                let (x, y) = (tx - rx, ty - ry);
                if x < 0 || y < 0 || x >= r.ancho as i64 || y >= r.alto as i64 {
                    continue;
                }
                a = (a * r.pixeles[(y * r.ancho as i64 + x) as usize][3] as u32 + 127) / 255;
            }
            if a == 0 {
                continue;
            }
            let d = &mut textura.pixeles[(ty * tw + tx) as usize];
            for k in 0..3 {
                d[k] = ((s[k] as u32 * a + d[k] as u32 * (255 - a) + 127) / 255) as u8;
            }
        }
    }
}

/// La imagen con el color de la silueta corrido unos pixeles hacia afuera: el
/// contorno suavizado puede caer medio pixel fuera y no debe tomar el fondo.
fn textura_extendida(img: &Imagen) -> Imagen {
    let (w, h) = (img.ancho as usize, img.alto as usize);
    let mut dentro = malla::silueta(img);
    let mut t = img.clone();
    for _ in 0..3 {
        let antes = dentro.clone();
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                if antes[i] {
                    continue;
                }
                // Primer vecino de adentro en orden fijo.
                for (dx, dy) in [(1isize, 0isize), (-1, 0), (0, 1), (0, -1)] {
                    let (nx, ny) = (x as isize + dx, y as isize + dy);
                    if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h {
                        let j = ny as usize * w + nx as usize;
                        if antes[j] {
                            t.pixeles[i] = t.pixeles[j];
                            dentro[i] = true;
                            break;
                        }
                    }
                }
            }
        }
    }
    t
}

fn normalizar([x, y, z]: [f64; 3]) -> [f64; 3] {
    let l = (x * x + y * y + z * z).sqrt();
    if l > 0.0 {
        [x / l, y / l, z / l]
    } else {
        [0.0, 0.0, 1.0]
    }
}

fn punto3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Giro (eje vertical) y luego inclinación (eje horizontal). Con los dos en 0 es la
/// identidad exacta.
#[derive(Clone, Copy)]
struct Rotacion {
    giro: (f64, f64),
    incl: (f64, f64),
}

impl Rotacion {
    fn de(v: &Vista) -> Self {
        Rotacion {
            giro: libm::sincos(v.giro.to_radians()),
            incl: libm::sincos(v.inclinacion.to_radians()),
        }
    }

    fn aplicar(&self, [x, y, z]: [f64; 3]) -> [f64; 3] {
        let ((sg, cg), (si, ci)) = (self.giro, self.incl);
        let (x1, z1) = (x * cg + z * sg, -x * sg + z * cg);
        // y hacia abajo: inclinar hacia arriba sube lo que está al frente.
        let (y2, z2) = (y * ci - z1 * si, y * si + z1 * ci);
        [x1, y2, z2]
    }
}

/// Matriz de 3 × 3 para girar una pieza sobre su pivote.
#[derive(Clone, Copy, PartialEq)]
struct Mat3([[f64; 3]; 3]);

impl Mat3 {
    /// Primero `rotacion` en el plano del dibujo (a favor de las manecillas, con y
    /// hacia abajo), luego `giro` (eje vertical) y luego `inclinacion` (eje
    /// horizontal), con los mismos signos que la vista.
    fn de_pose([giro, inclinacion, rotacion]: [f64; 3]) -> Mat3 {
        let (sr, cr) = libm::sincos(rotacion.to_radians());
        let (sg, cg) = libm::sincos(giro.to_radians());
        let (si, ci) = libm::sincos(inclinacion.to_radians());
        let rz = Mat3([[cr, -sr, 0.0], [sr, cr, 0.0], [0.0, 0.0, 1.0]]);
        let ry = Mat3([[cg, 0.0, sg], [0.0, 1.0, 0.0], [-sg, 0.0, cg]]);
        let rx = Mat3([[1.0, 0.0, 0.0], [0.0, ci, -si], [0.0, si, ci]]);
        rx.por(&ry).por(&rz)
    }

    fn por(&self, o: &Mat3) -> Mat3 {
        let mut m = [[0.0; 3]; 3];
        for (i, fila) in m.iter_mut().enumerate() {
            for (j, v) in fila.iter_mut().enumerate() {
                *v = self.0[i][0] * o.0[0][j] + self.0[i][1] * o.0[1][j] + self.0[i][2] * o.0[2][j];
            }
        }
        Mat3(m)
    }

    fn aplicar(&self, v: [f64; 3]) -> [f64; 3] {
        let m = &self.0;
        [
            m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
            m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
            m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
        ]
    }
}

/// Pose de una pieza en un cuadro: giro, inclinacion y rotacion en grados sobre su
/// pivote, y luego cuánto se corre en x e y, en pixeles del lienzo.
pub type Pose = [f64; 5];

/// Giro y traslación de una pieza en el mundo; `None` si no se mueve.
type Mundo = Option<(Mat3, [f64; 3])>;

/// Dónde queda cada pieza con las poses del cuadro: giro y traslación del mundo, o
/// `None` si ni ella ni sus padres se mueven (así, sin poses, los bytes son los de
/// antes). Cada pieza gira sobre su pivote y luego con su padre.
fn mundos(m: &Muneco, poses: &[Pose]) -> Vec<Mundo> {
    let n = m.piezas.len();
    let mut salida: Vec<Option<Mundo>> = vec![None; n];
    fn uno(i: usize, m: &Muneco, poses: &[Pose], hechas: &mut Vec<Option<Mundo>>, pasos: usize) -> Mundo {
        if let Some(h) = hechas[i] {
            return h;
        }
        let pose = poses.get(i).copied().unwrap_or([0.0; 5]);
        let local = (pose != [0.0; 5]).then(|| {
            let [giro, inclinacion, rotacion, x, y] = pose;
            let r = Mat3::de_pose([giro, inclinacion, rotacion]);
            let c = m.piezas[i].pivote;
            let rc = r.aplicar(c);
            (r, [c[0] - rc[0] + x, c[1] - rc[1] + y, c[2] - rc[2]])
        });
        let padre = match m.piezas[i].padre {
            Some(p) if pasos < m.piezas.len() => uno(p, m, poses, hechas, pasos + 1),
            _ => None,
        };
        let total = match (padre, local) {
            (None, l) => l,
            (Some(w), None) => Some(w),
            (Some((rp, tp)), Some((rl, tl))) => {
                let t = rp.aplicar(tl);
                Some((rp.por(&rl), [t[0] + tp[0], t[1] + tp[1], t[2] + tp[2]]))
            }
        };
        hechas[i] = Some(total);
        total
    }
    (0..n).map(|i| uno(i, m, poses, &mut salida, 0)).collect()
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
        let s = MUESTREO as f64;
        let rot = Rotacion::de(vista);
        let (cx, cy) = (vista.centro[0] * s, vista.centro[1] * s);
        let k = vista.escala * s;
        let c = muneco.centro;
        let a_pantalla = |p: [f64; 3]| -> [f64; 3] {
            let q = rot.aplicar([p[0] - c[0], p[1] - c[1], p[2] - c[2]]);
            [cx + q[0] * k, cy + q[1] * k, q[2] * k]
        };
        let mundos = mundos(muneco, poses);
        // Las direcciones (normales) de cada pieza: su giro y luego el de la vista.
        let girar = |w: &Mundo, d: [f64; 3]| match w {
            Some((r, _)) => rot.aplicar(r.aplicar(d)),
            None => rot.aplicar(d),
        };
        let telas: Vec<Option<Vec<tela::Deformado>>> = muneco
            .piezas
            .iter()
            .map(|p| p.tela.map(|t| t.deformar(&p.vertices, p.pivote)))
            .collect();
        let pantallas: Vec<Vec<[f64; 3]>> = muneco
            .piezas
            .iter()
            .zip(&mundos)
            .zip(&telas)
            .map(|((p, w), tela)| {
                let sesgo = p.sesgo * k;
                p.vertices
                    .iter()
                    .enumerate()
                    .map(|(i, v)| {
                        let vp = tela.as_ref().map_or(v.p, |d| d[i].p);
                        let q = match w {
                            Some((r, t)) => {
                                let q = r.aplicar(vp);
                                [q[0] + t[0], q[1] + t[1], q[2] + t[2]]
                            }
                            None => vp,
                        };
                        let mut s = a_pantalla(q);
                        s[2] += sesgo;
                        s
                    })
                    .collect()
            })
            .collect();

        // Solo se limpia y se promedia la caja de pixeles que el muñeco (con su
        // contorno) puede tocar; lo de afuera de la caja no se lee en este cuadro.
        let margen = estilo.contorno.max(0.0) * s + 2.0;
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for p in pantallas.iter().flatten() {
            x0 = x0.min(p[0]);
            y0 = y0.min(p[1]);
            x1 = x1.max(p[0]);
            y1 = y1.max(p[1]);
        }
        salida.fill(0);
        let a_pixel = |v: f64, tope: usize| ((v / s).floor().max(0.0) as usize).min(tope);
        let caja = [
            a_pixel(x0 - margen, self.ancho),
            a_pixel(y0 - margen, self.alto),
            a_pixel(x1 + margen + s, self.ancho),
            a_pixel(y1 + margen + s, self.alto),
        ];
        if caja[0] >= caja[2] || caja[1] >= caja[3] {
            return;
        }
        let ancho_m = self.ancho * MUESTREO;
        for y in caja[1] * MUESTREO..caja[3] * MUESTREO {
            let fila = y * ancho_m;
            self.profundidad[fila + caja[0] * MUESTREO..fila + caja[2] * MUESTREO].fill(f32::NEG_INFINITY);
            self.color[fila + caja[0] * MUESTREO..fila + caja[2] * MUESTREO].fill([0; 4]);
        }

        let luz = {
            let (sa, ca) = libm::sincos(estilo.luz[0].to_radians());
            let (se, ce) = libm::sincos(estilo.luz[1].to_radians());
            [sa * ce, -se, ca * ce]
        };
        let medio = normalizar([luz[0], luz[1], luz[2] + 1.0]);
        let pintado = estilo.acabado == Acabado::Pintado;
        let zona = acabado::Zona { caja, ancho_m };
        if pintado {
            let n = zona.ancho() * zona.alto() * MUESTREO * MUESTREO;
            self.muestras.normal.resize(n, [0; 4]);
            self.muestras.id.clear();
            self.muestras.id.resize(n, 0);
        }
        // Tamaño de las manchas del ruido, en pixeles del dibujo.
        let grano = (muneco.lado * 0.035).max(1.0);
        let Lienzo {
            profundidad,
            color,
            muestras,
            pintura,
            brocha,
            ..
        } = self;
        // Lo de cada pieza que no cambia de una franja a otra.
        let puestas: Vec<Puesta> = muneco
            .piezas
            .iter()
            .zip(&pantallas)
            .zip(&mundos)
            .zip(&telas)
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
            .collect();
        // Casco invertido: la superficie inflada por sus normales, solo las caras de
        // atrás, en tinta y empujada hacia el fondo. Por vértice: su lugar y si mira muy
        // hacia atrás.
        let cascos: Vec<Vec<([f64; 3], bool)>> = if estilo.contorno > 0.0 {
            let ancho = estilo.contorno * s;
            let empuje = EMPUJE_CONTORNO * muneco.lado * k;
            muneco
                .piezas
                .iter()
                .zip(&pantallas)
                .zip(&mundos)
                .map(|((pieza, pantalla), w)| {
                    pantalla
                        .iter()
                        .zip(&pieza.vertices)
                        .map(|(p, v)| {
                            let n = girar(w, v.n);
                            // Del lado de la luz, la línea se adelgaza.
                            let ancho = if pintado {
                                ancho * (0.95 - 0.6 * (n[0] * luz[0] + n[1] * luz[1]).clamp(-0.2, 1.0))
                            } else {
                                ancho
                            };
                            let q = [p[0] + n[0] * ancho, p[1] + n[1] * ancho, p[2] + n[2] * ancho - empuje];
                            (q, n[2] < -CASCO_OCULTO)
                        })
                        .collect()
                })
                .collect()
        } else {
            Vec::new()
        };

        // Una franja: sus renglones de muestras [desde, hasta) y sus búferes.
        struct Franja<'a> {
            desde: usize,
            hasta: usize,
            profundidad: &'a mut [f32],
            color: &'a mut [[u8; 4]],
            normal: &'a mut [[i16; 4]],
            id: &'a mut [u16],
        }
        let dibujar = |f: Franja| {
            let Franja {
                desde,
                hasta,
                profundidad,
                color,
                normal,
                id: ids,
            } = f;
            let tam = (ancho_m, desde, hasta);
            // Dentro de la franja los renglones empiezan en cero.
            let propia = acabado::Zona {
                caja: [caja[0], 0, caja[2], 0],
                ancho_m,
            };
            // De la pieza de arriba a la de abajo: lo que queda tapado falla la prueba de
            // profundidad antes de sombrearse.
            for p in puestas.iter().rev() {
                let (pieza, id) = (p.pieza, p.id);
                let tex = &pieza.textura;
                for (j, t) in pieza.triangulos.iter().enumerate() {
                    let idx = [t[0] as usize, t[1] as usize, t[2] as usize];
                    let v = idx.map(|i| p.pantalla[i]);
                    if !toca(v, desde, hasta) {
                        continue;
                    }
                    let z = if j < pieza.frente { p.eje_z } else { p.eje_z.map(|c| -c) };
                    let n = idx.map(|i| p.horizontal[i]);
                    let cb = idx.map(|i| p.comba[i]);
                    let u = idx.map(|i| pieza.vertices[i].u);
                    let uv = idx.map(|i| pieza.vertices[i].uv);
                    rasterizar(profundidad, tam, v, true, |i, b| {
                        let base = match estilo.color {
                            Some(c) => c.0,
                            None => {
                                let u = b[0] * uv[0][0] + b[1] * uv[1][0] + b[2] * uv[2][0];
                                let w = b[0] * uv[0][1] + b[1] * uv[1][1] + b[2] * uv[2][1];
                                let x = (u.max(0.0) as usize).min(tex.ancho as usize - 1);
                                let y = (w.max(0.0) as usize).min(tex.alto as usize - 1);
                                tex.pixeles[y * tex.ancho as usize + x]
                            }
                        };
                        let h = (2.0 * (b[0] * u[0] + b[1] * u[1] + b[2] * u[2]).max(0.0)).sqrt();
                        let nn = [
                            b[0] * n[0][0] + b[1] * n[1][0] + b[2] * n[2][0] + h * z[0],
                            b[0] * n[0][1] + b[1] * n[1][1] + b[2] * n[2][1] + h * z[1],
                            b[0] * n[0][2] + b[1] * n[1][2] + b[2] * n[2][2] + h * z[2],
                        ];
                        // En la cara plana de un bisel la normal es una sola: con brillo o luz
                        // de borde se encendería entera de golpe al girar.
                        let lisa = pieza.con_cara && {
                            let a = [nn[0] - h * z[0], nn[1] - h * z[1], nn[2] - h * z[2]];
                            punto3(a, a) < CARA_LISA * CARA_LISA * h * h
                        };
                        let nn = [0, 1, 2].map(|k| nn[k] + b[0] * cb[0][k] + b[1] * cb[1][k] + b[2] * cb[2][k]);
                        if pintado {
                            let u = (b[0] * uv[0][0] + b[1] * uv[1][0] + b[2] * uv[2][0]) / grano;
                            let w = (b[0] * uv[0][1] + b[1] * uv[1][1] + b[2] * uv[2][1]) / grano;
                            // Manchas alargadas, como pasadas de pincel, más un grano fino.
                            let r = 0.65 * acabado::ruido(u * 1.6 + w * 0.5, w * 0.6, id as u32)
                                + 0.35 * acabado::ruido(u * 5.0, w * 3.0, id as u32 + 77);
                            let n = normalizar(nn);
                            let l = propia.local(i);
                            normal[l] = [n[0], n[1], n[2], r].map(acabado::a_i16);
                            ids[l] = id;
                            color[i] = base;
                        } else {
                            color[i] = sombrear(base, nn, luz, medio, estilo, !lisa);
                        }
                    });
                }
            }
            // El casco va después de la superficie: casi todas sus muestras quedan detrás
            // y no escriben.
            let tinta = estilo.tinta.0;
            for (p, casco) in puestas.iter().zip(&cascos) {
                let (pieza, tex) = (p.pieza, &p.pieza.textura);
                for t in &pieza.triangulos {
                    let c = t.map(|i| casco[i as usize]);
                    let v = c.map(|c| c.0);
                    // Lo que mira muy hacia atrás queda detrás del frente de su pieza.
                    if c.iter().all(|c| c.1) || !toca(v, desde, hasta) {
                        continue;
                    }
                    if !pintado {
                        rasterizar(profundidad, tam, v, false, |i, _| color[i] = tinta);
                        continue;
                    }
                    // La línea es el color de su pieza, oscurecido hacia la tinta.
                    let [x, y] = pieza.vertices[t[0] as usize].uv;
                    let x = (x.max(0.0) as usize).min(tex.ancho as usize - 1);
                    let y = (y.max(0.0) as usize).min(tex.alto as usize - 1);
                    let c = estilo.color.map_or(tex.pixeles[y * tex.ancho as usize + x], |c| c.0);
                    let linea = [0, 1, 2].map(|k| ((c[k] as u32 * 30 + tinta[k] as u32 * 70) / 100) as u8);
                    rasterizar(profundidad, tam, v, false, |i, _| {
                        color[i] = [linea[0], linea[1], linea[2], 255];
                        ids[propia.local(i)] = acabado::TINTA;
                    });
                }
            }
        };
        let alto = hilos::franja(zona.alto()) * MUESTREO;
        let (arriba, abajo) = (caja[1] * MUESTREO, caja[3] * MUESTREO);
        let ancho_z = zona.ancho() * MUESTREO;
        // Sin acabado pintado no hay muestras que guardar: cada franja lleva vacías.
        let mut normales = muestras.normal.chunks_mut(alto * ancho_z);
        let mut ids = muestras.id.chunks_mut(alto * ancho_z);
        let franjas = profundidad[arriba * ancho_m..abajo * ancho_m]
            .chunks_mut(alto * ancho_m)
            .zip(color[arriba * ancho_m..abajo * ancho_m].chunks_mut(alto * ancho_m))
            .enumerate()
            .map(|(i, (profundidad, color))| Franja {
                desde: arriba + i * alto,
                hasta: (arriba + (i + 1) * alto).min(abajo),
                profundidad,
                color,
                normal: normales.next().unwrap_or_default(),
                id: ids.next().unwrap_or_default(),
            })
            .collect();
        hilos::repartir(franjas, dibujar);

        if pintado {
            let fondos: Vec<bool> = muneco.piezas.iter().map(|p| p.fondo).collect();
            acabado::iluminar(
                muestras,
                zona,
                profundidad,
                color,
                luz,
                muneco.lado * k,
                estilo,
                pintura,
                &fondos,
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

        // Promedio de cada bloque de muestras: cobertura y color premultiplicado.
        let total = (MUESTREO * MUESTREO) as u32;
        for y in caja[1]..caja[3] {
            for x in caja[0]..caja[2] {
                let mut suma = [0u32; 4];
                for sy in 0..MUESTREO {
                    let fila = (y * MUESTREO + sy) * ancho_m + x * MUESTREO;
                    // Cada muestra es opaca o vacía (ceros): ya está premultiplicada.
                    for c in &color[fila..fila + MUESTREO] {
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

/// Una pieza en este cuadro, lista para dibujarse.
struct Puesta<'a> {
    pieza: &'a Pieza,
    /// Sus vértices en muestras de pantalla.
    pantalla: &'a [[f64; 3]],
    id: u16,
    eje_z: [f64; 3],
    /// Parte horizontal de la normal (−g·∇u) y la comba, ya giradas.
    horizontal: Vec<[f64; 3]>,
    comba: Vec<[f64; 3]>,
}

/// Si el triángulo puede tener muestras en esos renglones.
fn toca(v: [[f64; 3]; 3], desde: usize, hasta: usize) -> bool {
    let (a, b) = (v[0][1].min(v[1][1]).min(v[2][1]), v[0][1].max(v[1][1]).max(v[2][1]));
    b >= desde as f64 && a <= hasta as f64
}

/// Rellena las muestras cuyo centro cae dentro del triángulo y pasa el z-buffer.
/// Solo los renglones [desde, hasta); `profundidad` empieza en `desde`.
/// `escribir` recibe la muestra (contada igual) y sus coordenadas baricéntricas.
/// Con `frente`, solo si se ve de frente (área positiva); si no, solo de espaldas.
/// La regla arriba-izquierda evita pintar dos veces una arista compartida.
fn rasterizar(
    profundidad: &mut [f32],
    (ancho_m, desde, hasta): (usize, usize, usize),
    v: [[f64; 3]; 3],
    frente: bool,
    mut escribir: impl FnMut(usize, [f64; 3]),
) {
    let area = (v[1][0] - v[0][0]) * (v[2][1] - v[0][1]) - (v[1][1] - v[0][1]) * (v[2][0] - v[0][0]);
    if area == 0.0 || (area > 0.0) != frente {
        return;
    }
    // Siempre en el sentido positivo para las funciones de arista.
    let v = if area > 0.0 { v } else { [v[0], v[2], v[1]] };
    let area = area.abs();
    let w = ancho_m as f64;
    let x0 = v.iter().map(|p| p[0]).fold(f64::MAX, f64::min).max(0.0);
    let x1 = v.iter().map(|p| p[0]).fold(f64::MIN, f64::max).min(w);
    let y0 = v.iter().map(|p| p[1]).fold(f64::MAX, f64::min).max(desde as f64);
    let y1 = v.iter().map(|p| p[1]).fold(f64::MIN, f64::max).min(hasta as f64);
    if x0 > x1 || y0 > y1 {
        return;
    }
    // Arista de a a b; con y hacia abajo y área positiva, adentro es positivo.
    let arista = |a: [f64; 3], b: [f64; 3], px: f64, py: f64| (b[0] - a[0]) * (py - a[1]) - (b[1] - a[1]) * (px - a[0]);
    // Una arista compartida va en sentidos opuestos en sus dos triángulos: solo uno
    // de los dos sentidos la incluye.
    let incluye = |a: [f64; 3], b: [f64; 3]| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        (dy == 0.0 && dx > 0.0) || dy < 0.0
    };
    let aristas = [(v[1], v[2]), (v[2], v[0]), (v[0], v[1])];
    let incl = aristas.map(|(a, b)| incluye(a, b));
    // Muestras con centro (i + 0.5) dentro de la caja.
    let (xa, xb) = ((x0 - 0.5).ceil().max(0.0), (x1 - 0.5).floor());
    let (ya, yb) = ((y0 - 0.5).ceil().max(0.0), (y1 - 0.5).floor());
    if xb < xa || yb < ya {
        return;
    }
    for y in ya as usize..=(yb as usize).min(hasta - 1) {
        let py = y as f64 + 0.5;
        for x in xa as usize..=xb as usize {
            let px = x as f64 + 0.5;
            let e = [0, 1, 2].map(|k| arista(aristas[k].0, aristas[k].1, px, py));
            if (0..3).any(|k| e[k] < 0.0 || (e[k] == 0.0 && !incl[k])) {
                continue;
            }
            let b = [e[0] / area, e[1] / area, e[2] / area];
            let z = (b[0] * v[0][2] + b[1] * v[1][2] + b[2] * v[2][2]) as f32;
            let i = (y - desde) * ancho_m + x;
            if z > profundidad[i] {
                profundidad[i] = z;
                escribir(i, b);
            }
        }
    }
}

/// Bandas entre el color por el tinte de sombra y el color, más brillo y luz de borde.
/// `n` es la normal interpolada, sin normalizar; sin `reflejos`, solo las bandas.
fn sombrear(base: [u8; 4], n: [f64; 3], luz: [f64; 3], medio: [f64; 3], e: &Estilo, reflejos: bool) -> [u8; 4] {
    let largo = punto3(n, n).sqrt();
    let inv = if largo > 0.0 { 1.0 / largo } else { 0.0 };
    let d = (punto3(n, luz) * inv).max(0.0);
    let t = if e.bandas >= 2 {
        let b = e.bandas.min(8) as f64;
        // d ≥ 0: truncar es el piso.
        ((d * b) as u32).min(e.bandas.min(8) - 1) as f64 / (b - 1.0)
    } else {
        1.0
    };
    let mut c = [0.0f64; 3];
    for k in 0..3 {
        let f = e.sombra.0[k] as f64 / 255.0;
        c[k] = base[k] as f64 * (f + (1.0 - f) * t);
    }
    if reflejos && e.borde && d > 0.0 && 1.0 - n[2] * inv > BORDE_UMBRAL {
        let borde = [255.0, 206.0, 160.0];
        for k in 0..3 {
            c[k] += (borde[k] - c[k]) * 0.6;
        }
    }
    if reflejos && e.brillo && punto3(n, medio) * inv > BRILLO_UMBRAL {
        c = [255.0; 3];
    }
    // Todos en [0, 255]: sumar 0.5 y truncar redondea.
    [(c[0] + 0.5) as u8, (c[1] + 0.5) as u8, (c[2] + 0.5) as u8, 255]
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn disco(r: f64) -> Malla {
        let n = 400;
        let borde: Vec<Punto> = (0..n)
            .map(|i| {
                let (s, c) = libm::sincos(i as f64 / n as f64 * std::f64::consts::TAU);
                [r * c, r * s]
            })
            .collect();
        Malla::de_contorno(&borde).unwrap()
    }

    /// Un bisel de radio 20 en un disco de radio 100: cara plana a altura 20 desde la
    /// distancia 20 del borde, y la normal ahí apunta de frente.
    #[test]
    fn bisel_plano_arriba_con_orilla_redonda() {
        let m = disco(100.0);
        let f = Inflado::de(&m, Some(20.0));
        for i in 0..m.puntos.len() {
            let rho = (m.puntos[i][0].powi(2) + m.puntos[i][1].powi(2)).sqrt();
            let h = f.escala * (2.0 * f.q[i]).sqrt();
            if rho < 75.0 {
                assert!((h - 20.0).abs() < 1e-9 && f.a[i] == [0.0, 0.0], "ρ = {rho}: h = {h}");
            }
            // En la orilla, un cuarto de círculo: h² + (20 − d)² = 20².
            let d = 100.0 - rho;
            if d > 1.0 && d < 19.0 {
                let esperada = (400.0 - (20.0 - d).powi(2)).sqrt();
                assert!((h - esperada).abs() < 0.6, "d = {d}: {h} contra {esperada}");
            }
        }
    }

    /// El globo es exactamente el Poisson de V2.1.
    #[test]
    fn globo_es_poisson() {
        let m = disco(60.0);
        let f = Inflado::de(&m, None);
        assert_eq!(f.q, m.u);
        assert_eq!(f.escala, 1.0);
    }

    /// El relieve sale por el frente y la espalda conserva su perfil: una nariz no
    /// abulta la nuca. Y uno muy hondo no atraviesa la espalda.
    #[test]
    fn el_relieve_es_solo_del_frente() {
        let m = disco(100.0);
        let pieza = |altura: f64| {
            let mut f = Inflado::de(&m, None);
            let punto = crate::proyecto::PuntoRelieve {
                x: 0.0,
                y: 0.0,
                altura,
                radio: None,
            };
            f.extra = relieve::relieve(&m, &[punto]).unwrap();
            let img = Imagen {
                ancho: 1,
                alto: 1,
                pixeles: vec![[0; 4]],
            };
            Pieza::nueva(&m, &f, img, [0.0, 0.0], 1.0, 0.0)
        };
        let limites = |p: &Pieza| {
            let z = p.vertices.iter().map(|v| v.p[2]);
            (z.clone().fold(f64::MAX, f64::min), z.fold(f64::MIN, f64::max))
        };
        let (atras, adelante) = limites(&pieza(30.0));
        assert!((adelante - 130.0).abs() < 2.0, "frente a {adelante}");
        assert!((atras + 100.0).abs() < 2.0, "espalda a {atras}");
        let hondo = pieza(-500.0);
        let n = m.puntos.len();
        assert!(hondo.vertices[..n].iter().all(|v| v.p[2] >= 0.0));
    }
}
