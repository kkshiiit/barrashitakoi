#![windows_subsystem = "windows"]
mod bandeja;
mod colores;
mod config;
mod dibujos;
mod galeria;
mod imagen;
mod sistema;

use config::{OPCIONES, ORDEN};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use galeria::{Galeria, Propia};
use imagen::Recorte;
use sistema::{Anclada, Gesto, Icono, Miniatura, Monitor, Ventana};
use slint::{ComponentHandle, Image, Model, ModelRc, PhysicalPosition, PhysicalSize, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering::Relaxed};
use std::thread;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::RECT;

slint::include_modules!();

/// Un boton de la barra: una app anclada, abierta, o las dos cosas.
#[derive(Clone, Default)]
struct App {
    /// Solo en las ancladas.
    nombre: Option<String>,
    titulo: String,
    abrir: String,
    iconos: Vec<String>,
    aumid: String,
    exe: String,
    ventanas: Vec<isize>,
    activa: bool,
    aviso: bool,
    icono: Option<Icono>,
}

impl App {
    fn clave(&self) -> String {
        if self.aumid.is_empty() { self.exe.to_lowercase() } else { self.aumid.clone() }
    }
}

#[derive(Clone)]
struct Programa {
    nombre: String,
    id: String,
    icono: Option<Icono>,
}

#[derive(Clone, Copy, PartialEq)]
enum Emergente {
    Menu,
    Ajustes,
    Contexto,
    Calendario,
    Opciones,
    Bandeja,
    Musica,
}

enum Lugar {
    Izquierda,
    Derecha,
    /// Centrado en esta posicion horizontal.
    Sobre(i32),
}

#[derive(Clone, Copy)]
struct Abierto {
    cual: Emergente,
    lugar: RECT,
    desde: Instant,
}

#[derive(Clone, Copy, PartialEq)]
enum Orden {
    Abrir,
    Anclar,
    Quitar,
    Finalizar,
    Cerrar,
}

struct Ui {
    barras: Vec<(Monitor, Barra)>,
    menu: Menu,
    ajustes: Ajustes,
    contexto: Contexto,
    calendario: Calendario,
    opciones: Opciones,
    bandeja: Bandeja,
    musica: Musica,
    /// Cuando se cerro Inicio solo, por perder el foco.
    inicio_cerrado: Option<Instant>,
    /// Pedidos de recorte: solo vale el ultimo.
    recorte_vez: u32,
    /// Las imagenes propias, en el orden de la galeria, y sus miniaturas ya dibujadas.
    propias: Vec<Propia>,
    miniaturas_propias: HashMap<String, Dibujo>,
    en_bandeja: Vec<bandeja::Registro>,
    /// Los que quedan a la vista en la barra, y los programas elegidos.
    en_barra: Vec<bandeja::Registro>,
    fijos: Vec<String>,
    /// De que app es la cancion que se ve, y su titulo.
    suena: (String, String),
    puestos: Vec<String>,
    salidas: Vec<String>,
    /// Cuadros de la imagen de Inicio y numero de la animacion en curso.
    inicio: Vec<(Image, Duration)>,
    inicio_vez: u32,
    indicador: Indicador,
    abierto: Option<Abierto>,
    selector: Selector,
    eligiendo: Option<(Vec<Ventana>, usize)>,
    vista: Selector,
    /// Ventanas en la vista previa y donde esta.
    previa: Option<(Vec<isize>, RECT)>,
    /// Boton bajo el mouse, para la vista previa.
    encima: Option<i32>,
    miniaturas: Vec<Miniatura>,
    ordenes: Vec<Orden>,
    app_contexto: App,
    mes: (i32, i32),
    sonidos: Vec<String>,
    indicador_vez: u32,
    apps: Vec<App>,
    programas: Vec<Programa>,
    visibles: Vec<usize>,
    ancladas: Vec<String>,
    original_hasta: Option<Instant>,
}

impl Ui {
    fn ventana(&self, c: Emergente) -> &slint::Window {
        match c {
            Emergente::Menu => self.menu.window(),
            Emergente::Ajustes => self.ajustes.window(),
            Emergente::Contexto => self.contexto.window(),
            Emergente::Calendario => self.calendario.window(),
            Emergente::Opciones => self.opciones.window(),
            Emergente::Bandeja => self.bandeja.window(),
            Emergente::Musica => self.musica.window(),
        }
    }

    /// Lo que mide su contenido.
    fn alto(&self, c: Emergente) -> f32 {
        match c {
            Emergente::Menu => self.menu.get_alto(),
            Emergente::Ajustes => self.ajustes.get_alto(),
            Emergente::Contexto => self.contexto.get_alto(),
            Emergente::Calendario => self.calendario.get_alto(),
            Emergente::Opciones => self.opciones.get_alto(),
            Emergente::Bandeja => self.bandeja.get_alto(),
            Emergente::Musica => self.musica.get_alto(),
        }
    }

    fn escala(&self, m: Monitor) -> f32 {
        self.barras.iter().find(|(x, _)| *x == m).map_or(1.0, |(_, b)| b.window().scale_factor())
    }
}

/// Lo que fija la interfaz y lee el hilo que vigila las apps.
static FIJAS: Mutex<Vec<Anclada>> = Mutex::new(Vec::new());
/// Con un juego en pantalla completa no se mide ni se dibuja nada.
static PAUSA: AtomicBool = AtomicBool::new(false);
/// Con el panel de musica abierto se lee mas seguido, y tambien la tapa.
static VE_MUSICA: AtomicBool = AtomicBool::new(false);
static HILO_MUSICA: OnceLock<thread::Thread> = OnceLock::new();

thread_local!(static UI: RefCell<Option<Ui>> = const { RefCell::new(None) });

fn con_ui<R>(f: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    UI.with_borrow_mut(|u| u.as_mut().map(f))
}

fn en_ui(f: impl FnOnce() + Send + 'static) {
    _ = slint::invoke_from_event_loop(f);
}

fn modelo<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(v)))
}

/// Cambia solo las filas distintas. Un modelo nuevo rehace los botones y pierden el mouse y el clic a medio hacer.
fn actualizar<T: Clone + PartialEq + 'static>(m: ModelRc<T>, filas: Vec<T>) -> ModelRc<T> {
    let Some(v) = m.as_any().downcast_ref::<VecModel<T>>() else { return modelo(filas) };
    while v.row_count() > filas.len() {
        v.remove(v.row_count() - 1);
    }
    for (i, f) in filas.into_iter().enumerate() {
        match v.row_data(i) {
            None => v.push(f),
            Some(a) if a != f => v.set_row_data(i, f),
            _ => {}
        }
    }
    m
}

/// Minusculas y sin acentos, para buscar.
pub fn normalizar(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' => 'a',
            'é' | 'è' | 'ë' => 'e',
            'í' | 'ì' | 'ï' => 'i',
            'ó' | 'ò' | 'ö' => 'o',
            'ú' | 'ù' | 'ü' => 'u',
            c => c,
        })
        .collect()
}

/// Que tan bien coincide: 0 empieza igual, 1 lo contiene, 2 son sus iniciales, 3 tiene un error de tipeo.
fn puntaje(nombre: &str, t: &str) -> Option<u8> {
    let n = normalizar(nombre);
    if let Some(p) = n.find(t) {
        return Some((p != 0) as u8);
    }
    let palabras = || n.split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty());
    if palabras().filter_map(|p| p.chars().next()).collect::<String>().starts_with(t) {
        return Some(2);
    }
    let largo = t.chars().count();
    let parecida = |p: &str| {
        // Compara con el comienzo de la palabra, para que sirva mientras se escribe.
        (largo - 1..=largo + 1).any(|k| distancia(&p.chars().take(k).collect::<Vec<_>>(), &t.chars().collect::<Vec<_>>()) <= 1)
    };
    (largo >= 4 && palabras().any(parecida)).then_some(3)
}

/// Letras a cambiar, agregar o quitar para pasar de una palabra a otra.
fn distancia(a: &[char], b: &[char]) -> usize {
    let mut fila: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut diagonal = fila[0];
        fila[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let nuevo = (diagonal + (x != y) as usize).min(fila[j] + 1).min(fila[j + 1] + 1);
            diagonal = std::mem::replace(&mut fila[j + 1], nuevo);
        }
    }
    fila[b.len()]
}

fn filtrar<'a>(nombres: impl Iterator<Item = &'a str>, texto: &str) -> Vec<usize> {
    let t = normalizar(texto.trim());
    let mut v: Vec<_> = nombres.enumerate().filter_map(|(i, n)| puntaje(n, &t).map(|p| (p, i))).collect();
    v.sort();
    v.into_iter().map(|(_, i)| i).collect()
}

/// Discord y otras se instalan en una subcarpeta por version, "app-1.0.9", y el acceso apunta a un lanzador de afuera.
fn mismo_exe(acceso: &str, ventana: &str) -> bool {
    let (a, v) = (acceso.to_lowercase(), ventana.to_lowercase());
    if a == v {
        return !v.is_empty();
    }
    let (Some((ca, na)), Some((cv, nv))) = (a.rsplit_once('\\'), v.rsplit_once('\\')) else { return false };
    na == nv && cv.strip_prefix(ca).is_some_and(|r| r.starts_with("\\app-") && !r[1..].contains('\\'))
}

fn agrupar(ancladas: &[Anclada], mut ventanas: Vec<Ventana>, activa: isize, atencion: &HashSet<isize>) -> Vec<App> {
    // EnumWindows las da por orden de uso; por id los botones no saltan de lugar.
    ventanas.sort_by_key(|v| v.id);
    let mut apps: Vec<App> = ancladas
        .iter()
        .map(|a| App {
            nombre: Some(a.nombre.clone()),
            titulo: a.nombre.clone(),
            abrir: a.ruta.clone(),
            iconos: vec![a.ruta.clone()],
            aumid: a.aumid.clone(),
            exe: a.exe.clone(),
            ..Default::default()
        })
        .collect();
    for v in ventanas {
        // Los juegos con lanzador tienen otro ejecutable: se reconocen por el nombre exacto.
        let misma = |a: &App| {
            if a.nombre.as_deref() == Some(v.titulo.trim()) {
                return true;
            }
            if !a.aumid.is_empty() && !v.aumid.is_empty() { a.aumid == v.aumid } else { mismo_exe(&a.exe, &v.exe) }
        };
        let i = apps.iter().position(misma).unwrap_or_else(|| {
            let mut iconos = Vec::new();
            if !v.aumid.is_empty() {
                iconos.push(format!(r"shell:AppsFolder\{}", v.aumid));
            }
            iconos.push(v.exe.clone());
            apps.push(App { iconos, aumid: v.aumid.clone(), exe: v.exe.clone(), ..Default::default() });
            apps.len() - 1
        });
        let a = &mut apps[i];
        if a.ventanas.is_empty() || v.id == activa {
            a.titulo = v.titulo;
        }
        a.activa |= v.id == activa;
        a.aviso |= atencion.contains(&v.id);
        a.ventanas.push(v.id);
    }
    apps
}

/// Las apps que no estan en el orden guardado van al final, como estaban.
fn ordenar(apps: &mut [App], orden: &[String]) {
    apps.sort_by_key(|a| orden.iter().position(|o| *o == a.clave()).unwrap_or(usize::MAX));
}

/// La app abierta que corresponde a un programa del menu.
fn app_abierta<'a>(apps: &'a [App], p: &Programa) -> Option<&'a App> {
    let archivo = |r: &str| r.rsplit('\\').next().unwrap_or("").to_lowercase();
    apps.iter().filter(|a| !a.ventanas.is_empty()).find(|a| {
        a.aumid == p.id || a.nombre.as_deref() == Some(&p.nombre) || (p.id.to_lowercase().ends_with(".exe") && archivo(&a.exe) == archivo(&p.id))
    })
}

#[derive(Debug, PartialEq)]
enum Accion {
    Abrir,
    Minimizar(isize),
    Activar(isize),
}

fn al_hacer_clic(ventanas: &[isize], activa: isize) -> Accion {
    match (ventanas, ventanas.iter().position(|v| *v == activa)) {
        ([], _) => Accion::Abrir,
        ([una], Some(_)) => Accion::Minimizar(*una),
        (v, Some(i)) => Accion::Activar(v[(i + 1) % v.len()]),
        (v, None) => Accion::Activar(v[0]),
    }
}

fn ventana_id(w: &slint::Window) -> Option<isize> {
    match w.window_handle().window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
        _ => None,
    }
}

/// Lado de los iconos chicos: volumen por app y barra chica.
const ICONO_BARRA: f32 = 18.0;
/// Alto de la barra sin escalar, el que esta en uso.
static ALTO: AtomicI32 = AtomicI32::new(32);

/// Lado de los iconos de la barra segun su alto, igual que en barra.slint.
fn icono_barra() -> f32 {
    match ALTO.load(Relaxed) {
        ..36 => ICONO_BARRA,
        36..44 => 22.0,
        _ => 26.0,
    }
}

/// Cuanto crece el icono de Inicio en las barras mas altas.
fn crece() -> f32 {
    icono_barra() / ICONO_BARRA
}

fn alto_elegido() -> i32 {
    [0, 32, 40, 48][OPCIONES.lock().unwrap().tamano as usize]
}
const ICONO_MENU: f32 = 40.0;

fn en_pixeles(lado: f32) -> i32 {
    (lado * sistema::escala()).round() as i32
}

fn pintar(i: &Option<Icono>) -> Image {
    i.clone().map(Image::from_rgba8_premultiplied).unwrap_or_default()
}

fn aplicar_apps(u: &Ui, barra: &Barra) {
    let filas: Vec<_> = u
        .apps
        .iter()
        .map(|a| AppBarra { icono: pintar(&a.icono), titulo: a.titulo.as_str().into(), abierta: !a.ventanas.is_empty(), activa: a.activa, aviso: a.aviso })
        .collect();
    barra.set_apps(actualizar(barra.get_apps(), filas));
}

fn aplicar_menu(u: &mut Ui, texto: &str) {
    if texto.trim().is_empty() && !u.menu.get_todas() {
        u.visibles = u.ancladas.iter().filter_map(|a| u.programas.iter().position(|p| p.id == *a)).collect();
    } else {
        u.visibles = filtrar(u.programas.iter().map(|p| p.nombre.as_str()), texto);
    }
    let filas: Vec<_> = u
        .visibles
        .iter()
        .map(|&i| {
            let p = &u.programas[i];
            AppMenu { icono: pintar(&p.icono), nombre: p.nombre.as_str().into(), abierta: app_abierta(&u.apps, p).is_some(), anclada: u.ancladas.contains(&p.id) }
        })
        .collect();
    u.menu.set_apps(modelo(filas));
}

fn marcar_abierto(u: &Ui, cual: Option<(Emergente, Monitor)>) {
    for (m, b) in &u.barras {
        b.set_menu_abierto(cual == Some((Emergente::Menu, *m)));
        b.set_ajustes_abierto(cual == Some((Emergente::Ajustes, *m)));
        b.set_bandeja_abierta(cual == Some((Emergente::Bandeja, *m)));
        b.set_calendario_abierto(cual == Some((Emergente::Calendario, *m)));
        b.set_musica_abierta(cual == Some((Emergente::Musica, *m)));
    }
}

fn cerrar_emergente() {
    VE_MUSICA.store(false, Relaxed);
    con_ui(|u| {
        u.opciones.set_viva(false);
        if let Some(a) = u.abierto.take() {
            u.opciones.set_iconos(false);
            _ = u.ventana(a.cual).hide();
        }
        marcar_abierto(u, None);
    });
}

/// Abre la ventana tapada, porque Windows la muestra vacia hasta que se dibuja. Sigue en `asentar`.
fn mostrar(w: &slint::Window, r: RECT) -> Option<isize> {
    let nueva = !w.is_visible();
    w.set_position(PhysicalPosition::new(r.left, r.top));
    w.set_size(PhysicalSize::new((r.right - r.left) as u32, (r.bottom - r.top) as u32));
    _ = w.show();
    let id = ventana_id(w)?;
    if nueva {
        sistema::tapar(id, true);
    }
    Some(id)
}

/// La deja en su lugar y la destapa cuando ya se dibujo. Fuera de `con_ui`: Windows responde en el momento.
fn asentar(id: isize, r: RECT, activable: bool) {
    sistema::acomodar(id, r, true, activable);
    sistema::redondear(id);
    Timer::single_shot(Duration::from_millis(30), move || {
        sistema::tapar(id, false);
        if activable && con_ui(|u| u.abierto.and_then(|a| ventana_id(u.ventana(a.cual)))).flatten() == Some(id) {
            sistema::traer(id);
        }
    });
}

