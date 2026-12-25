//! Preferencias en %USERPROFILE%\.barra-shitakoi, un dato por linea.
use crate::sistema::Anclada;
use std::path::PathBuf;
use std::sync::Mutex;

pub fn ruta(nombre: &str) -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("USERPROFILE")?).join(".barra-shitakoi").join(nombre))
}

pub fn leer(nombre: &str) -> Option<Vec<String>> {
    Some(std::fs::read_to_string(ruta(nombre)?).ok()?.lines().map(String::from).collect())
}

pub fn guardar(nombre: &str, lineas: &[String]) {
    if let Some(r) = ruta(nombre) {
        _ = r.parent().map(std::fs::create_dir_all);
        _ = std::fs::write(r, lineas.join("\n"));
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opciones {
    /// 0 sigue a Windows, 1 oscuro, 2 claro.
    pub tema: i32,
    pub centro: bool,
    pub equipo: bool,
    pub gpu: bool,
    pub internet: bool,
    pub musica: bool,
}

impl Opciones {
    const INICIAL: Self = Self { tema: 0, centro: true, equipo: true, gpu: true, internet: true, musica: true };

    pub fn de_lineas(lineas: &[String]) -> Self {
        let mut o = Self::INICIAL;
        for (k, v) in lineas.iter().filter_map(|l| l.split_once('=')) {
            let si = v == "1";
            match k {
                "tema" => o.tema = v.parse().unwrap_or(0).clamp(0, 2),
                "centro" => o.centro = si,
                "equipo" => o.equipo = si,
                "gpu" => o.gpu = si,
                "internet" => o.internet = si,
                "musica" => o.musica = si,
                _ => {}
            }
        }
        o
    }

    pub fn a_lineas(self) -> Vec<String> {
        let b = |k: &str, v: bool| format!("{k}={}", v as u8);
        vec![
            format!("tema={}", self.tema),
            b("centro", self.centro),
            b("equipo", self.equipo),
            b("gpu", self.gpu),
            b("internet", self.internet),
            b("musica", self.musica),
        ]
    }
}

pub static OPCIONES: Mutex<Opciones> = Mutex::new(Opciones::INICIAL);
/// Orden de los botones de la barra, por clave de app.
pub static ORDEN: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub fn cargar() {
    *OPCIONES.lock().unwrap() = Opciones::de_lineas(&leer("opciones.txt").unwrap_or_default());
    *ORDEN.lock().unwrap() = leer("orden.txt").unwrap_or_default();
}

/// Las ancladas de la barra. Sigue a Windows hasta que se cambia algo en la nuestra.
pub fn fijas() -> Vec<Anclada> {
    let Some(l) = leer("barra.txt") else { return crate::sistema::ancladas() };
    l.iter()
        .filter_map(|l| {
            let mut c = l.split('\t').map(String::from);
            Some(Anclada { nombre: c.next()?, ruta: c.next()?, aumid: c.next()?, exe: c.next()? })
        })
        .collect()
}

pub fn guardar_fijas(v: &[Anclada]) {
    let l: Vec<_> = v.iter().map(|a| [&*a.nombre, &a.ruta, &a.aumid, &a.exe].join("\t")).collect();
    guardar("barra.txt", &l);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opciones_van_y_vuelven() {
        let o = Opciones { tema: 2, centro: false, gpu: false, ..Opciones::INICIAL };
        assert_eq!(Opciones::de_lineas(&o.a_lineas()), o);
        assert_eq!(Opciones::de_lineas(&["tema=99".into(), "basura".into()]).tema, 2);
    }
}
