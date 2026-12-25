//! Las imagenes propias para Inicio, en .barra-shitakoi\inicio. Cada una son dos archivos: <id>.img y <id>.txt (recorte y nombre).
//! Borrar una la mueve a la subcarpeta "borradas": siempre se puede recuperar.
// shortcut: las borradas no se limpian solas, agregar un tope si la carpeta crece demasiado.
use crate::config;
use crate::imagen::Recorte;
use std::fs;
use std::io::Result;
use std::path::PathBuf;
use std::time::SystemTime;

#[derive(Clone, Debug, PartialEq)]
pub struct Propia {
    pub id: String,
    pub nombre: String,
    pub recorte: Recorte,
}

pub struct Galeria(PathBuf);

fn ahora() -> u128 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis())
}

/// Los .img de una carpeta, sin extension y del mas viejo al mas nuevo.
fn imagenes(de: PathBuf) -> Vec<String> {
    let mut v: Vec<_> = fs::read_dir(de)
        .into_iter()
        .flatten()
        .filter_map(|e| Some(e.ok()?.file_name().to_str()?.strip_suffix(".img")?.to_string()))
        .collect();
    v.sort();
    v
}

impl Galeria {
    pub fn nueva() -> Option<Self> {
        config::ruta("inicio").map(Self)
    }

    fn archivo(&self, id: &str, tipo: &str) -> PathBuf {
        self.0.join(format!("{id}.{tipo}"))
    }

    /// La mas nueva primero.
    pub fn lista(&self) -> Vec<Propia> {
        let una = |id: String| {
            let l: Vec<_> = fs::read_to_string(self.archivo(&id, "txt")).unwrap_or_default().lines().map(String::from).collect();
            Propia { recorte: Recorte::de_lineas(&l), nombre: l.get(4).cloned().unwrap_or_else(|| "Mi imagen".into()), id }
        };
        imagenes(self.0.clone()).into_iter().rev().map(una).collect()
    }

    pub fn leer(&self, id: &str) -> Option<Vec<u8>> {
        fs::read(self.archivo(id, "img")).ok()
    }

    pub fn guardar(&self, p: &Propia) -> Result<()> {
        let mut l = p.recorte.a_lineas();
        l.push(p.nombre.clone());
        fs::write(self.archivo(&p.id, "txt"), l.join("\n"))
    }

    fn id_nuevo(&self) -> String {
        let mut n = ahora();
        while self.archivo(&n.to_string(), "img").exists() {
            n += 1;
        }
        n.to_string()
    }

    /// Copia propia: sigue andando aunque se borre la original. Si ya estaba, devuelve esa.
    pub fn agregar(&self, datos: &[u8], nombre: &str, recorte: Recorte) -> Result<String> {
        fs::create_dir_all(&self.0)?;
        let igual = |id: &String| {
            let a = self.archivo(id, "img");
            fs::metadata(&a).is_ok_and(|m| m.len() == datos.len() as u64) && fs::read(a).is_ok_and(|d| d == datos)
        };
        if let Some(id) = imagenes(self.0.clone()).into_iter().find(igual) {
            return Ok(id);
        }
        let id = self.id_nuevo();
        self.guardar(&Propia { id: id.clone(), nombre: nombre.into(), recorte })?;
        // Primero con otro nombre: si se corta a la mitad no queda una imagen rota en la galeria.
        let a_medias = self.archivo(&id, "tmp");
        fs::write(&a_medias, datos)?;
        fs::rename(a_medias, self.archivo(&id, "img"))?;
        Ok(id)
    }

    fn mover(&self, de: &str, a: &str) -> Result<()> {
        fs::rename(self.archivo(de, "img"), self.archivo(a, "img"))?;
        // Sin este solo se pierde el recorte.
        _ = fs::rename(self.archivo(de, "txt"), self.archivo(a, "txt"));
        Ok(())
    }

