//! Formato de proyecto: JSON legible y versionable con git.
//!
//! El orden de las llaves es el de los structs, y serde_json escribe cada `f64` con
//! la representación más corta que se lee de vuelta igual, así que guardar, abrir y
//! volver a guardar da el mismo archivo byte a byte (RF-11).

use crate::cine::ParametrosCine;
use crate::color::Rgba;
use crate::dunas::ParametrosDunas;
use crate::ora;
use crate::pistas::{Parametro, Pista};
use crate::vectorizar::ParametrosVectorizacion;
use crate::{Result, error};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

/// Versión del formato que escribe esta versión de Zootropo. Un archivo con versión
/// menor se migra al abrir; uno con versión mayor se rechaza (RNF-08).
///
/// - 1: iteración 1 (SVG con epiciclos).
/// - 2: vectorización de PNG y JPG, orden de trazos, relleno y colores de la fuente.
///   Un archivo de la 1 se lee igual: los campos nuevos toman su valor por omisión,
///   que dibuja lo mismo que antes.
/// - 3: capas `morph` (`destinos` y el parámetro `forma`). Las capas de antes no
///   cambian: los dos campos se omiten cuando no se usan.
/// - 4: curvas `ease-in`, `ease-out`, `ease-in-out` y `bezier` en los keyframes;
///   parámetros `x`, `y` y `rotacion` (se omiten en 0) y pista de `color`. Un
///   archivo de antes solo cambia su número de versión.
/// - 5: capas `volumen` (v2): un muñeco de piezas, cada una la silueta de un PNG o
///   JPG inflada, girado en 3D, con el bloque `volumen` y los parámetros `giro`,
///   `inclinacion`, `luz_azimut` y `luz_altura`. Las capas de antes no cambian.
/// - 6: capas `humo`, la pista `visible` de los detalles de un muñeco y su `color_luz`.
///   Las capas de antes no cambian.
/// - 7: pistas `mueve_x` y `mueve_y` de las piezas y detalles de un muñeco, y el
///   `recorte` de un detalle. Las capas de antes no cambian.
/// - 8: capas `dunas`, el acabado `cine` de una toma y la `onda` de una pieza. Lo de antes no cambia.
/// - 9: la `capa` de un asset, que lee el PNG de adentro de un `.ora`. Sin ella, el
///   asset es el archivo completo, como antes.
pub const VERSION: u32 = 9;

/// Tope de muestras por contorno: la DFT directa cuesta N², y con 16 384 ya tarda
/// cerca de un segundo por contorno.
pub const MAX_MUESTRAS: u32 = 16_384;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proyecto {
    pub version: u32,
    pub fps: u32,
    /// [ancho, alto] en pixeles.
    pub resolucion: [u32; 2],
    /// Se mezcla (XOR) con la semilla de cada capa `humo` y `dunas`: el mismo número da
    /// el mismo resultado. Las demás capas no la usan.
    pub semilla: u64,
    /// Color de fondo, opaco.
    pub fondo: String,
    pub assets: Vec<Asset>,
    pub escenas: Vec<Escena>,
}

