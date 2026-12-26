//! La paleta: la de Shitakoi y, si se eligen, el acento y el tono de Windows.

pub type Rgb = [u8; 3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paleta {
    pub fondo: Rgb,
    pub tarjeta: Rgb,
    pub texto: Rgb,
    pub suave: Rgb,
    pub rojo: Rgb,
    /// Texto y glifos encima del rojo o del acento.
    pub sobre_rojo: Rgb,
}

const BLANCO: Rgb = [255; 3];
const NEGRO: Rgb = [0; 3];

const fn hex(v: u32) -> Rgb {
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

/// Contraste WCAG, de 1 a 21.
pub fn contraste(a: Rgb, b: Rgb) -> f32 {
    let luz = |c: Rgb| {
        let l = c.map(|v| {
            let v = v as f32 / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        });
        0.2126 * l[0] + 0.7152 * l[1] + 0.0722 * l[2] + 0.05
    };
    let (a, b) = (luz(a), luz(b));
    a.max(b) / a.min(b)
}

fn mezclar(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8)
}

/// `windows` es el acento del sistema, si Windows lo informa.
pub fn paleta(oscuro: bool, windows: Option<Rgb>, acento: bool, tenir: bool) -> Paleta {
    let [mut fondo, mut tarjeta, texto, suave, rojo] = if oscuro {
        [0x151312, 0x1F1B19, 0xF3EDE2, 0xB3AA9C, 0xE63946].map(hex)
    } else {
        [0xF7F1E5, 0xFFFDF8, 0x1B1B1B, 0x5C564D, 0xD7263D].map(hex)
    };
    if let Some(w) = windows.filter(|_| tenir) {
        // La mezcla mas fuerte, hasta 12 %, con la que el texto y los avisos rojos se siguen viendo.
        let legible = |c: Rgb| contraste(texto, c) >= 7.0 && contraste(suave, c) >= 4.5 && contraste(rojo, c) >= 3.0;
        if let Some((f, t)) = (0..=12).rev().map(|p| (mezclar(fondo, w, p as f32 / 100.0), mezclar(tarjeta, w, p as f32 / 100.0))).find(|(f, t)| legible(*f) && legible(*t)) {
            (fondo, tarjeta) = (f, t);
        }
    }
    let elegido = windows.filter(|_| acento);
    // Un acento que se pierde en el fondo (negro sobre oscuro) se aclara u oscurece lo justo.
    let hacia = if oscuro { BLANCO } else { NEGRO };
    let rojo = (0..=100)
        .map(|p| mezclar(elegido.unwrap_or(rojo), hacia, p as f32 / 100.0))
        .find(|c| contraste(*c, fondo) >= 3.0 && contraste(*c, tarjeta) >= 3.0)
        .unwrap_or(hacia);
    let sobre_rojo = if elegido.is_some() && contraste(NEGRO, rojo) > contraste(BLANCO, rojo) { NEGRO } else { BLANCO };
    Paleta { fondo, tarjeta, texto, suave, rojo, sobre_rojo }
}

/// El valor AccentColor de Windows viene como 0xAABBGGRR.
pub fn de_windows(v: u32) -> Rgb {
    let [r, g, b, _] = v.to_le_bytes();
    [r, g, b]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apagadas_quedan_los_colores_shitakoi() {
        assert_eq!(de_windows(0xFF4639E6), hex(0xE63946));
        for w in [None, Some(NEGRO)] {
            let o = paleta(true, w, false, false);
            assert_eq!([o.fondo, o.tarjeta, o.texto, o.suave, o.rojo, o.sobre_rojo], [0x151312, 0x1F1B19, 0xF3EDE2, 0xB3AA9C, 0xE63946, 0xFFFFFF].map(hex));
            let c = paleta(false, w, false, false);
            assert_eq!([c.fondo, c.tarjeta, c.texto, c.suave, c.rojo, c.sobre_rojo], [0xF7F1E5, 0xFFFDF8, 0x1B1B1B, 0x5C564D, 0xD7263D, 0xFFFFFF].map(hex));
        }
        assert_eq!(paleta(true, None, true, true), paleta(true, None, false, false));
    }

    #[test]
    fn todo_acento_se_ve() {
        for w in [0x000000, 0xFFFFFF, 0x808080, 0xFFFF00, 0x0000FF, 0xFF0000].map(hex) {
            for (oscuro, acento, tenir) in [(true, true, false), (true, false, true), (true, true, true), (false, true, false), (false, false, true), (false, true, true)] {
                let p = paleta(oscuro, Some(w), acento, tenir);
                for f in [p.fondo, p.tarjeta] {
                    assert!(contraste(p.rojo, f) >= 3.0, "acento {w:?} {p:?}");
                    // `Tema.alerta`, que no sigue al acento.
                    assert!(contraste(hex(if oscuro { 0xE63946 } else { 0xD7263D }), f) >= 3.0, "aviso {w:?} {p:?}");
                    assert!(contraste(p.texto, f) >= 7.0 && contraste(p.suave, f) >= 4.5, "texto {w:?} {p:?}");
                }
                if acento {
                    assert!(contraste(p.sobre_rojo, p.rojo) >= 4.5, "sobre {w:?} {p:?}");
                }
            }
        }
    }
}
