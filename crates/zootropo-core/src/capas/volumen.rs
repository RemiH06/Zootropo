//! Capas `volumen`: un muñeco de piezas infladas que gira, se ilumina y se actúa en 3D.
//!
//! Aquí va lo que es de la capa: sus campos en el proyecto, sus reglas, qué detalles se
//! ven y qué pista mueve a cada pieza. Inflar, posar y rasterizar es de `crate::volumen`.

use super::limites::{self, Limites};
use super::{Capa, Comun, Contexto, Cuadro, Preparada, contenido, es_cero};
use crate::color::Rgba;
use crate::pistas::{Parametro, Pista};
use crate::raster::{Formato, Imagen};
use crate::volumen::{Angulos, Base, Detalle, EntradaPieza, Estilo, GIROS, Lienzo, MallaRigida, Muneco, Pose, Tela, Vista};
use crate::{Result, error};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use tiny_skia::{Pixmap, PixmapPaint, Transform};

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

/// Rayado: líneas de tinta donde la luz bajó, pegadas al dibujo, como el sombreado a
/// pluma. Va al final, con toda la luz ya puesta (bandas, sombras, oclusión), y sirve igual
/// en los dos acabados. Se ensanchan hacia lo más oscuro.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Rayado {
    /// Distancia entre líneas, en pixeles del dibujo de la pieza.
    pub espacio: f64,
    /// Ángulo de las líneas en el dibujo, en grados (0: horizontales).
    pub angulo: f64,
    /// Desde cuánta oscuridad se raya: 0 en todo, 1 en nada. La oscuridad es cuánto bajó
    /// la luz contra el color del dibujo (la banda más oscura con la sombra de Constantina
    /// queda en ~0.6).
    pub umbral: f64,
    /// Una segunda familia, a 90°, en la mitad más oscura de lo rayado.
    pub cruzado: bool,
    /// Cuánto siguen las líneas la forma, en grados: cada línea es el corte de la pieza
    /// con un plano inclinado esto hacia la cámara, así se curva donde la pieza se abulta
    /// (anillos alrededor de un brazo, curvas en una mejilla). 0: rectas en el dibujo.
    pub curva: f64,
    /// Cuánto vuelve la pieza papel, como el manga: con 1 el color se aclara a blanco y
    /// las líneas miden lo oscuro del tono y no solo cuánto bajó la luz, así un manto
    /// oscuro queda muy rayado y no negro lleno. La oscuridad de la pieza se estira además
    /// a todo el rango en cada cuadro (del 5 % más claro al 5 % más oscuro), para que lo
    /// claro quede en papel. 0: el color del dibujo con su sombra.
    #[serde(skip_serializing_if = "es_cero")]
    pub papel: f64,
    /// Desde qué oscuridad va tinta llena, como el negro sólido del pelo en el manga. Con
    /// papel, la oscuridad ya va estirada. 0: sin negro lleno.
    #[serde(skip_serializing_if = "es_cero")]
    pub negro: f64,
    /// Desde qué saturación (0 a 1) un color del dibujo se queda como es: ni se raya, ni se
    /// vuelve papel, ni cuenta al estirar lo oscuro. Lo que queda por estirar puede ser solo
    /// tinta o solo claro: la tinta no se vuelve papel ni lo claro negro lleno. Para lo que
    /// sobrevive en una página en blanco y negro. 0: ninguno.
    #[serde(skip_serializing_if = "es_cero")]
    pub color: f64,
}