/// Imagen de entrada guardada por referencia, no embebida.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Asset {
    pub id: String,
    /// Ruta relativa a la carpeta del proyecto, con `/`.
    pub ruta: String,
    /// Si `ruta` es un `.ora`, el id de la capa que se usa (el que da `ora::ids`). Sin
    /// ella, el asset es el archivo completo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capa: Option<String>,
    /// `sha256:...` del archivo, o del PNG de la capa; si cambia, el render se detiene en vez de dar otro resultado.
    pub hash: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Escena {
    pub id: String,
    pub nombre: String,
    pub tomas: Vec<Toma>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Toma {
    pub id: String,
    /// Segundos.
    pub duracion: f64,
    pub capas: Vec<Capa>,
    /// Lo que la cámara le hace al cuadro ya compuesto: resplandor, viñeta, grano. No se
    /// aplica con fondo transparente.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cine: Option<ParametrosCine>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TipoCapa {
    /// Contornos de un asset dibujados con epiciclos.
    Fourier,
    /// Igual, pero la forma se transforma de `fuente` a cada asset de `destinos`, en
    /// orden, según el parámetro `forma`.
    Morph,
    /// La silueta de un asset PNG o JPG inflada como pieza con volumen y dibujada en
    /// 3D (v2). De `parametros` usa `escala`, `x`, `y`, `color` y
    /// `colores_originales`; lo demás va en `volumen`.
    Volumen,
    /// Una columna de humo o vapor dibujada por fórmula. De `parametros` usa `x` e `y`
    /// (de dónde sale), `escala` (cuánto sube, en fracción del lado menor del cuadro) y
    /// `color` (el de la luz; su alfa, la opacidad); lo demás va en `humo`.
    Humo,
    /// Un desierto con su cielo, dibujado por fórmula (ver `ParametrosDunas`).
    Dunas,
}

/// Cómo se reparte el avance entre los contornos de una capa.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Orden {
    /// Todos los contornos se dibujan a la vez.
    #[default]
    Simultaneo,
    /// Uno tras otro, en el orden de la fuente; cada uno recibe una parte del avance
    /// proporcional a su largo. Solo el que se está dibujando muestra epiciclos.
    Secuencial,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Capa {
    pub id: String,
    pub tipo: TipoCapa,
    /// Id del asset del que salen los contornos. Vacío (y se omite) en una capa
    /// `volumen`, que lleva un asset por pieza, y en una `humo`, que no usa ninguno.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub fuente: String,
    /// Solo en `morph`: assets a los que se transforma la fuente, en orden. Un asset
    /// puede repetirse (ir y volver).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub destinos: Vec<String>,
    /// En una capa `volumen` puede omitirse: toma los valores por omisión.
    #[serde(default)]
    pub parametros: ParametrosFourier,
    /// Cómo pasar un asset PNG o JPG a contornos. Obligatorio en esos assets y
    /// prohibido en una capa solo de SVG. En `morph` aplica a todos sus raster.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vectorizacion: Option<ParametrosVectorizacion>,
    /// Obligatorio en las capas `volumen` y prohibido en las demás.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volumen: Option<ParametrosVolumen>,
    /// Obligatorio en las capas `humo` y prohibido en las demás.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub humo: Option<ParametrosHumo>,
    /// Obligatorio en las capas `dunas` y prohibido en las demás.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dunas: Option<ParametrosDunas>,
    /// Lo que una pista anima reemplaza al valor fijo de `parametros`.
    pub pistas: Vec<Pista>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParametrosFourier {
    /// N: puntos del contorno más largo para la DFT (par). Los demás contornos de la
    /// capa reciben la misma densidad, con un mínimo de 8.
    pub muestras: u32,
    /// K: epiciclos usados (de 1 a N).
    pub terminos: u32,
    /// Fracción dibujada del recorrido, de 0 a 1.
    pub avance: f64,
    #[serde(default)]
    pub orden: Orden,
    /// Grosor del trazo en pixeles de referencia (1 = 1 px a 1080p).
    pub grosor: f64,
    /// Lado mayor de la figura como fracción del lado menor del cuadro.
    pub escala: f64,
    pub color: String,
    /// Usa el color de cada figura de la fuente (relleno del SVG, color de la región)
    /// en vez de `color`, cuando lo tiene.
    #[serde(default)]
    pub colores_originales: bool,
    /// Opacidad del relleno de las figuras cerradas, de 0 a 1. En orden secuencial,
    /// cada figura se rellena cuando termina de dibujarse.
    #[serde(default)]
    pub relleno: f64,
    /// Dibuja los círculos y brazos de los epiciclos (RF-17).
    pub epiciclos: bool,
    pub color_epiciclos: String,
    /// Solo en `morph`: 0 es la fuente, 1 el primer destino, 1.5 la mitad entre el
    /// primero y el segundo. Se omite en 0.
    #[serde(default, skip_serializing_if = "es_cero")]
    pub forma: f64,
    /// Corrimiento del centro en fracciones del ancho del cuadro. Se omite en 0.
    #[serde(default, skip_serializing_if = "es_cero")]
    pub x: f64,
    /// Corrimiento del centro en fracciones del alto, hacia abajo. Se omite en 0.
    #[serde(default, skip_serializing_if = "es_cero")]
    pub y: f64,
    /// Giro sobre el centro de la figura, en grados y en el sentido de las manecillas.
    /// Se omite en 0.
    #[serde(default, skip_serializing_if = "es_cero")]
    pub rotacion: f64,
}

/// Una columna de humo (ver `crate::humo`). Las medidas van en alturas de la columna (lo
/// que sube una bocanada en su vida), así que cambiar `escala` no cambia su forma.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParametrosHumo {
    /// Bocanadas por segundo: pocas y grandes hacen una columna; muchas y chicas, una hebra.
    pub ritmo: f64,
    /// Segundos que vive una bocanada.
    pub vida: f64,
    /// Radio al salir.
    pub radio: f64,
    /// Cuántas veces ese radio mide al final.
    pub crecimiento: f64,
    /// Ancho de la boca de donde sale.
    pub ancho: f64,
    /// Cuánto la corre el viento a la derecha (negativo: a la izquierda).
    pub viento: f64,
    /// Cuánto se enrosca.
    pub turbulencia: f64,
    /// Ancho de la orilla difusa de cada bocanada, en sus radios.
    pub suavidad: f64,
    pub opacidad: f64,
    /// Dibujos por segundo: 12 es «a doses» en un video de 24.
    pub cadencia: u32,
    /// Hacia dónde está la luz, en grados, como en `volumen`.
    pub luz_azimut: f64,
    pub luz_altura: f64,
    /// Color del lado sin luz.
    pub sombra: String,
    /// Dos columnas con distinta semilla no se mueven igual.
    pub semilla: u32,
}

impl Default for ParametrosHumo {
    fn default() -> Self {
        ParametrosHumo {
            ritmo: 7.0,
            vida: 5.0,
            radio: 0.04,
            crecimiento: 4.0,
            ancho: 0.02,
            viento: 0.2,
            turbulencia: 0.12,
            suavidad: 0.35,
            opacidad: 0.9,
            cadencia: 12,
            luz_azimut: -40.0,
            luz_altura: 35.0,
            sombra: "#6f6484".into(),
            semilla: 0,
        }
    }
}

/// Más bocanadas vivas que esto tardan sin verse distinto.
const MAX_BOCANADAS: f64 = 2000.0;

impl ParametrosHumo {
    pub fn validar(&self) -> Result<()> {
        for (nombre, v, a, b) in [
            ("ritmo", self.ritmo, 0.1, 240.0),
            ("vida", self.vida, 0.1, 120.0),
            ("radio", self.radio, 0.001, 1.0),
            ("crecimiento", self.crecimiento, 0.1, 50.0),
            ("ancho", self.ancho, 0.0, 10.0),
            ("viento", self.viento, -10.0, 10.0),
            ("turbulencia", self.turbulencia, 0.0, 10.0),
            ("suavidad", self.suavidad, 0.0, 1.0),
            ("opacidad", self.opacidad, 0.0, 1.0),
        ] {
            if !(a..=b).contains(&v) {
                return Err(error!("humo: {nombre} = {v} fuera de {a} a {b}"));
            }
        }
        if self.ritmo * self.vida > MAX_BOCANADAS {
            return Err(error!(
                "humo: ritmo × vida = {} bocanadas a la vez; el máximo es {MAX_BOCANADAS}",
                self.ritmo * self.vida
            ));
        }
        if !(1..=240).contains(&self.cadencia) {
            return Err(error!("humo: cadencia = {} fuera de 1 a 240", self.cadencia));
        }
        if !(self.luz_azimut.is_finite() && self.luz_altura.is_finite()) {
            return Err(error!("humo: los ángulos deben ser números finitos"));
        }
        Rgba::desde_hex(&self.sombra).map_err(|e| error!("humo: sombra: {e}"))?;
        Ok(())
    }
}

/// Cómo se ilumina un muñeco.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Acabado {
    /// Cada pieza por su lado, con bandas duras, brillo blanco y línea pareja.
    #[default]
    Vinilo,
    /// La figura completa: luz compartida, sombras entre piezas, oclusión y línea de
    /// color (`volumen::acabado`).
    Pintado,
}

