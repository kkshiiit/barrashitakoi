//! Iconos propios para el boton de Inicio. Cada PNG es una tira de cuadros cuadrados; los genera dibujos/dibujar.py.
use crate::imagen;
use crate::sistema::Icono;
use std::time::Duration;

/// Identificador que se guarda, nombre y tira. El primero es el sello de la familia, el que viene puesto.
pub const TODOS: [(&str, &str, &[u8]); 13] = [
    ("sello", "Sello Shitakoi", include_bytes!("../dibujos/sello-vivo.png")),
    ("koi", "Koi nadando", include_bytes!("../dibujos/koi.png")),
    ("shiitake", "Hongo shiitake", include_bytes!("../dibujos/shiitake.png")),
    ("gato", "Gato de la suerte", include_bytes!("../dibujos/gato.png")),
    ("oni", "Máscara oni", include_bytes!("../dibujos/oni.png")),
    ("daruma", "Daruma", include_bytes!("../dibujos/daruma.png")),
    ("kitsune", "Máscara kitsune", include_bytes!("../dibujos/kitsune.png")),
    ("ramen", "Ramen", include_bytes!("../dibujos/ramen.png")),
    ("sakura", "Flor de sakura", include_bytes!("../dibujos/sakura.png")),
    ("onibi", "Onibi, fuego fatuo", include_bytes!("../dibujos/onibi.png")),
    ("ola", "Gran ola", include_bytes!("../dibujos/ola.png")),
    ("onigiri", "Onigiri", include_bytes!("../dibujos/onigiri.png")),
    ("farol", "Farol de papel", include_bytes!("../dibujos/farol.png")),
];
/// El oficial, sin koi ni textura: a 24 pixeles o menos no se entenderian.
const SELLO_LIMPIO: &[u8] = include_bytes!("../dibujos/sello.png");

pub fn cual(id: &str) -> Option<usize> {
    TODOS.iter().position(|d| d.0 == id)
}

/// Los cuadros para la barra. Entre vuelta y vuelta descansa: no distrae ni gasta.
pub fn cuadros(i: usize, escala: f32) -> Vec<(Icono, Duration)> {
    let chico = (24.0 * escala).round() as u32;
    if i == 0 && chico <= 24 {
        return vec![(imagen::tira(SELLO_LIMPIO, chico).0, Duration::ZERO)];
    }
    let lado = (28.0 * escala).round() as u32;
    let (t, n) = imagen::tira(TODOS[i].2, lado);
    (0..n).map(|k| (imagen::cuadro(&t, k), Duration::from_millis(if k == 0 { 2500 } else { 80 }))).collect()
}
