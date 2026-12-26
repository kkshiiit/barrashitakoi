//! Imagen o GIF propio para el boton de Inicio, y achicado nitido de iconos.
use crate::sistema::Icono;
use image::{AnimationDecoder, DynamicImage, ImageDecoder, ImageReader, Limits, RgbaImage, codecs::gif::GifDecoder, codecs::webp::WebPDecoder, imageops};
use std::io::Cursor;
use std::time::Duration;

const MAXIMO: usize = 20 << 20;
const CUADROS: usize = 300;
/// Mas de 20 cuadros por segundo no se nota en un icono y gasta de mas.
const MINIMO: Duration = Duration::from_millis(50);

/// Lanczos sobre color premultiplicado, para que los bordes no queden con halo.
fn achicar(mut i: RgbaImage, ancho: u32, alto: u32, directo: bool) -> Icono {
    if directo {
        for p in i.pixels_mut() {
            let a = p[3] as u16;
            (0..3).for_each(|c| p[c] = (p[c] as u16 * a / 255) as u8);
        }
    }
    let mut r = if i.dimensions() == (ancho, alto) { i } else { imageops::resize(&i, ancho, alto, imageops::FilterType::Lanczos3) };
    // Lanczos puede pasarse: premultiplicado, ningun color supera al alfa.
    for p in r.pixels_mut() {
        (0..3).for_each(|c| p[c] = p[c].min(p[3]));
    }
    Icono::clone_from_slice(r.as_raw(), ancho, alto)
}

pub fn a_medida(i: &Icono, lado: u32) -> Icono {
    RgbaImage::from_raw(i.width(), i.height(), i.as_bytes().to_vec()).map_or_else(|| i.clone(), |x| achicar(x, lado, lado, false))
}

/// Que parte de la imagen se usa. Las mismas unidades que en barra.slint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Recorte {
    /// 0 completa, 1 cuadrado, 2 circulo.
    pub forma: i32,
    /// Centro, en milesimas del ancho y del alto.
    pub x: i32,
    pub y: i32,
    /// De 0 (lo mas grande que entra) a 100.
    pub zoom: i32,
}

impl Recorte {
    pub const COMPLETA: Self = Self { forma: 0, x: 500, y: 500, zoom: 0 };

    pub fn de_lineas(l: &[String]) -> Self {
        let n = |i: usize, d: i32, max: i32| l.get(i).and_then(|v| v.parse().ok()).unwrap_or(d).clamp(0, max);
        Self { forma: n(0, 0, 2), x: n(1, 500, 1000), y: n(2, 500, 1000), zoom: n(3, 0, 100) }
    }

    pub fn a_lineas(self) -> Vec<String> {
        [self.forma, self.x, self.y, self.zoom].map(|n| n.to_string()).to_vec()
    }

    /// Esquina y lado del cuadrado dentro de una imagen de w x h.
    fn zona(self, w: u32, h: u32) -> (u32, u32, u32) {
        let lado = ((w.min(h) as f32 * (1.0 - self.zoom as f32 * 0.0085)).round() as u32).max(1);
        let desde = |largo: u32, c: i32| (largo as f32 * c as f32 / 1000.0 - lado as f32 / 2.0).clamp(0.0, (largo - lado) as f32) as u32;
        (desde(w, self.x), desde(h, self.y), lado)
    }
}

/// Deja transparente lo que queda fuera del circulo, con el borde suavizado.
fn redondo(mut i: Icono) -> Icono {
    let (w, radio) = (i.width() as usize, i.width() as f32 / 2.0);
    for (n, p) in i.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = ((n % w) as f32 + 0.5 - radio, (n / w) as f32 + 0.5 - radio);
        let k = (radio - x.hypot(y) + 0.5).clamp(0.0, 1.0);
        for c in [&mut p.r, &mut p.g, &mut p.b, &mut p.a] {
            *c = (*c as f32 * k).round() as u8;
        }
    }
    i
}