impl Acabado {
    fn es_vinilo(&self) -> bool {
        *self == Acabado::Vinilo
    }
}

/// Cómo se infla, se gira y se ilumina una capa `volumen` (RF-V2-07 y RF-V2-08).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParametrosVolumen {
    /// Grados alrededor del eje vertical; positivo, la cara gira hacia la derecha de
    /// quien mira.
    #[serde(default)]
    pub giro: f64,
    /// Grados alrededor del eje horizontal; positivo, la cara mira hacia arriba.
    #[serde(default)]
    pub inclinacion: f64,
    /// Las piezas del muñeco, de la de abajo a la de arriba (el orden del dibujo).
    pub piezas: Vec<PiezaVolumen>,
    /// Multiplica la altura del inflado de todas las piezas: 1 vuelve un disco una esfera.
    pub grosor: f64,
    /// Dirección de la luz en grados: azimut desde el frente (positivo a la derecha)
    /// y altura sobre el horizonte.
    pub luz_azimut: f64,
    pub luz_altura: f64,
    /// 0 sin bandas (color plano); si no, de 2 a 8.
    pub bandas: u32,
    pub brillo: bool,
    /// Luz de borde (rim).
    pub borde: bool,
    /// Grosor del contorno en pixeles de referencia (1 = 1 px a 1080p); 0 lo apaga.
    pub contorno: f64,
    /// Tinte que multiplica al color en la banda más oscura.
    pub sombra: String,
    /// Color del contorno.
    pub tinta: String,
    #[serde(default, skip_serializing_if = "Acabado::es_vinilo")]
    pub acabado: Acabado,
    /// Tamaño de las pinceladas del acabado pintado: 1 el normal, hasta 4. Se omite en
    /// 0 (sin ellas).
    #[serde(default, skip_serializing_if = "es_cero")]
    pub pinceladas: f64,
    /// Color de la luz en el acabado pintado: multiplica lo iluminado (un atardecer
    /// naranja). Sin él, un blanco apenas cálido.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_luz: Option<String>,
}

/// Una pieza de un muñeco: un asset PNG o JPG con fondo transparente.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PiezaVolumen {
    pub id: String,
    /// Id del asset.
    pub fuente: String,
    /// Esquina superior izquierda de la imagen en el lienzo del personaje, en
    /// pixeles. Se omite en [0, 0].
    #[serde(default, skip_serializing_if = "es_origen")]
    pub origen: [f64; 2],
    /// Multiplica la altura de esta pieza. Se omite en 1.
    #[serde(default = "uno", skip_serializing_if = "es_uno")]
    pub grosor: f64,
    /// z del plano medio de la pieza, en pixeles del lienzo, hacia quien mira. Sin
    /// ella, la menor que deja la pieza delante de las de abajo donde se tapan, para
    /// que de frente se vea el dibujo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profundidad: Option<f64>,
    /// Pieza a la que va cosida: toma su profundidad si no trae una propia y sigue sus
    /// movimientos. En un detalle, la pieza sobre la que se pega.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub padre: Option<String>,
    /// Punto del lienzo sobre el que gira la pieza. Sin él, el centro de lo que comparte
    /// con su padre, o el de su caja.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pivote: Option<[f64; 2]>,
    /// No se infla: su dibujo se pega a la superficie del padre (ojos, boca, líneas).
    #[serde(default, skip_serializing_if = "es_falso")]
    pub detalle: bool,
    /// En un detalle: otro detalle de la misma pieza que lo recorta. Solo se ve donde
    /// aquel tiene tinta, aunque esté escondido (un iris dentro de su ojo).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recorte: Option<String>,
    /// Toda la imagen es la pieza, aunque no tenga transparencia: un cielo o un fondo.
    /// Sin esto, en una imagen opaca la pieza es lo que no se parece al color de la
    /// esquina (un dibujo sobre papel).
    #[serde(default, skip_serializing_if = "es_falso")]
    pub completa: bool,
    /// Forma del corte de la pieza. Se omite en `globo`.
    #[serde(default, skip_serializing_if = "Perfil::es_globo")]
    pub perfil: Perfil,
    /// En `bisel` y `lamina`: distancia al borde, en pixeles del lienzo, en la que la
    /// orilla redonda llega a la cara plana (también la mitad del grueso). Sin ella,
    /// 24 en `bisel` y 4 en `lamina`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radio: Option<f64>,
    /// Puntos de altura puestos a mano: suman `altura` (pixeles del lienzo; negativa
    /// hunde) a la del perfil, solo en el frente, y valen cero en el
    /// contorno.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub relieve: Vec<PuntoRelieve>,
    /// Ondea como tela desde su pivote (una venda, un mechón). Sin ella es rígida.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub onda: Option<Onda>,
}