/// Todas las ventanas emergentes se abren desde aca: mismo margen y forma.
fn desplegar(cual: Emergente, m: Monitor, lugar: Lugar, ancho: i32) {
    cerrar_emergente();
    cerrar_vista();
    let datos = con_ui(|u| {
        let k = u.escala(m);
        let px = |v: i32| (v as f32 * k).round() as i32;
        let (ancho, margen) = (px(ancho), px(12));
        let bottom = m.barra.top - margen;
        let left = match lugar {
            Lugar::Izquierda => m.total.left + margen,
            Lugar::Derecha => m.total.right - margen - ancho,
            Lugar::Sobre(x) => (x - ancho / 2).clamp(m.total.left + margen, (m.total.right - margen - ancho).max(m.total.left + margen)),
        };
        let r = RECT { left, top: (bottom - (u.alto(cual) * k).ceil() as i32).max(m.total.top + margen), right: left + ancho, bottom };
        u.abierto = Some(Abierto { cual, lugar: r, desde: Instant::now() });
        let id = mostrar(u.ventana(cual), r);
        match cual {
            Emergente::Menu => u.menu.invoke_preparar(),
            Emergente::Ajustes => u.ajustes.invoke_preparar(),
            Emergente::Contexto => u.contexto.invoke_preparar(),
            Emergente::Calendario => u.calendario.invoke_preparar(),
            Emergente::Opciones => u.opciones.invoke_preparar(),
            Emergente::Bandeja => u.bandeja.invoke_preparar(),
            Emergente::Musica => u.musica.invoke_preparar(),
        }
        marcar_abierto(u, Some((cual, m)));
        Some((id?, r))
    });
    if let Some(Some((id, r))) = datos {
        asentar(id, r, true);
    }
}

/// Crece o se achica hacia arriba cuando cambia lo que hay en la ventana abierta.
fn ajustar_alto() {
    let datos = con_ui(|u| {
        let a = u.abierto?;
        let m = u.barras.iter().map(|(m, _)| *m).find(|m| m.total.left <= a.lugar.left && a.lugar.right <= m.total.right)?;
        let k = u.escala(m);
        let top = (a.lugar.bottom - (u.alto(a.cual) * k).ceil() as i32).max(m.total.top + (12.0 * k) as i32);
        if top == a.lugar.top {
            return None;
        }
        let r = RECT { top, ..a.lugar };
        u.abierto = Some(Abierto { lugar: r, ..a });
        Some((ventana_id(u.ventana(a.cual))?, r))
    });
    if let Some(Some((id, r))) = datos {
        sistema::acomodar(id, r, true, true);
    }
}

fn alternar(cual: Emergente, m: Monitor) {
    if con_ui(|u| u.abierto.is_some_and(|a| a.cual == cual)) == Some(true) {
        return cerrar_emergente();
    }
    match cual {
        Emergente::Menu => {
            con_ui(|u| {
                u.menu.set_todas(false);
                u.menu.set_editando(false);
                // Antes de medir: la busqueda anterior cambiaria el alto.
                u.menu.set_busqueda("".into());
                aplicar_menu(u, "");
            });
            desplegar(cual, m, Lugar::Izquierda, 480);
            thread::spawn(cargar_programas);
        }
        Emergente::Ajustes => {
            leer_sonidos();
            con_ui(|u| {
                u.ajustes.set_editando(false);
                u.ajustes.set_eligiendo_salida(false);
            });
            aplicar_accesos();
            leer_salidas();
            desplegar(cual, m, Lugar::Derecha, 360);
        }
        Emergente::Calendario => {
            let (a, mes, _) = sistema::hoy();
            mostrar_mes(a, mes);
            desplegar(cual, m, Lugar::Derecha, 320);
        }
        Emergente::Opciones => {
            aplicar_opciones();
            desplegar(cual, m, Lugar::Izquierda, 360);
            con_ui(|u| u.opciones.set_viva(true));
            thread::spawn(cargar_dibujos);
            ver_iconos();
        }
        Emergente::Bandeja => {
            con_ui(|u| u.bandeja.set_eligiendo(false));
            leer_bandeja();
            desplegar(cual, m, Lugar::Sobre(sistema::cursor().x), 244);
            thread::spawn(buscar_en_bandeja);
        }
        Emergente::Musica => {
            desplegar(cual, m, Lugar::Sobre(sistema::cursor().x), 340);
            VE_MUSICA.store(true, Relaxed);
            leer_musica_ya();
        }
        Emergente::Contexto => {}
    }
}

fn monitor_del_mouse() -> Option<Monitor> {
    con_ui(|u| {
        let mut ms = u.barras.iter().map(|(m, _)| *m);
        ms.clone().find(|m| sistema::cursor_en(m.total)).or(ms.next())
    })
    .flatten()
}

fn al_gesto(g: Gesto) {
    en_ui(move || {
        let Some(m) = monitor_del_mouse() else { return };
        match g {
            Gesto::Win => alternar(Emergente::Menu, m),
            Gesto::InicioDeWindows => reemplazar_inicio(m),
            Gesto::Paso(d) => pasar_ventana(d, m),
            Gesto::Confirmar => cerrar_selector(true),
            Gesto::Cancelar => cerrar_selector(false),
            Gesto::CerrarElegida => cerrar_elegida(m),
            Gesto::App(i) => usar_app(i),
            Gesto::Volumen(d) => {
                subir_volumen(d);
                mostrar_indicador(m, -1);
            }
            Gesto::Silencio => {
                _ = sistema::alternar_silencio();
                mostrar_volumen();
                mostrar_indicador(m, -1);
            }
        }
    });
}

/// El de Windows ya se cerro: si el nuestro estaba abierto la tecla lo cierra, si no lo abre.
fn reemplazar_inicio(m: Monitor) {
    let abierto = con_ui(|u| {
        let recien = u.inicio_cerrado.take().is_some_and(|t| t.elapsed() < Duration::from_millis(400));
        recien || u.abierto.is_some_and(|a| a.cual == Emergente::Menu)
    });
    if abierto == Some(true) {
        cerrar_emergente();
        sistema::volver_a_la_previa();
    } else {
        alternar(Emergente::Menu, m);
    }
}

// ---------- vista previa y Alt + Tab ----------

const COLUMNAS: usize = 5;

fn rotar(actual: usize, paso: i32, total: usize) -> usize {
    (actual as i32 + paso).rem_euclid(total.max(1) as i32) as usize
}

fn llenar(s: &Selector, apps: &[App], ventanas: &[(isize, String)]) {
    let filas = ventanas.iter().map(|(id, titulo)| AppMenu {
        icono: apps.iter().find(|a| a.ventanas.contains(id)).map(|a| pintar(&a.icono)).unwrap_or_default(),
        nombre: titulo.as_str().into(),
        ..Default::default()
    });
    s.set_ventanas(modelo(filas.collect()));
}

/// Tamano en pixeles del selector para esa cantidad de ventanas.
fn medida(n: usize, k: f32) -> (i32, i32) {
    let (c, f) = (n.min(COLUMNAS), n.div_ceil(COLUMNAS));
    (((c * 200 + 24) as f32 * k) as i32, ((f * 156 + 24) as f32 * k) as i32)
}

fn poner_miniaturas(destino: isize, ventanas: &[isize], k: f32) -> Vec<Miniatura> {
    let px = |v: usize| (v as f32 * k) as i32;
    let cada = |(i, v): (usize, &isize)| {
        let (x, y) = (12 + i % COLUMNAS * 200 + 12, 12 + i / COLUMNAS * 156 + 38);
        Miniatura::nueva(destino, *v, RECT { left: px(x), top: px(y), right: px(x + 176), bottom: px(y + 104) })
    };
    ventanas.iter().enumerate().filter_map(cada).collect()
}

fn ubicar(s: &Selector, r: RECT) {
    s.window().set_position(PhysicalPosition::new(r.left, r.top));
    s.window().set_size(PhysicalSize::new((r.right - r.left) as u32, (r.bottom - r.top) as u32));
}

fn abrir_selector(m: Monitor, espera: u64) {
    let lugar = con_ui(|u| {
        let (v, e) = u.eligiendo.as_ref()?;
        let (ancho, alto) = medida(v.len(), u.escala(m));
        let (left, top) = ((m.total.left + m.total.right - ancho) / 2, (m.total.top + m.total.bottom - alto) / 2);
        let r = RECT { left, top, right: left + ancho, bottom: top + alto };
        u.miniaturas.clear();
        llenar(&u.selector, &u.apps, &v.iter().map(|v| (v.id, v.titulo.clone())).collect::<Vec<_>>());
        u.selector.set_elegida(*e as i32);
        ubicar(&u.selector, r);
        Some(r)
    });
    let Some(Some(r)) = lugar else { return };
    // Un toque corto de Alt + Tab cambia de ventana sin que llegue a verse el selector.
    Timer::single_shot(Duration::from_millis(espera), move || {
        let id = con_ui(|u| {
            u.eligiendo.as_ref()?;
            mostrar(u.selector.window(), r)
        });
        let Some(Some(id)) = id else { return };
        asentar(id, r, false);
        con_ui(|u| {
            let ids: Vec<_> = u.eligiendo.iter().flat_map(|(v, _)| v.iter().map(|v| v.id)).collect();
            u.miniaturas = poner_miniaturas(id, &ids, u.escala(m));
        });
    });
}

fn pasar_ventana(paso: i32, m: Monitor) {
    let sigue = con_ui(|u| {
        let (v, e) = u.eligiendo.as_mut()?;
        *e = rotar(*e, paso, v.len());
        u.selector.set_elegida(*e as i32);
        Some(())
    });
    if sigue.flatten().is_some() {
        return;
    }
    cerrar_emergente();
    cerrar_vista();
    // Vienen por orden de uso: la 0 es la actual y la 1 la anterior.
    let mut ventanas = sistema::ventanas();
    // shortcut: muestra las 15 ventanas mas recientes, agregar desplazamiento si no alcanza
    ventanas.truncate(15);
    if ventanas.is_empty() {
        return;
    }
    let actual = ventanas[0].id == sistema::en_primer_plano();
    let elegida = if paso > 0 && !actual { 0 } else { rotar(0, paso, ventanas.len()) };
    con_ui(|u| u.eligiendo = Some((ventanas, elegida)));
    abrir_selector(m, 80);
}

fn cerrar_selector(confirmar: bool) {
    let elegida = con_ui(|u| {
        u.miniaturas.clear();
        _ = u.selector.hide();
        u.eligiendo.take().and_then(|(v, i)| v.get(i).map(|v| v.id))
    });
    if let (true, Some(Some(id))) = (confirmar, elegida) {
        sistema::traer(id);
    }
}

fn cerrar_elegida(m: Monitor) {
    let cerrada = con_ui(|u| {
        let (v, e) = u.eligiendo.as_mut()?;
        let id = v.remove(*e).id;
        *e = (*e).min(v.len().saturating_sub(1));
        Some((id, v.is_empty()))
    });
    if let Some(Some((id, vacio))) = cerrada {
        sistema::cerrar_ventana(id);
        if vacio { cerrar_selector(false) } else { abrir_selector(m, 0) }
    }
}

fn cerrar_vista() {
    con_ui(|u| {
        if u.previa.take().is_some() {
            u.miniaturas.clear();
            _ = u.vista.hide();
        }
    });
}

fn mostrar_vista(i: i32, m: Monitor) {
    let x = sistema::cursor().x;
    let sin_ventanas = |u: &mut Ui| u.encima == Some(i) && u.apps.get(i as usize).is_none_or(|a| a.ventanas.is_empty());
    if con_ui(sin_ventanas) == Some(true) {
        return cerrar_vista();
    }
    let lugar = con_ui(|u| {
        if u.encima != Some(i) || u.abierto.is_some() || u.eligiendo.is_some() {
            return None;
        }
        let ids: Vec<_> = u.apps.get(i as usize)?.ventanas.iter().copied().take(COLUMNAS).collect();
        if ids.is_empty() {
            return None;
        }
        let k = u.escala(m);
        let (ancho, alto) = medida(ids.len(), k);
        let margen = (12.0 * k) as i32;
        let left = (x - ancho / 2).clamp(m.total.left + margen, (m.total.right - margen - ancho).max(m.total.left + margen));
        let bottom = m.barra.top - margen;
        let r = RECT { left, top: bottom - alto, right: left + ancho, bottom };
        let filas: Vec<_> = ids.iter().map(|id| (*id, sistema::titulo(*id))).collect();
        llenar(&u.vista, &u.apps, &filas);
        u.miniaturas.clear();
        u.previa = Some((ids, r));
        Some((mostrar(u.vista.window(), r)?, r, k))
    });
    if let Some(Some((id, r, k))) = lugar {
        asentar(id, r, false);
        con_ui(|u| u.miniaturas = u.previa.as_ref().map(|(v, _)| poner_miniaturas(id, v, k)).unwrap_or_default());
    }
}

fn sobre_app(i: i32, dentro: bool, m: Monitor) {
    con_ui(|u| {
        if dentro {
            u.encima = Some(i);
        } else if u.encima == Some(i) {
            u.encima = None;
        }
    });
    if dentro {
        // Al instante. De una app a otra la ventana se mueve, sin cerrarse. Va aparte: Slint todavia esta avisando del mouse.
        Timer::single_shot(Duration::ZERO, move || mostrar_vista(i, m));
    }
}

// ---------- barra ----------

fn usar_app(i: usize) {
    cerrar_vista();
    let Some(a) = con_ui(|u| u.apps.get(i).cloned()).flatten() else { return };
    match al_hacer_clic(&a.ventanas, sistema::en_primer_plano()) {
        Accion::Abrir => sistema::abrir(&a.abrir),
        Accion::Minimizar(v) => sistema::minimizar(v),
        Accion::Activar(v) => sistema::activar(v),
    }
}

/// Trae la ventana de una app. Si quedo en segundo plano sin ventana, abrirla de nuevo se la hace mostrar.
/// `app` es su identificador, su archivo o su ruta. `pista` elige entre varias ventanas, como las del navegador.
fn mostrar_app(app: &str, pista: &str) {
    cerrar_emergente();
    if app.is_empty() {
        return;
    }
    let ventanas = sistema::ventanas();
    let suyas: Vec<_> = ventanas.iter().filter(|v| es_de(v, app)).collect();
    if let Some(v) = suyas.iter().find(|v| !pista.is_empty() && v.titulo.contains(pista)).or(suyas.first()) {
        sistema::traer(v.id);
    } else if !app.to_lowercase().ends_with(".exe") {
        sistema::abrir(&format!(r"shell:AppsFolder\{app}"));
    } else if app.contains('\\') {
        sistema::abrir(app);
    } else if let Some(r) = sistema::ruta_de(app) {
        sistema::abrir(&r);
    }
}

fn es_de(v: &Ventana, app: &str) -> bool {
    let archivo = |r: &str| r.rsplit('\\').next().unwrap_or(r).to_lowercase();
    v.aumid == app || (!v.exe.is_empty() && archivo(&v.exe) == archivo(app)) || sistema::familia_de_exe(&v.exe).is_some_and(|f| app.starts_with(&f))
}

fn abrir_contexto(i: i32, m: Monitor) {
    let filas = con_ui(|u| {
        let a = u.apps.get(i as usize)?.clone();
        let anclar = if a.nombre.is_some() { (Orden::Quitar, "Quitar de la barra") } else { (Orden::Anclar, "Anclar a la barra") };
        let mut v = vec![(Orden::Abrir, if a.ventanas.is_empty() { "Abrir" } else { "Abrir otra ventana" }), anclar];
        // Tambien sin ventanas: hay apps que siguen abiertas entre los iconos ocultos.
        if sistema::se_puede_finalizar(&a.ventanas, &a.exe, mismo_exe) {
            v.push((Orden::Finalizar, "Finalizar tarea"));
        }
        match a.ventanas.len() {
            0 => {}
            1 => v.push((Orden::Cerrar, "Cerrar ventana")),
            _ => v.push((Orden::Cerrar, "Cerrar todas las ventanas")),
        }
        u.app_contexto = a;
        u.ordenes = v.iter().map(|(o, _)| *o).collect();
        u.contexto.set_acciones(modelo(v.iter().map(|(_, t)| (*t).into()).collect()));
        Some(())
    });
    if filas.flatten().is_some() {
        desplegar(Emergente::Contexto, m, Lugar::Sobre(sistema::cursor().x), 220);
    }
}