/// La tapa como un disco que gira: tira de `n` cuadros redondos con un agujero al medio.
pub fn disco(tapa: &Icono, lado: u32, n: u32) -> Icono {
    let (w, h) = (tapa.width() as f32, tapa.height() as f32);
    let (de, centro, escala) = (tapa.as_slice(), lado as f32 / 2.0, w.min(h) / lado as f32);
    let mut r = Icono::new(lado * n, lado);
    for (i, p) in r.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = (i as u32 % (lado * n), i as u32 / (lado * n));
        let (s, c) = (std::f32::consts::TAU * (x / lado) as f32 / n as f32).sin_cos();
        let mut suma = [0u32; 4];
        // 16 muestras por pixel: achica y suaviza los bordes a la vez.
        for k in 0..16 {
            let (dx, dy) = ((x % lado) as f32 + (k % 4) as f32 / 4.0 + 0.125 - centro, y as f32 + (k / 4) as f32 / 4.0 + 0.125 - centro);
            let radio = dx.hypot(dy);
            if radio > centro || radio < lado as f32 * 0.09 {
                continue;
            }
            let (u, v) = (w / 2.0 + (dx * c + dy * s) * escala, h / 2.0 + (dy * c - dx * s) * escala);
            let q = de[v.clamp(0.0, h - 1.0) as usize * w as usize + u.clamp(0.0, w - 1.0) as usize];
            [q.r, q.g, q.b, q.a].iter().zip(&mut suma).for_each(|(a, b)| *b += *a as u32);
        }
        let [r, g, b, a] = suma.map(|v| (v / 16) as u8);
        *p = slint::Rgba8Pixel { r, g, b, a };
    }
    r
}

fn limites() -> Limits {
    let mut l = Limits::default();
    (l.max_image_width, l.max_image_height) = (Some(4096), Some(4096));
    l
}

/// Un solo cuadro, el primero si es una animacion, para entrar en lado x lado.
pub fn primera(datos: &[u8], lado: u32) -> Option<Icono> {
    let mut l = ImageReader::new(Cursor::new(datos)).with_guessed_format().ok()?;
    l.limits(limites());
    Some(encajar(l.decode().ok()?.into_rgba8(), lado, lado))
}

/// El cuadro con mas contraste: muchos GIF empiezan en negro y no dejarian ver que se recorta.
pub fn mas_claro(datos: &[u8], lado: u32) -> Option<Icono> {
    let contraste = |i: &Icono| {
        let luz = || i.as_slice().iter().map(|p| p.r as i64 + p.g as i64 + p.b as i64);
        let media = luz().sum::<i64>() / i.as_slice().len() as i64;
        luz().map(|l| (l - media).abs()).sum::<i64>()
    };
    Some(abrir(datos, lado, lado, Recorte::COMPLETA).ok()?.into_iter().max_by_key(|(i, _)| contraste(i))?.0)
}

/// Una tira de cuadros cuadrados llevada a ese lado, y cuantos cuadros trae.
pub fn tira(png: &[u8], lado: u32) -> (Icono, u32) {
    let i = image::load_from_memory(png).expect("viene dentro del programa").into_rgba8();
    let n = i.width() / i.height();
    let mut r = Icono::new(lado * n, lado);
    // De a uno: achicar la tira entera mezclaria los bordes de cuadros vecinos.
    for k in 0..n {
        let c = achicar(imageops::crop_imm(&i, k * i.height(), 0, i.height(), i.height()).to_image(), lado, lado, true);
        for (y, fila) in c.as_slice().chunks_exact(lado as usize).enumerate() {
            let en = y * (lado * n) as usize + (k * lado) as usize;
            r.make_mut_slice()[en..en + lado as usize].copy_from_slice(fila);
        }
    }
    (r, n)
}

/// Una animacion cualquiera como tira de cuadros de 80 ms, el paso de las miniaturas de Opciones.
// shortcut: las miniaturas muestran hasta 8 segundos de cada GIF; en la barra se ve entero.
pub fn a_tira(cuadros: &[(Icono, Duration)]) -> (Icono, u32) {
    let paso = Duration::from_millis(80);
    let total: Duration = cuadros.iter().map(|c| c.1).sum();
    let n = (total.as_millis() / paso.as_millis()).clamp(1, 100) as usize;
    let (w, h) = (cuadros[0].0.width() as usize, cuadros[0].0.height());
    let mut r = Icono::new((w * n) as u32, h);
    let (mut i, mut hasta) = (0, cuadros[0].1);
    for k in 0..n {
        while hasta <= paso * k as u32 && i + 1 < cuadros.len() {
            i += 1;
            hasta += cuadros[i].1;
        }
        for (fila, de) in r.make_mut_slice().chunks_exact_mut(w * n).zip(cuadros[i].0.as_slice().chunks_exact(w)) {
            fila[k * w..][..w].copy_from_slice(de);
        }
    }
    (r, n as u32)
}

