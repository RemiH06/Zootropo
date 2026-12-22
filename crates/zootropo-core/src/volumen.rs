//! Piezas con profundidad (v2): cada pieza de un muñeco es una silueta inflada por
//! Poisson sobre una malla que sigue su contorno; el muñeco se dibuja con un
//! rasterizador propio en CPU, con z-buffer, bandas de luz, brillo, luz de borde y
//! contorno de casco invertido. Los detalles (ojos, boca) no se inflan: se pegan como
//! calcomanía en la textura de su pieza, así que siguen su superficie al girar.
//!
//! Todo en `f64` con sumas en orden fijo y senos de `libm`: el mismo cuadro da los
//! mismos bytes en nativo y en WASM (RNF-V2-01). La cámara es ortográfica.
//!
//! - `muneco`: las piezas, su profundidad y sus detalles; `inflado`, su perfil;
//!   `rigida`, la forma de una pieza que trae su malla en 3D, `huesos`, los que la posan, y
//!   `musculos`, su carne, que cambia con la pose.
//! - `pose`: la vista y el giro de cada pieza.
//! - `lienzo`: el cuadro y su estilo; `franja`, el rasterizador y la luz del acabado
//!   vinilo; `acabado`, la del pintado, con las pinceladas de `pincel`.

pub mod acabado;
mod contacto;
mod franja;
mod huesos;
mod inflado;
mod lienzo;
pub mod malla;
mod muneco;
mod musculos;
pub mod pincel;
mod pose;
pub mod relieve;
mod rigida;
mod tela;

pub(crate) use huesos::limite_valido;
pub use huesos::{Angulos, Esqueleto, GIROS};
pub use lienzo::{Estilo, Lienzo, MUESTREO};
pub use muneco::{Base, Detalle, EntradaPieza, Muneco, Pieza};
pub use pose::{Pose, Vista};
pub use rigida::MallaRigida;
pub use tela::Tela;