fn ejecutar_orden(i: i32) {
    let Some(Some((orden, a))) = con_ui(|u| Some((*u.ordenes.get(i as usize)?, u.app_contexto.clone()))) else { return };
    cerrar_emergente();
    let destino = if !a.abrir.is_empty() {
        a.abrir.clone()
    } else if a.aumid.is_empty() || con_ui(|u| u.programas.iter().any(|p| p.id == a.aumid)) != Some(true) {
        a.exe.clone()
    } else {
        format!(r"shell:AppsFolder\{}", a.aumid)
    };
    match orden {
        Orden::Abrir => sistema::abrir(&destino),
        Orden::Finalizar => sistema::finalizar(&a.ventanas, &a.exe, mismo_exe),
        Orden::Cerrar => a.ventanas.iter().for_each(|v| sistema::cerrar_ventana(*v)),
        Orden::Anclar | Orden::Quitar => {
            let mut fijas = FIJAS.lock().unwrap();
            if orden == Orden::Anclar {
                let nombre = sistema::nombre_de_exe(&a.exe);
                fijas.push(Anclada { nombre, ruta: destino, aumid: a.aumid, exe: a.exe });
            } else {
                fijas.retain(|f| f.ruta != a.abrir);
            }
            config::guardar_fijas(&fijas);
        }
    }
}

fn mover_app(i: i32, d: i32) {
    let claves = con_ui(|u| {
        let destino = (i + d).clamp(0, u.apps.len() as i32 - 1) as usize;
        if i as usize >= u.apps.len() {
            return None;
        }
        let a = u.apps.remove(i as usize);
        u.apps.insert(destino, a);
        for (_, b) in &u.barras {
            aplicar_apps(u, b);
        }
        Some(u.apps.iter().map(App::clave).collect::<Vec<_>>())
    });
    if let Some(Some(c)) = claves {
        config::guardar("orden.txt", &c);
        *ORDEN.lock().unwrap() = c;
    }
}

// ---------- sonido ----------

fn mostrar_volumen() {
    if let Ok((v, s)) = sistema::volumen() {
        con_ui(|u| {
            for (_, b) in &u.barras {
                b.set_volumen(v);
                b.set_silencio(s);
            }
            u.ajustes.set_volumen(v);
            u.ajustes.set_silencio(s);
            u.indicador.set_volumen(v);
            u.indicador.set_silencio(s);
        });
    }
}

fn subir_volumen(d: i32) {
    if let Ok((v, mudo)) = sistema::volumen() {
        _ = sistema::fijar_volumen(v + d);
        if mudo && d > 0 {
            _ = sistema::alternar_silencio();
        }
    }
    mostrar_volumen();
}

/// La rueda sobre la cancion cambia solo el volumen de la app que suena.
fn subir_musica(d: i32, m: Monitor) {
    let Some((origen, _)) = con_ui(|u| u.suena.clone()) else { return };
    // Sin saber de que app es, coincidirian todas.
    if origen.is_empty() {
        return;
    }
    let ventanas = sistema::ventanas();
    let suyo = |exe: &str| es_de(&Ventana { exe: exe.into(), ..Default::default() }, &origen) || ventanas.iter().any(|v| v.aumid == origen && v.exe == exe);
    let suyos: Vec<_> = sistema::sonidos().into_iter().filter(|(exe, _)| suyo(exe)).collect();
    let Some((_, v)) = suyos.first() else { return };
    let v = (v + d).clamp(0, 100);
    suyos.iter().for_each(|(exe, _)| sistema::fijar_sonido(exe, v));
    mostrar_indicador(m, v);
}

/// Actualiza el volumen por app en ajustes rapidos. Hasta 6, las que tienen sonido ahora.
fn leer_sonidos() -> Vec<String> {
    let mut s = sistema::sonidos();
    s.truncate(6);
    let exes: Vec<_> = s.iter().map(|(e, _)| e.clone()).collect();
    con_ui(|u| {
        if u.sonidos == exes {
            // Las filas se conservan para no cortar un arrastre.
            let filas = u.ajustes.get_sonidos();
            for (i, (_, v)) in s.iter().enumerate() {
                if let Some(mut f) = filas.row_data(i)
                    && f.volumen != *v
                {
                    f.volumen = *v;
                    filas.set_row_data(i, f);
                }
            }
            return;
        }
        let filas = s.iter().map(|(exe, v)| Sonido {
            icono: pintar(&sistema::icono(exe, en_pixeles(ICONO_BARRA))),
            nombre: nombre_de_app(&u.programas, exe).into(),
            volumen: *v,
        });
        u.ajustes.set_sonidos(modelo(filas.collect()));
        u.sonidos = exes.clone();
    });
    exes
}

/// Como figura en Inicio si es de la Store; si no, como se llama a si mismo.
fn nombre_de_app(programas: &[Programa], exe: &str) -> String {
    let p = sistema::familia_de_exe(exe).and_then(|f| programas.iter().find(|p| p.id.starts_with(&f)));
    p.map_or_else(|| sistema::nombre_de_exe(exe), |p| p.nombre.clone())
}

/// `musica`: volumen de la app que suena, o -1 para el general.
fn mostrar_indicador(m: Monitor, musica: i32) {
    let datos = con_ui(|u| {
        u.indicador_vez += 1;
        u.indicador.set_musica(musica);
        let k = u.escala(m);
        let (ancho, alto) = ((240.0 * k) as i32, (52.0 * k) as i32);
        let left = (m.total.left + m.total.right - ancho) / 2;
        let bottom = m.barra.top - (12.0 * k) as i32;
        let r = RECT { left, top: bottom - alto, right: left + ancho, bottom };
        Some((mostrar(u.indicador.window(), r)?, r, u.indicador_vez))
    });
    let Some(Some((id, r, vez))) = datos else { return };
    asentar(id, r, false);
    Timer::single_shot(Duration::from_millis(1500), move || {
        con_ui(|u| {
            if u.indicador_vez == vez {
                _ = u.indicador.hide();
            }
        });
    });
}

fn leer_salidas() {
    let v = sistema::salidas().unwrap_or_default();
    con_ui(|u| {
        let actual = v.iter().find(|(_, _, a)| *a).map(|(_, n, _)| n.as_str()).unwrap_or_default();
        u.ajustes.set_salida(actual.into());
        u.ajustes.set_salidas(modelo(v.iter().map(|(_, n, a)| Salida { nombre: n.into(), activa: *a }).collect()));
        u.salidas = v.into_iter().map(|(id, _, _)| id).collect();
    });
}

// ---------- accesos de ajustes rapidos ----------

/// Identificador, icono, nombre y que abre con clic derecho.
type Boton = (&'static str, &'static str, &'static str, &'static str);
const ACCESOS: [Boton; 14] = [
    ("red", "\u{E774}", "Red", "ms-settings:network-status"),
    ("pantalla", "\u{E7F4}", "Pantalla", "ms-settings:display"),
    ("sonido", "\u{E767}", "Sonido", "ms-settings:sound"),
    ("notificaciones", "\u{EA8F}", "Notificaciones", "ms-settings:notifications"),
    ("captura", "\u{E8C6}", "Capturar", "ms-settings:easeofaccess-keyboard"),
    ("config", "\u{E713}", "Configuración", "ms-settings:"),
    ("oscuro", "\u{E708}", "Modo oscuro", "ms-settings:colors"),
    ("microfono", "\u{E720}", "Micrófono", "ms-settings:sound"),
    ("despierta", "\u{EC32}", "No suspender", "ms-settings:powersleep"),
    ("nocturna", "\u{E706}", "Luz nocturna", "ms-settings:nightlight"),
    ("bluetooth", "\u{E702}", "Bluetooth", "ms-settings:bluetooth"),
    ("proyectar", "\u{EBC6}", "Proyectar", "ms-settings:display"),
    ("grabar", "\u{E714}", "Grabar pantalla", "ms-settings:gaming-gamedvr"),
    ("bloquear", "\u{E72E}", "Bloquear", "ms-settings:signinoptions"),
];
const INICIALES: [&str; 6] = ["red", "pantalla", "sonido", "notificaciones", "captura", "config"];
const MAXIMO_ACCESOS: usize = 9;
static DESPIERTA: AtomicBool = AtomicBool::new(false);

fn sin_poner(puestos: &[String]) -> Vec<Boton> {
    ACCESOS.into_iter().filter(|a| !puestos.iter().any(|p| p == a.0)).collect()
}

/// Los guardados que existen, sin repetir y hasta el maximo.
fn accesos_guardados(lineas: Option<Vec<String>>) -> Vec<String> {
    let Some(l) = lineas else { return INICIALES.map(String::from).to_vec() };
    let mut v: Vec<String> = Vec::new();
    for x in l {
        if v.len() < MAXIMO_ACCESOS && !v.contains(&x) && ACCESOS.iter().any(|a| a.0 == x) {
            v.push(x);
        }
    }
    v
}

fn pagina(id: &str) -> &'static str {
    ACCESOS.iter().find(|a| a.0 == id).map_or("ms-settings:", |a| a.3)
}

fn abrir_y_cerrar(que: &str) {
    cerrar_emergente();
    sistema::abrir(que);
}

fn aplicar_accesos() {
    let mudo = sistema::microfono_mudo();
    let oscuro = sistema::tema_oscuro();
    let (red_icono, red_nombre) = sistema::red();
    let fila = |(id, glifo, nombre, _): Boton| {
        let (glifo, nombre, activo) = match id {
            "red" => (red_icono, red_nombre.as_str(), false),
            "oscuro" => (glifo, nombre, oscuro),
            "microfono" => match mudo {
                None => (glifo, "Sin micrófono", false),
                Some(true) => ("\u{F781}", "Mic. apagado", false),
                Some(false) => (glifo, "Mic. prendido", true),
            },
            "despierta" => (glifo, nombre, DESPIERTA.load(Relaxed)),
            _ => (glifo, nombre, false),
        };
        Acceso { id: id.into(), glifo: glifo.into(), nombre: nombre.into(), activo }
    };
    con_ui(|u| {
        let puestos = u.puestos.iter().filter_map(|p| ACCESOS.into_iter().find(|a| a.0 == p)).map(&fila);
        u.ajustes.set_puestos(modelo(puestos.collect()));
        u.ajustes.set_guardados(modelo(sin_poner(&u.puestos).into_iter().map(&fila).collect()));
    });
}

fn cambiar_accesos(f: impl FnOnce(&mut Vec<String>)) {
    let v = con_ui(|u| {
        f(&mut u.puestos);
        u.puestos.clone()
    });
    if let Some(v) = v {
        config::guardar("accesos.txt", &v);
    }
    aplicar_accesos();
    ajustar_alto();
}

fn usar_acceso(id: &str) {
    match id {
        "oscuro" => {
            let si = !sistema::tema_oscuro();
            thread::spawn(move || {
                sistema::fijar_tema_oscuro(si);
                en_ui(|| {
                    aplicar_accesos();
                    aplicar_opciones();
                });
            });
        }
        "microfono" => {
            if let Some(m) = sistema::microfono_mudo() {
                sistema::silenciar_microfono(!m);
            }
            aplicar_accesos();
        }
        "despierta" => {
            sistema::mantener_despierta(!DESPIERTA.fetch_xor(true, Relaxed));
            aplicar_accesos();
        }
        "bloquear" => {
            cerrar_emergente();
            sistema::bloquear();
        }
        "captura" | "grabar" | "proyectar" => {
            cerrar_emergente();
            let que = match id {
                "captura" => "ms-screenclip:",
                "grabar" => "ms-screenclip:?type=recording",
                _ => "displayswitch.exe",
            };
            // Espera a que se vaya la ventana, para que no salga en la captura.
            Timer::single_shot(Duration::from_millis(200), move || sistema::abrir(que));
        }
        _ => abrir_y_cerrar(pagina(id)),
    }
}

// ---------- iconos ocultos ----------

fn leer_bandeja() {
    let v = bandeja::iconos();
    con_ui(|u| {
        let fijo = |r: &bandeja::Registro| u.fijos.contains(&r.app);
        let fila = |r: &bandeja::Registro| AppMenu { icono: pintar(&r.icono), nombre: r.nombre.lines().next().unwrap_or_default().into(), abierta: fijo(r), anclada: false };
        let a_la_vista: Vec<_> = v.iter().filter(|r| fijo(r)).cloned().collect();
        // Al elegir se ven todos; si no, solo los que no estan ya en la barra.
        let resto: Vec<_> = v.iter().filter(|r| u.bandeja.get_eligiendo() || !fijo(r)).cloned().collect();
        for (_, b) in &u.barras {
            b.set_fijos(actualizar(b.get_fijos(), a_la_vista.iter().map(fila).collect()));
        }
        u.bandeja.set_iconos(actualizar(u.bandeja.get_iconos(), resto.iter().map(fila).collect()));
        (u.en_barra, u.en_bandeja) = (a_la_vista, resto);
    });
}

/// Deja un icono en la barra, o lo devuelve al panel.
fn alternar_fijo(i: i32) {
    let lista = con_ui(|u| {
        let app = u.en_bandeja.get(i as usize)?.app.clone();
        match u.fijos.iter().position(|f| *f == app) {
            Some(p) => _ = u.fijos.remove(p),
            None if !app.is_empty() => u.fijos.push(app),
            None => {}
        }
        Some(u.fijos.clone())
    });
    if let Some(Some(l)) = lista {
        config::guardar("bandeja.txt", &l);
        leer_bandeja();
    }
}

/// Llega desde el hilo de la bandeja.
fn cambio_bandeja() {
    static PEDIDO: AtomicBool = AtomicBool::new(false);
    if !PEDIDO.swap(true, Relaxed) {
        en_ui(|| {
            PEDIDO.store(false, Relaxed);
            let abierto = con_ui(|u| u.abierto.is_some_and(|a| a.cual == Emergente::Bandeja)) == Some(true);
            if abierto || con_ui(|u| !u.fijos.is_empty()) == Some(true) {
                leer_bandeja();
            }
            if abierto {
                ajustar_alto();
            }
        });
    }
}

fn buscar_en_bandeja() {
    sistema::iniciar_com();
    bandeja::buscar_faltantes(en_pixeles(16.0));
}

fn clic_bandeja(i: i32, f: impl FnOnce(&bandeja::Registro), espera: Duration) {
    let Some(Some(r)) = con_ui(|u| u.en_bandeja.get(i as usize).cloned()) else { return };
    f(&r);
    // Despues de avisarle: si se cierra antes, la app pierde el permiso de venir al frente.
    Timer::single_shot(espera, || {
        if con_ui(|u| u.abierto.is_some_and(|a| a.cual == Emergente::Bandeja)) == Some(true) {
            cerrar_emergente();
        }
    });
}

// ---------- icono de Inicio ----------

fn agregar_imagen() {
    let m = monitor_del_mouse();
    thread::spawn(move || {
        let Some(ruta) = sistema::elegir_imagen() else { return };
        let r = std::fs::read(&ruta).map_err(|_| "No se pudo leer el archivo".to_string()).and_then(|d| {
            // En 26 pixeles una foto entera no se entiende: arranca con el cuadrado del centro.
            let nuevo = Recorte { forma: 1, ..Recorte::COMPLETA };
            cuadros_inicio(&d, nuevo, 1.0)?;
            let nombre = std::path::Path::new(&ruta).file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let id = Galeria::nueva().and_then(|g| g.agregar(&d, &nombre, nuevo).ok()).ok_or("No se pudo guardar la imagen")?;
            galeria::elegir(&id);
            Ok(leer_elegido())
        });
        en_ui(move || {
            let aviso = match r {
                Ok(e) => {
                    con_ui(|u| u.recorte_vez += 1);
                    poner_elegido(e);
                    String::new()
                }
                Err(e) => e,
            };
            con_ui(|u| {
                u.opciones.set_aviso(aviso.into());
                u.opciones.set_iconos(true);
            });
            // El cuadro de Windows cerro las opciones: se reabren para mostrar como quedo.
            if let Some(m) = m
                && con_ui(|u| u.abierto.is_some_and(|a| a.cual == Emergente::Opciones)) != Some(true)
            {
                alternar(Emergente::Opciones, m);
            } else {
                ver_iconos();
            }
        });
    });
}

/// `k` agranda sobre la medida de la barra chica, que es tambien la de las miniaturas.
fn cuadros_inicio(datos: &[u8], r: Recorte, k: f32) -> Result<Vec<(Icono, Duration)>, String> {
    imagen::abrir(datos, en_pixeles(40.0 * k) as u32, en_pixeles(26.0 * k) as u32, r)
}

fn poner_recorte(r: Recorte) {
    con_ui(|u| {
        u.opciones.set_forma(r.forma);
        u.opciones.set_centro_x(r.x);
        u.opciones.set_centro_y(r.y);
        u.opciones.set_zoom(r.zoom);
    });
}