/// La onda que recorre una pieza de tela, del pivote a la punta suelta.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Onda {
    /// Hacia dónde cuelga o vuela desde el pivote, en grados: 0 a la derecha, 90 abajo.
    pub direccion: f64,
    /// Cuánto se aparta la punta y cuánto mide una onda, en pixeles del lienzo.
    pub amplitud: f64,
    pub largo: f64,
    /// Ondas por segundo, y en qué parte de la onda empieza (de 0 a 1).
    pub velocidad: f64,
    #[serde(default, skip_serializing_if = "es_cero")]
    pub fase: f64,
}

impl Onda {
    fn validar(&self) -> Result<()> {
        let todos = [self.direccion, self.amplitud, self.velocidad, self.fase];
        if todos.iter().any(|v| !v.is_finite() || v.abs() > 1e5) || !(1.0..=1e5).contains(&self.largo) {
            return Err(error!("onda: números fuera de rango (el largo, de 1 a 100 000)"));
        }
        Ok(())
    }
}

/// Un punto de altura sobre una pieza, en pixeles del lienzo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PuntoRelieve {
    pub x: f64,
    pub y: f64,
    pub altura: f64,
    /// Hasta dónde llega, en pixeles: un bulto local (una nariz), recortado al borde de
    /// la pieza. Sin él, la altura se reparte por toda la pieza (una panza).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radio: Option<f64>,
}

/// Cómo se infla una pieza (V2.3).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Perfil {
    /// Poisson: cada parte se infla según su grosor, como un globo (cabeza, cuerpo).
    /// En lo alargado el corte sale √2 más alto que ancho; `grosor` 0.7 lo vuelve un
    /// tubo redondo (brazos, piernas).
    #[default]
    Globo,
    /// Cara plana con la orilla redonda de radio `radio` (ropa, zapatos, placas).
    Bisel,
    /// Un bisel delgado: lámina de grueso 2·`radio` (mechones, tela, papel).
    Lamina,
}

impl Perfil {
    fn es_globo(&self) -> bool {
        *self == Perfil::Globo
    }

    /// Radio de la orilla redonda si no se da otro; `None` en `globo`.
    pub fn radio_por_omision(self) -> Option<f64> {
        match self {
            Perfil::Globo => None,
            Perfil::Bisel => Some(24.0),
            Perfil::Lamina => Some(4.0),
        }
    }
}

fn uno() -> f64 {
    1.0
}

fn es_uno(v: &f64) -> bool {
    *v == 1.0
}

fn es_origen(v: &[f64; 2]) -> bool {
    *v == [0.0, 0.0]
}

fn es_falso(v: &bool) -> bool {
    !*v
}

impl PiezaVolumen {
    /// Una pieza con todo por omisión.
    pub fn nueva(id: &str, fuente: &str) -> Self {
        PiezaVolumen {
            id: id.into(),
            fuente: fuente.into(),
            origen: [0.0, 0.0],
            grosor: 1.0,
            profundidad: None,
            padre: None,
            pivote: None,
            detalle: false,
            recorte: None,
            completa: false,
            perfil: Perfil::Globo,
            radio: None,
            relieve: Vec::new(),
            onda: None,
        }
    }
}

impl Default for ParametrosVolumen {
    fn default() -> Self {
        ParametrosVolumen {
            piezas: Vec::new(),
            giro: 0.0,
            inclinacion: 0.0,
            grosor: 1.0,
            luz_azimut: -40.0,
            luz_altura: 35.0,
            bandas: 3,
            brillo: true,
            borde: true,
            contorno: 3.0,
            sombra: "#585080".into(),
            tinta: "#100e14".into(),
            acabado: Acabado::Vinilo,
            pinceladas: 0.0,
            color_luz: None,
        }
    }
}