pub fn cuadro(t: &Icono, k: u32) -> Icono {
    let (ancho, lado) = (t.width() as usize, t.height() as usize);
    let mut r = Icono::new(lado as u32, lado as u32);
    for (fila, de) in r.make_mut_slice().chunks_exact_mut(lado).zip(t.as_slice().chunks_exact(ancho)) {
        fila.copy_from_slice(&de[k as usize * lado..][..lado]);
    }
    r
}

fn encajar(i: RgbaImage, ancho: u32, alto: u32) -> Icono {
    let (w, h) = i.dimensions();
    let k = (ancho as f32 / w as f32).min(alto as f32 / h as f32);
    achicar(i, ((w as f32 * k).round() as u32).max(1), ((h as f32 * k).round() as u32).max(1), true)
}

/// Los cuadros ya recortados y achicados para entrar en ancho x alto, y cuanto dura cada uno.
pub fn abrir(datos: &[u8], ancho: u32, alto: u32, recorte: Recorte) -> Result<Vec<(Icono, Duration)>, String> {
    if datos.len() > MAXIMO {
        return Err("La imagen pesa más de 20 MB".into());
    }
    let malo = |_| "No se pudo leer la imagen".to_string();
    let limites = limites();
    let entra = |i: RgbaImage| {
        let (w, h) = i.dimensions();
        if recorte.forma == 0 {
            return encajar(i, ancho, alto);
        }
        let (x, y, lado) = recorte.zona(w, h);
        let r = encajar(imageops::crop_imm(&i, x, y, lado, lado).to_image(), alto, alto);
        if recorte.forma == 2 { redondo(r) } else { r }
    };
    let cuadros = match image::guess_format(datos).map_err(malo)? {
        image::ImageFormat::Gif => {
            let mut d = GifDecoder::new(Cursor::new(datos)).map_err(malo)?;
            d.set_limits(limites.clone()).map_err(malo)?;
            Some(d.into_frames())
        }
        image::ImageFormat::WebP => {
            let mut d = WebPDecoder::new(Cursor::new(datos)).map_err(malo)?;
            d.set_limits(limites.clone()).map_err(malo)?;
            d.has_animation().then(|| d.into_frames())
        }
        _ => None,
    };
    let Some(cuadros) = cuadros else {
        let mut l = ImageReader::new(Cursor::new(datos)).with_guessed_format().map_err(|_| "No se pudo leer la imagen".to_string())?;
        l.limits(limites);
        return Ok(vec![(entra(l.decode().map(DynamicImage::into_rgba8).map_err(malo)?), Duration::ZERO)]);
    };
    let mut v: Vec<(Icono, Duration)> = Vec::new();
    for c in cuadros.take(CUADROS) {
        // Un GIF cortado se usa hasta donde se pudo leer.
        let Ok(c) = c else { break };
        let dura = Duration::from(c.delay());
        // Los cuadros demasiado cortos se juntan con el anterior.
        match v.last_mut() {
            Some((_, d)) if *d < MINIMO => *d += dura,
            _ => v.push((entra(c.into_buffer()), dura)),
        }
    }
    if let Some((_, d)) = v.last_mut() {
        *d = (*d).max(MINIMO);
    }
    if v.is_empty() { Err("No se pudo leer la imagen".into()) } else { Ok(v) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Delay, Frame, Rgba, codecs::gif::GifEncoder};

    #[test]
    fn abre_gif_png_y_rechaza_basura() {
        let cuadro = |c: u8, ms| Frame::from_parts(RgbaImage::from_pixel(40, 20, Rgba([c, 0, 0, 255])), 0, 0, Delay::from_numer_denom_ms(ms, 1));
        let mut gif = Vec::new();
        GifEncoder::new(&mut gif).encode_frames([cuadro(255, 100), cuadro(0, 20), cuadro(90, 40), cuadro(255, 100)]).unwrap();
        let v = abrir(&gif, 22, 22, Recorte::COMPLETA).unwrap();
        // El de 20 ms absorbe al de 40.
        assert_eq!(v.iter().map(|(i, d)| (i.width(), i.height(), d.as_millis())).collect::<Vec<_>>(), [(22, 11, 100), (22, 11, 60), (22, 11, 100)]);
        let mitad = RgbaImage::from_fn(40, 20, |x, _| Rgba([if x < 20 { 255 } else { 0 }, 0, 0, 255]));
        let mut gif2 = Vec::new();
        GifEncoder::new(&mut gif2).encode_frames([cuadro(0, 100), Frame::from_parts(mitad, 0, 0, Delay::from_numer_denom_ms(100, 1)), cuadro(9, 100)]).unwrap();
        assert!(mas_claro(&gif2, 40).unwrap().as_slice()[0].r > 200 && mas_claro(b"hola", 40).is_none());
        let mut png = Cursor::new(Vec::new());
        RgbaImage::from_pixel(10, 30, Rgba([200, 100, 0, 128])).write_to(&mut png, image::ImageFormat::Png).unwrap();
        let v = abrir(png.get_ref(), 30, 30, Recorte::COMPLETA).unwrap();
        assert_eq!((v.len(), v[0].0.width(), v[0].0.height()), (1, 10, 30));
        assert!(v[0].0.as_slice()[0].r <= 128);
        assert!(abrir(b"hola", 22, 22, Recorte::COMPLETA).is_err() && abrir(&gif[..12], 22, 22, Recorte::COMPLETA).is_err());
    }

    #[test]
    fn tira_respeta_los_tiempos() {
        let c = |r: u8, ms| {
            let mut i = Icono::new(2, 1);
            i.make_mut_slice().fill(slint::Rgba8Pixel { r, g: 0, b: 0, a: 255 });
            (i, Duration::from_millis(ms))
        };
        let (t, n) = a_tira(&[c(1, 160), c(2, 80), c(3, 100)]);
        assert_eq!((n, t.as_slice().iter().map(|p| p.r).collect::<Vec<_>>()), (4, vec![1, 1, 1, 1, 2, 2, 3, 3]));
        assert_eq!((a_tira(&[c(9, 0)]).1, a_tira(&[c(1, 60_000)]).1), (1, 100));
    }

    #[test]
    fn disco_gira() {
        let mut t = Icono::new(40, 40);
        t.make_mut_slice()[..800].fill(slint::Rgba8Pixel { r: 255, g: 0, b: 0, a: 255 });
        let d = disco(&t, 20, 4);
        let en = |cuadro: usize, x: usize, y: usize| d.as_slice()[y * 80 + cuadro * 20 + x];
        assert_eq!((d.width(), d.height()), (80, 20));
        // Lo de arriba pasa a la derecha, abajo y a la izquierda.
        assert!(en(0, 10, 3).r > 200 && en(1, 16, 10).r > 200 && en(2, 10, 16).r > 200 && en(3, 3, 10).r > 200);
        // Esquinas y agujero transparentes.
        assert_eq!((en(0, 0, 0).a, en(0, 10, 10).a), (0, 0));
    }

    #[test]
    fn recorta_cuadrado_y_circulo() {
        let r = |forma, x, zoom| Recorte { forma, x, y: 500, zoom };
        assert_eq!(r(1, 500, 0).zona(400, 200), (100, 0, 200));
        // En el borde no se sale, y con acercamiento maximo queda el 15%.
        assert_eq!((r(1, 0, 0).zona(400, 200), r(1, 1000, 100).zona(400, 200)), ((0, 0, 200), (370, 85, 30)));
        assert_eq!(r(1, 1000, 0).zona(1, 1), (0, 0, 1));
        let mut png = Cursor::new(Vec::new());
        RgbaImage::from_fn(40, 20, |x, _| Rgba([if x < 20 { 255 } else { 0 }, 0, 0, 255])).write_to(&mut png, image::ImageFormat::Png).unwrap();
        let foto = |rec| abrir(png.get_ref(), 40, 20, rec).unwrap().remove(0).0;
        let (izq, cir) = (foto(r(1, 0, 0)), foto(r(2, 0, 0)));
        assert_eq!((izq.width(), izq.height(), izq.as_slice()[0].r), (20, 20, 255));
        assert_eq!((cir.as_slice()[0].a, cir.as_slice()[10 * 20 + 10].a), (0, 255));
        assert_eq!(Recorte::de_lineas(&r(2, 30, 40).a_lineas()), r(2, 30, 40));
        assert_eq!(Recorte::de_lineas(&["9".into(), "x".into()]), Recorte { forma: 2, ..Recorte::COMPLETA });
    }
}