/// La imagen propia en uso, si hay una.
fn propia_en_uso(u: &Ui) -> Option<&Propia> {
    u.propias.get((u.opciones.get_dibujo() as usize).checked_sub(dibujos::TODOS.len())?)
}

/// La imagen original en grande, para elegir que parte se ve.
fn mostrar_foto() {
    let id = |u: &mut Ui| propia_en_uso(u).map(|p| p.id.clone());
    let Some(Some(propia)) = con_ui(id) else { return };
    thread::spawn(move || {
        let foto = Galeria::nueva().and_then(|g| g.leer(&propia)).and_then(|d| imagen::mas_claro(&d, en_pixeles(144.0) as u32));
        en_ui(move || {
            if con_ui(id).flatten() == Some(propia) {
                con_ui(|u| u.opciones.set_foto(pintar(&foto)));
            }
        });
    });
}

/// Mientras se arrastra llegan muchos pedidos: se guarda y se dibuja cuando se queda quieto.
fn recortar() {
    ajustar_alto();
    let Some((vez, r)) = con_ui(|u| {
        u.recorte_vez += 1;
        let o = &u.opciones;
        (u.recorte_vez, Recorte { forma: o.get_forma(), x: o.get_centro_x(), y: o.get_centro_y(), zoom: o.get_zoom() })
    }) else {
        return;
    };
    let vigente = move || con_ui(|u| u.recorte_vez == vez) == Some(true);
    Timer::single_shot(Duration::from_millis(150), move || {
        if !vigente() {
            return;
        }
        let propia = con_ui(|u| {
            let id = propia_en_uso(u)?.id.clone();
            let p = u.propias.iter_mut().find(|p| p.id == id)?;
            p.recorte = r;
            Some(p.clone())
        });
        let Some(Some(p)) = propia else { return };
        thread::spawn(move || {
            let Some(g) = Galeria::nueva() else { return };
            _ = g.guardar(&p);
            if let Some((Ok(chicos), Ok(c))) = g.leer(&p.id).map(|d| (cuadros_inicio(&d, r, 1.0), cuadros_inicio(&d, r, crece()))) {
                let t = imagen::a_tira(&chicos);
                en_ui(move || {
                    if vigente() {
                        con_ui(|u| poner_miniatura(u, &p, t));
                        poner_inicio(c);
                    }
                });
            }
        });
    });
}

type Cuadros = Vec<(Icono, Duration)>;

/// Lee la galeria y dibuja lo elegido. Sin nada elegido, o si falta su archivo, queda el sello.
fn leer_elegido() -> (Vec<Propia>, usize, usize, Cuadros) {
    let g = Galeria::nueva();
    let elegido = g.as_ref().map(Galeria::elegido).unwrap_or_default();
    let propias = g.as_ref().map(Galeria::lista).unwrap_or_default();
    let borradas = g.as_ref().map_or(0, Galeria::borradas);
    let propia = propias.iter().position(|p| p.id == elegido).and_then(|k| {
        let c = cuadros_inicio(&g?.leer(&elegido)?, propias[k].recorte, crece()).ok()?;
        Some((dibujos::TODOS.len() + k, c))
    });
    let (i, c) = propia.unwrap_or_else(|| {
        let i = dibujos::cual(&elegido).unwrap_or(0);
        (i, dibujos::cuadros(i, sistema::escala() * crece()))
    });
    (propias, borradas, i, c)
}

fn poner_elegido((propias, borradas, i, c): (Vec<Propia>, usize, usize, Cuadros)) {
    con_ui(|u| {
        u.propias = propias;
        u.opciones.set_dibujo(i as i32);
        u.opciones.set_borradas(borradas as i32);
        mostrar_galeria(u);
    });
    if let Some(Some(r)) = con_ui(|u| propia_en_uso(u).map(|p| p.recorte)) {
        poner_recorte(r);
    }
    poner_inicio(c);
    ajustar_alto();
}

/// Vuelve a leer lo elegido sin trabar la interfaz. Si mientras tanto se eligio otra cosa, no se usa.
fn cargar_inicio() {
    let Some(vez) = con_ui(|u| {
        u.recorte_vez += 1;
        u.recorte_vez
    }) else {
        return;
    };
    thread::spawn(move || {
        let e = leer_elegido();
        en_ui(move || {
            if con_ui(|u| u.recorte_vez == vez) == Some(true) {
                poner_elegido(e);
                ver_iconos();
            }
        });
    });
}

fn mostrar_galeria(u: &Ui) {
    let v = u.propias.iter().map(|p| u.miniaturas_propias.get(&p.id).cloned().unwrap_or(Dibujo { nombre: p.nombre.as_str().into(), ..Default::default() }));
    u.opciones.set_propias(modelo(v.collect()));
}

fn poner_miniatura(u: &mut Ui, p: &Propia, (tira, n): (Icono, u32)) {
    u.miniaturas_propias.insert(p.id.clone(), dibujo(&p.nombre, tira, n));
    mostrar_galeria(u);
}

/// Lo que solo hace falta con las opciones abiertas: las miniaturas que falten y, en la vista de iconos, la foto grande.
fn ver_iconos() {
    ajustar_alto();
    if con_ui(|u| u.opciones.get_viva()) != Some(true) {
        return;
    }
    if con_ui(|u| u.opciones.get_iconos()) == Some(true) {
        mostrar_foto();
    }
    let faltan = con_ui(|u| u.propias.iter().filter(|p| !u.miniaturas_propias.contains_key(&p.id)).cloned().collect::<Vec<_>>()).unwrap_or_default();
    if faltan.is_empty() {
        return;
    }
    thread::spawn(move || {
        let Some(g) = Galeria::nueva() else { return };
        for p in faltan {
            if let Some(Ok(c)) = g.leer(&p.id).map(|d| cuadros_inicio(&d, p.recorte, 1.0)) {
                let t = imagen::a_tira(&c);
                en_ui(move || {
                    con_ui(|u| {
                        // Un recorte hecho mientras tanto ya puso la suya.
                        if !u.miniaturas_propias.contains_key(&p.id) {
                            poner_miniatura(u, &p, t);
                        }
                    });
                });
            }
        }
    });
}

fn borrar_imagen() {
    let Some(Some(id)) = con_ui(|u| propia_en_uso(u).map(|p| p.id.clone())) else { return };
    let ok = Galeria::nueva().is_some_and(|g| g.borrar(&id).is_ok());
    con_ui(|u| u.opciones.set_aviso(if ok { "" } else { "No se pudo borrar la imagen" }.into()));
    if ok {
        galeria::elegir(dibujos::TODOS[0].0);
        cargar_inicio();
    }
}

fn recuperar_imagen() {
    let id = Galeria::nueva().and_then(|g| g.recuperar());
    con_ui(|u| u.opciones.set_aviso(if id.is_some() { "" } else { "No se pudo recuperar la imagen" }.into()));
    if let Some(id) = id {
        galeria::elegir(&id);
    }
    cargar_inicio();
}

/// `i` es el lugar en la vista de iconos: primero los dibujos, despues las imagenes propias.
fn elegir_dibujo(i: i32) {
    let id = con_ui(|u| {
        if u.opciones.get_dibujo() == i {
            return None;
        }
        u.opciones.set_aviso("".into());
        let i = i as usize;
        dibujos::TODOS.get(i).map(|d| d.0.to_string()).or_else(|| Some(u.propias.get(i - dibujos::TODOS.len())?.id.clone()))
    });
    if let Some(Some(id)) = id {
        galeria::elegir(&id);
        cargar_inicio();
    }
}

/// Las miniaturas animadas de la grilla. Se arman la primera vez que se abren las opciones.
fn cargar_dibujos() {
    static LISTO: AtomicBool = AtomicBool::new(false);
    if LISTO.swap(true, Relaxed) {
        return;
    }
    let tiras = tiras_de_dibujos();
    let (sello, n) = imagen::tira(dibujos::TODOS[0].2, en_pixeles(64.0) as u32);
    en_ui(move || {
        con_ui(|u| {
            u.opciones.set_dibujos(modelo(tiras.into_iter().map(|(n, t, c)| dibujo(n, t, c)).collect()));
            u.opciones.set_sello(dibujo("", sello, n));
        });
    });
}

fn tiras_de_dibujos() -> Vec<(&'static str, Icono, u32)> {
    dibujos::TODOS
        .iter()
        .map(|d| {
            let (t, n) = imagen::tira(d.2, en_pixeles(32.0) as u32);
            (d.1, t, n)
        })
        .collect()
}

fn dibujo(nombre: &str, tira: Icono, cuadros: u32) -> Dibujo {
    Dibujo { nombre: nombre.into(), tira: pintar(&Some(tira)), cuadros: cuadros as i32 }
}

fn poner_inicio(cuadros: Cuadros) {
    let vez = con_ui(|u| {
        u.inicio = cuadros.into_iter().map(|(i, d)| (pintar(&Some(i)), d)).collect();
        u.inicio_vez += 1;
        for (_, b) in &u.barras {
            b.set_es_sello(u.opciones.get_dibujo() == 0);
        }
        u.opciones.set_imagen_inicio(u.inicio.first().map(|(i, _)| i.clone()).unwrap_or_default());
        u.inicio_vez
    });
    if let Some(v) = vez {
        cuadro_inicio(v, 0);
    }
}

/// Dibuja un cuadro y agenda el siguiente. Se detiene si hay otra imagen o no hay nada que animar.
fn cuadro_inicio(vez: u32, i: usize) {
    let pausa = PAUSA.load(Relaxed);
    let sigue = con_ui(|u| {
        if u.inicio_vez != vez {
            return None;
        }
        let actual = u.inicio.get(i).cloned();
        if !pausa {
            for (_, b) in &u.barras {
                b.set_imagen_inicio(actual.clone().map(|(i, _)| i).unwrap_or_default());
            }
        }
        (u.inicio.len() > 1).then(|| (actual.map_or(Duration::from_secs(1), |(_, d)| d), (i + 1) % u.inicio.len()))
    });
    if let Some(Some((espera, otro))) = sigue {
        let (espera, otro) = if pausa { (Duration::from_secs(1), i) } else { (espera, otro) };
        Timer::single_shot(espera, move || cuadro_inicio(vez, otro));
    }
}

// ---------- calendario ----------

const MESES: [&str; 12] =
    ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];