impl ParametrosVolumen {
    pub fn validar(&self) -> Result<()> {
        if !(self.grosor > 0.0 && self.grosor <= 10.0) {
            return Err(error!("volumen: grosor = {} fuera de (0, 10]", self.grosor));
        }
        if self.bandas == 1 || self.bandas > 8 {
            return Err(error!(
                "volumen: bandas = {} (0 para apagarlas o de 2 a 8)",
                self.bandas
            ));
        }
        if !(self.contorno >= 0.0 && self.contorno <= 100.0) {
            return Err(error!("volumen: contorno = {} fuera de 0 a 100", self.contorno));
        }
        if self.pinceladas != 0.0 && !(0.25..=4.0).contains(&self.pinceladas) {
            return Err(error!(
                "volumen: pinceladas = {} (0 para quitarlas o de 0.25 a 4)",
                self.pinceladas
            ));
        }
        for v in [self.giro, self.inclinacion, self.luz_azimut, self.luz_altura] {
            if !v.is_finite() {
                return Err(error!("volumen: los ángulos deben ser números finitos"));
            }
        }
        Rgba::desde_hex(&self.sombra).map_err(|e| error!("volumen: sombra: {e}"))?;
        Rgba::desde_hex(&self.tinta).map_err(|e| error!("volumen: tinta: {e}"))?;
        if let Some(c) = &self.color_luz {
            Rgba::desde_hex(c).map_err(|e| error!("volumen: color_luz: {e}"))?;
        }
        if !self.piezas.iter().any(|p| !p.detalle) {
            return Err(error!("volumen: hace falta al menos una pieza que no sea detalle"));
        }
        let mut ids = HashSet::new();
        for p in &self.piezas {
            if !ids.insert(p.id.as_str()) {
                return Err(error!("volumen: pieza repetida {}", p.id));
            }
            let finitos = p
                .origen
                .iter()
                .chain(&p.profundidad)
                .chain(p.pivote.iter().flatten())
                .all(|v| v.is_finite());
            if let Some(o) = &p.onda {
                o.validar().map_err(|e| error!("volumen: pieza {}: {e}", p.id))?;
                if p.detalle {
                    return Err(error!("volumen: {}: un detalle no lleva «onda»", p.id));
                }
            }
            if let Some(r) = p.radio {
                if p.perfil == Perfil::Globo {
                    return Err(error!(
                        "volumen: pieza {}: «radio» solo aplica a los perfiles bisel y lamina",
                        p.id
                    ));
                }
                if !(r > 0.0 && r <= 4096.0) {
                    return Err(error!("volumen: pieza {}: radio = {r} fuera de (0, 4096]", p.id));
                }
            }
            if p.relieve
                .iter()
                .any(|r| !(r.x.is_finite() && r.y.is_finite() && r.altura.abs() <= 4096.0))
            {
                return Err(error!(
                    "volumen: pieza {}: un punto de relieve no es finito o pasa de ±4096",
                    p.id
                ));
            }
            if p.relieve
                .iter()
                .filter_map(|r| r.radio)
                .any(|r| !(4.0..=4096.0).contains(&r))
            {
                return Err(error!(
                    "volumen: pieza {}: el radio de un punto de relieve va de 4 a 4096",
                    p.id
                ));
            }
            if p.detalle && !p.relieve.is_empty() {
                return Err(error!(
                    "volumen: pieza {}: un detalle no se infla y no lleva relieve",
                    p.id
                ));
            }
            if !finitos || !(p.grosor > 0.0 && p.grosor <= 10.0) {
                return Err(error!(
                    "volumen: pieza {}: origen, profundidad, pivote o grosor fuera de rango",
                    p.id
                ));
            }
        }
        let pieza = |id: &str| self.piezas.iter().find(|p| p.id == id);
        for p in &self.piezas {
            match (&p.padre, p.detalle) {
                (None, true) => return Err(error!("volumen: el detalle {} necesita un padre", p.id)),
                (Some(padre), _) => {
                    let Some(q) = pieza(padre) else {
                        return Err(error!("volumen: pieza {}: no existe el padre «{padre}»", p.id));
                    };
                    if q.detalle {
                        return Err(error!("volumen: pieza {}: el padre «{padre}» es un detalle", p.id));
                    }
                    // Sin ciclos: subir de padre en padre termina antes de dar la vuelta.
                    let mut actual = q;
                    for _ in 0..self.piezas.len() {
                        match actual.padre.as_deref().and_then(pieza) {
                            Some(siguiente) if siguiente.id == p.id => {
                                return Err(error!("volumen: la pieza {} es su propio ancestro", p.id));
                            }
                            Some(siguiente) => actual = siguiente,
                            None => break,
                        }
                    }
                }
                (None, false) => {}
            }
            if let Some(r) = &p.recorte
                && !(p.detalle && *r != p.id && pieza(r).is_some_and(|q| q.detalle && q.padre == p.padre))
            {
                return Err(error!(
                    "volumen: pieza {}: solo un detalle se recorta, y con otro detalle de su misma pieza, no con «{r}»",
                    p.id
                ));
            }
        }
        Ok(())
    }
}

fn es_cero(v: &f64) -> bool {
    *v == 0.0
}

impl Default for ParametrosFourier {
    fn default() -> Self {
        ParametrosFourier {
            muestras: 1024,
            terminos: 1024,
            avance: 1.0,
            orden: Orden::Simultaneo,
            grosor: 4.0,
            escala: 0.8,
            color: "#f2ead8".into(),
            colores_originales: false,
            relleno: 0.0,
            epiciclos: true,
            color_epiciclos: "#8f88b880".into(),
            forma: 0.0,
            x: 0.0,
            y: 0.0,
            rotacion: 0.0,
        }
    }
}

impl Proyecto {
    pub fn desde_json(texto: &str) -> Result<Proyecto> {
        // Se lee la versión antes que el resto para dar un error claro con archivos más nuevos.
        #[derive(Deserialize)]
        struct SoloVersion {
            version: u32,
        }
        let SoloVersion { version } =
            serde_json::from_str(texto).map_err(|e| error!("el proyecto no es JSON válido o no tiene versión: {e}"))?;
        if version > VERSION {
            return Err(error!(
                "el proyecto es de la versión {version} del formato; esta versión de Zootropo lee hasta la {VERSION}"
            ));
        }
        if version == 0 {
            return Err(error!("versión de formato 0 inválida"));
        }
        let mut proyecto: Proyecto = serde_json::from_str(texto).map_err(|e| error!("proyecto inválido: {e}"))?;
        // De la 1 a la 9: solo agregan campos o curvas con valor por omisión; serde ya los llenó.
        proyecto.version = VERSION;
        proyecto.validar()?;
        Ok(proyecto)
    }