    pub fn borrar(&self, id: &str) -> Result<()> {
        fs::create_dir_all(self.0.join("borradas"))?;
        // La fecha adelante las deja en el orden en que se borraron.
        self.mover(id, &format!(r"borradas\{}-{id}", ahora()))
    }

    pub fn borradas(&self) -> usize {
        imagenes(self.0.join("borradas")).len()
    }

    /// Devuelve a la galeria la ultima que se borro.
    pub fn recuperar(&self) -> Option<String> {
        let b = imagenes(self.0.join("borradas")).pop()?;
        let id = b.split_once('-').map(|(_, id)| id.to_string()).filter(|id| !self.archivo(id, "img").exists()).unwrap_or_else(|| self.id_nuevo());
        self.mover(&format!(r"borradas\{b}"), &id).ok()?;
        Some(id)
    }

    /// Antes habia una sola imagen, inicio.img, con su recorte en inicio.txt. Pasa a ser la primera de la galeria.
    /// Devuelve lo que estaba elegido: un dibujo, una imagen o nada.
    fn migrar(&self, vieja: PathBuf, l: &[String]) -> Result<String> {
        let dibujo = l.get(4).cloned().unwrap_or_default();
        if !vieja.exists() {
            return Ok(dibujo);
        }
        fs::create_dir_all(&self.0)?;
        let id = self.id_nuevo();
        self.guardar(&Propia { id: id.clone(), nombre: "Mi imagen".into(), recorte: Recorte::de_lineas(l) })?;
        fs::rename(vieja, self.archivo(&id, "img"))?;
        Ok(if dibujo.is_empty() { id } else { dibujo })
    }

    /// El identificador del dibujo o la imagen en uso.
    pub fn elegido(&self) -> String {
        let l = config::leer("inicio.txt").unwrap_or_default();
        let vieja = config::ruta("inicio.img").filter(|v| v.exists());
        if l.len() == 1 && vieja.is_none() {
            return l[0].clone();
        }
        let Ok(e) = self.migrar(vieja.unwrap_or_default(), &l) else { return String::new() };
        elegir(&e);
        e
    }
}

pub fn elegir(id: &str) {
    config::guardar("inicio.txt", &[id.to_string()]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guarda_borra_y_recupera() {
        let base = std::env::temp_dir().join(format!("barra-galeria-{}", std::process::id()));
        let g = Galeria(base.join("inicio"));
        assert_eq!((g.lista().len(), g.borradas(), g.recuperar()), (0, 0, None));
        let r = Recorte { forma: 2, x: 10, y: 20, zoom: 30 };
        let a = g.agregar(b"uno", "Gato, el 1", r).unwrap();
        let b = g.agregar(b"dos", "Dos", Recorte::COMPLETA).unwrap();
        // La misma imagen no se repite ni pierde su recorte.
        assert_eq!(g.agregar(b"uno", "Otro", Recorte::COMPLETA).unwrap(), a);
        let antes = g.lista();
        assert_eq!(antes.iter().map(|p| &p.id).collect::<Vec<_>>(), [&b, &a]);
        assert_eq!((antes[1].nombre.as_str(), antes[1].recorte), ("Gato, el 1", r));
        g.borrar(&a).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(3));
        g.borrar(&b).unwrap();
        assert_eq!((g.lista().len(), g.borradas()), (0, 2));
        // Vuelve primero la ultima borrada, con todo lo suyo.
        assert_eq!((g.recuperar(), g.recuperar(), g.recuperar()), (Some(b), Some(a.clone()), None));
        assert_eq!((g.lista(), g.leer(&a).unwrap().as_slice()), (antes, &b"uno"[..]));
        // La imagen unica de la version anterior.
        let vieja = base.join("inicio.img");
        fs::write(&vieja, b"vieja").unwrap();
        let l = ["1", "500", "400", "7"].map(String::from);
        let id = g.migrar(vieja.clone(), &l).unwrap();
        assert!(!vieja.exists() && g.leer(&id).unwrap() == b"vieja" && g.lista()[0].recorte.y == 400);
        fs::remove_dir_all(base).unwrap();
    }
}