fn dias_del_mes(a: i32, m: i32) -> i32 {
    match m {
        2 if a % 4 == 0 && (a % 100 != 0 || a % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Dia de la semana del 1 de ese mes, con lunes = 0 (congruencia de Zeller).
fn primer_dia(a: i32, m: i32) -> i32 {
    let (a, m) = if m < 3 { (a - 1, m + 12) } else { (a, m) };
    (1 + 13 * (m + 1) / 5 + a + a / 4 - a / 100 + a / 400 + 5).rem_euclid(7)
}

/// Seis semanas de lunes a domingo: numero y si es de ese mes.
fn cuadricula(a: i32, m: i32) -> Vec<(i32, bool)> {
    let (n, antes) = (dias_del_mes(a, m), dias_del_mes(a, (m + 10) % 12 + 1));
    (1 - primer_dia(a, m)..).take(42).map(|d| if d < 1 { (d + antes, false) } else if d > n { (d - n, false) } else { (d, true) }).collect()
}

fn mostrar_mes(a: i32, m: i32) {
    let hoy = sistema::hoy();
    con_ui(|u| {
        u.mes = (a, m);
        u.calendario.set_mes(format!("{} de {a}", MESES[m as usize - 1]).into());
        let dias = cuadricula(a, m).into_iter().map(|(numero, del_mes)| Dia { numero, del_mes, hoy: del_mes && hoy == (a, m, numero) });
        u.calendario.set_dias(modelo(dias.collect()));
    });
}

// ---------- opciones ----------

fn poner_tema(t: Tema, oscuro: bool, p: colores::Paleta) {
    let c = |[r, g, b]: colores::Rgb| slint::Color::from_rgb_u8(r, g, b);
    t.set_oscuro(oscuro);
    t.set_fondo(c(p.fondo));
    t.set_tarjeta(c(p.tarjeta));
    t.set_texto(c(p.texto));
    t.set_suave(c(p.suave));
    t.set_rojo(c(p.rojo));
    t.set_sobre_rojo(c(p.sobre_rojo));
}

fn aplicar_opciones() {
    let o = *OPCIONES.lock().unwrap();
    let inicio = sistema::inicia_con_windows();
    let oscuro = if o.tema == 0 { sistema::tema_oscuro() } else { o.tema == 1 };
    let am_pm = || sistema::hora_y_fecha(0, true, false).0.contains(char::is_alphabetic);
    let reloj = if o.reloj > 0 { o.reloj } else if am_pm() { 12 } else { 24 };
    // Se relee junto con el tema, cada 2 segundos: con acento automatico cambia al cambiar el fondo.
    let windows = sistema::acento();
    let paleta = colores::paleta(oscuro, windows, o.acento, o.tenir);
    let [r, g, b] = colores::paleta(oscuro, windows, true, o.tenir).rojo;
    con_ui(|u| {
        macro_rules! tema {
            ($($v:expr),*) => {$(
                poner_tema($v.global::<Tema>(), oscuro, paleta);
            )*};
        }
        tema!(u.menu, u.ajustes, u.contexto, u.calendario, u.opciones, u.bandeja, u.musica, u.indicador, u.selector, u.vista);
        for (_, b) in &u.barras {
            tema!(b);
            b.set_centro(o.centro);
            b.set_ver_equipo(o.equipo);
            b.set_ver_gpu(o.gpu);
            b.set_ver_internet(o.internet);
            b.set_girar(o.girar);
            b.set_deslizar(o.deslizar);
            if !o.musica {
                b.set_cancion("".into());
            }
        }
        u.opciones.set_tema(o.tema);
        u.opciones.set_centro(o.centro);
        u.opciones.set_equipo(o.equipo);
        u.opciones.set_gpu(o.gpu);
        u.opciones.set_internet(o.internet);
        u.opciones.set_musica(o.musica);
        u.opciones.set_girar(o.girar);
        u.opciones.set_deslizar(o.deslizar);
        u.opciones.set_inicio(inicio);
        u.opciones.set_acento(o.acento);
        u.opciones.set_tenir(o.tenir);
        u.opciones.set_hay_acento(windows.is_some());
        u.opciones.set_muestra(slint::Color::from_rgb_u8(r, g, b));
        // Sin elegir nada todavia, se marca el tamaño que esta puesto.
        let talla = |alto| match alto {
            ..36 => 1,
            36..44 => 2,
            _ => 3,
        };
        u.opciones.set_tamano(talla(ALTO.load(Relaxed)));
        u.opciones.set_minimo(talla(sistema::alto_de_windows()));
        u.opciones.set_reloj(reloj);
        u.opciones.set_segundos(o.segundos);
        u.opciones.set_dia(o.dia);
    });
}

fn cambiar_opcion(cual: &str, v: i32) {
    if cual == "inicio" {
        _ = sistema::iniciar_con_windows(v == 1);
    } else {
        let mut o = OPCIONES.lock().unwrap();
        // Se reusa la lectura del archivo: la ultima linea con la misma clave manda.
        let mut l = o.a_lineas();
        l.push(format!("{cual}={v}"));
        *o = config::Opciones::de_lineas(&l);
        config::guardar("opciones.txt", &o.a_lineas());
    }
    if cual == "tamano" {
        revisar();
    }
    aplicar_opciones();
}

// ---------- menu ----------

/// Las guardadas; la primera vez, las de la barra de Windows y algunas esenciales.
fn ancladas_iniciales(programas: &[Programa], barra: &[Anclada]) -> Vec<String> {
    let esenciales = [
        "Microsoft.Windows.Explorer", "windows.immersivecontrolpanel_", "Microsoft.WindowsNotepad_",
        "Microsoft.WindowsCalculator_", "Microsoft.Paint_", "Microsoft.ScreenSketch_", "Microsoft.WindowsTerminal_",
    ];
    let de_barra = barra.iter().filter_map(|a| programas.iter().find(|p| p.id == a.aumid || p.nombre == a.nombre));
    let de_windows = esenciales.iter().filter_map(|e| programas.iter().find(|p| p.id.starts_with(e)));
    let mut v: Vec<String> = Vec::new();
    for p in de_barra.chain(de_windows) {
        if !v.contains(&p.id) {
            v.push(p.id.clone());
        }
    }
    v
}

fn alternar_anclada(i: i32) {
    let lista = con_ui(|u| {
        let id = u.programas[*u.visibles.get(i as usize)?].id.clone();
        match u.ancladas.iter().position(|a| *a == id) {
            Some(p) => _ = u.ancladas.remove(p),
            None => u.ancladas.push(id),
        }
        let t = u.menu.get_busqueda();
        if t.trim().is_empty() && !u.menu.get_todas() {
            aplicar_menu(u, &t);
        } else {
            // Solo cambia la chinche: la lista, el desplazamiento y lo elegido quedan donde estaban.
            let filas = u.menu.get_apps();
            if let Some(mut fila) = filas.row_data(i as usize) {
                fila.anclada = !fila.anclada;
                filas.set_row_data(i as usize, fila);
            }
        }
        Some(u.ancladas.clone())
    });
    if let Some(Some(l)) = lista {
        config::guardar("ancladas.txt", &l);
        ajustar_alto();
    }
}

/// Pone `de` en el lugar que ocupa `a`.
fn mover(v: &mut Vec<String>, de: &str, a: &str) {
    let lugar = |x| v.iter().position(|y| y == x);
    if let (Some(i), Some(j)) = (lugar(de), lugar(a)) {
        let x = v.remove(i);
        v.insert(j, x);
    }
}

fn mover_anclada(i: i32, j: i32) {
    let lista = con_ui(|u| {
        let id = |n: i32| Some(u.programas[*u.visibles.get(n as usize)?].id.clone());
        let (de, a) = (id(i)?, id(j)?);
        mover(&mut u.ancladas, &de, &a);
        aplicar_menu(u, "");
        Some(u.ancladas.clone())
    });
    if let Some(Some(l)) = lista {
        config::guardar("ancladas.txt", &l);
    }
}

/// La direccion para abrir un programa de la lista de Inicio.
fn direccion(i: i32) -> Option<String> {
    con_ui(|u| Some(u.programas[*u.visibles.get(i as usize)?].id.clone())).flatten()
}

/// Si el programa ya esta abierto va a su ventana, si no lo abre.
fn abrir_programa(i: i32) {
    let destino = con_ui(|u| {
        let p = &u.programas[*u.visibles.get(i as usize)?];
        Some((app_abierta(&u.apps, p).map(|a| a.ventanas[0]), p.id.clone()))
    });
    let Some(Some((ventana, id))) = destino else { return };
    cerrar_emergente();
    match ventana {
        Some(v) => sistema::activar(v),
        None => sistema::abrir(&format!(r"shell:AppsFolder\{id}")),
    }
}

fn cargar_programas() {
    sistema::iniciar_com();
    let Ok(lista) = sistema::programas() else { return };
    // Los iconos se piden una sola vez: si la lista no cambio, no hay nada que hacer.
    let (tx, rx) = std::sync::mpsc::channel();
    let ids: Vec<_> = lista.iter().map(|(_, id)| id.clone()).collect();
    _ = slint::invoke_from_event_loop(move || {
        _ = tx.send(con_ui(|u| u.programas.iter().map(|p| &p.id).eq(ids.iter())).unwrap_or(false));
    });
    if rx.recv() != Ok(false) {
        return;
    }
    let programas: Vec<_> = lista
        .into_iter()
        .map(|(nombre, id)| Programa { icono: sistema::icono(&format!(r"shell:AppsFolder\{id}"), en_pixeles(ICONO_MENU)), nombre, id })
        .collect();
    let ancladas = config::leer("ancladas.txt")
        .unwrap_or_else(|| ancladas_iniciales(&programas, &sistema::ancladas()));
    _ = slint::invoke_from_event_loop(move || {
        con_ui(|u| {
            u.programas = programas;
            u.ancladas = ancladas;
            let t = u.menu.get_busqueda();
            aplicar_menu(u, &t);
        });
        if con_ui(|u| u.abierto.is_some_and(|a| a.cual == Emergente::Menu)) == Some(true) {
            ajustar_alto();
        }
    });
}

fn crear_barra(m: Monitor) -> Result<Barra, slint::PlatformError> {
    let b = Barra::new()?;
    b.on_inicio(move || alternar(Emergente::Menu, m));
    b.on_ajustes(move || alternar(Emergente::Ajustes, m));
    b.on_calendario(move || alternar(Emergente::Calendario, m));
    b.on_app(|i| usar_app(i as usize));
    b.on_contexto(move |i| abrir_contexto(i, m));
    b.on_sobre(move |i, dentro| sobre_app(i, dentro, m));
    b.on_mover(mover_app);
    b.on_tareas(|| sistema::abrir_rendimiento());
    b.on_privacidad(|p| sistema::abrir(&p));
    b.on_cambiar_volumen(move |d| {
        subir_volumen(d * 2);
        mostrar_indicador(m, -1);
    });
    b.on_volumen_musica(move |d| subir_musica(d * 2, m));
    b.on_anterior(|| orden_musica(sistema::musica_anterior));
    let fijo = |i: i32| con_ui(|u| u.en_barra.get(i as usize).cloned()).flatten();
    b.on_fijo_clic(move |i| _ = fijo(i).map(|r| bandeja::clic(&r, false)));
    b.on_fijo_derecho(move |i| _ = fijo(i).map(|r| bandeja::clic(&r, true)));
    b.on_fijo_doble(move |i| _ = fijo(i).map(|r| bandeja::doble_clic(&r)));
    b.on_pausa(|| orden_musica(sistema::musica_pausa));
    b.on_siguiente(|| orden_musica(sistema::musica_siguiente));
    b.on_musica(move || alternar(Emergente::Musica, m));
    b.on_origen_musica(|| {
        if let Some((app, titulo)) = con_ui(|u| u.suena.clone()) {
            mostrar_app(&app, &titulo);
        }
    });
    b.on_escritorio(|| {
        cerrar_emergente();
        sistema::mostrar_escritorio();
    });
    b.on_bandeja(move || alternar(Emergente::Bandeja, m));
    b.window().set_position(PhysicalPosition::new(m.barra.left, m.barra.top));
    b.window().set_size(PhysicalSize::new((m.barra.right - m.barra.left) as u32, (m.barra.bottom - m.barra.top) as u32));
    b.show()?;
    Ok(b)
}

/// Mantiene las barras en su lugar, la original oculta y el menu cerrado si pierde el foco.
fn revisar() {
    let elegido = alto_elegido();
    let monitores = sistema::monitores(elegido);
    reservar_lugar(elegido, &monitores);
    let cambio = con_ui(|u| !monitores.is_empty() && !u.barras.iter().map(|(m, _)| m).eq(monitores.iter())) == Some(true);
    if cambio {
        let m = monitores[0].barra;
        ALTO.store(((m.bottom - m.top) as f32 / sistema::escala()).round() as i32, Relaxed);
        let nuevas: Vec<_> = monitores.iter().filter_map(|m| Some((*m, crear_barra(*m).ok()?))).collect();
        let viejas = con_ui(|u| {
            for (_, b) in &nuevas {
                aplicar_apps(u, b);
                b.set_es_sello(u.opciones.get_dibujo() == 0);
                b.set_imagen_inicio(u.inicio.first().map(|(i, _)| i.clone()).unwrap_or_default());
                if let Some((_, a)) = u.barras.first() {
                    heredar(a, b);
                }
            }
            std::mem::replace(&mut u.barras, nuevas)
        });
        let habia = viejas.as_ref().is_some_and(|v| !v.is_empty());
        for (_, b) in viejas.into_iter().flatten() {
            _ = b.hide();
        }
        if habia {
            cargar_inicio();
            leer_bandeja();
            aplicar_opciones();
            seguir_barra();
        }
    }

    // La vista previa se cierra al salir de ella y del boton.
    let fuera = con_ui(|u| {
        let (_, r) = u.previa.as_ref()?;
        let piso = u.barras.iter().map(|(m, _)| m.barra.top).filter(|t| *t >= r.bottom).min().unwrap_or(r.bottom);
        Some(u.encima.is_none() && !sistema::cursor_en(RECT { bottom: piso, ..*r }))
    });
    if fuera.flatten() == Some(true) {
        cerrar_vista();
    }

    let Some((ids, emergente, hasta)) = con_ui(|u| {
        let ids: Vec<_> = u.barras.iter().map(|(m, b)| (*m, ventana_id(b.window()))).collect();
        (ids, u.abierto.and_then(|a| Some((a, ventana_id(u.ventana(a.cual))?))), u.original_hasta)
    }) else {
        return;
    };
    // Sigue visible mientras el mouse este encima, para poder usar los iconos de la bandeja.
    let original = hasta.is_some_and(|t| Instant::now() < t || ids.iter().any(|(m, _)| sistema::cursor_en(m.barra)));
    if hasta.is_some() && !original {
        con_ui(|u| u.original_hasta = None);
    }
    // Nunca se oculta la original si no hay una barra propia que la reemplace.
    if ids.iter().any(|(_, id)| id.is_some()) {
        sistema::mostrar_original(original);
    }
    let mut todas_tapadas = true;
    for (m, id) in ids {
        let tapada = sistema::pantalla_completa(m.total);
        todas_tapadas &= tapada;
        if let Some(id) = id {
            sistema::acomodar(id, m.barra, !original && !tapada, false);
        }
    }
    PAUSA.store(todas_tapadas, Relaxed);
    // Aunque Windows tenga las animaciones apagadas: estas las eligio el usuario.
    con_ui(|u| u.barras.iter().for_each(|(_, b)| b.set_animado(!todas_tapadas)));
    if let Some((a, id)) = emergente
        && a.desde.elapsed() > Duration::from_millis(500)
        && sistema::en_primer_plano() != id
    {
        if a.cual == Emergente::Menu {
            con_ui(|u| u.inicio_cerrado = Some(Instant::now()));
        }
        cerrar_emergente();
    }
}

/// Una barra recien hecha arranca con lo que mostraba la anterior, sin esperar la proxima lectura.
fn heredar(a: &Barra, b: &Barra) {
    macro_rules! copiar {
        ($($pon:ident $lee:ident),*) => {$( b.$pon(a.$lee()); )*};
    }
    copiar!(
        set_hora get_hora, set_fecha get_fecha, set_cpu get_cpu, set_ram get_ram, set_gpu get_gpu, set_baja get_baja, set_sube get_sube,
        set_volumen get_volumen, set_silencio get_silencio, set_red_icono get_red_icono, set_red_nombre get_red_nombre, set_bateria get_bateria,
        set_cancion get_cancion, set_sonando get_sonando, set_avance get_avance, set_disco get_disco,
        set_microfono get_microfono, set_camara get_camara, set_ubicacion get_ubicacion
    );
}

/// El panel abierto se apoya en la barra: si ella cambia de alto, se mueve con ella y conserva el foco.
fn seguir_barra() {
    let datos = con_ui(|u| {
        let a = u.abierto?;
        let m = u.barras.iter().map(|(m, _)| *m).find(|m| m.total.left <= a.lugar.left && a.lugar.right <= m.total.right)?;
        let bottom = m.barra.top - (12.0 * u.escala(m)).round() as i32;
        let r = RECT { top: (a.lugar.top + bottom - a.lugar.bottom).max(m.total.top), bottom, ..a.lugar };
        u.abierto = Some(Abierto { lugar: r, desde: Instant::now(), ..a });
        Some((ventana_id(u.ventana(a.cual))?, r))
    });
    if let Some(Some((id, r))) = datos {
        sistema::acomodar(id, r, true, true);
        sistema::traer(id);
    }
}

/// Con un alto elegido, las ventanas maximizadas tienen que terminar justo arriba de la barra.
/// En un hilo: le avisa a todas las ventanas y alguna puede estar trabada.
fn reservar_lugar(elegido: i32, monitores: &[Monitor]) {
    /// Que se pidio, cuantas veces y cuando.
    static PEDIDO: Mutex<Option<(Vec<Monitor>, u32, Instant)>> = Mutex::new(None);
    if elegido == 0 || !sistema::falta_reservar(monitores) {
        return;
    }
    let mut p = PEDIDO.lock().unwrap();
    let veces = match &*p {
        // Windows tarda un momento. Si no lo acepta no se insiste sin fin: moveria las ventanas cada vez.
        Some((m, n, cuando)) if m == monitores => {
            let espera = if *n < 5 { 3 } else { 60 };
            if cuando.elapsed() < Duration::from_secs(espera) {
                return;
            }
            n + 1
        }
        _ => 1,
    };
    let m = monitores.to_vec();
    *p = Some((m.clone(), veces, Instant::now()));
    thread::spawn(move || sistema::reservar(&m));
}

fn velocidad(bytes: u64) -> String {
    let k = bytes as f64 / 1024.0;
    if k < 1000.0 { format!("{k:.0} KB/s") } else { format!("{:.1} MB/s", k / 1024.0) }
}

/// Cada 250 ms mira las ventanas; cada 2 segundos, los medidores que esten a la vista.
fn vigilar_apps() {
    sistema::iniciar_com();
    // Aca y no en main: leer los accesos directos necesita COM iniciado.
    *FIJAS.lock().unwrap() = config::fijas();
    let mut iconos: HashMap<Vec<String>, Option<Icono>> = HashMap::new();
    let mut lado = 0;
    let mut cpu = sistema::Cpu::default();
    cpu.medir();
    let mut gpu = None;
    let mut trafico = (Instant::now(), sistema::trafico());
    let mut anterior = Vec::new();
    let mut reloj = Default::default();
    for vuelta in 0u64.. {
        thread::sleep(Duration::from_millis(250));
        if PAUSA.load(Relaxed) {
            continue;
        }
        let o = *OPCIONES.lock().unwrap();
        let hora = sistema::hora_y_fecha(o.reloj, o.segundos, o.dia);
        if hora != reloj {
            reloj = hora.clone();
            en_ui(move || {
                con_ui(|u| {
                    for (_, b) in &u.barras {
                        b.set_hora(hora.0.as_str().into());
                        b.set_fecha(hora.1.as_str().into());
                    }
                });
            });
        }
        let activa = sistema::en_primer_plano();
        let fijas = FIJAS.lock().unwrap().clone();
        let mut apps = agrupar(&fijas, sistema::ventanas(), activa, &sistema::con_atencion(activa));
        ordenar(&mut apps, &ORDEN.lock().unwrap());
        let nuevo = en_pixeles(icono_barra());
        if nuevo != lado {
            lado = nuevo;
            iconos.clear();
            anterior = Vec::new();
        }
        let firma: Vec<_> = apps.iter().map(|a| (a.clave(), a.titulo.clone(), a.ventanas.clone(), a.activa, a.aviso, a.nombre.is_some())).collect();
        if firma != anterior {
            anterior = firma;
            for a in &mut apps {
                // Al iniciar sesion el escritorio puede no estar listo: el que falto se vuelve a pedir.
                let i = iconos.entry(a.iconos.clone()).or_default();
                if i.is_none() {
                    *i = a.iconos.iter().find_map(|r| sistema::icono(r, lado));
                }
                a.icono = i.clone();
            }
            en_ui(move || {
                con_ui(|u| {
                    u.apps = apps;
                    for (_, b) in &u.barras {
                        aplicar_apps(u, b);
                    }
                });
            });
        }
        if vuelta % 8 != 0 {
            continue;
        }
        // Se mide siempre, porque no cuesta nada: asi al activarlo no aparece un 0% falso.
        let (c, r) = (cpu.medir(), sistema::ram());
        let g = match &gpu {
            Some(x) if o.gpu => sistema::Gpu::medir(x),
            _ => {
                gpu = if o.gpu { sistema::Gpu::nuevo() } else { None };
                -1
            }
        };
        let ahora = (Instant::now(), if o.internet { sistema::trafico() } else { None });
        let (baja, sube) = match (trafico.1, ahora.1) {
            (Some(a), Some(b)) => {
                let s = (ahora.0 - trafico.0).as_secs_f64().max(0.1);
                let por = |x: u64, y: u64| velocidad((y.saturating_sub(x) as f64 / s) as u64);
                (por(a.0, b.0), por(a.1, b.1))
            }
            _ => (velocidad(0), velocidad(0)),
        };
        trafico = ahora;
        let ((red_icono, red_nombre), bateria) = (sistema::red(), sistema::bateria());
        let [mic, cam, ubi] = ["microphone", "webcam", "location"].map(sistema::usando);
        en_ui(move || {
            con_ui(|u| {
                for (_, b) in &u.barras {
                    b.set_red_icono(red_icono.into());
                    b.set_red_nombre(red_nombre.as_str().into());
                    b.set_bateria(bateria);
                    b.set_cpu(c);
                    b.set_ram(r);
                    b.set_gpu(g);
                    b.set_baja(baja.as_str().into());
                    b.set_sube(sube.as_str().into());
                    b.set_microfono(mic.as_str().into());
                    b.set_camara(cam.as_str().into());
                    b.set_ubicacion(ubi.as_str().into());
                }
            });
            aplicar_opciones();
            mostrar_volumen();
            // Un programa que se cae no avisa que se va su icono.
            if con_ui(|u| !u.fijos.is_empty()) == Some(true) {
                leer_bandeja();
            }
            if con_ui(|u| u.abierto.is_some_and(|a| a.cual == Emergente::Ajustes)) == Some(true) {
                leer_sonidos();
            }
        });
    }
}

fn leer_musica_ya() {
    if let Some(h) = HILO_MUSICA.get() {
        h.unpark();
    }
}

fn orden_musica(f: impl FnOnce() -> windows::core::Result<bool> + Send + 'static) {
    thread::spawn(move || {
        _ = f();
        // El reproductor tarda un momento en informar la cancion nueva.
        thread::sleep(Duration::from_millis(300));
        leer_musica_ya();
    });
}

/// Cuadros de una vuelta de la tapa, igual que en barra.slint.
const CUADROS_DISCO: u32 = 48;

fn minutos(s: f64) -> String {
    format!("{}:{:02}", s as u64 / 60, s as u64 % 60)
}

fn vigilar_musica() {
    sistema::iniciar_com();
    _ = HILO_MUSICA.set(thread::current());
    // De que cancion es la tapa que se muestra.
    let mut tapa_de = None;
    let mut lado_disco = 0;
    loop {
        let panel = VE_MUSICA.load(Relaxed);
        let en_barra = OPCIONES.lock().unwrap().musica;
        if !PAUSA.load(Relaxed) && (en_barra || panel) {
            let c = sistema::musica().unwrap_or_default();
            let esta = (c.titulo.clone(), c.artista.clone());
            let lado = en_pixeles(icono_barra() + 4.0);
            let tapa = (tapa_de.as_ref() != Some(&esta) || lado != lado_disco).then(|| {
                let t = sistema::tapa().ok().and_then(|d| imagen::primera(&d, en_pixeles(96.0) as u32));
                // Sin tapa se vuelve a probar: suele llegar despues que el titulo.
                tapa_de = t.is_some().then_some(esta);
                lado_disco = lado;
                let disco = t.as_ref().map(|t| imagen::disco(t, lado as u32, CUADROS_DISCO));
                (t, disco)
            });
            en_ui(move || {
                con_ui(|u| {
                    let texto = if c.artista.is_empty() { c.titulo.clone() } else { format!("{} · {}", c.titulo, c.artista) };
                    let avance = if c.dura > 0.0 { (c.va / c.dura).clamp(0.0, 1.0) as f32 } else { 0.0 };
                    for (_, b) in &u.barras {
                        b.set_cancion(if en_barra { texto.as_str().into() } else { "".into() });
                        b.set_sonando(c.sonando);
                        b.set_avance(avance);
                        if let Some((_, d)) = &tapa {
                            b.set_disco(pintar(d));
                        }
                    }
                    u.suena = (c.origen.clone(), c.titulo.clone());
                    u.musica.set_titulo(c.titulo.as_str().into());
                    u.musica.set_artista(c.artista.as_str().into());
                    u.musica.set_sonando(c.sonando);
                    u.musica.set_avance(avance);
                    u.musica.set_segundos(c.dura as f32);
                    u.musica.set_movible(c.movible);
                    u.musica.set_dura(if c.dura > 0.0 { minutos(c.dura).into() } else { "".into() });
                    if let Some((t, _)) = tapa {
                        u.musica.set_tapa(pintar(&t));
                    }
                });
            });
        }
        thread::park_timeout(Duration::from_millis(if panel { 500 } else { 2000 }));
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--restaurar"] => {
            sistema::mostrar_original(true);
            return Ok(());
        }
        ["--cerrar"] => {
            sistema::cerrar_abierta();
            return Ok(());
        }
        // Lo llama el desinstalador: no debe quedar nada que intente abrirla.
        ["--desinstalar"] => {
            sistema::cerrar_abierta();
            if let Some(h) = sistema::iniciar_con_windows(false) {
                _ = h.join();
            }
            return Ok(());
        }
        // Segundo proceso: si la barra se cierra o falla, devuelve la original.
        ["--vigia", pid] => {
            sistema::esperar_proceso(pid.parse()?);
            sistema::mostrar_original(true);
            return Ok(());
        }
        _ => {}
    }
    if !sistema::unica_instancia() {
        return Ok(());
    }
    std::process::Command::new(std::env::current_exe()?).args(["--vigia", &std::process::id().to_string()]).spawn()?;

    sistema::al_pedir_cierre(|| en_ui(|| _ = slint::quit_event_loop()));

    // Lo que se abre desde la barra arranca en la carpeta del usuario, no en System32.
    _ = std::env::var_os("USERPROFILE").map(std::env::set_current_dir);
    config::cargar();
    // Sin esto cada ventana nueva le quita el foco a la app en uso, incluso el cartel de volumen.
    slint::BackendSelector::new().with_winit_window_attributes_hook(|a| a.with_active(false)).select()?;

    let menu = Menu::new()?;
    menu.on_buscar(|t| {
        con_ui(|u| aplicar_menu(u, &t));
        ajustar_alto();
    });
    menu.on_cerrar(cerrar_emergente);
    menu.on_anclar(alternar_anclada);
    menu.on_salir(|| _ = slint::quit_event_loop());
    menu.on_abrir(abrir_programa);
    menu.on_mover_anclada(mover_anclada);
    menu.on_puede_admin(|i| direccion(i).is_some_and(|id| sistema::puede_admin(&id)));
    menu.on_abrir_admin(|i| {
        let Some(id) = direccion(i) else { return };
        cerrar_emergente();
        thread::spawn(move || {
            sistema::iniciar_com();
            sistema::abrir_como_admin(&format!(r"shell:AppsFolder\{id}"));
        });
    });
    menu.on_opciones(|| {
        if let Some(m) = monitor_del_mouse() {
            alternar(Emergente::Opciones, m);
        }
    });
    let ajustes = Ajustes::new()?;
    ajustes.on_cerrar(cerrar_emergente);
    ajustes.on_silenciar(|| {
        _ = sistema::alternar_silencio();
        mostrar_volumen();
    });
    ajustes.on_fijar_volumen(|v| {
        _ = sistema::fijar_volumen(v);
        mostrar_volumen();
    });
    ajustes.on_fijar_sonido(|i, v| {
        if let Some(Some(exe)) = con_ui(|u| u.sonidos.get(i as usize).cloned()) {
            sistema::fijar_sonido(&exe, v);
            leer_sonidos();
        }
    });
    ajustes.on_medir(ajustar_alto);
    ajustes.on_usar(|i| {
        if let Some(Some(id)) = con_ui(|u| u.puestos.get(i as usize).cloned()) {
            usar_acceso(&id);
        }
    });
    ajustes.on_configurar(|i| {
        if let Some(Some(id)) = con_ui(|u| u.puestos.get(i as usize).cloned()) {
            abrir_y_cerrar(pagina(&id));
        }
    });
    ajustes.on_quitar(|i| {
        cambiar_accesos(|v| {
            if (i as usize) < v.len() {
                v.remove(i as usize);
            }
        })
    });
    ajustes.on_agregar(|i| {
        cambiar_accesos(|v| {
            let id = sin_poner(v).get(i as usize).map(|a| a.0.to_string());
            v.extend(id);
        })
    });
    ajustes.on_mover(|i, j| {
        cambiar_accesos(|v| {
            if let (Some(de), Some(a)) = (v.get(i as usize).cloned(), v.get(j as usize).cloned()) {
                mover(v, &de, &a);
            }
        })
    });
    ajustes.on_ver_sonido(|i| {
        if let Some(Some(exe)) = con_ui(|u| u.sonidos.get(i as usize).cloned()) {
            mostrar_app(&exe, "");
        }
    });
    ajustes.on_elegir_salida(|i| {
        if let Some(Some(id)) = con_ui(|u| u.salidas.get(i as usize).cloned()) {
            _ = sistema::elegir_salida(&id);
            con_ui(|u| u.ajustes.set_eligiendo_salida(false));
            leer_salidas();
            leer_sonidos();
            mostrar_volumen();
            ajustar_alto();
        }
    });
    let contexto = Contexto::new()?;
    contexto.on_elegir(ejecutar_orden);
    contexto.on_cerrar(cerrar_emergente);
    let calendario = Calendario::new()?;
    calendario.on_cerrar(cerrar_emergente);
    calendario.on_pasar(|d| {
        if let Some((a, m)) = con_ui(|u| u.mes) {
            let n = a * 12 + m - 1 + d;
            mostrar_mes(n.div_euclid(12), n.rem_euclid(12) + 1);
        }
    });
    calendario.on_hoy(|| {
        let (a, m, _) = sistema::hoy();
        mostrar_mes(a, m);
    });
    let opciones = Opciones::new()?;
    opciones.on_cerrar(cerrar_emergente);
    opciones.on_salir(|| _ = slint::quit_event_loop());
    opciones.on_cambiar(|c, v| cambiar_opcion(&c, v));
    opciones.set_version(env!("CARGO_PKG_VERSION").into());
    opciones.on_descargas(|| abrir_y_cerrar(concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/latest")));
    opciones.on_elegir_dibujo(elegir_dibujo);
    opciones.on_agregar_imagen(agregar_imagen);
    opciones.on_borrar_imagen(borrar_imagen);
    opciones.on_recuperar_imagen(recuperar_imagen);
    opciones.on_cambio_vista(ver_iconos);
    opciones.on_recortar(recortar);
    let en_panel = Bandeja::new()?;
    en_panel.on_cerrar(cerrar_emergente);
    // Queda un momento abierta por si llega el segundo clic.
    en_panel.on_clic(|i| clic_bandeja(i, |r| bandeja::clic(r, false), bandeja::espera_doble()));
    en_panel.on_clic_derecho(|i| clic_bandeja(i, |r| bandeja::clic(r, true), Duration::from_millis(150)));
    en_panel.on_doble_clic(|i| clic_bandeja(i, bandeja::doble_clic, Duration::from_millis(150)));
    en_panel.on_elegir(alternar_fijo);
    en_panel.on_cambio_eleccion(|| {
        leer_bandeja();
        ajustar_alto();
    });
    en_panel.on_ver_original(|| {
        cerrar_emergente();
        con_ui(|u| u.original_hasta = Some(Instant::now() + Duration::from_secs(8)));
        revisar();
    });
    let musica = Musica::new()?;
    musica.on_cerrar(cerrar_emergente);
    musica.on_anterior(|| orden_musica(sistema::musica_anterior));
    musica.on_pausa(|| orden_musica(sistema::musica_pausa));
    musica.on_siguiente(|| orden_musica(sistema::musica_siguiente));
    musica.on_ir(|s| orden_musica(move || sistema::musica_ir(s as f64)));
    let selector = Selector::new()?;
    selector.on_elegir(|i| {
        con_ui(|u| {
            if let Some((_, e)) = &mut u.eligiendo {
                *e = i as usize;
            }
        });
        cerrar_selector(true);
    });
    let vista = Selector::new()?;
    vista.set_con_cerrar(true);
    let elegida = |i: i32| con_ui(|u| u.previa.as_ref().and_then(|(v, _)| v.get(i as usize).copied())).flatten();
    vista.on_elegir(move |i| {
        if let Some(v) = elegida(i) {
            cerrar_vista();
            sistema::activar(v);
        }
    });
    vista.on_cerrar(move |i| {
        if let Some(v) = elegida(i) {
            cerrar_vista();
            sistema::cerrar_ventana(v);
        }
    });
    let previo = sistema::en_primer_plano();
    UI.set(Some(Ui {
        barras: Vec::new(),
        menu,
        ajustes,
        contexto,
        calendario,
        opciones,
        bandeja: en_panel,
        musica,
        inicio_cerrado: None,
        recorte_vez: 0,
        propias: Vec::new(),
        miniaturas_propias: HashMap::new(),
        suena: Default::default(),
        en_bandeja: Vec::new(),
        en_barra: Vec::new(),
        fijos: config::leer("bandeja.txt").unwrap_or_default(),
        puestos: accesos_guardados(config::leer("accesos.txt")),
        salidas: Vec::new(),
        inicio: Vec::new(),
        inicio_vez: 0,
        indicador: Indicador::new()?,
        abierto: None,
        selector,
        eligiendo: None,
        vista,
        previa: None,
        encima: None,
        miniaturas: Vec::new(),
        ordenes: Vec::new(),
        app_contexto: App::default(),
        mes: (2000, 1),
        sonidos: Vec::new(),
        indicador_vez: 0,
        apps: Vec::new(),
        programas: Vec::new(),
        visibles: Vec::new(),
        ancladas: Vec::new(),
        original_hasta: None,
    }));
    revisar();
    aplicar_opciones();
    // Al crearse, la barra toma el foco: se devuelve a la ventana que se estaba usando.
    Timer::single_shot(Duration::from_millis(300), move || {
        let propia = con_ui(|u| u.barras.iter().any(|(_, b)| ventana_id(b.window()) == Some(sistema::en_primer_plano())));
        if propia == Some(true) {
            sistema::activar(previo);
        }
    });
    let reloj = Timer::default();
    reloj.start(TimerMode::Repeated, Duration::from_millis(250), revisar);
    thread::spawn(vigilar_apps);
    thread::spawn(vigilar_musica);
    thread::spawn(cargar_programas);
    thread::spawn(|| sistema::escuchar(al_gesto));
    thread::spawn(|| bandeja::escuchar(cambio_bandeja));
    thread::spawn(|| {
        // Primero el tiempo de responder para las que si repiten su icono.
        thread::sleep(Duration::from_secs(3));
        buscar_en_bandeja();
    });
    cargar_inicio();
    if sistema::inicia_con_windows() {
        // Si el programa se mudo de carpeta, se corrige la ruta guardada.
        _ = sistema::iniciar_con_windows(true);
    }
    // Las ventanas ya estan creadas: el pedido de winit ya se hizo.
    sistema::soltar_entrada_cruda();
    slint::run_event_loop_until_quit()?;
    sistema::soltar_reservas();
    sistema::mostrar_original(true);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn busca_sin_acentos_y_prioriza_el_comienzo() {
        let n = ["Mi Música", "Configuración", "Música"];
        assert_eq!(filtrar(n.into_iter(), "musi"), [2, 0]);
        assert_eq!(filtrar(n.into_iter(), "CION"), [1]);
        assert_eq!(filtrar(n.into_iter(), ""), [0, 1, 2]);
        let n = ["VALORANT", "Visual Studio Installer", "Paint"];
        assert_eq!(filtrar(n.into_iter(), "valornt"), [0]);
        assert_eq!(filtrar(n.into_iter(), "vsi"), [1]);
        assert!(filtrar(n.into_iter(), "zzz").is_empty());
    }

    #[test]
    fn accesos_soportan_archivos_raros() {
        let l = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(accesos_guardados(None).len(), 6);
        assert_eq!(accesos_guardados(Some(l(&["red", "red", "inventado", "config"]))), ["red", "config"]);
        assert_eq!(accesos_guardados(Some(ACCESOS.iter().map(|a| a.0.into()).collect())).len(), MAXIMO_ACCESOS);
        assert_eq!(sin_poner(&l(&["red"])).len(), ACCESOS.len() - 1);
    }

    #[test]
    fn calendario_correcto() {
        // 1/12/2026 fue martes, 1/2/2024 jueves, 1/1/2027 viernes.
        assert_eq!((primer_dia(2026, 12), primer_dia(2024, 2), primer_dia(2027, 1)), (1, 3, 4));
        assert_eq!((dias_del_mes(2024, 2), dias_del_mes(2100, 2)), (29, 28));
        let c = cuadricula(2027, 1);
        assert_eq!((c[0], c[4], c[34], c[35], c.len()), ((28, false), (1, true), (31, true), (1, false), 42));
    }

    #[test]
    fn respeta_el_orden_guardado() {
        let a = |e: &str| App { exe: e.into(), ..Default::default() };
        let mut v = [a("uno"), a("DOS"), a("tres")];
        ordenar(&mut v, &["tres".into(), "dos".into()]);
        assert_eq!(v.map(|a| a.exe), ["tres", "DOS", "uno"]);
    }

    #[test]
    fn agrupa_ventanas_con_su_anclada() {
        let v = |id, aumid: &str, exe: &str| Ventana { id, titulo: format!("v{id}"), aumid: aumid.into(), exe: exe.into() };
        let zen = Anclada { nombre: "Zen".into(), exe: r"C:\zen.exe".into(), ..Default::default() };
        let apps = agrupar(&[zen], vec![v(3, "", r"c:\ZEN.exe"), v(2, "x", "a.exe"), v(1, "", r"C:\zen.exe")], 3, &HashSet::from([2]));
        assert_eq!(apps.len(), 2);
        assert_eq!((apps[0].ventanas.as_slice(), apps[0].activa, apps[0].titulo.as_str()), ([1, 3].as_slice(), true, "v3"));
        let juego = Anclada { nombre: "Juego".into(), exe: "lanzador.exe".into(), ..Default::default() };
        let ventana = Ventana { id: 1, titulo: "Juego  ".into(), exe: "juego.exe".into(), ..Default::default() };
        assert_eq!(agrupar(&[juego], vec![ventana], 0, &HashSet::new()).len(), 1);
        assert!(!apps[1].activa && apps[1].aviso && !apps[0].aviso);
    }

    #[test]
    fn reconoce_apps_con_carpeta_por_version() {
        let d = r"C:\U\Discord\Discord.exe";
        assert!(mismo_exe(d, r"c:\u\discord\app-1.0.9274\discord.exe") && mismo_exe(d, d));
        assert!(!mismo_exe(d, r"C:\U\Discord\app-1\otro.exe") && !mismo_exe(d, r"C:\U\DiscordPTB\app-1\Discord.exe") && !mismo_exe("", ""));
        let v = |aumid: &str, exe: &str| Ventana { id: 1, titulo: "x".into(), aumid: aumid.into(), exe: exe.into() };
        assert!(es_de(&v("F0", r"C:\zen.exe"), "F0") && es_de(&v("", r"C:\S\Spotify.exe"), "Spotify.exe") && !es_de(&v("", ""), "Spotify.exe"));
    }

    #[test]
    fn dibujos_sanos() {
        for i in 0..dibujos::TODOS.len() {
            for escala in [1.0, 1.5] {
                let c = dibujos::cuadros(i, escala);
                assert!(c.iter().all(|(x, _)| x.as_slice().iter().any(|p| p.a == 255)));
                assert_eq!(c.len(), if i > 0 { 24 } else if escala > 1.0 { 48 } else { 1 });
            }
        }
        assert_eq!((dibujos::cual("oni"), dibujos::cual("nada")), (Some(4), None));
    }

    #[test]
    fn arrastrar_ordena() {
        let mut v = ["a", "b", "c", "d"].map(String::from).to_vec();
        mover(&mut v, "a", "c");
        assert_eq!(v, ["b", "c", "a", "d"]);
        mover(&mut v, "d", "b");
        assert_eq!(v, ["d", "b", "c", "a"]);
        mover(&mut v, "x", "b");
        assert_eq!(v, ["d", "b", "c", "a"]);
        assert_eq!((minutos(187.9), minutos(5.0)), ("3:07".into(), "0:05".into()));
    }

    #[test]
    fn actualizar_conserva_las_filas() {
        let m = actualizar(ModelRc::default(), vec![1, 2, 3]);
        let mismo = actualizar(m.clone(), vec![1, 9]);
        assert!(m == mismo && m.iter().eq([1, 9]));
        assert!(actualizar(mismo, vec![1, 9, 4]) == m && m.iter().eq([1, 9, 4]));
    }

    #[test]
    fn reloj_a_gusto() {
        let h = |r, s, d| sistema::hora_y_fecha(r, s, d);
        assert_eq!((h(24, true, false).0.len(), h(24, false, false).0.len()), (8, 5));
        assert!(h(12, false, false).0.len() > 5 && h(0, false, false).0.len() < h(0, true, false).0.len());
        assert!(h(24, true, true).1.ends_with(&h(24, true, false).1) && h(24, true, true).1.len() > h(24, true, false).1.len());
    }

    #[test]
    fn alt_tab_da_la_vuelta() {
        assert_eq!(rotar(0, 1, 3), 1);
        assert_eq!(rotar(2, 1, 3), 0);
        assert_eq!(rotar(0, -1, 3), 2);
        assert_eq!(rotar(0, 1, 1), 0);
    }

    #[test]
    fn clic_abre_minimiza_o_rota() {
        assert_eq!(al_hacer_clic(&[], 0), Accion::Abrir);
        assert_eq!(al_hacer_clic(&[5], 5), Accion::Minimizar(5));
        assert_eq!(al_hacer_clic(&[5], 9), Accion::Activar(5));
        assert_eq!(al_hacer_clic(&[5, 6], 6), Accion::Activar(5));
    }

    /// Clics y teclas de verdad sobre las ventanas, sin abrirlas ni tocar el equipo.
    #[test]
    fn la_interfaz_responde() {
        use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
        use slint::platform::{Key, PointerEventButton, WindowEvent};
        struct P;
        impl slint::platform::Platform for P {
            fn create_window_adapter(&self) -> Result<Rc<dyn slint::platform::WindowAdapter>, slint::PlatformError> {
                Ok(MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer))
            }
        }
        slint::platform::set_platform(Box::new(P)).unwrap();
        let abrir = |w: &slint::Window, ancho: u32, alto: f32| {
            w.set_size(slint::PhysicalSize::new(ancho, alto as u32));
            w.show().unwrap();
        };
        let mouse = |w: &slint::Window, x: f32, y: f32| {
            w.dispatch_event(WindowEvent::PointerMoved { position: slint::LogicalPosition::new(x, y) });
            slint::platform::update_timers_and_animations();
        };
        let clic = |w: &slint::Window, x: f32, y: f32| {
            mouse(w, x, y);
            let (position, button) = (slint::LogicalPosition::new(x, y), PointerEventButton::Left);
            w.dispatch_event(WindowEvent::PointerPressed { position, button });
            w.dispatch_event(WindowEvent::PointerReleased { position, button });
            slint::platform::update_timers_and_animations();
        };
        let tecla = |w: &slint::Window, k: Key| {
            w.dispatch_event(WindowEvent::KeyPressed { text: k.into() });
            w.dispatch_event(WindowEvent::KeyReleased { text: k.into() });
        };
        let hechos = Rc::new(RefCell::new(Vec::<String>::new()));
        let anotar = |que: &'static str| {
            let h = hechos.clone();
            move |i: i32| h.borrow_mut().push(format!("{que} {i}"))
        };
        let pasaron = || hechos.take();

        // Inicio: en Todas la chinche ancla sin abrir.
        let m = Menu::new().unwrap();
        let fila = |anclada| AppMenu { nombre: "App".into(), anclada, ..Default::default() };
        m.set_apps(modelo(vec![fila(true), fila(false), fila(false)]));
        m.on_abrir(anotar("abrir"));
        m.on_anclar(anotar("anclar"));
        m.set_todas(true);
        abrir(m.window(), 480, m.get_alto());
        mouse(m.window(), 185.0, 180.0);
        clic(m.window(), 222.0, 134.0);
        assert_eq!(pasaron(), ["anclar 1"]);
        clic(m.window(), 185.0, 180.0);
        assert_eq!(pasaron(), ["abrir 1"]);
        // Ancladas: sin chinche. Editando, el clic no abre y "−" quita.
        m.set_todas(false);
        let alto = m.get_alto();
        clic(m.window(), 222.0, 134.0);
        assert_eq!(pasaron(), ["abrir 1"]);
        clic(m.window(), 288.0, 87.0);
        assert!(m.get_editando() && m.get_alto() == alto);
        clic(m.window(), 185.0, 180.0);
        assert!(pasaron().is_empty());
        clic(m.window(), 222.0, 134.0);
        assert_eq!(pasaron(), ["anclar 1"]);
        // La casilla "Agregar" lleva a todas las apps.
        clic(m.window(), 405.0, 170.0);
        assert!(m.get_todas() && !m.get_editando());

        // Ajustes: el mosaico usa, y editando quita.
        let a = Ajustes::new().unwrap();
        a.set_puestos(modelo(vec![Acceso { activo: true, ..Default::default() }]));
        a.on_usar(anotar("usar"));
        a.on_quitar(anotar("quitar"));
        abrir(a.window(), 360, a.get_alto());
        clic(a.window(), 70.0, 100.0);
        a.set_editando(true);
        clic(a.window(), 70.0, 120.0);
        assert_eq!(pasaron(), ["usar 0", "quitar 0"]);

        // Opciones: pestañas con el mouse y el teclado, y lo que depende de la musica no responde.
        let o = Opciones::new().unwrap();
        let h = hechos.clone();
        o.on_cambiar(move |c, v| h.borrow_mut().push(format!("{c}={v}")));
        abrir(o.window(), 360, o.get_alto());
        o.invoke_preparar();
        let alto = o.get_alto();
        clic(o.window(), 20.0 + 64.0 * 2.0 + 32.0, 117.0);
        assert!(o.get_seccion() == 2 && o.get_alto() == alto);
        clic(o.window(), 100.0, 208.0);
        assert!(pasaron().is_empty());
        o.set_musica(true);
        clic(o.window(), 100.0, 208.0);
        assert_eq!(pasaron(), ["girar=1"]);
        tecla(o.window(), Key::RightArrow);
        assert_eq!(o.get_seccion(), 3);
        tecla(o.window(), Key::LeftArrow);
        o.window().dispatch_event(WindowEvent::KeyPressed { text: Key::Control.into() });
        tecla(o.window(), Key::Tab);
        o.window().dispatch_event(WindowEvent::KeyReleased { text: Key::Control.into() });
        assert_eq!(o.get_seccion(), 3);
    }

    /// Revision visual sin abrir ventanas: `cargo test capturas -- --ignored`, guarda PPM en CAPTURAS.
    /// Con DEMO=1 salen al doble de tamaño y solo con apps de Windows: son las del README, sin datos de nadie.
    #[test]
    #[ignore]
    fn capturas() {
        use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
        thread_local!(static ULTIMA: RefCell<Option<Rc<MinimalSoftwareWindow>>> = const { RefCell::new(None) });
        struct P;
        impl slint::platform::Platform for P {
            fn create_window_adapter(&self) -> Result<Rc<dyn slint::platform::WindowAdapter>, slint::PlatformError> {
                let w = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
                ULTIMA.set(Some(w.clone()));
                Ok(w)
            }
        }
        slint::platform::set_platform(Box::new(P)).unwrap();
        let dir = std::path::PathBuf::from(std::env::var("CAPTURAS").unwrap());
        let demo = std::env::var_os("DEMO").is_some();
        let doble = if demo { 2 } else { 1 };
        let foto = |v: &slint::Window, nombre: &str, ancho: u32, alto: u32| {
            let (ancho, alto) = (ancho * doble, alto * doble);
            v.dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged { scale_factor: doble as f32 });
            v.set_size(slint::PhysicalSize::new(ancho, alto));
            v.show().unwrap();
            let w = ULTIMA.with_borrow(|u| u.clone().unwrap());
            let mut b = vec![slint::Rgb8Pixel::default(); (ancho * alto) as usize];
            w.request_redraw();
            w.draw_if_needed(|r| _ = r.render(&mut b, ancho as usize));
            let mut f = format!("P6 {ancho} {alto} 255\n").into_bytes();
            f.extend(b.iter().flat_map(|p| [p.r, p.g, p.b]));
            std::fs::write(dir.join(format!("{nombre}.ppm")), f).unwrap();
        };
        sistema::iniciar_com();
        let mut apps = agrupar(&sistema::ancladas(), sistema::ventanas(), 0, &HashSet::new());
        for a in &mut apps {
            a.icono = a.iconos.iter().find_map(|r| sistema::icono(r, en_pixeles(ICONO_BARRA)));
            println!("{} | {} | {} | {} ventanas | icono {}", a.titulo, a.aumid, a.exe, a.ventanas.len(), a.icono.is_some());
        }
        const DE_WINDOWS: [&str; 13] = [
            "Microsoft.Windows.Explorer", "windows.immersivecontrolpanel_", "Microsoft.WindowsNotepad_", "Microsoft.WindowsCalculator_",
            "Microsoft.Paint_", "Microsoft.ScreenSketch_", "Microsoft.WindowsTerminal_", "MSEdge", "Microsoft.Windows.Photos_",
            "Microsoft.WindowsCamera_", "Microsoft.WindowsAlarms_", "Microsoft.WindowsSoundRecorder_", "Microsoft.ZuneMusic_",
        ];
        let programas: Vec<_> = sistema::programas()
            .unwrap()
            .into_iter()
            .filter(|(_, id)| !demo || DE_WINDOWS.iter().any(|w| id.starts_with(w)))
            .map(|(nombre, id)| Programa { icono: sistema::icono(&format!(r"shell:AppsFolder\{id}"), en_pixeles(ICONO_MENU) * doble as i32), nombre, id })
            .collect();
        if demo {
            apps.truncate(5);
            for (a, p) in apps.iter_mut().zip(DE_WINDOWS.iter().filter_map(|w| programas.iter().find(|p| p.id.starts_with(w)))) {
                (a.titulo, a.icono) = (p.nombre.clone(), p.icono.clone());
            }
        }
        let sin: Vec<_> = programas.iter().filter(|p| p.icono.is_none()).map(|p| &p.nombre).collect();
        println!("{} programas, sin icono: {sin:?}", programas.len());
        println!("red {:?} bateria {} musica {:?} volumen {:?}", sistema::red().0, sistema::bateria(), sistema::musica(), sistema::volumen());
        let inicial = ancladas_iniciales(&programas, &sistema::ancladas());
        let (hora, fecha) = if demo { ("18:30".into(), "25/12/2026".into()) } else { sistema::hora_y_fecha(0, true, false) };
        // Los dos de siempre, y con el acento negro y con uno azul que tiñe.
        for (n, oscuro, windows, tenir) in [("oscuro", true, None, false), ("claro", false, None, false), ("negro", true, Some([0; 3]), false), ("azul", false, Some([0, 120, 215]), true)] {
            let paleta = colores::paleta(oscuro, windows, true, tenir);
            let b = Barra::new().unwrap();
            poner_tema(b.global::<Tema>(), oscuro, paleta);
            let filas: Vec<_> = apps
                .iter()
                .enumerate()
                .map(|(i, a)| AppBarra { icono: pintar(&a.icono), titulo: a.titulo.as_str().into(), abierta: i > 0, activa: i == 1, aviso: i == 2 })
                .collect();
            b.set_apps(modelo(filas));
            (b.set_cpu(100), b.set_ram(47), b.set_volumen(100), b.set_sonando(true));
            (b.set_gpu(100), b.set_baja("12.5 MB/s".into()), b.set_sube("999 KB/s".into()));
            if demo {
                (b.set_cpu(12), b.set_gpu(8), b.set_volumen(62));
            } else {
                (b.set_microfono("Discord".into()), b.set_ubicacion("Mapas".into()));
            }
            b.set_cancion(if demo { "Nombre de la canción · Artista" } else { "Una canción con un nombre bastante largo · Artista" }.into());
            b.set_red_icono(sistema::red().0.into());
            (b.set_hora(hora.as_str().into()), b.set_fecha(fecha.as_str().into()));
            b.set_es_sello(true);
            b.set_imagen_inicio(pintar(&Some(dibujos::cuadros(0, 1.0).remove(0).0)));
            let tapa = image::RgbaImage::from_fn(96, 96, |x, y| image::Rgba(if (x / 24 + y / 24) % 2 == 0 { [230, 57, 70, 255] } else { [243, 237, 226, 255] }));
            let tapa = Icono::clone_from_slice(tapa.as_raw(), 96, 96);
            b.set_avance(0.4);
            if !demo {
                b.set_fijos(modelo(apps.iter().take(2).map(|x| AppMenu { icono: pintar(&x.icono), nombre: "App".into(), abierta: true, anclada: false }).collect()));
            }
            for (alto, lado) in [(48, 30), (40, 26), (32, 22)] {
                ALTO.store(alto, Relaxed);
                b.set_disco(pintar(&Some(imagen::disco(&tapa, lado * doble, CUADROS_DISCO))));
                b.set_sonando(alto != 40);
                foto(b.window(), &if alto == 32 { format!("barra-{n}") } else { format!("barra-{alto}-{n}") }, 1366, alto as u32);
            }
            if n == "oscuro" && !demo {
                let correr = |ms: u64| {
                    let t = Instant::now();
                    while t.elapsed() < Duration::from_millis(ms) {
                        slint::platform::update_timers_and_animations();
                        thread::sleep(Duration::from_millis(5));
                    }
                };
                let trozo = |nombre: &str, x: usize, ancho: usize| {
                    foto(b.window(), nombre, 1366, 32);
                    let d = std::fs::read(dir.join(format!("{nombre}.ppm"))).unwrap();
                    let d = &d[d.len() - 1366 * 32 * 3..];
                    (0..32).flat_map(|y| d[(y * 1366 + x) * 3..][..ancho * 3].to_vec()).collect::<Vec<u8>>()
                };
                // El sello baja al entrar el mouse y vuelve a su lugar.
                b.window().dispatch_event(slint::platform::WindowEvent::PointerMoved { position: slint::LogicalPosition::new(24.0, 16.0) });
                let quieto = trozo("sello-0", 0, 48);
                correr(100);
                let bajo = trozo("sello-1", 0, 48);
                correr(200);
                assert!(quieto != bajo && quieto == trozo("sello-2", 0, 48));
                b.window().dispatch_event(slint::platform::WindowEvent::PointerExited);
                // El nombre largo espera, corre mientras suena y al pausar vuelve al comienzo.
                b.set_sonando(true);
                correr(100);
                let inicio = trozo("nombre-0", 400, 150);
                correr(4500);
                let corrido = trozo("nombre-1", 400, 150);
                b.set_deslizar(false);
                correr(50);
                assert!(trozo("nombre-3", 420, 130) == trozo("nombre-4", 420, 130));
                b.set_girar(false);
                correr(50);
                let quieta = trozo("tapa-0", 350, 50);
                let nombre = trozo("nombre-5", 400, 150);
                correr(3500);
                assert!(quieta == trozo("tapa-1", 350, 50) && nombre == trozo("nombre-6", 400, 150));
                (b.set_deslizar(true), b.set_girar(true));
                b.set_sonando(false);
                correr(50);
                assert!(inicio != corrido && corrido != trozo("nombre-2", 400, 150));
                // El mouse sigue sobre la app aunque cambien los titulos: si no, la vista previa se corta.
                let avisos = Rc::new(RefCell::new(Vec::new()));
                let a = avisos.clone();
                b.on_sobre(move |i, si| a.borrow_mut().push((i, si)));
                let mouse = |x: f32| {
                    b.window().dispatch_event(slint::platform::WindowEvent::PointerMoved { position: slint::LogicalPosition::new(x, 16.0) });
                    correr(10);
                };
                let x = (300..1300).step_by(10).map(|x| x as f32).find(|x| {
                    mouse(*x);
                    !avisos.borrow().is_empty()
                });
                let x = x.unwrap() + 15.0;
                mouse(x);
                let cambiar = |t: &str| {
                    let mut filas: Vec<_> = b.get_apps().iter().collect();
                    filas[0].titulo = t.into();
                    b.set_apps(actualizar(b.get_apps(), filas));
                    correr(10);
                };
                cambiar("otro título");
                mouse(x + 2.0);
                assert_eq!(*avisos.borrow(), [(0, true)]);
                mouse(5.0);
                assert_eq!(*avisos.borrow(), [(0, true), (0, false)]);
                // Rueda y clic sobre la tapa.
                let hechos = Rc::new(RefCell::new(Vec::new()));
                let (h1, h2) = (hechos.clone(), hechos.clone());
                b.on_pausa(move || h1.borrow_mut().push("pausa".to_string()));
                b.on_volumen_musica(move |d| h2.borrow_mut().push(format!("volumen {d}")));
                let position = slint::LogicalPosition::new(375.0, 16.0);
                let button = slint::platform::PointerEventButton::Left;
                mouse(375.0);
                b.window().dispatch_event(slint::platform::WindowEvent::PointerScrolled { position, delta_x: 0.0, delta_y: 60.0 });
                b.window().dispatch_event(slint::platform::WindowEvent::PointerPressed { position, button });
                b.window().dispatch_event(slint::platform::WindowEvent::PointerReleased { position, button });
                assert_eq!(*hechos.borrow(), ["volumen 1", "pausa"]);
                // Despues de la rueda y el clic, volver a una app sigue avisando.
                mouse(x);
                assert_eq!(avisos.borrow().last(), Some(&(0, true)));
                b.window().dispatch_event(slint::platform::WindowEvent::PointerExited);
                correr(10);
                assert_eq!(avisos.borrow().last(), Some(&(0, false)));
            }
            for (vista, lista) in [
                ("ancladas", if demo { DE_WINDOWS.iter().filter_map(|w| programas.iter().find(|p| p.id.starts_with(w))).collect() } else { inicial.iter().filter_map(|a| programas.iter().find(|p| p.id == *a)).chain(programas.iter().take(4)).collect::<Vec<_>>() }),
                ("todas", programas.iter().collect()),
                ("vacio", Vec::new()),
            ] {
                let m = Menu::new().unwrap();
                poner_tema(m.global::<Tema>(), oscuro, paleta);
                m.set_todas(vista == "todas");
                if vista == "vacio" {
                    m.set_busqueda("zzz".into());
                }
                let filas: Vec<_> = lista.iter().enumerate().map(|(i, p)| AppMenu { icono: pintar(&p.icono), nombre: p.nombre.as_str().into(), abierta: p.nombre == "Zen" || demo && p.id.contains("Explorer"), anclada: vista == "ancladas" || i == 2 }).collect();
                m.set_apps(modelo(filas));
                foto(m.window(), &format!("menu-{vista}-{n}"), 480, m.get_alto() as u32);
                if vista == "ancladas" {
                    // El clic derecho del lado derecho de un icono no tiene que arrastrarlo.
                    let position = slint::LogicalPosition::new(20.0 + 110.0 + 95.0, 150.0);
                    let button = slint::platform::PointerEventButton::Right;
                    m.window().dispatch_event(slint::platform::WindowEvent::PointerMoved { position });
                    m.window().dispatch_event(slint::platform::WindowEvent::PointerPressed { position, button });
                    m.window().dispatch_event(slint::platform::WindowEvent::PointerMoved { position: slint::LogicalPosition::new(226.0, 151.0) });
                    m.window().dispatch_event(slint::platform::WindowEvent::PointerReleased { position, button });
                    assert_eq!((m.get_menu_de(), m.get_llevada()), (1, -1));
                    m.window().dispatch_event(slint::platform::WindowEvent::PointerExited);
                    m.set_admin(true);
                    m.set_menu_de(2);
                    foto(m.window(), &format!("menu-clic-{n}"), 480, m.get_alto() as u32);
                    m.set_menu_de(-1);
                    // El boton Editar, como lo toca el usuario: la ventana no cambia de alto.
                    let (antes, position, button) = (m.get_alto(), slint::LogicalPosition::new(288.0, 87.0), slint::platform::PointerEventButton::Left);
                    m.window().dispatch_event(slint::platform::WindowEvent::PointerPressed { position, button });
                    m.window().dispatch_event(slint::platform::WindowEvent::PointerReleased { position, button });
                    assert!(m.get_editando() && m.get_alto() == antes);
                    foto(m.window(), &format!("menu-editar-{n}"), 480, m.get_alto() as u32);
                }
            }
            let s = Selector::new().unwrap();
            poner_tema(s.global::<Tema>(), oscuro, paleta);
            s.set_elegida(1);
            s.set_con_cerrar(true);
            let filas: Vec<_> = programas.iter().take(7).map(|p| AppMenu { icono: pintar(&p.icono), nombre: p.nombre.as_str().into(), ..Default::default() }).collect();
            s.set_ventanas(modelo(filas));
            foto(s.window(), &format!("selector-{n}"), 1024, 336);
            let a = Ajustes::new().unwrap();
            poner_tema(a.global::<Tema>(), oscuro, paleta);
            a.set_volumen(62);
            let fila = |a: Boton, activo| Acceso { id: a.0.into(), glifo: a.1.into(), nombre: a.2.into(), activo };
            a.set_puestos(modelo(ACCESOS.iter().take(9).map(|x| fila(*x, matches!(x.0, "oscuro" | "microfono"))).collect()));
            a.set_guardados(modelo(ACCESOS.iter().skip(8).map(|x| fila(*x, false)).collect()));
            a.set_salida("Auriculares (Realtek High Definition Audio)".into());
            a.set_salidas(modelo(["Auriculares (Realtek High Definition Audio)", "Monitor"].iter().enumerate().map(|(i, n)| Salida { nombre: (*n).into(), activa: i == 0 }).collect()));
            let filas = apps.iter().take(3).map(|x| Sonido { icono: pintar(&x.icono), nombre: x.titulo.as_str().into(), volumen: 40 }).collect();
            a.set_sonidos(modelo(filas));
            foto(a.window(), &format!("ajustes-{n}"), 360, a.get_alto() as u32);
            let muchas = apps.iter().cycle().take(6).map(|x| Sonido { icono: pintar(&x.icono), nombre: x.titulo.as_str().into(), volumen: 40 }).collect();
            let pocas = a.get_sonidos();
            a.set_sonidos(modelo(muchas));
            assert!(a.get_alto() <= 648.0);
            foto(a.window(), &format!("ajustes-muchas-{n}"), 360, a.get_alto() as u32);
            a.set_sonidos(pocas);
            a.set_silencio(true);
            a.set_eligiendo_salida(true);
            foto(a.window(), &format!("salidas-{n}"), 360, a.get_alto() as u32);
            a.set_puestos(modelo(ACCESOS.iter().take(8).map(|x| fila(*x, false)).collect()));
            a.set_editando(true);
            assert!(a.get_alto() <= 648.0);
            foto(a.window(), &format!("editar-{n}"), 360, a.get_alto() as u32);
            let t = Bandeja::new().unwrap();
            poner_tema(t.global::<Tema>(), oscuro, paleta);
            t.set_iconos(modelo(apps.iter().chain(&apps).take(7).map(|x| AppMenu { icono: pintar(&x.icono), nombre: x.titulo.as_str().into(), ..Default::default() }).collect()));
            foto(t.window(), &format!("bandeja-{n}"), 244, t.get_alto() as u32);
            t.set_eligiendo(true);
            t.set_iconos(modelo(apps.iter().take(7).enumerate().map(|(i, x)| AppMenu { icono: pintar(&x.icono), nombre: x.titulo.as_str().into(), abierta: i < 2, anclada: false }).collect()));
            foto(t.window(), &format!("bandeja-elegir-{n}"), 244, t.get_alto() as u32);
            let c = Contexto::new().unwrap();
            poner_tema(c.global::<Tema>(), oscuro, paleta);
            c.set_acciones(modelo(["Abrir otra ventana", "Quitar de la barra", "Finalizar tarea", "Cerrar todas las ventanas"].map(Into::into).to_vec()));
            foto(c.window(), &format!("contexto-{n}"), 220, c.get_alto() as u32);
            let c = Calendario::new().unwrap();
            poner_tema(c.global::<Tema>(), oscuro, paleta);
            c.set_mes("diciembre de 2026".into());
            c.set_dias(modelo(cuadricula(2026, 12).into_iter().map(|(numero, del_mes)| Dia { numero, del_mes, hoy: del_mes && numero == 25 }).collect()));
            foto(c.window(), &format!("calendario-{n}"), 320, c.get_alto() as u32);
            let o = Opciones::new().unwrap();
            poner_tema(o.global::<Tema>(), oscuro, paleta);
            (o.set_acento(windows.is_some()), o.set_tenir(tenir), o.set_hay_acento(true));
            let [r, g, bl] = colores::paleta(oscuro, windows.or(Some([0; 3])), true, tenir).rojo;
            o.set_muestra(slint::Color::from_rgb_u8(r, g, bl));
            (o.set_musica(true), o.set_girar(true), o.set_centro(true), o.set_gpu(true), o.set_tamano(2), o.set_reloj(24), o.set_segundos(true));
            o.set_version(env!("CARGO_PKG_VERSION").into());
            o.set_imagen_inicio(pintar(&apps[0].icono));
            if !demo {
                o.set_aviso("La imagen pesa más de 20 MB".into());
            }
            let mut png = std::io::Cursor::new(Vec::new());
            image::RgbaImage::from_fn(600, 400, |x, y| image::Rgba([(x / 3) as u8, (y / 2) as u8, 120, 255])).write_to(&mut png, image::ImageFormat::Png).unwrap();
            let r = Recorte { forma: 2, x: 300, y: 500, zoom: 40 };
            o.set_dibujos(modelo(tiras_de_dibujos().into_iter().map(|(n, t, c)| dibujo(n, t, c)).collect()));
            let (sello, k) = imagen::tira(dibujos::TODOS[0].2, 64);
            o.set_sello(dibujo("", sello, k));
            o.set_tic(6);
            for (i, nombre) in ["aspecto", "barra", "musica", "reloj", "general"].into_iter().enumerate() {
                o.set_seccion(i as i32);
                foto(o.window(), &format!("opciones-{nombre}-{n}"), 360, o.get_alto() as u32);
            }
            o.set_musica(false);
            o.set_seccion(2);
            foto(o.window(), &format!("opciones-sin-musica-{n}"), 360, o.get_alto() as u32);
            o.set_seccion(0);
            o.set_iconos(true);
            foto(o.window(), &format!("iconos-{n}"), 360, o.get_alto() as u32);
            assert_eq!(o.get_fabrica() as usize, dibujos::TODOS.len());
            let propia = |forma| {
                let (t, n) = imagen::a_tira(&cuadros_inicio(png.get_ref(), Recorte { forma, ..r }, 1.0).unwrap());
                dibujo("Un nombre de archivo larguísimo que no entra en el lugar", t, n)
            };
            o.set_propias(modelo((0..20).map(|i| propia(i % 3)).collect()));
            (o.set_dibujo(15), o.set_borradas(2));
            o.set_foto(pintar(&imagen::primera(png.get_ref(), 144)));
            o.set_imagen_inicio(pintar(&Some(cuadros_inicio(png.get_ref(), r, 1.0).unwrap().remove(0).0)));
            (o.set_forma(r.forma), o.set_centro_x(r.x), o.set_centro_y(r.y), o.set_zoom(r.zoom), o.set_aviso("".into()));
            foto(o.window(), &format!("recorte-{n}"), 360, o.get_alto() as u32);
            let x = Musica::new().unwrap();
            poner_tema(x.global::<Tema>(), oscuro, paleta);
            foto(x.window(), &format!("musica-vacia-{n}"), 340, x.get_alto() as u32);
            (x.set_titulo("Una canción con un nombre bastante largo que no entra".into()), x.set_artista("Artista, Otro Artista".into()));
            (x.set_sonando(true), x.set_avance(0.4), x.set_segundos(187.0), x.set_dura("3:07".into()));
            foto(x.window(), &format!("musica-fija-{n}"), 340, x.get_alto() as u32);
            x.set_movible(true);
            if demo {
                x.set_titulo("Nombre de la canción".into());
                x.set_artista("Artista".into());
            }
            x.set_tapa(pintar(&sistema::tapa().ok().filter(|_| !demo).and_then(|d| imagen::primera(&d, 96))));
            foto(x.window(), &format!("musica-{n}"), 340, x.get_alto() as u32);
            // Se elige el minuto arrastrando y se pide una sola vez, al soltar.
            let pedidos = Rc::new(RefCell::new(Vec::new()));
            let p = pedidos.clone();
            x.on_ir(move |s| p.borrow_mut().push(s.round() as i32));
            let lugar = |x: f32| slint::LogicalPosition::new(x, 132.0);
            let button = slint::platform::PointerEventButton::Left;
            let arrastrar = || {
                x.window().dispatch_event(slint::platform::WindowEvent::PointerMoved { position: lugar(60.0) });
                x.window().dispatch_event(slint::platform::WindowEvent::PointerPressed { position: lugar(60.0), button });
                x.window().dispatch_event(slint::platform::WindowEvent::PointerMoved { position: lugar(170.0) });
                assert_eq!(pedidos.borrow().len() % 2, 0);
                foto(x.window(), &format!("musica-elige-{n}"), 340, x.get_alto() as u32);
                x.window().dispatch_event(slint::platform::WindowEvent::PointerReleased { position: lugar(170.0), button });
            };
            arrastrar();
            assert_eq!(*pedidos.borrow(), [94]);
            let tecla = slint::platform::Key::RightArrow;
            x.window().dispatch_event(slint::platform::WindowEvent::KeyPressed { text: tecla.into() });
            assert_eq!(*pedidos.borrow(), [94, 99]);
            // Hasta el final no: saltaria de cancion.
            x.window().dispatch_event(slint::platform::WindowEvent::PointerPressed { position: lugar(319.0), button });
            x.window().dispatch_event(slint::platform::WindowEvent::PointerReleased { position: lugar(319.0), button });
            assert_eq!(*pedidos.borrow(), [94, 99, 186]);
            x.set_movible(false);
            pedidos.borrow_mut().clear();
            arrastrar();
            assert!(pedidos.borrow().is_empty());
            let i = Indicador::new().unwrap();
            poner_tema(i.global::<Tema>(), oscuro, paleta);
            i.set_volumen(62);
            foto(i.window(), &format!("indicador-{n}"), 240, 52);
            i.set_musica(35);
            foto(i.window(), &format!("indicador-musica-{n}"), 240, 52);
        }
    }
}