    pub fn a_json(&self) -> String {
        let mut texto = serde_json::to_string_pretty(self).expect("un Proyecto siempre se serializa");
        texto.push('\n');
        texto
    }

    pub fn cargar(ruta: &Path) -> Result<Proyecto> {
        let texto = std::fs::read_to_string(ruta).map_err(|e| error!("no se pudo leer {}: {e}", ruta.display()))?;
        Proyecto::desde_json(&texto).map_err(|e| error!("{}: {e}", ruta.display()))
    }

    pub fn guardar(&self, ruta: &Path) -> Result<()> {
        self.validar()?;
        std::fs::write(ruta, self.a_json()).map_err(|e| error!("no se pudo escribir {}: {e}", ruta.display()))
    }

    /// Proyecto de una toma con una capa de Fourier sobre `asset`, listo para renderizar.
    /// `vectorizacion` va solo si el asset es PNG o JPG.
    pub fn nuevo(
        asset: Asset,
        duracion: f64,
        parametros: ParametrosFourier,
        vectorizacion: Option<ParametrosVectorizacion>,
        pistas: Vec<Pista>,
    ) -> Proyecto {
        Proyecto {
            version: VERSION,
            fps: 24,
            resolucion: [1920, 1080],
            semilla: 0,
            fondo: "#16141c".into(),
            escenas: vec![Escena {
                id: "escena-1".into(),
                nombre: "Escena 1".into(),
                tomas: vec![Toma {
                    id: "toma-1".into(),
                    duracion,
                    capas: vec![Capa {
                        id: "capa-1".into(),
                        tipo: TipoCapa::Fourier,
                        fuente: asset.id.clone(),
                        destinos: Vec::new(),
                        parametros,
                        vectorizacion,
                        volumen: None,
                        humo: None,
                        dunas: None,
                        pistas,
                    }],
                    cine: None,
                }],
            }],
            assets: vec![asset],
        }
    }

