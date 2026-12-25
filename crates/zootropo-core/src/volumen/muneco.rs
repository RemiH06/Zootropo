//! Las piezas del muñeco: inflarlas, coserlas, darles profundidad y pegarles sus
//! detalles. Lo caro (malla y textura) se hace una vez por imagen (`Base`).

use super::huesos::Angulos;
use super::inflado::{Alturas, Inflado};
use super::malla::{self, Malla};
use super::pose::normalizar;
use super::rigida::MallaRigida;
use super::tela::Tela;
use super::{pincel, relieve};
use crate::capas::volumen::PuntoRelieve;
use crate::contorno::Punto;
use crate::raster::Imagen;
use crate::{Result, error};
use std::cell::OnceCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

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
pub(super) struct Vertice {
    pub(super) p: [f64; 3],
    pub(super) n: [f64; 3],
    /// Pixel de la imagen de la pieza del que sale su color.
    pub(super) uv: [f64; 2],
    /// q y g·a del perfil (`Inflado`; g: grosor): la normal de cada muestra se arma con
    /// ellos interpolados, (−g·a, ±sqrt(2q)). En un globo con forma de disco a = ∇u es
    /// lineal y sale exacta; con la normal interpolada, el corte de las bandas quedaba
    /// en facetas.
    pub(super) u: f64,
    pub(super) g: [f64; 2],
    /// Comba de una cara plana, solo para la luz (`COMBA`).
    pub(super) comba: [f64; 2],
}

/// Una pieza inflada: frente, espalda en espejo y la costura compartida en su plano medio.
pub struct Pieza {
    pub(super) vertices: Vec<Vertice>,
    /// Frente y espalda, con el área proyectada positiva cuando se ven de frente.
    pub(super) triangulos: Vec<[u32; 3]>,
    /// Los primeros `frente` triángulos son del frente; los demás, de la espalda.
    pub(super) frente: usize,
    pub(super) textura: Imagen,
    /// Bisel o lámina: tiene una cara plana.
    pub(super) con_cara: bool,
    /// Trae su forma de una malla (`rigida`): la normal es la de la malla y no lleva
    /// pinceladas, que se apoyan en el frente y la espalda en espejo de las infladas.
    pub(super) rigida: bool,
    /// Su malla, si tiene huesos que la posen, y su grosor.
    malla: Option<(Arc<MallaRigida>, f64)>,
    /// Un fondo que llena su imagen (un cielo): las demás no le hacen sombra.
    pub(super) fondo: bool,
    /// Da luz en vez de recibirla (un ojo que brilla): ni se sombrea ni se raya.
    pub(super) luz_propia: bool,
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
    /// La primera pieza de su piel: sube por los padres mientras la pieza es `piel`.
    /// Entre piezas de la misma piel la prueba de profundidad no cuenta el sesgo; sin
    /// `piel`, cada pieza es su propia piel.
    pub piel: usize,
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
    /// Misma piel que el padre: entre ellos la profundidad no cuenta el sesgo.
    pub piel: bool,
    /// Su forma en 3D, en vez de inflarse; la imagen solo da el color.
    pub malla: Option<Arc<MallaRigida>>,
    /// Ondea: al doblarse no sigue la superficie de su padre.
    pub suelta: bool,
    /// Da luz en vez de recibirla: se ve de su color, sin sombra ni rayado.
    pub luz_propia: bool,
}

/// Un muñeco: sus piezas de abajo a arriba, girando sobre el centro de su caja.
pub struct Muneco {
    pub piezas: Vec<Pieza>,
    pub centro: [f64; 3],
    /// Lado mayor de la caja en x e y, en pixeles del lienzo.
    pub lado: f64,
}