impl Default for Rayado {
    fn default() -> Self {
        Rayado {
            espacio: 8.0,
            angulo: 45.0,
            umbral: 0.35,
            cruzado: true,
            curva: 45.0,
            papel: 0.0,
            negro: 0.0,
            color: 0.0,
        }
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
    /// Cuánto cambia el grosor del contorno a lo largo de la línea, como el trazo de una
    /// pluma que aprieta y suelta: 0 parejo; 1, de 0.3 a 1.7 veces el grosor. Va pegado al
    /// dibujo, no a la pantalla: al girar, el trazo grueso sigue en su lugar. Se omite en 0.
    #[serde(default, skip_serializing_if = "es_cero")]
    pub temblor: f64,
    /// Dibujos por segundo con los que el temblor cambia, como una línea que se redibuja a
    /// mano (12: a doses en un video de 24). 0 lo deja fijo. Se omite en 0.
    #[serde(default, skip_serializing_if = "es_cero")]
    pub hervor: f64,
    /// Con el acabado pintado, el contorno en `tinta` en vez del color de su pieza
    /// oscurecido: la línea de pluma. En vinilo ya es tinta. Se omite si es falso.
    #[serde(default, skip_serializing_if = "es_falso")]
    pub linea_tinta: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rayado: Option<Rayado>,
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
    /// Es la misma piel que su padre (pantorrilla y muslo, pie y pantorrilla): no le
    /// gana encima donde se tapan. Se unen como dos volúmenes que se tocan: la silueta
    /// sigue entera, sin la orilla ni la línea de la hija sobre el padre, y donde se
    /// cruzan queda el pliegue. Necesita `padre`.
    #[serde(default, skip_serializing_if = "es_falso")]
    pub piel: bool,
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
    /// Id de un asset JSON con su forma en 3D (`vertices` en pixeles del lienzo, z hacia
    /// quien mira desde su plano medio, y `triangulos`): no se infla, y su imagen solo
    /// da el color, visto de frente. Sin perfil, radio ni relieve. Cosida a otra
    /// pieza con malla (el pelo sobre la cabeza), la tapa o no solo por su geometría; si
    /// ondea (un mechón), manda el orden del dibujo: al doblarse no sigue la superficie.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub malla: Option<String>,
    /// Hasta dónde la deja girar su articulación: lo que una pista pida de más se
    /// recorta. Los de una malla con huesos van en su asset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limites: Option<Limites>,
    /// Da luz en vez de recibirla (un ojo que brilla, una llama): se ve del color de su
    /// dibujo, sin sombra ni rayado. El halo lo pone `cine.resplandor`.
    #[serde(default, skip_serializing_if = "es_falso")]
    pub luz_propia: bool,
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
            piel: false,
            perfil: Perfil::Globo,
            radio: None,
            relieve: Vec::new(),
            onda: None,
            malla: None,
            limites: None,
            luz_propia: false,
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
            temblor: 0.0,
            hervor: 0.0,
            linea_tinta: false,
            rayado: None,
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
        if !(0.0..=1.0).contains(&self.temblor) {
            return Err(error!("volumen: temblor = {} fuera de 0 a 1", self.temblor));
        }
        if !(0.0..=60.0).contains(&self.hervor) {
            return Err(error!("volumen: hervor = {} fuera de 0 a 60 dibujos por segundo", self.hervor));
        }
        if let Some(r) = &self.rayado {
            if !(1.0..=200.0).contains(&r.espacio) {
                return Err(error!("volumen: rayado.espacio = {} fuera de 1 a 200 pixeles", r.espacio));
            }
            if !(-360.0..=360.0).contains(&r.angulo) {
                return Err(error!("volumen: rayado.angulo = {} fuera de -360 a 360", r.angulo));
            }
            // Más de 60 corta casi paralelo a la superficie: anillos de mapa topográfico.
            if !(0.0..=60.0).contains(&r.curva) {
                return Err(error!("volumen: rayado.curva = {} fuera de 0 a 60 grados", r.curva));
            }
            if !(0.0..=1.0).contains(&r.papel) {
                return Err(error!("volumen: rayado.papel = {} fuera de 0 a 1", r.papel));
            }
            if !(0.0..=1.0).contains(&r.negro) {
                return Err(error!("volumen: rayado.negro = {} fuera de 0 a 1", r.negro));
            }
            if !(0.0..=1.0).contains(&r.color) {
                return Err(error!("volumen: rayado.color = {} fuera de 0 a 1", r.color));
            }
            if !(0.0..1.0).contains(&r.umbral) {
                return Err(error!("volumen: rayado.umbral = {} fuera de 0 a menos de 1", r.umbral));
            }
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
            if let Some(l) = &p.limites {
                l.validar().map_err(|e| error!("volumen: pieza {}: {e}", p.id))?;
                if p.detalle {
                    return Err(error!("volumen: {}: un detalle no lleva «limites»", p.id));
                }
            }
            if p.malla.is_some()
                && (p.detalle || p.radio.is_some() || !p.relieve.is_empty() || p.perfil != Perfil::Globo)
            {
                return Err(error!(
                    "volumen: pieza {}: una pieza con malla no es detalle ni lleva perfil, radio ni relieve",
                    p.id
                ));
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
            if p.piel && (p.detalle || p.padre.is_none()) {
                return Err(error!(
                    "volumen: pieza {}: «piel» es para una pieza sólida con padre",
                    p.id
                ));
            }
            if p.detalle && p.luz_propia {
                return Err(error!("volumen: {}: un detalle no lleva «luz_propia», es de su pieza", p.id));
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

/// Reglas de las pistas con «pieza» y de las que la necesitan. Se revisan en todas las
/// capas: en las que no son `volumen` no hay piezas que animar.
pub(super) fn validar_pistas(capa: &Capa) -> Result<()> {
    for p in &capa.pistas {
        let visible = p.parametro == Parametro::Visible;
        let tela = matches!(p.parametro, Parametro::Onda | Parametro::Dobla);
        let mueve = matches!(p.parametro, Parametro::MueveX | Parametro::MueveY);
        if p.hueso.is_some() != p.parametro.es_de_hueso() || p.hueso.is_some() && p.pieza.is_none() {
            return Err(error!(
                "capa {}: flexion, abduccion y torsion animan un «hueso» de una «pieza», y solo ellas (pista de {:?})",
                capa.id, p.parametro
            ));
        }
        let activa = p.parametro == Parametro::Activacion;
        if p.musculo.is_some() != activa || activa && (p.pieza.is_none() || p.hueso.is_some()) {
            return Err(error!(
                "capa {}: activacion anima un «musculo» de una «pieza», y solo ella (pista de {:?})",
                capa.id, p.parametro
            ));
        }
        let Some(id) = &p.pieza else {
            if visible || mueve || tela {
                return Err(error!(
                    "capa {}: la pista de {:?} necesita en «pieza» lo que anima",
                    capa.id, p.parametro
                ));
            }
            continue;
        };
        let pieza = capa.volumen.iter().flat_map(|v| &v.piezas).find(|q| &q.id == id);
        if visible {
            if !matches!(pieza, Some(q) if q.detalle) {
                return Err(error!(
                    "capa {}: la pista visible anima «{id}», que no es un detalle",
                    capa.id
                ));
            }
            continue;
        }
        if tela && pieza.is_some_and(|q| q.onda.is_none() || q.detalle) {
            return Err(error!("capa {}: la pieza «{id}» no tiene «onda» que animar", capa.id));
        }
        if (p.hueso.is_some() || activa) && pieza.is_some() {
            // Que el hueso o el músculo exista se revisa al leer la malla (`revisar_huesos`).
            if pieza.is_some_and(|q| q.malla.is_none()) {
                return Err(error!("capa {}: la pieza «{id}» no tiene malla con huesos", capa.id));
            }
            continue;
        }
        if (mueve || tela) && pieza.is_some() {
            continue;
        }
        if !matches!(pieza, Some(q) if !q.detalle) {
            return Err(error!(
                "capa {}: la pista de {:?} anima la pieza «{id}», que no existe o es un detalle",
                capa.id, p.parametro
            ));
        }
        if !matches!(
            p.parametro,
            Parametro::Giro | Parametro::Inclinacion | Parametro::Rotacion
        ) {
            return Err(error!(
                "capa {}: una pieza solo anima giro, inclinacion, rotacion, mueve_x o mueve_y, no {:?}",
                capa.id, p.parametro
            ));
        }
    }
    Ok(())
}

/// Lo que se hornea al armar el muñeco: las piezas y el grosor global. Si no cambia,
/// `Renderizador::retocar` reusa la preparación.
#[derive(Debug, Clone, PartialEq)]
struct Geometria {
    piezas: Vec<PiezaVolumen>,
    grosor: f64,
}

impl Geometria {
    fn de(p: &ParametrosVolumen) -> Geometria {
        Geometria {
            piezas: p.piezas.clone(),
            grosor: p.grosor,
        }
    }
}

/// Una capa `volumen` lista para dibujar.
pub(super) struct CapaVolumen {
    geometria: Geometria,
    comun: Comun,
    /// Lado mayor de la caja del muñeco.
    lado: f64,
    volumen: VolumenPreparado,
    /// Lo que `revisar` armó y `retocar` pone en su lugar.
    rearmado: Option<(Geometria, (Vec<String>, Muneco))>,
    /// Las pistas que piden más que su límite.
    avisos: Vec<String>,
}

/// Imágenes ya preparadas, por asset y si cuentan completas.
type Bases = BTreeMap<(String, bool), Rc<Base>>;
/// La malla de cada asset que la usa como forma.
type Mallas = BTreeMap<String, Arc<MallaRigida>>;

/// La malla de la pieza `id`, si trae una.
fn malla_de<'a>(p: &ParametrosVolumen, mallas: &'a Mallas, id: &str) -> Option<&'a Arc<MallaRigida>> {
    let pieza = p.piezas.iter().find(|q| q.id == id)?;
    mallas.get(pieza.malla.as_ref()?)
}

/// Cada pista de un hueso anima uno que está en su malla y que gira así.
fn revisar_huesos(capa: &Capa, mallas: &Mallas) -> Result<()> {
    let p = bloque(capa)?;
    for pista in &capa.pistas {
        let Some(pieza) = &pista.pieza else { continue };
        if pista.hueso.is_none() && pista.musculo.is_none() {
            continue;
        }
        let falla = |que: String| Err(error!("capa {}: la malla de «{pieza}» {que}", capa.id));
        let Some(malla) = malla_de(p, mallas, pieza) else {
            return falla("no se ha leído".into());
        };
        let e = &malla.esqueleto;
        if let Some(m) = &pista.musculo {
            if e.indice_musculo(m).is_none() {
                let hay: Vec<&str> = e.ids_musculos().collect();
                return falla(format!("no tiene el músculo «{m}»; hay: {}", hay.join(", ")));
            }
            continue;
        }
        let Some(hueso) = &pista.hueso else { continue };
        let Some(i) = e.indice(hueso) else {
            let hay: Vec<&str> = e.ids().collect();
            return falla(format!("no tiene el hueso «{hueso}»; hay: {}", hay.join(", ")));
        };
        if e.giro(i, pista.parametro).is_none() {
            return falla(format!("no deja animar {:?} en el hueso «{hueso}»", pista.parametro));
        }
    }
    Ok(())
}

/// El límite de la pista, de su pieza o de su hueso.
fn limite(p: &ParametrosVolumen, mallas: &Mallas, pista: &Pista) -> Option<[f64; 2]> {
    let id = pista.pieza.as_ref()?;
    if pista.musculo.is_some() {
        return Some([0.0, 1.0]);
    }
    match &pista.hueso {
        Some(h) => {
            let e = &malla_de(p, mallas, id)?.esqueleto;
            e.giro(e.indice(h)?, pista.parametro)?
        }
        None => limites::de_pieza(p.piezas.iter().find(|q| q.id == *id)?, pista.parametro),
    }
}

fn clave(q: &PiezaVolumen) -> (String, bool) {
    (q.fuente.clone(), q.completa)
}

/// El muñeco (se arma al preparar) y los búferes del
/// rasterizador a la resolución del render.
struct VolumenPreparado {
    muneco: Muneco,
    /// Imagen, malla y textura de cada asset, para rearmar el muñeco sin triangular.
    bases: Bases,
    mallas: Mallas,
    /// Id de cada pieza del muñeco (sin los detalles), para sus pistas.
    ids: Vec<String>,
    /// Cómo está cada detalle en `muneco`, en el orden de `parametros.piezas`.
    detalles: Vec<EstadoDetalle>,
    /// Búfer de la pose de cada pieza en el cuadro actual.
    poses: Vec<Pose>,
    parametros: ParametrosVolumen,
    sombra: Rgba,
    tinta: Rgba,
    color_luz: Option<Rgba>,
    lienzo: Lienzo,
    capa: Pixmap,
}

/// Si un detalle se ve y cuánto se corre, en pixeles enteros del lienzo.
type EstadoDetalle = (bool, [f64; 2]);

fn detalles_quietos(p: &ParametrosVolumen) -> Vec<EstadoDetalle> {
    vec![(true, [0.0; 2]); p.piezas.iter().filter(|q| q.detalle).count()]
}

/// Lo que se pega en la pieza `padre` con sus detalles como dice `estado`.
fn detalles_de(p: &ParametrosVolumen, bases: &Bases, padre: &str, estado: &[EstadoDetalle]) -> Vec<Detalle> {
    let suyos: Vec<(&PiezaVolumen, EstadoDetalle)> = p
        .piezas
        .iter()
        .filter(|q| q.detalle)
        .zip(estado.iter().copied())
        .collect();
    let puesto = |(d, (_, m)): &(&PiezaVolumen, EstadoDetalle)| {
        (bases[&clave(d)].clone(), [d.origen[0] + m[0], d.origen[1] + m[1]])
    };
    suyos
        .iter()
        .filter(|(d, (visible, _))| *visible && d.padre.as_deref() == Some(padre))
        .map(|d| {
            let (imagen, origen) = puesto(d);
            let recorte =
                d.0.recorte
                    .as_ref()
                    .and_then(|r| suyos.iter().find(|(q, _)| q.id == *r))
                    .map(puesto);
            Detalle {
                imagen,
                origen,
                recorte,
            }
        })
        .collect()
}

/// El muñeco de `p` y el id de cada una de sus piezas sólidas, con las imágenes de
/// `bases` (todas las que usa `p`). Los detalles, todos visibles y en su lugar.
fn armar(p: &ParametrosVolumen, bases: &Bases, mallas: &Mallas) -> Result<(Vec<String>, Muneco)> {
    let quietos = detalles_quietos(p);
    let solidas: Vec<&PiezaVolumen> = p.piezas.iter().filter(|q| !q.detalle).collect();
    let indice = |id: &str| solidas.iter().position(|q| q.id == id);
    let entradas = solidas
        .iter()
        .map(|pieza| EntradaPieza {
            imagen: bases[&clave(pieza)].clone(),
            origen: pieza.origen,
            grosor: pieza.grosor * p.grosor,
            profundidad: pieza.profundidad,
            bisel: pieza
                .radio
                .or(pieza.perfil.radio_por_omision())
                .filter(|_| pieza.perfil != Perfil::Globo),
            relieve: pieza.relieve.clone(),
            detalles: detalles_de(p, bases, &pieza.id, &quietos),
            padre: pieza.padre.as_deref().and_then(indice),
            pivote: pieza.pivote,
            piel: pieza.piel,
            malla: pieza.malla.as_ref().map(|m| mallas[m].clone()),
            suelta: pieza.onda.is_some(),
            luz_propia: pieza.luz_propia,
        })
        .collect();
    Ok((solidas.iter().map(|q| q.id.clone()).collect(), Muneco::nuevo(entradas)?))
}

impl VolumenPreparado {
    fn nuevo<'a>(
        p: &ParametrosVolumen,
        contenido: impl Fn(&str) -> Result<&'a [u8]>,
        [ancho, alto]: [u32; 2],
    ) -> Result<Self> {
        let mut bases: Bases = BTreeMap::new();
        for pieza in &p.piezas {
            if bases.contains_key(&clave(pieza)) {
                continue;
            }
            let datos = contenido(&pieza.fuente)?;
            if Formato::de(datos) == Formato::Svg {
                return Err(error!("pieza {}: una pieza necesita un PNG o JPG", pieza.id));
            }
            let imagen = Imagen::decodificar(datos).map_err(|e| error!("pieza {}: {e}", pieza.id))?;
            bases.insert(clave(pieza), Base::nueva(imagen, pieza.completa));
        }
        let mut mallas: Mallas = BTreeMap::new();
        for id in p.piezas.iter().filter_map(|q| q.malla.as_ref()) {
            if !mallas.contains_key(id) {
                let m = MallaRigida::de_json(contenido(id)?).map_err(|e| error!("asset {id}: {e}"))?;
                mallas.insert(id.clone(), Arc::new(m));
            }
        }
        let (ids, muneco) = armar(p, &bases, &mallas)?;
        Ok(VolumenPreparado {
            detalles: detalles_quietos(p),
            poses: vec![[0.0; 5]; ids.len()],
            ids,
            muneco,
            bases,
            mallas,
            parametros: p.clone(),
            sombra: Rgba([0; 4]),
            tinta: Rgba([0; 4]),
            color_luz: None,
            lienzo: Lienzo::new(ancho, alto),
            capa: Pixmap::new(ancho, alto).expect("resolución validada"),
        })
    }

    /// Deja los detalles de `muneco` como tocan en el segundo `t`. Solo cambia la
    /// textura de las piezas cuyos detalles se movieron: nada se vuelve a inflar.
    fn mostrar(&mut self, pistas: &[Pista], t: f64) {
        let p = &self.parametros;
        let quiere: Vec<EstadoDetalle> = p
            .piezas
            .iter()
            .filter(|q| q.detalle)
            .map(|q| {
                let valor = |parametro: Parametro| {
                    pistas
                        .iter()
                        .find(|p| p.parametro == parametro && p.pieza.as_deref() == Some(&q.id))
                        .map(|p| p.valor(t))
                };
                (
                    valor(Parametro::Visible).is_none_or(|v| v >= 0.5),
                    [Parametro::MueveX, Parametro::MueveY].map(|k| valor(k).unwrap_or(0.0).round()),
                )
            })
            .collect();
        if quiere == self.detalles {
            return;
        }
        for (i, id) in self.ids.iter().enumerate() {
            let cambia = p
                .piezas
                .iter()
                .filter(|q| q.detalle)
                .zip(quiere.iter().zip(&self.detalles))
                .any(|(q, (a, b))| a != b && q.padre.as_ref() == Some(id));
            if cambia {
                let pieza = p.piezas.iter().find(|q| q.id == *id).expect("pieza del muñeco");
                let detalles = detalles_de(p, &self.bases, id, &quiere);
                self.muneco
                    .vestir(i, &self.bases[&clave(pieza)], pieza.origen, &detalles)
                    .expect("pieza ya armada");
            }
        }
        self.detalles = quiere;
    }

    fn redimensionar(&mut self, [ancho, alto]: [u32; 2]) {
        self.lienzo = Lienzo::new(ancho, alto);
        self.capa = Pixmap::new(ancho, alto).expect("resolución validada");
    }
}

/// El bloque `volumen` de la capa.
fn bloque(capa: &Capa) -> Result<&ParametrosVolumen> {
    capa.volumen
        .as_ref()
        .ok_or_else(|| error!("capa {}: falta el bloque volumen", capa.id))
}

impl CapaVolumen {
    pub fn preparar(capa: &Capa, c: &Contexto, assets: &BTreeMap<String, Vec<u8>>) -> Result<Self> {
        let p = bloque(capa)?;
        let volumen = VolumenPreparado::nuevo(p, |id| contenido(assets, id), c.resolucion)
            .map_err(|e| error!("capa {}: {e}", capa.id))?;
        let mut preparada = CapaVolumen {
            geometria: Geometria::de(p),
            comun: Comun::de(capa)?,
            lado: volumen.muneco.lado,
            volumen,
            rearmado: None,
            avisos: Vec::new(),
        };
        revisar_huesos(capa, &preparada.volumen.mallas)?;
        preparada.retocar(capa, c)?;
        Ok(preparada)
    }
}

impl Preparada for CapaVolumen {
    /// Con las mismas imágenes, rearma el muñeco con las mallas que ya tiene.
    fn revisar(&mut self, capa: &Capa) -> Result<bool> {
        self.rearmado = None;
        let Some(nuevo) = &capa.volumen else {
            return Ok(false);
        };
        let geometria = Geometria::de(nuevo);
        let bases = &self.volumen.bases;
        let mallas = &self.volumen.mallas;
        if geometria == self.geometria {
            revisar_huesos(capa, mallas)?;
            return Ok(true);
        }
        if !nuevo
            .piezas
            .iter()
            .all(|q| bases.contains_key(&clave(q)) && q.malla.as_ref().is_none_or(|m| mallas.contains_key(m)))
        {
            return Ok(false);
        }
        revisar_huesos(capa, mallas)?;
        let armado = armar(nuevo, bases, mallas).map_err(|e| error!("capa {}: {e}", capa.id))?;
        self.rearmado = Some((geometria, armado));
        Ok(true)
    }

    /// Toma lo que solo se usa al dibujar de `capa`, y el muñeco rearmado si lo hay.
    fn retocar(&mut self, capa: &Capa, c: &Contexto) -> Result<()> {
        let p = bloque(capa)?;
        let v = &mut self.volumen;
        if let Some((geometria, (ids, muneco))) = self.rearmado.take() {
            self.lado = muneco.lado;
            self.geometria = geometria;
            v.poses = vec![[0.0; 5]; ids.len()];
            v.ids = ids;
            v.muneco = muneco;
            v.detalles = detalles_quietos(p);
        }
        self.comun = Comun::de(capa)?;
        v.sombra = Rgba::desde_hex(&p.sombra)?;
        v.tinta = Rgba::desde_hex(&p.tinta)?;
        v.color_luz = p.color_luz.as_deref().map(Rgba::desde_hex).transpose()?;
        v.parametros = p.clone();
        self.avisos = self
            .comun
            .pistas
            .iter()
            .filter_map(|q| limites::aviso(q, limite(p, &v.mallas, q)?, c))
            .collect();
        if [v.capa.width(), v.capa.height()] != c.resolucion {
            v.redimensionar(c.resolucion);
        }
        Ok(())
    }

    fn adelantar(&mut self, cuadro: &Cuadro) {
        dibujar_volumen(self, cuadro);
    }

    fn avisos(&self) -> &[String] {
        &self.avisos
    }

    fn silueta(&self) -> Option<&[u8]> {
        Some(self.volumen.capa.data())
    }

    fn dibujar(&mut self, _cuadro: &Cuadro, lienzo: &mut Pixmap) {
        lienzo.draw_pixmap(
            0,
            0,
            self.volumen.capa.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }
}

/// Dibuja una capa `volumen` en su propio pixmap.
fn dibujar_volumen(capa: &mut CapaVolumen, cuadro: &Cuadro) {
    let (t, unidad) = (cuadro.t, cuadro.unidad);
    let [ancho, alto] = cuadro.lados();
    let p = &capa.comun.parametros;
    let base = capa.comun.color(t);
    let escala = capa.comun.valor(Parametro::Escala, p.escala, t).max(0.0) * ancho.min(alto) / capa.lado;
    let centro = [
        ancho / 2.0 + capa.comun.valor(Parametro::X, p.x, t) * ancho,
        alto / 2.0 + capa.comun.valor(Parametro::Y, p.y, t) * alto,
    ];
    let colores_originales = p.colores_originales;
    let pv = &capa.volumen.parametros;
    let (bandas, brillo, borde, contorno) = (pv.bandas, pv.brillo, pv.borde, pv.contorno);
    let (acabado, pinceladas, temblor, hervor) = (pv.acabado, pv.pinceladas, pv.temblor, pv.hervor);
    let (linea_tinta, rayado) = (pv.linea_tinta, pv.rayado);
    let vista = Vista {
        giro: capa.comun.valor(Parametro::Giro, pv.giro, t),
        inclinacion: capa.comun.valor(Parametro::Inclinacion, pv.inclinacion, t),
        escala,
        centro,
    };
    let luz = [
        capa.comun.valor(Parametro::LuzAzimut, pv.luz_azimut, t),
        capa.comun.valor(Parametro::LuzAltura, pv.luz_altura, t),
    ];
    let v = &mut capa.volumen;
    v.mostrar(&capa.comun.pistas, t);
    for (pose, id) in v.poses.iter_mut().zip(&v.ids) {
        *pose = [0.0; 5];
        for p in capa
            .comun
            .pistas
            .iter()
            .filter(|p| p.pieza.as_deref() == Some(id.as_str()))
        {
            let k = match p.parametro {
                Parametro::Giro => 0,
                Parametro::Inclinacion => 1,
                Parametro::Rotacion => 2,
                Parametro::MueveX => 3,
                Parametro::MueveY => 4,
                _ => continue,
            };
            pose[k] = limites::valor(p, limite(&v.parametros, &v.mallas, p), t);
        }
    }
    let VolumenPreparado {
        muneco,
        ids,
        parametros,
        mallas,
        ..
    } = &mut *v;
    for (pieza, id) in muneco.piezas.iter_mut().zip(ids.iter()) {
        if let Some(e) = malla_de(parametros, mallas, id).map(|m| &m.esqueleto).filter(|e| !e.vacio()) {
            let mut angulos: Vec<Angulos> = vec![[0.0; 3]; e.cuantos()];
            let mut activos = vec![0.0; e.musculos()];
            for p in capa.comun.pistas.iter().filter(|p| p.pieza.as_deref() == Some(id.as_str())) {
                if let Some(j) = p.musculo.as_ref().and_then(|m| e.indice_musculo(m)) {
                    activos[j] = limites::valor(p, limite(parametros, mallas, p), t);
                    continue;
                }
                let hueso = p.hueso.as_ref().and_then(|h| e.indice(h));
                let giro = GIROS.iter().position(|g| *g == p.parametro);
                if let (Some(i), Some(k)) = (hueso, giro) {
                    angulos[i][k] = limites::valor(p, limite(parametros, mallas, p), t);
                }
            }
            pieza.posar(&angulos, &activos);
        }
        let valor = |q: Parametro, fijo: f64| {
            let mut suyas = capa.comun.pistas.iter().filter(|p| p.parametro == q);
            suyas
                .find(|p| p.pieza.as_deref() == Some(id.as_str()))
                .map_or(fijo, |p| p.valor(t))
        };
        let onda = parametros.piezas.iter().find(|q| q.id == *id).and_then(|q| q.onda);
        pieza.tela = onda.map(|onda| Tela {
            onda,
            fuerza: valor(Parametro::Onda, 1.0),
            dobla: valor(Parametro::Dobla, 0.0),
            t,
        });
    }
    let estilo = Estilo {
        luz,
        bandas,
        brillo,
        borde,
        contorno: contorno * unidad,
        color: if colores_originales { None } else { Some(base) },
        sombra: v.sombra,
        tinta: v.tinta,
        acabado,
        pinceladas,
        color_luz: v.color_luz,
        temblor,
        // El número de dibujo: con hervor 12 en un video de 24, cambia cada dos cuadros.
        dibujo: if hervor > 0.0 { (t * hervor + 1e-9).floor() as u32 } else { 0 },
        linea_tinta,
        rayado,
    };
    v.lienzo
        .dibujar(&v.muneco, &vista, &v.poses, &estilo, v.capa.data_mut());
}