    pub fn validar(&self) -> Result<()> {
        if self.version != VERSION {
            return Err(error!("versión de formato {} (se esperaba {VERSION})", self.version));
        }
        if !(1..=240).contains(&self.fps) {
            return Err(error!("fps = {} fuera de 1 a 240", self.fps));
        }
        validar_resolucion(self.resolucion)?;
        if Rgba::desde_hex(&self.fondo)?.0[3] != 255 {
            return Err(error!("el fondo debe ser opaco"));
        }

        let mut ids_assets = HashSet::new();
        for a in &self.assets {
            if !ids_assets.insert(a.id.as_str()) {
                return Err(error!("asset repetido: {}", a.id));
            }
            if a.ruta.is_empty() || Path::new(&a.ruta).is_absolute() || a.ruta.contains('\\') {
                return Err(error!(
                    "asset {}: la ruta debe ser relativa al proyecto y con «/»",
                    a.id
                ));
            }
            if !a.hash.starts_with("sha256:") || a.hash.len() != 71 {
                return Err(error!("asset {}: hash inválido «{}»", a.id, a.hash));
            }
            if a.capa.as_ref().is_some_and(String::is_empty) {
                return Err(error!("asset {}: la capa está vacía; sin capa, omite el campo", a.id));
            }
        }

        // Ids de escenas y tomas únicos en todo el proyecto: `--toma X` no puede ser ambiguo.
        let mut ids = HashSet::new();
        for e in &self.escenas {
            if !ids.insert(e.id.as_str()) {
                return Err(error!("id repetido: {}", e.id));
            }
            for t in &e.tomas {
                if !ids.insert(t.id.as_str()) {
                    return Err(error!("id repetido: {}", t.id));
                }
                if !(t.duracion > 0.0 && t.duracion <= 86_400.0) {
                    return Err(error!("toma {}: duración {} s fuera de rango", t.id, t.duracion));
                }
                if let Some(c) = &t.cine {
                    c.validar().map_err(|e| error!("toma {}: {e}", t.id))?;
                }
                let mut ids_capas = HashSet::new();
                for c in &t.capas {
                    if !ids_capas.insert(c.id.as_str()) {
                        return Err(error!("toma {}: capa repetida {}", t.id, c.id));
                    }
                    let volumen = c.tipo == TipoCapa::Volumen;
                    let humo = c.tipo == TipoCapa::Humo;
                    let dunas = c.tipo == TipoCapa::Dunas;
                    if (volumen || humo || dunas) != c.fuente.is_empty() {
                        return Err(error!(
                            "capa {}: {}",
                            c.id,
                            match c.tipo {
                                TipoCapa::Volumen => "una capa volumen no lleva fuente: cada pieza tiene la suya",
                                TipoCapa::Humo | TipoCapa::Dunas => "una capa humo o dunas no lleva fuente",
                                _ => "falta la fuente",
                            }
                        ));
                    }
                    match (&c.humo, humo) {
                        (Some(h), true) => h.validar().map_err(|e| error!("capa {}: {e}", c.id))?,
                        (None, true) => return Err(error!("capa {}: una capa humo necesita el bloque «humo»", c.id)),
                        (Some(_), false) => return Err(error!("capa {}: «humo» solo aplica a capas humo", c.id)),
                        (None, false) => {}
                    }
                    match (&c.dunas, dunas) {
                        (Some(d), true) => {
                            d.validar().map_err(|e| error!("capa {}: {e}", c.id))?;
                            if let Some(f) = &d.figura
                                && !t.capas.iter().any(|q| q.id == *f && q.tipo == TipoCapa::Volumen)
                            {
                                return Err(error!(
                                    "capa {}: la figura «{f}» no es una capa volumen de la toma",
                                    c.id
                                ));
                            }
                        }
                        (None, true) => return Err(error!("capa {}: una capa dunas necesita el bloque «dunas»", c.id)),
                        (Some(_), false) => return Err(error!("capa {}: «dunas» solo aplica a capas dunas", c.id)),
                        (None, false) => {}
                    }
                    let piezas = c.volumen.iter().flat_map(|v| &v.piezas).map(|p| &p.fuente);
                    for fuente in std::iter::once(&c.fuente)
                        .filter(|f| !f.is_empty())
                        .chain(&c.destinos)
                        .chain(piezas)
                    {
                        if !ids_assets.contains(fuente.as_str()) {
                            return Err(error!("capa {}: no existe el asset «{fuente}»", c.id));
                        }
                    }
                    c.parametros.validar().map_err(|e| error!("capa {}: {e}", c.id))?;
                    let morph = c.tipo == TipoCapa::Morph;
                    if morph && c.destinos.is_empty() {
                        return Err(error!("capa {}: una capa morph necesita al menos un destino", c.id));
                    }
                    if !morph && !c.destinos.is_empty() {
                        return Err(error!("capa {}: «destinos» solo aplica a capas morph", c.id));
                    }
                    if c.parametros.forma > c.destinos.len() as f64 {
                        return Err(error!(
                            "capa {}: forma = {} pasa del último destino ({})",
                            c.id,
                            c.parametros.forma,
                            c.destinos.len()
                        ));
                    }
                    if !morph && c.pistas.iter().any(|p| p.parametro == Parametro::Forma) {
                        return Err(error!("capa {}: la pista de forma solo aplica a capas morph", c.id));
                    }
                    match (&c.volumen, volumen) {
                        (Some(v), true) => v.validar().map_err(|e| error!("capa {}: {e}", c.id))?,
                        (None, true) => {
                            return Err(error!("capa {}: una capa volumen necesita el bloque «volumen»", c.id));
                        }
                        (Some(_), false) => return Err(error!("capa {}: «volumen» solo aplica a capas volumen", c.id)),
                        (None, false) => {}
                    }
                    if (volumen || humo || dunas) && c.vectorizacion.is_some() {
                        return Err(error!("capa {}: una capa volumen, humo o dunas no se vectoriza", c.id));
                    }
                    for p in &c.pistas {
                        let visible = p.parametro == Parametro::Visible;
                        let tela = matches!(p.parametro, Parametro::Onda | Parametro::Dobla);
                        let mueve = matches!(p.parametro, Parametro::MueveX | Parametro::MueveY);
                        let Some(id) = &p.pieza else {
                            if visible || mueve || tela {
                                return Err(error!(
                                    "capa {}: la pista de {:?} necesita en «pieza» lo que anima",
                                    c.id, p.parametro
                                ));
                            }
                            continue;
                        };
                        let pieza = c.volumen.iter().flat_map(|v| &v.piezas).find(|q| &q.id == id);
                        if visible {
                            if !matches!(pieza, Some(q) if q.detalle) {
                                return Err(error!(
                                    "capa {}: la pista visible anima «{id}», que no es un detalle",
                                    c.id
                                ));
                            }
                            continue;
                        }
                        if tela && pieza.is_some_and(|q| q.onda.is_none() || q.detalle) {
                            return Err(error!("capa {}: la pieza «{id}» no tiene «onda» que animar", c.id));
                        }
                        if (mueve || tela) && pieza.is_some() {
                            continue;
                        }
                        if !matches!(pieza, Some(q) if !q.detalle) {
                            return Err(error!(
                                "capa {}: la pista de {:?} anima la pieza «{id}», que no existe o es un detalle",
                                c.id, p.parametro
                            ));
                        }
                        if !matches!(
                            p.parametro,
                            Parametro::Giro | Parametro::Inclinacion | Parametro::Rotacion
                        ) {
                            return Err(error!(
                                "capa {}: una pieza solo anima giro, inclinacion, rotacion, mueve_x o mueve_y, no {:?}",
                                c.id, p.parametro
                            ));
                        }
                    }
                    if let Some(p) = c.pistas.iter().filter(|p| p.pieza.is_none()).find(|p| {
                        p.parametro.es_de_volumen() != volumen
                            && !matches!(
                                p.parametro,
                                Parametro::X | Parametro::Y | Parametro::Escala | Parametro::Color
                            )
                    }) {
                        let cual = if volumen { "una capa volumen" } else { "capas volumen" };
                        return Err(error!("capa {}: la pista {:?} no aplica a {cual}", c.id, p.parametro));
                    }
                    if (humo || dunas)
                        && let Some(p) = c.pistas.iter().find(|p| {
                            !matches!(
                                p.parametro,
                                Parametro::X | Parametro::Y | Parametro::Escala | Parametro::Color
                            )
                        })
                    {
                        return Err(error!(
                            "capa {}: la pista {:?} no aplica a una capa humo o dunas",
                            c.id, p.parametro
                        ));
                    }
                    if let Some(v) = &c.vectorizacion {
                        v.validar().map_err(|e| error!("capa {}: vectorizacion: {e}", c.id))?;
                    }
                    let mut animados = HashSet::new();
                    for p in &c.pistas {
                        p.validar().map_err(|e| error!("capa {}: {e}", c.id))?;
                        if !animados.insert((p.parametro, p.pieza.clone())) {
                            return Err(error!("capa {}: dos pistas para {:?}", c.id, p.parametro));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Todas las tomas en orden de escenas.
    pub fn tomas(&self) -> impl Iterator<Item = &Toma> {
        self.escenas.iter().flat_map(|e| &e.tomas)
    }

    pub fn toma(&self, id: &str) -> Result<&Toma> {
        self.tomas().find(|t| t.id == id).ok_or_else(|| {
            let ids: Vec<&str> = self.tomas().map(|t| t.id.as_str()).collect();
            error!("no existe la toma «{id}»; hay: {}", ids.join(", "))
        })
    }

    /// Lee los bytes de cada asset desde la carpeta del proyecto y verifica su hash. Un
    /// `.ora` se abre una sola vez aunque dé muchas capas.
    pub fn leer_assets(&self, carpeta: &Path) -> Result<BTreeMap<String, Vec<u8>>> {
        let mut salida = BTreeMap::new();
        let mut oras: BTreeMap<&str, BTreeMap<String, Vec<u8>>> = BTreeMap::new();
        for a in &self.assets {
            let ruta = carpeta.join(&a.ruta);
            let leer =
                || std::fs::read(&ruta).map_err(|e| error!("asset {}: no se pudo leer {}: {e}", a.id, ruta.display()));
            let datos = if let Some(capa) = &a.capa {
                if !oras.contains_key(a.ruta.as_str()) {
                    let (capas, _) =
                        ora::leer(&leer()?).map_err(|e| error!("asset {}: {}: {e}", a.id, ruta.display()))?;
                    let ids = ora::ids(&capas);
                    oras.insert(&a.ruta, ids.into_iter().zip(capas.into_iter().map(|c| c.png)).collect());
                }
                let capas = &oras[a.ruta.as_str()];
                let png = capas.get(capa).ok_or_else(|| {
                    let hay: Vec<&str> = capas.keys().map(String::as_str).collect();
                    error!(
                        "asset {}: {} no tiene la capa «{capa}»; hay: {}.\nSi le cambiaste el nombre o la quitaste, usa «actualizar» con ese .ora.",
                        a.id,
                        ruta.display(),
                        hay.join(", ")
                    )
                })?;
                png.clone()
            } else {
                leer()?
            };
            let hash = crate::sha256(&datos);
            if hash != a.hash {
                if let Some(capa) = &a.capa {
                    return Err(error!(
                        "la capa «{capa}» de {} cambió desde que se agregó al proyecto (asset {}).\nSi el cambio es a propósito, usa «actualizar» con ese .ora en cada toma donde salga.",
                        ruta.display(),
                        a.id
                    ));
                }
                return Err(error!(
                    "el asset {} cambió desde que se agregó al proyecto ({}).\n  guardado: {}\n  actual:   {}\nSi el cambio es a propósito, pon el hash actual en el proyecto.",
                    a.id,
                    ruta.display(),
                    a.hash,
                    hash
                ));
            }
            salida.insert(a.id.clone(), datos);
        }
        Ok(salida)
    }
}

pub fn validar_resolucion([ancho, alto]: [u32; 2]) -> Result<()> {
    // Pares porque el video sale en yuv420p, que submuestrea el color en bloques de 2×2.
    let valido = |v: u32| (16..=8192).contains(&v) && v.is_multiple_of(2);
    if !valido(ancho) || !valido(alto) {
        return Err(error!(
            "resolución {ancho}x{alto} inválida: cada lado debe ser par y de 16 a 8192"
        ));
    }
    Ok(())
}

impl ParametrosFourier {
    pub fn validar(&self) -> Result<()> {
        if self.muestras < 4 || !self.muestras.is_multiple_of(2) || self.muestras > MAX_MUESTRAS {
            return Err(error!(
                "muestras = {} debe ser par, de 4 a {MAX_MUESTRAS}",
                self.muestras
            ));
        }
        if self.terminos < 1 || self.terminos > self.muestras {
            return Err(error!(
                "terminos = {} debe ir de 1 a muestras ({})",
                self.terminos, self.muestras
            ));
        }
        if !(0.0..=1.0).contains(&self.avance) {
            return Err(error!("avance = {} fuera de 0 a 1", self.avance));
        }
        if !(self.forma >= 0.0 && self.forma.is_finite()) {
            return Err(error!("forma = {} debe ser 0 o más", self.forma));
        }
        if !(0.0..=1.0).contains(&self.relleno) {
            return Err(error!("relleno = {} fuera de 0 a 1", self.relleno));
        }
        if !(self.grosor > 0.0 && self.grosor.is_finite()) || !(self.escala > 0.0 && self.escala.is_finite()) {
            return Err(error!("grosor y escala deben ser positivos"));
        }
        if ![self.x, self.y, self.rotacion].iter().all(|v| v.is_finite()) {
            return Err(error!("x, y y rotacion deben ser finitos"));
        }
        Rgba::desde_hex(&self.color)?;
        Rgba::desde_hex(&self.color_epiciclos)?;
        Ok(())
    }
}