impl Muneco {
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
            let mut pieza = match &e.malla {
                Some(r) => Pieza::rigida(r, textura, e.origen, e.grosor, d),
                None => Pieza::nueva(malla, &inflado, textura, e.origen, e.grosor, d),
            };
            // Un fondo que llena la imagen sí es plano.
            if e.imagen.completa {
                pieza.fondo = true;
                for v in &mut pieza.vertices {
                    v.comba = [0.0, 0.0];
                }
            }
            // Una malla cosida a otra malla (el pelo sobre la cabeza) trae su lugar en 3D:
            // decide la geometría, sin la ventaja del dibujo. Una que ondea se mete en la
            // superficie al doblarse: conserva la ventaja, hasta un cuarto del fondo de su
            // padre, para que no se vea a través de él desde el otro lado.
            let padre = e.padre.and_then(|p| entradas[p].malla.as_ref().map(|m| m.fondo() * entradas[p].grosor));
            pieza.sesgo = match (&e.malla, padre) {
                (Some(_), Some(fondo)) if e.suelta => (prueba[i] - d).clamp(0.0, fondo / 4.0),
                (Some(_), Some(_)) => 0.0,
                _ => prueba[i] - d,
            };
            pieza.luz_propia = e.luz_propia;
            pieza.padre = e.padre;
            // Sin ciclos: los padres ya se recorrieron arriba.
            let mut j = i;
            while let (true, Some(p)) = (entradas[j].piel, entradas[j].padre) {
                j = p;
            }
            pieza.piel = j;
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

    pub(super) fn trazos(&self, lado: f64, tamano: f64, semilla: u32) -> Arc<pincel::Trazos> {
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

    pub(super) fn nueva(
        m: &Malla,
        f: &Inflado,
        textura: Imagen,
        origen: [f64; 2],
        grosor: f64,
        profundidad: f64,
    ) -> Pieza {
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
            rigida: false,
            malla: None,
            fondo: false,
            luz_propia: false,
            profundidad,
            sesgo: 0.0,
            pivote: [0.0, 0.0, profundidad],
            padre: None,
            piel: 0,
            tela: None,
            trazos: Mutex::new(None),
            hechos: Arc::default(),
            detalles: Vec::new(),
        }
    }
}

impl Pieza {
    /// Una pieza con la forma de `m`, con z desde su plano medio (`profundidad`) por
    /// `grosor`; su color, el de la imagen en el mismo punto visto de frente.
    fn rigida(m: &Arc<MallaRigida>, textura: Imagen, origen: [f64; 2], grosor: f64, profundidad: f64) -> Pieza {
        let vertices = m
            .vertices
            .iter()
            .zip(&m.normales)
            .map(|(v, n)| Vertice {
                p: en_la_pieza(*v, profundidad, grosor),
                n: normal_en_la_pieza(*n, grosor),
                uv: [v[0] - origen[0], v[1] - origen[1]],
                u: 0.0,
                g: [0.0; 2],
                comba: [0.0; 2],
            })
            .collect();
        Pieza {
            vertices,
            triangulos: m.triangulos.clone(),
            frente: m.triangulos.len(),
            textura,
            con_cara: false,
            rigida: true,
            malla: (!m.esqueleto.vacio()).then(|| (m.clone(), grosor)),
            fondo: false,
            luz_propia: false,
            profundidad,
            sesgo: 0.0,
            pivote: [0.0, 0.0, profundidad],
            padre: None,
            piel: 0,
            tela: None,
            trazos: Mutex::new(None),
            hechos: Arc::default(),
            detalles: Vec::new(),
        }
    }
}

/// Un punto de una malla en la pieza: su z cuenta desde el plano medio y por `grosor`.
fn en_la_pieza([x, y, z]: [f64; 3], profundidad: f64, grosor: f64) -> [f64; 3] {
    [x, y, profundidad + grosor * z]
}

fn normal_en_la_pieza([x, y, z]: [f64; 3], grosor: f64) -> [f64; 3] {
    normalizar([x, y, z / grosor])
}

impl Pieza {
    /// Los huesos de su malla en `angulos`, uno por hueso. La imagen sigue pegada a la
    /// piel como en reposo.
    pub fn posar(&mut self, angulos: &[Angulos], activos: &[f64]) {
        let Some((malla, grosor)) = &self.malla else { return };
        let (puntos, normales) = malla.posar(angulos, activos);
        for ((v, p), n) in self.vertices.iter_mut().zip(puntos).zip(normales) {
            v.p = en_la_pieza(p, self.profundidad, *grosor);
            v.n = normal_en_la_pieza(n, *grosor);
        }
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
