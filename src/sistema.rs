//! Llamadas a Windows. Lo unico que escriben es el inicio con Windows y el tema, y solo cuando se pide.
use slint::{Rgba8Pixel, SharedPixelBuffer};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::{collections::HashSet, ffi::c_void, mem::size_of, path::Path};
use windows::Networking::Connectivity::NetworkInformation;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Sesion, GlobalSystemMediaTransportControlsSessionManager as Gestor,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Estado,
};
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::*;
use windows::Win32::Graphics::{Dwm::*, Gdi::*};
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::Media::Audio::{Endpoints::IAudioEndpointVolume, *};
use windows::Win32::Storage::EnhancedStorage::{
    PKEY_AppUserModel_ID, PKEY_FileDescription, PKEY_Link_TargetParsingPath, PKEY_Software_ProductName,
};
use windows::Win32::System::{Com::*, Diagnostics::ToolHelp::*, Performance::*, Power::*, Registry::*, SystemInformation::*, Threading::*};
use windows::Storage::Streams::DataReader;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{PropertiesSystem::*, *};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::core::{BOOL, GUID, HRESULT, HSTRING, IUnknown, Interface, PCWSTR, PWSTR, Result, w};

pub type Icono = SharedPixelBuffer<Rgba8Pixel>;

pub fn iniciar_com() {
    unsafe { _ = CoInitializeEx(None, COINIT_MULTITHREADED) }
}

fn h(v: isize) -> HWND {
    HWND(v as *mut c_void)
}

// ---------- monitores y barra original ----------

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Monitor {
    pub total: RECT,
    /// Franja que ocupa la barra: el espacio que Windows reserva para la suya, o el alto elegido.
    pub barra: RECT,
}

/// `alto` sin escalar. Con 0 se usa el espacio que Windows ya reserva; nunca es menos que eso.
pub fn monitores(alto: i32) -> Vec<Monitor> {
    let mut v = todos();
    if alto > 0 {
        let suyas = reservado_por_windows();
        for (m, id, _) in &mut v {
            let (mut x, mut y) = (96, 96);
            unsafe { _ = GetDpiForMonitor(HMONITOR(*id as _), MDT_EFFECTIVE_DPI, &mut x, &mut y) };
            m.barra.top = m.total.bottom - (alto * y as i32 / 96).max(reservado_en(&suyas, m.total));
        }
    }
    v.into_iter().map(|(m, _, _)| m).collect()
}

/// Cada monitor, su identificador y el espacio que hoy les queda a las ventanas.
fn todos() -> Vec<(Monitor, isize, RECT)> {
    unsafe extern "system" fn cada(m: HMONITOR, _: HDC, _: *mut RECT, salida: LPARAM) -> BOOL {
        let salida = unsafe { &mut *(salida.0 as *mut Vec<(Monitor, isize, RECT)>) };
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if unsafe { GetMonitorInfoW(m, &mut i) }.as_bool() {
            let reservado = i.rcMonitor.bottom - i.rcWork.bottom;
            let alto = if reservado > 0 { reservado } else { 40 };
            let barra = RECT { top: i.rcMonitor.bottom - alto, ..i.rcMonitor };
            salida.push((Monitor { total: i.rcMonitor, barra }, m.0 as isize, i.rcWork));
        }
        true.into()
    }
    let mut v = Vec::new();
    unsafe { _ = EnumDisplayMonitors(None, None, Some(cada), LPARAM(&mut v as *mut _ as isize)) };
    v
}

/// Donde esta cada barra de Windows, aunque este oculta.
fn reservado_por_windows() -> Vec<RECT> {
    let lugar = |v: HWND| {
        let mut r = RECT::default();
        unsafe { GetWindowRect(v, &mut r) }.ok().map(|_| r)
    };
    originales().into_iter().filter_map(lugar).collect()
}

fn reservado_en(barras: &[RECT], m: RECT) -> i32 {
    let suya = barras.iter().find(|r| r.left >= m.left && r.right <= m.right && r.top >= m.top && r.bottom >= m.bottom);
    // La que se oculta sola deja asomar un par de pixeles y no reserva lugar.
    suya.map(|r| m.bottom - r.top).filter(|a| *a >= 8).unwrap_or(0)
}

/// Alto de la barra de Windows sin escalar: menos que eso no se puede elegir.
pub fn alto_de_windows() -> i32 {
    let suyas = reservado_por_windows();
    let mayor = todos().iter().map(|(m, _, _)| reservado_en(&suyas, m.total)).max().unwrap_or(0);
    (mayor as f32 / escala()).round() as i32
}

pub fn falta_reservar(barras: &[Monitor]) -> bool {
    todos().iter().any(|(m, _, area)| barras.iter().any(|b| b.total == m.total && b.barra.top != area.bottom))
}

/// Lo que hay que sumarle en cada monitor a lo que reserva Windows. Vacio es nada.
static PEDIDO: Mutex<Vec<Monitor>> = Mutex::new(Vec::new());
static HILO_RESERVAS: AtomicU32 = AtomicU32::new(0);

/// Pide a Windows que las ventanas maximizadas terminen donde empieza la barra.
pub fn reservar(barras: &[Monitor]) {
    *PEDIDO.lock().unwrap() = barras.to_vec();
    match HILO_RESERVAS.load(Relaxed) {
        0 => {
            let (avisar, listo) = std::sync::mpsc::channel();
            std::thread::spawn(move || atender_reservas(avisar));
            _ = listo.recv();
        }
        hilo => unsafe { _ = PostThreadMessageW(hilo, WM_APP, WPARAM(0), LPARAM(0)) },
    }
}

/// Un hilo con ventanas invisibles: Windows exige una por cada espacio reservado, y que atienda sus mensajes.
fn atender_reservas(listo: std::sync::mpsc::Sender<()>) {
    let mut puestas: Vec<HWND> = Vec::new();
    let datos = |v: HWND| APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: v, uCallbackMessage: WM_APP + 1, uEdge: ABE_BOTTOM, ..Default::default() };
    let mut aplicar = || unsafe {
        for v in puestas.drain(..) {
            SHAppBarMessage(ABM_REMOVE, &mut datos(v));
            _ = DestroyWindow(v);
        }
        let suyas = reservado_por_windows();
        let pedido = PEDIDO.lock().unwrap().clone();
        for m in pedido {
            let extra = m.barra.bottom - m.barra.top - reservado_en(&suyas, m.total);
            if extra <= 0 {
                continue;
            }
            let Ok(v) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("Static"), None, WS_POPUP, 0, 0, 0, 0, None, None, None, None) else { continue };
            let mut d = APPBARDATA { rc: m.barra, ..datos(v) };
            SHAppBarMessage(ABM_NEW, &mut d);
            // Windows la corre para arriba de la suya: queda pegada, con lo que falta de alto.
            SHAppBarMessage(ABM_QUERYPOS, &mut d);
            d.rc.top = d.rc.bottom - extra;
            SHAppBarMessage(ABM_SETPOS, &mut d);
            puestas.push(v);
        }
    };
    unsafe {
        let mut m = MSG::default();
        // Crea la cola de mensajes antes de avisar que se le puede escribir.
        _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
        HILO_RESERVAS.store(GetCurrentThreadId(), Relaxed);
        crate::bandeja::sin_intermediario(&mut aplicar);
        _ = listo.send(());
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            if m.message == WM_APP && m.hwnd.is_invalid() {
                crate::bandeja::sin_intermediario(&mut aplicar);
                if PEDIDO.lock().unwrap().is_empty() {
                    break;
                }
            }
            DispatchMessageW(&m);
        }
        HILO_RESERVAS.store(0, Relaxed);
    }
}

/// Al cerrar: devuelve el espacio y espera un momento a que Windows lo tome.
pub fn soltar_reservas() {
    if HILO_RESERVAS.load(Relaxed) != 0 {
        reservar(&[]);
        for _ in 0..40 {
            if HILO_RESERVAS.load(Relaxed) == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
}

/// Las barras de Windows, sin la de bandeja.rs, que tiene la misma clase y nunca se muestra.
fn originales() -> Vec<HWND> {
    let mut r = Vec::new();
    for clase in [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")] {
        let mut anterior = None;
        while let Ok(v) = unsafe { FindWindowExW(None, anterior, clase, PCWSTR::null()) } {
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(v, Some(&mut pid)) };
            if pid != unsafe { GetCurrentProcessId() } {
                r.push(v);
            }
            anterior = Some(v);
        }
    }
    r
}

pub fn mostrar_original(visible: bool) {
    for v in originales() {
        if unsafe { IsWindowVisible(v) }.as_bool() != visible {
            unsafe { _ = ShowWindowAsync(v, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
        }
    }
}

pub fn esperar_proceso(pid: u32) {
    unsafe {
        if let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            WaitForSingleObject(p, INFINITE);
            _ = CloseHandle(p);
        }
    }
}

const CIERRE: PCWSTR = w!("Local\\BarraShitakoiCerrar");

/// Avisa cuando otra copia pide cerrar esta, por ejemplo el instalador.
pub fn al_pedir_cierre(f: fn()) {
    std::thread::spawn(move || unsafe {
        if let Ok(e) = CreateEventW(None, false, false, CIERRE) {
            WaitForSingleObject(e, INFINITE);
            f();
        }
    });
}

/// Cierra la barra abierta y espera a que termine. Matarla de golpe junto con su vigia dejaria escondida la de Windows.
pub fn cerrar_abierta() {
    let espera = |ms| std::thread::sleep(std::time::Duration::from_millis(ms));
    unsafe {
        if let Ok(e) = OpenEventW(EVENT_MODIFY_STATE, false, CIERRE) {
            _ = SetEvent(e);
            _ = CloseHandle(e);
            for _ in 0..100 {
                let Ok(m) = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, UNICA) else { break };
                _ = CloseHandle(m);
                espera(50);
            }
            // El vigia termina apenas despues y usa el mismo archivo.
            espera(500);
        }
    }
    mostrar_original(true);
}

const UNICA: PCWSTR = w!("Local\\BarraRust");

/// Falso si ya hay otra copia abierta. El mutex vive hasta que termina el proceso.
pub fn unica_instancia() -> bool {
    unsafe { CreateMutexW(None, false, UNICA).is_ok() && GetLastError() != ERROR_ALREADY_EXISTS }
}

// ---------- ventanas propias ----------

pub fn acomodar(v: isize, r: RECT, visible: bool, activable: bool) {
    unsafe {
        let mut estilo = GetWindowLongPtrW(h(v), GWL_EXSTYLE) as u32;
        let querido = (estilo | WS_EX_TOOLWINDOW.0 | if activable { 0 } else { WS_EX_NOACTIVATE.0 }) & !WS_EX_APPWINDOW.0;
        if estilo != querido {
            estilo = querido;
            SetWindowLongPtrW(h(v), GWL_EXSTYLE, estilo as isize);
        }
        let mut actual = RECT::default();
        _ = GetWindowRect(h(v), &mut actual);
        if actual != r || IsWindowVisible(h(v)).as_bool() != visible {
            let mostrar = if visible { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW };
            _ = SetWindowPos(h(v), Some(HWND_TOPMOST), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE | mostrar);
        }
    }
}

pub fn redondear(v: isize) {
    let p = DWMWCP_ROUND;
    unsafe { _ = DwmSetWindowAttribute(h(v), DWMWA_WINDOW_CORNER_PREFERENCE, &p as *const _ as _, size_of_val(&p) as u32) };
}

/// Tapada existe y se dibuja, pero no se ve: asi aparece ya pintada.
pub fn tapar(v: isize, si: bool) {
    let b = BOOL::from(si);
    unsafe { _ = DwmSetWindowAttribute(h(v), DWMWA_CLOAK, &b as *const _ as _, size_of_val(&b) as u32) };
}

pub fn en_primer_plano() -> isize {
    unsafe { GetForegroundWindow() }.0 as isize
}

pub fn cursor_en(r: RECT) -> bool {
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p) }.is_ok() && unsafe { PtInRect(&r, p) }.as_bool()
}

fn clase(v: HWND) -> String {
    let mut b = [0u16; 128];
    let n = unsafe { GetClassNameW(v, &mut b) } as usize;
    String::from_utf16_lossy(&b[..n])
}

/// Un juego o video a pantalla completa en este monitor.
pub fn pantalla_completa(m: RECT) -> bool {
    cubre(unsafe { GetForegroundWindow() }, m)
}

fn cubre(v: HWND, m: RECT) -> bool {
    unsafe {
        let mut r = RECT::default();
        if v.is_invalid() || GetWindowRect(v, &mut r).is_err() {
            return false;
        }
        let cubre = r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom;
        let maximizada = IsZoomed(v).as_bool() && GetWindowLongPtrW(v, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0;
        cubre
            && !maximizada
            && !matches!(clase(v).as_str(), "Progman" | "WorkerW" | "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow")
    }
}

// ---------- ventanas de otras apps ----------

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Ventana {
    pub id: isize,
    pub titulo: String,
    pub aumid: String,
    pub exe: String,
}

pub fn ventanas() -> Vec<Ventana> {
    unsafe extern "system" fn cada(v: HWND, salida: LPARAM) -> BOOL {
        let salida = unsafe { &mut *(salida.0 as *mut Vec<Ventana>) };
        if let Some(x) = unsafe { ventana(v) } {
            salida.push(x);
        }
        true.into()
    }
    let mut v = Vec::new();
    unsafe { _ = EnumWindows(Some(cada), LPARAM(&mut v as *mut _ as isize)) };
    v
}

unsafe fn ventana(v: HWND) -> Option<Ventana> {
    unsafe {
        if !IsWindowVisible(v).as_bool() {
            return None;
        }
        let ex = GetWindowLongPtrW(v, GWL_EXSTYLE) as u32;
        let de_app = ex & WS_EX_APPWINDOW.0 != 0;
        let con_duenio = GetWindow(v, GW_OWNER).is_ok_and(|d| !d.is_invalid());
        if !de_app && (con_duenio || ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0) {
            return None;
        }
        let mut oculta = 0u32;
        _ = DwmGetWindowAttribute(v, DWMWA_CLOAKED, &mut oculta as *mut _ as _, 4);
        if oculta != 0 || clase(v) == "Progman" {
            return None;
        }
        let mut b = [0u16; 512];
        let n = GetWindowTextW(v, &mut b) as usize;
        if n == 0 {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(v, Some(&mut pid));
        if pid == GetCurrentProcessId() {
            return None;
        }
        let aumid = SHGetPropertyStoreForWindow::<IPropertyStore>(v).map(|p| aumid_de(&p)).unwrap_or_default();
        Some(Ventana { id: v.0 as isize, titulo: String::from_utf16_lossy(&b[..n]), aumid, exe: exe_de(pid) })
    }
}

fn aumid_de(p: &IPropertyStore) -> String {
    unsafe { p.GetValue(&PKEY_AppUserModel_ID) }.map(|v| v.to_string()).unwrap_or_default()
}

pub fn exe_de(pid: u32) -> String {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let mut b = [0u16; 1024];
        let mut n = b.len() as u32;
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok();
        _ = CloseHandle(p);
        if ok { String::from_utf16_lossy(&b[..n as usize]) } else { String::new() }
    }
}

pub fn activar(v: isize) {
    unsafe {
        if IsIconic(h(v)).as_bool() {
            _ = ShowWindowAsync(h(v), SW_RESTORE);
        }
        _ = SetForegroundWindow(h(v));
    }
}

/// Como `activar`, cuando la orden no vino de un clic en la barra. Windows solo lo permite a quien tuvo la ultima tecla o clic.
pub fn traer(v: isize) {
    activar(v);
    if en_primer_plano() != v {
        tocar_nula();
        activar(v);
    }
}

/// Minimiza todo, y al repetirlo lo devuelve.
pub fn mostrar_escritorio() {
    unsafe { _ = CoCreateInstance::<_, IShellDispatch4>(&Shell, None, CLSCTX_ALL).and_then(|s| s.ToggleDesktop()) };
}

pub fn minimizar(v: isize) {
    unsafe { _ = ShowWindowAsync(h(v), SW_MINIMIZE) };
}

pub fn abrir(ruta: &str) {
    unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(ruta), None, None, SW_SHOWNORMAL) };
}

/// El JSON con otra pagina inicial (None la quita) y la que tenia.
fn con_pagina(json: &str, pagina: Option<&str>) -> Option<(String, Option<String>)> {
    const CLAVE: &str = "\"DefaultStartPage\":";
    let mut j = json.trim().strip_prefix('{')?.strip_suffix('}')?.to_string();
    let mut antes = None;
    if let Some(i) = j.find(CLAVE) {
        let valor = &j[i + CLAVE.len()..];
        let fin = valor.find(',').unwrap_or(valor.len());
        antes = Some(valor[..fin].trim().to_string());
        j.replace_range(i..(i + CLAVE.len() + fin + 1).min(j.len()), "");
    }
    let resto = j.trim().trim_end_matches(',');
    let nueva = pagina.map(|p| format!("{CLAVE}{p}"));
    let partes: Vec<_> = nueva.as_deref().into_iter().chain((!resto.is_empty()).then_some(resto)).collect();
    Some((format!("{{{}}}", partes.join(",")), antes))
}

/// El Administrador de tareas no acepta la pagina al abrirlo: se le cambia la inicial y se repone cuando se cierra.
/// shortcut: si ya esta abierto en otra pagina queda en esa; corre como administrador y no se lo puede manejar.
pub fn abrir_rendimiento() {
    static CUIDANDO: AtomicBool = AtomicBool::new(false);
    let abierto = || unsafe { FindWindowW(w!("TaskManagerWindow"), None) }.is_ok();
    if abierto() || CUIDANDO.swap(true, Relaxed) {
        return abrir("taskmgr.exe");
    }
    std::thread::spawn(move || {
        let espera = |ms| std::thread::sleep(std::time::Duration::from_millis(ms));
        let ruta = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join(r"Microsoft\Windows\TaskManager\settings.json");
        let cambiar = |pagina: Option<&str>| {
            let (nuevo, antes) = con_pagina(&std::fs::read_to_string(&ruta).ok()?, pagina)?;
            // Primero al costado: un corte a mitad de camino no rompe el original.
            let al_lado = ruta.with_extension("shitakoi");
            std::fs::write(&al_lado, nuevo).and_then(|_| std::fs::rename(&al_lado, &ruta)).ok()?;
            Some(antes)
        };
        let antes = cambiar(Some("1"));
        abrir("taskmgr.exe");
        if let Some(antes) = antes.filter(|a| a.as_deref() != Some("1")) {
            for _ in 0..50 {
                if abierto() {
                    break;
                }
                espera(200);
            }
            while abierto() {
                espera(1000);
            }
            // Al cerrarse guarda sus opciones: hay que esperarlo para no perder la reposicion.
            espera(1500);
            cambiar(antes.as_deref());
        }
        CUIDANDO.store(false, Relaxed);
    });
}

/// Windows pide la confirmacion y espera la respuesta: usar en un hilo propio.
pub fn abrir_como_admin(ruta: &str) {
    unsafe { ShellExecuteW(None, w!("runas"), &HSTRING::from(ruta), None, None, SW_SHOWNORMAL) };
}

/// Si un programa del menu Inicio se puede abrir como administrador: los comunes y los de la Store que no son aislados.
pub fn puede_admin(id: &str) -> bool {
    // System.AppUserModel.HostEnvironment: 0 comun, 1 aislada, 2 de la Store con permisos completos.
    const ENTORNO: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 14 };
    unsafe {
        let Ok(i) = SHCreateItemFromParsingName::<_, _, IShellItem2>(&HSTRING::from(format!(r"shell:AppsFolder\{id}")), None) else { return false };
        match i.GetUInt32(&ENTORNO).unwrap_or(0) {
            0 => i.GetString(&PKEY_Link_TargetParsingPath).is_ok_and(|p| {
                let s = p.to_string().unwrap_or_default().to_lowercase();
                CoTaskMemFree(Some(p.0 as _));
                s.ends_with(".exe")
            }),
            n => n == 2,
        }
    }
}

// ---------- programas e iconos ----------

#[derive(Clone, Debug, Default)]
pub struct Anclada {
    pub nombre: String,
    pub ruta: String,
    pub aumid: String,
    pub exe: String,
}

/// Donde aparece cada acceso en la lista de Windows: el orden de su barra.
fn orden_original() -> impl Fn(&str) -> usize {
    let clave = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Taskband");
    let leer = |b: Option<*mut c_void>, n: &mut u32| unsafe { RegGetValueW(HKEY_CURRENT_USER, clave, w!("Favorites"), RRF_RT_REG_BINARY, None, b, Some(n)) }.is_ok();
    let mut n = 0;
    leer(None, &mut n);
    let mut b = vec![0u8; n as usize];
    if !leer(Some(b.as_mut_ptr() as _), &mut n) {
        b.clear();
    }
    move |nombre| {
        let t: Vec<u8> = format!("{nombre}.lnk").encode_utf16().flat_map(u16::to_le_bytes).collect();
        b.windows(t.len()).position(|x| x == t).unwrap_or(usize::MAX)
    }
}

// shortcut: Windows solo guarda aca los anclados clasicos, leer la clave Taskband si faltan apps de la Store
pub fn ancladas() -> Vec<Anclada> {
    let Ok(base) = std::env::var("APPDATA") else { return Vec::new() };
    let dir = Path::new(&base).join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar");
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")))
        .filter_map(|p| leer_acceso(&p).ok())
        .collect();
    let orden = orden_original();
    v.sort_by_cached_key(|a| (orden(&a.nombre), a.nombre.clone()));
    v
}

fn leer_acceso(p: &Path) -> Result<Anclada> {
    unsafe {
        let enlace: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        enlace.cast::<IPersistFile>()?.Load(&HSTRING::from(p), STGM_READ)?;
        let mut b = [0u16; 1024];
        _ = enlace.GetPath(&mut b, std::ptr::null_mut(), 0);
        let mut exe = PCWSTR(b.as_ptr()).to_string().unwrap_or_default();
        let nombre = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let aumid = enlace.cast::<IPropertyStore>().map(|s| aumid_de(&s)).unwrap_or_default();
        if exe.is_empty() && (aumid == "Microsoft.Windows.Explorer" || nombre == "File Explorer") {
            exe = format!(r"{}\explorer.exe", std::env::var("WINDIR").unwrap_or_default());
        }
        Ok(Anclada { nombre, ruta: p.to_string_lossy().into_owned(), aumid, exe })
    }
}

/// Nombre e identificador de todo lo que aparece en el menu Inicio.
pub fn programas() -> Result<Vec<(String, String)>> {
    unsafe {
        let carpeta: IShellItem = SHCreateItemFromParsingName(w!("shell:AppsFolder"), None)?;
        let lista: IEnumShellItems = carpeta.BindToHandler(None, &BHID_EnumItems)?;
        let mut v = Vec::new();
        loop {
            let mut uno = [None];
            if lista.Next(&mut uno, None).is_err() {
                break;
            }
            let Some(i) = uno[0].take() else { break };
            if let (Ok(n), Ok(id)) = (texto(&i, SIGDN_NORMALDISPLAY), texto(&i, SIGDN_PARENTRELATIVEPARSING)) {
                v.push((n, id));
            }
        }
        v.sort_by_key(|(n, _)| crate::normalizar(n));
        Ok(v)
    }
}

/// El nombre que declara el programa, o el del archivo si no tiene.
pub fn nombre_de_exe(ruta: &str) -> String {
    let declarado = |clave| -> Result<String> {
        unsafe {
            let i: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(ruta), None)?;
            let p = i.GetString(clave)?;
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as _));
            Ok(s)
        }
    };
    let archivo = || Path::new(ruta).file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let n = [&PKEY_FileDescription, &PKEY_Software_ProductName]
        .into_iter()
        .find_map(|c| declarado(c).ok().filter(|n| !n.trim().is_empty()))
        .unwrap_or_else(archivo);
    n.strip_suffix(".exe").unwrap_or(&n).to_string()
}

/// Con que empieza el identificador de una app de la Store, segun su carpeta: "Nombre_version_x64__abc" a "Nombre_abc!".
pub fn familia_de_exe(ruta: &str) -> Option<String> {
    let carpeta = ruta.split_once(r"\WindowsApps\")?.1.split('\\').next()?;
    Some(format!("{}_{}!", carpeta.split('_').next()?, carpeta.rsplit('_').next()?))
}

unsafe fn texto(i: &IShellItem, tipo: SIGDN) -> Result<String> {
    unsafe {
        let p = i.GetDisplayName(tipo)?;
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        Ok(s)
    }
}

/// BGRA a RGBA premultiplicado. Windows entrega el alfa de tres formas segun el icono.
fn corregir_pixeles(b: &mut [u8]) {
    let sin_alfa = b.chunks_exact(4).all(|p| p[3] == 0);
    let directo = !sin_alfa && b.chunks_exact(4).any(|p| p[..3].iter().any(|c| *c > p[3]));
    for p in b.chunks_exact_mut(4) {
        p.swap(0, 2);
        if sin_alfa {
            p[3] = 255;
        } else if directo {
            for i in 0..3 {
                p[i] = (p[i] as u16 * p[3] as u16 / 255) as u8;
            }
        }
    }
}

/// Icono de `lado` pixeles reales. Se achica una sola vez, con buen filtro.
/// No se pide a mas de 32 porque Windows enmarca los iconos viejos que no tienen tamanos grandes.
pub fn icono(ruta: &str, lado: i32) -> Option<Icono> {
    icono_directo(ruta, lado.max(32)).map(|i| crate::imagen::a_medida(&i, lado as u32))
}

/// Cuantos pixeles reales tiene uno de la interfaz.
pub fn escala() -> f32 {
    unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() as f32 / 96.0 }
}

pub fn icono_de_hicon(i: HICON) -> Option<Icono> {
    unsafe {
        let mut datos = ICONINFO::default();
        GetIconInfo(i, &mut datos).ok()?;
        let mut mapa = BITMAP::default();
        GetObjectW(datos.hbmMask.into(), size_of::<BITMAP>() as i32, Some(&mut mapa as *mut _ as _));
        _ = DeleteObject(datos.hbmMask.into());
        _ = DeleteObject(datos.hbmColor.into());
        let lado = mapa.bmWidth.clamp(1, 256);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: lado, biHeight: -lado, biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        let dibujar = |modo| -> Option<Vec<u8>> {
            let dc = CreateCompatibleDC(None);
            let mut p = std::ptr::null_mut();
            let dib = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut p, None, 0);
            let r = dib.ok().and_then(|dib| {
                let anterior = SelectObject(dc, dib.into());
                let bien = DrawIconEx(dc, 0, 0, i, lado, lado, 0, None, modo).is_ok();
                _ = GdiFlush();
                let b = bien.then(|| std::slice::from_raw_parts(p as *const u8, (lado * lado * 4) as usize).to_vec());
                SelectObject(dc, anterior);
                _ = DeleteObject(dib.into());
                b
            });
            _ = DeleteDC(dc);
            r
        };
        let mut b = dibujar(DI_NORMAL)?;
        if b.chunks_exact(4).all(|p| p[3] == 0) {
            // Icono viejo sin transparencia propia: la da su mascara, negra donde se ve.
            let m = dibujar(DI_MASK)?;
            for (p, m) in b.chunks_exact_mut(4).zip(m.chunks_exact(4)) {
                p[3] = if m[0] == 0 { 255 } else { 0 };
            }
        }
        corregir_pixeles(&mut b);
        Some(Icono::clone_from_slice(&b, lado as u32, lado as u32))
    }
}

fn icono_directo(ruta: &str, lado: i32) -> Option<Icono> {
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(ruta), None).ok()?;
        let mapa = f.GetImage(SIZE { cx: lado, cy: lado }, SIIGBF_ICONONLY).ok()?;
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: lado,
                biHeight: -lado,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut buf = Icono::new(lado as u32, lado as u32);
        let dc = GetDC(None);
        let filas = GetDIBits(dc, mapa, 0, lado as u32, Some(buf.make_mut_bytes().as_mut_ptr() as _), &mut info, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        _ = DeleteObject(mapa.into());
        if filas == 0 {
            return None;
        }
        corregir_pixeles(buf.make_mut_bytes());
        Some(buf)
    }
}

// ---------- estado del equipo ----------

#[derive(Default)]
pub struct Cpu(u64, u64);

impl Cpu {
    pub fn medir(&mut self) -> i32 {
        let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
        let (mut libre, mut nucleo, mut usuario) = Default::default();
        if unsafe { GetSystemTimes(Some(&mut libre), Some(&mut nucleo), Some(&mut usuario)) }.is_err() {
            return 0;
        }
        // El tiempo de nucleo ya incluye el ocioso.
        let (libre, total) = (n(libre), n(nucleo) + n(usuario));
        let (dl, dt) = (libre - self.0, total - self.1);
        *self = Cpu(libre, total);
        if dt == 0 { 0 } else { (100 - (dl * 100 / dt).min(100)) as i32 }
    }
}

pub fn ram() -> i32 {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe { _ = GlobalMemoryStatusEx(&mut m) };
    m.dwMemoryLoad as i32
}

/// `reloj`: 12 o 24 horas, 0 como en Windows. `dia` agrega el de la semana.
pub fn hora_y_fecha(reloj: i32, segundos: bool, dia: bool) -> (String, String) {
    let texto = |b: &[u16], n: i32| String::from_utf16_lossy(&b[..(n as usize).saturating_sub(1)]);
    let forma = match (reloj, segundos) {
        (12, true) => w!("h:mm:ss tt"),
        (12, false) => w!("h:mm tt"),
        (24, true) => w!("HH:mm:ss"),
        (24, false) => w!("HH:mm"),
        _ => PCWSTR::null(),
    };
    // Con una forma propia Windows no acepta banderas.
    let banderas = if forma.is_null() && !segundos { TIME_NOSECONDS } else { Default::default() };
    let mut b = [0u16; 64];
    unsafe {
        let n = GetTimeFormatEx(PCWSTR::null(), banderas, None, forma, Some(&mut b));
        let hora = texto(&b, n);
        let n = GetDateFormatEx(PCWSTR::null(), DATE_SHORTDATE, None, None, Some(&mut b), PCWSTR::null());
        let mut fecha = texto(&b, n);
        if dia {
            let n = GetDateFormatEx(PCWSTR::null(), Default::default(), None, w!("ddd"), Some(&mut b), PCWSTR::null());
            fecha = format!("{} {fecha}", texto(&b, n));
        }
        (hora, fecha)
    }
}

fn dispositivos() -> Result<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}

fn salida_audio() -> Result<IAudioEndpointVolume> {
    unsafe { dispositivos()?.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None) }
}

/// Identificador, nombre y si es la que se usa, de cada salida de sonido conectada.
pub fn salidas() -> Result<Vec<(String, String, bool)>> {
    const NOMBRE: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 14 };
    unsafe {
        let e = dispositivos()?;
        let id = |d: &IMMDevice| -> Result<String> {
            let p = d.GetId()?;
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as _));
            Ok(s)
        };
        let actual = e.GetDefaultAudioEndpoint(eRender, eMultimedia).and_then(|d| id(&d)).unwrap_or_default();
        let l = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        let mut v = Vec::new();
        for i in 0..l.GetCount()? {
            let d = l.Item(i)?;
            let (i, n) = (id(&d)?, d.OpenPropertyStore(STGM_READ)?.GetValue(&NOMBRE)?.to_string());
            v.push((i.clone(), n, i == actual));
        }
        Ok(v)
    }
}

/// Windows no publica como cambiar la salida: se usa IPolicyConfig, la misma interfaz de su panel de sonido.
pub fn elegir_salida(id: &str) -> Result<()> {
    const CLIENTE: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    const POLITICA: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
    type Fijar = unsafe extern "system" fn(*mut c_void, PCWSTR, ERole) -> HRESULT;
    unsafe {
        let c: IUnknown = CoCreateInstance(&CLIENTE, None, CLSCTX_ALL)?;
        let mut p = std::ptr::null_mut();
        c.query(&POLITICA, &mut p).ok()?;
        // Decima funcion despues de las tres de IUnknown: SetDefaultEndpoint.
        let tabla = *(p as *const *const *const c_void);
        let fijar: Fijar = std::mem::transmute(*tabla.add(13));
        let id = HSTRING::from(id);
        let r = [eConsole, eMultimedia, eCommunications].into_iter().try_for_each(|rol| fijar(p, PCWSTR(id.as_ptr()), rol).ok());
        drop(IUnknown::from_raw(p));
        r
    }
}

fn microfono() -> Result<IAudioEndpointVolume> {
    unsafe { dispositivos()?.GetDefaultAudioEndpoint(eCapture, eCommunications)?.Activate(CLSCTX_ALL, None) }
}

/// Si el microfono esta silenciado. None cuando no hay microfono.
pub fn microfono_mudo() -> Option<bool> {
    unsafe { microfono().ok()?.GetMute().ok().map(|b| b.as_bool()) }
}

pub fn silenciar_microfono(si: bool) {
    unsafe { _ = microfono().and_then(|m| m.SetMute(si, std::ptr::null())) };
}

/// Mientras esta activo la pantalla no se apaga. Vale para el hilo que lo pide, y termina con el programa.
pub fn mantener_despierta(si: bool) {
    let extra = if si { ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED } else { Default::default() };
    unsafe { SetThreadExecutionState(ES_CONTINUOUS | extra) };
}

pub fn bloquear() {
    unsafe { _ = windows::Win32::System::Shutdown::LockWorkStation() };
}

/// Cuadro de Windows para elegir una imagen. Espera la respuesta: usar en un hilo propio.
pub fn elegir_imagen() -> Option<String> {
    unsafe {
        _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).ok()?;
        _ = d.SetTitle(w!("Ícono de Inicio"));
        _ = d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("Imágenes y GIF"), pszSpec: w!("*.gif;*.png;*.jpg;*.jpeg;*.webp;*.bmp") }]);
        // Vale la primera vez: despues Windows recuerda la ultima carpeta usada.
        if let Ok(c) = SHGetKnownFolderItem::<IShellItem>(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None) {
            _ = d.SetDefaultFolder(&c);
        }
        d.Show(None).ok()?;
        texto(&d.GetResult().ok()?, SIGDN_FILESYSPATH).ok()
    }
}

pub fn volumen() -> Result<(i32, bool)> {
    let a = salida_audio()?;
    unsafe { Ok(((a.GetMasterVolumeLevelScalar()? * 100.0).round() as i32, a.GetMute()?.as_bool())) }
}

pub fn fijar_volumen(porcentaje: i32) -> Result<()> {
    unsafe { salida_audio()?.SetMasterVolumeLevelScalar(porcentaje.clamp(0, 100) as f32 / 100.0, std::ptr::null()) }
}

pub fn alternar_silencio() -> Result<()> {
    let a = salida_audio()?;
    unsafe { a.SetMute(!a.GetMute()?.as_bool(), std::ptr::null()) }
}

fn sesion() -> Result<Sesion> {
    Gestor::RequestAsync()?.join()?.GetCurrentSession()
}

#[derive(Clone, Default, Debug)]
pub struct Cancion {
    pub titulo: String,
    pub artista: String,
    pub sonando: bool,
    /// En segundos. Duracion 0 cuando el reproductor no la informa.
    pub va: f64,
    pub dura: f64,
    /// Si el reproductor deja cambiar el minuto.
    pub movible: bool,
    /// Identificador o archivo de la app que suena.
    pub origen: String,
}

pub fn musica() -> Result<Cancion> {
    let s = sesion()?;
    let p = s.TryGetMediaPropertiesAsync()?.join()?;
    let estado = s.GetPlaybackInfo()?;
    let sonando = estado.PlaybackStatus()? == Estado::Playing;
    let movible = estado.Controls().and_then(|c| c.IsPlaybackPositionEnabled()).unwrap_or(false);
    let tiempo = || -> Result<(f64, f64)> {
        let t = s.GetTimelineProperties()?;
        let seg = |x: i64| x as f64 / 1e7;
        let (desde, dura) = (t.StartTime()?.Duration, t.EndTime()?.Duration);
        // El reproductor informa cada tanto: se suma lo que paso desde entonces.
        let f = unsafe { GetSystemTimeAsFileTime() };
        let ahora = ((f.dwHighDateTime as i64) << 32) | f.dwLowDateTime as i64;
        let extra = if sonando { (ahora - t.LastUpdatedTime()?.UniversalTime).max(0) } else { 0 };
        Ok((seg(t.Position()?.Duration - desde + extra), seg(dura - desde)))
    };
    let (va, dura) = tiempo().unwrap_or_default();
    Ok(Cancion { titulo: p.Title()?.to_string(), artista: p.Artist()?.to_string(), sonando, va: va.clamp(0.0, dura.max(0.0)), dura, movible, origen: s.SourceAppUserModelId()?.to_string() })
}

/// El archivo de imagen de la tapa.
pub fn tapa() -> Result<Vec<u8>> {
    let f = sesion()?.TryGetMediaPropertiesAsync()?.join()?.Thumbnail()?.OpenReadAsync()?.join()?;
    let n = f.Size()?.min(20 << 20) as u32;
    let l = DataReader::CreateDataReader(&f)?;
    let mut b = vec![0; l.LoadAsync(n)?.join()? as usize];
    l.ReadBytes(&mut b)?;
    Ok(b)
}

pub fn musica_anterior() -> Result<bool> {
    sesion()?.TrySkipPreviousAsync()?.join()
}

pub fn musica_pausa() -> Result<bool> {
    sesion()?.TryTogglePlayPauseAsync()?.join()
}

pub fn musica_siguiente() -> Result<bool> {
    sesion()?.TrySkipNextAsync()?.join()
}

/// Va a ese segundo de la cancion.
pub fn musica_ir(segundos: f64) -> Result<bool> {
    let s = sesion()?;
    let desde = s.GetTimelineProperties()?.StartTime()?.Duration;
    s.TryChangePlaybackPositionAsync(desde + (segundos * 1e7) as i64)?.join()
}

/// Icono (Segoe Fluent Icons) y nombre de la conexion.
pub fn red() -> (&'static str, String) {
    let conexion = || -> Result<(bool, String)> {
        let p = NetworkInformation::GetInternetConnectionProfile()?;
        Ok((p.IsWlanConnectionProfile()?, p.ProfileName()?.to_string()))
    };
    match conexion() {
        Ok((true, n)) => ("\u{E701}", n),
        Ok((false, n)) => ("\u{E839}", n),
        Err(_) => ("\u{F384}", "Sin internet".into()),
    }
}

/// Porcentaje, o -1 si el equipo no tiene bateria.
pub fn bateria() -> i32 {
    let mut e = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut e) }.is_err() || e.BatteryFlag & 128 != 0 || e.BatteryLifePercent > 100 {
        return -1;
    }
    e.BatteryLifePercent as i32
}

pub fn tema_oscuro() -> bool {
    let (mut v, mut n) = (0u32, 4u32);
    let clave = w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let r = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, clave, w!("SystemUsesLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n))
    };
    r.is_err() || v == 0
}

/// El color de acento de Windows, si lo informa.
pub fn acento() -> Option<crate::colores::Rgb> {
    let (mut v, mut n) = (0u32, 4u32);
    let clave = w!(r"Software\Microsoft\Windows\DWM");
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, clave, w!("AccentColor"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)) };
    r.is_ok().then(|| crate::colores::de_windows(v))
}

/// Avisa a cada ventana y espera su respuesta: usar en un hilo propio.
pub fn fijar_tema_oscuro(si: bool) {
    let v = !si as u32;
    let clave = w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    unsafe {
        for n in [w!("SystemUsesLightTheme"), w!("AppsUseLightTheme")] {
            _ = RegSetKeyValueW(HKEY_CURRENT_USER, clave, n, REG_DWORD.0, Some(&v as *const _ as _), 4);
        }
        SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(w!("ImmersiveColorSet").as_ptr() as isize), SMTO_ABORTIFHUNG, 500, None);
    }
}

// ---------- tecla Win, Alt + Tab y pedidos de atencion ----------

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesto {
    Win,
    /// Windows abrio su propio Inicio: con el cliente de Riot abierto no se escucha la tecla.
    InicioDeWindows,
    /// Alt + Tab avanza, con Mayus retrocede.
    Paso(i32),
    CerrarElegida,
    /// Win + 1 a 9.
    App(usize),
    Volumen(i32),
    Silencio,
    Confirmar,
    Cancelar,
}

static ATENCION: Mutex<Option<HashSet<isize>>> = Mutex::new(None);
static AL_GESTO: OnceLock<fn(Gesto)> = OnceLock::new();
static ELIGIENDO: AtomicBool = AtomicBool::new(false);
static WIN_SOLA: AtomicBool = AtomicBool::new(false);
static GANCHO: AtomicIsize = AtomicIsize::new(0);
const AVISO_DESTELLO: usize = 0x8006;
/// Codigo sin asignar: evita que Windows tome el toque de Win como propio.
const TECLA_NULA: u16 = 0xE8;

/// Ventanas que piden atencion. La que esta activa deja de pedirla.
pub fn con_atencion(activa: isize) -> HashSet<isize> {
    let mut a = ATENCION.lock().unwrap();
    let a = a.get_or_insert_default();
    a.remove(&activa);
    a.clone()
}

fn es_win(t: u32) -> bool {
    t == VK_LWIN.0 as u32 || t == VK_RWIN.0 as u32
}

fn avisar(g: Gesto) {
    if let Some(f) = AL_GESTO.get() {
        f(g);
    }
}

/// Un toque sin efecto, para que Windows no abra su Inicio ni la app enfoque su menu al soltar Alt.
fn tocar_nula() {
    tocar(VIRTUAL_KEY(TECLA_NULA));
}

/// Marca de las teclas que manda la barra, para no tomarlas como del usuario.
const MIA: usize = 0x5348_4954;

fn entrada(k: VIRTUAL_KEY, f: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, dwFlags: f, dwExtraInfo: MIA, ..Default::default() } } }
}

fn tocar(k: VIRTUAL_KEY) {
    unsafe { SendInput(&[entrada(k, KEYBD_EVENT_FLAGS(0)), entrada(k, KEYEVENTF_KEYUP)], size_of::<INPUT>() as i32) };
}

/// Si no se pudo mandar, la subida del usuario tiene que pasar: la tecla no puede quedar apretada.
fn soltar_win(win: VIRTUAL_KEY) -> bool {
    let nula = VIRTUAL_KEY(TECLA_NULA);
    let e = [entrada(nula, KEYBD_EVENT_FLAGS(0)), entrada(nula, KEYEVENTF_KEYUP), entrada(win, KEYEVENTF_KEYUP | KEYEVENTF_EXTENDEDKEY)];
    unsafe { SendInput(&e, size_of::<INPUT>() as i32) == e.len() as u32 }
}

// Solo mira Win sola y Alt + Tab. No guarda ni envia a ningun lado lo que se escribe.
unsafe extern "system" fn tecla(codigo: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
        let t = k.vkCode;
        if codigo == HC_ACTION as i32 && k.dwExtraInfo != MIA {
            let baja = matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
            let apretada = |k: VIRTUAL_KEY| GetAsyncKeyState(k.0 as i32) < 0;
            let es = |k: VIRTUAL_KEY| t == k.0 as u32;
            if baja && es(VK_TAB) && apretada(VK_MENU) && !apretada(VK_CONTROL) && !apretada(VK_LWIN) && !apretada(VK_RWIN) {
                if !ELIGIENDO.swap(true, Relaxed) {
                    tocar_nula();
                }
                avisar(Gesto::Paso(if apretada(VK_SHIFT) { -1 } else { 1 }));
                return LRESULT(1);
            }
            if baja && es(VK_DELETE) && ELIGIENDO.load(Relaxed) {
                avisar(Gesto::CerrarElegida);
                return LRESULT(1);
            }
            let con_win = apretada(VK_LWIN) || apretada(VK_RWIN);
            if baja && (0x31..=0x39).contains(&t) && con_win && ![VK_CONTROL, VK_SHIFT, VK_MENU].into_iter().any(apretada) {
                WIN_SOLA.store(false, Relaxed);
                tocar_nula();
                avisar(Gesto::App(t as usize - 0x31));
                return LRESULT(1);
            }
            if baja && es(VK_ESCAPE) && ELIGIENDO.swap(false, Relaxed) {
                avisar(Gesto::Cancelar);
                return LRESULT(1);
            }
            if !baja && (es(VK_LMENU) || es(VK_RMENU) || es(VK_MENU)) && ELIGIENDO.swap(false, Relaxed) {
                avisar(Gesto::Confirmar);
            }
            if !es_win(t) {
                WIN_SOLA.store(false, Relaxed);
            } else if baja {
                // Al mantenerla apretada se repite: solo cuenta la primera bajada.
                if GetAsyncKeyState(t as i32) >= 0 {
                    let otra = [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LBUTTON].iter().any(|k| GetAsyncKeyState(k.0 as i32) < 0);
                    WIN_SOLA.store(!otra, Relaxed);
                }
            } else if WIN_SOLA.swap(false, Relaxed) {
                avisar(Gesto::Win);
                // Se reemplaza la subida por "tecla nula y subida": mandada suelta, la nula llegaria despues y Windows abriria su Inicio.
                if soltar_win(VIRTUAL_KEY(t as u16)) {
                    return LRESULT(1);
                }
            }
        }
        CallNextHookEx(None, codigo, w, l)
    }
}

/// La ventana que se usaba antes de abrir el Inicio de Windows.
static PREVIA: AtomicIsize = AtomicIsize::new(0);
/// Habia algo a pantalla completa en la ultima revision.
static JUEGO: AtomicBool = AtomicBool::new(false);

pub fn volver_a_la_previa() {
    activar(PREVIA.load(Relaxed));
}

fn inicio_de_windows_visible() -> bool {
    unsafe { CoCreateInstance::<_, IAppVisibility>(&AppVisibility, None, CLSCTX_ALL).and_then(|a| a.IsLauncherVisible()) }.is_ok_and(|b| b.as_bool())
}

fn es_inicio_de_windows(v: HWND) -> bool {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(v, Some(&mut pid)) };
    let exe = exe_de(pid).to_lowercase();
    exe.ends_with(r"\searchhost.exe") || exe.ends_with(r"\startmenuexperiencehost.exe")
}

/// Mientras el Inicio de Windows esta al frente no deja pasar a nadie: se cierra con su propia tecla y despues se avisa.
fn reemplazar_inicio() {
    let espera = || std::thread::sleep(std::time::Duration::from_millis(10));
    // La busqueda de Windows usa la misma ventana: solo cuenta si ademas se ve el Inicio, que tarda unos 30 ms.
    if !(0..15).any(|_| inicio_de_windows_visible() || { espera(); false }) {
        return;
    }
    tocar(VK_LWIN);
    if (0..50).any(|_| !es_inicio_de_windows(unsafe { GetForegroundWindow() }) || { espera(); false }) {
        avisar(Gesto::InicioDeWindows);
    }
}

/// Windows avisa que ventana paso al frente. No lee el teclado ni entra en otros programas.
unsafe extern "system" fn al_frente(_: HWINEVENTHOOK, _: u32, v: HWND, _: i32, _: i32, _: u32, _: u32) {
    static OCUPADO: AtomicBool = AtomicBool::new(false);
    if !es_inicio_de_windows(v) {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(v, Some(&mut pid)) };
        if pid != unsafe { GetCurrentProcessId() } {
            PREVIA.store(v.0 as isize, Relaxed);
        }
        return;
    }
    // Con la barra de Windows a la vista, su Inicio es el que se pidio.
    let original = unsafe { FindWindowW(w!("Shell_TrayWnd"), None).is_ok_and(|b| IsWindowVisible(b).as_bool()) };
    if original || JUEGO.load(Relaxed) || (!es_de_mirar(PREVIA.load(Relaxed)) && monitores(0).iter().any(|m| cubre(h(PREVIA.load(Relaxed)), m.total))) {
        return;
    }
    // En otro hilo: este atiende el gancho del teclado y no puede esperar.
    if !OCUPADO.swap(true, Relaxed) {
        std::thread::spawn(|| {
            iniciar_com();
            reemplazar_inicio();
            OCUPADO.store(false, Relaxed);
        });
    }
}

unsafe extern "system" fn mensajes(v: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == AVISO.load(Relaxed) as u32 && w.0 & 0xFFFF == AVISO_DESTELLO {
        ATENCION.lock().unwrap().get_or_insert_default().insert(l.0);
    }
    unsafe { DefWindowProcW(v, m, w, l) }
}
static AVISO: AtomicIsize = AtomicIsize::new(-1);

/// Recorre los programas abiertos: su archivo, en minusculas, y su numero.
fn procesos() -> Result<Vec<(String, u32)>> {
    unsafe {
        let s = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)?;
        let mut p = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut v = Vec::new();
        let mut sigue = Process32FirstW(s, &mut p).is_ok();
        while sigue {
            v.push((PCWSTR(p.szExeFile.as_ptr()).to_string().unwrap_or_default().to_lowercase(), p.th32ProcessID));
            sigue = Process32NextW(s, &mut p).is_ok();
        }
        _ = CloseHandle(s);
        Ok(v)
    }
}

/// Donde esta un programa abierto, por el nombre de su archivo.
pub fn ruta_de(archivo: &str) -> Option<String> {
    let v = procesos().ok()?;
    v.iter().filter(|(n, _)| n.eq_ignore_ascii_case(archivo)).map(|(_, p)| exe_de(*p)).find(|r| !r.is_empty())
}

/// Los juegos con Vanguard. El icono de Vanguard solo no cuenta: esta siempre abierto.
const JUEGOS: [&str; 5] = ["valorant.exe", "valorant-win64-shipping.exe", "riotclientservices.exe", "leagueclient.exe", "league of legends.exe"];

fn juego_de_riot() -> bool {
    // Si no se puede comprobar, se asume que si.
    procesos().map_or(true, |v| v.iter().any(|(n, _)| JUEGOS.contains(&n.as_str())))
}

/// Un video o una llamada a pantalla completa no son un juego.
fn es_de_mirar(v: isize) -> bool {
    const DE_MIRAR: [&str; 9] = ["zen.exe", "chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "discord.exe", "spotify.exe", "vlc.exe"];
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h(v), Some(&mut pid)) };
    let exe = exe_de(pid).to_lowercase();
    DE_MIRAR.contains(&exe.rsplit('\\').next().unwrap_or_default())
}

fn ajustar_gancho() {
    let juego = !es_de_mirar(en_primer_plano()) && monitores(0).iter().any(|m| pantalla_completa(m.total));
    JUEGO.store(juego, Relaxed);
    let pausa = juego || juego_de_riot();
    let actual = GANCHO.load(Relaxed);
    unsafe {
        if pausa && actual != 0 {
            _ = UnhookWindowsHookEx(HHOOK(actual as _));
            GANCHO.store(0, Relaxed);
            if ELIGIENDO.swap(false, Relaxed) {
                avisar(Gesto::Cancelar);
            }
        } else if !pausa && actual == 0 && let Ok(g) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(tecla), None, 0) {
            GANCHO.store(g.0 as isize, Relaxed);
        }
    }
}

/// winit pide teclado y mouse "crudos" al arrancar y nadie los usa. Con eso Windows no llama al gancho
/// mientras el foco esta en una ventana propia: al cerrar el menu con Win se asomaba el Inicio original.
pub fn soltar_entrada_cruda() {
    use windows::Win32::UI::Input::{RAWINPUTDEVICE, RIDEV_REMOVE, RegisterRawInputDevices};
    // 1 es "escritorio"; 2, mouse; 6, teclado.
    let d = [2, 6].map(|uso| RAWINPUTDEVICE { usUsagePage: 1, usUsage: uso, dwFlags: RIDEV_REMOVE, ..Default::default() });
    unsafe { _ = RegisterRawInputDevices(&d, size_of::<RAWINPUTDEVICE>() as u32) };
}

/// Hilo propio con ventana oculta: recibe los destellos, la tecla Win y Alt + Tab.
pub fn escuchar(al_gesto: fn(Gesto)) {
    _ = AL_GESTO.set(al_gesto);
    iniciar_com();
    PREVIA.store(en_primer_plano(), Relaxed);
    unsafe {
        let c = WNDCLASSW { lpfnWndProc: Some(mensajes), lpszClassName: w!("BarraRustAvisos"), ..Default::default() };
        RegisterClassW(&c);
        let Ok(v) = CreateWindowExW(WS_EX_TOOLWINDOW, c.lpszClassName, None, WS_POPUP, 0, 0, 0, 0, None, None, None, None) else { return };
        AVISO.store(RegisterWindowMessageW(w!("SHELLHOOK")) as isize, Relaxed);
        _ = RegisterShellHookWindow(v);
        ajustar_gancho();
        SetTimer(Some(v), 1, 1000, None);
        SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(al_frente), 0, 0, WINEVENT_OUTOFCONTEXT);
        // Al tomar estas teclas Windows no las ve, y por eso no muestra su propio cartel. No usa el gancho de teclado.
        for (id, t) in [(1, VK_VOLUME_UP), (2, VK_VOLUME_DOWN), (3, VK_VOLUME_MUTE)] {
            _ = RegisterHotKey(None, id, HOT_KEY_MODIFIERS(0), t.0 as u32);
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            if m.message == WM_TIMER {
                ajustar_gancho();
            }
            if m.message == WM_HOTKEY {
                avisar(match m.wParam.0 {
                    1 => Gesto::Volumen(2),
                    2 => Gesto::Volumen(-2),
                    _ => Gesto::Silencio,
                });
            }
            DispatchMessageW(&m);
        }
    }
}

// ---------- miniaturas ----------

/// Vista en vivo de una ventana dibujada por Windows. Se quita sola al soltarla.
pub struct Miniatura(isize);

impl Miniatura {
    pub fn nueva(destino: isize, origen: isize, r: RECT) -> Option<Self> {
        unsafe {
            let m = DwmRegisterThumbnail(h(destino), h(origen)).ok()?;
            let yo = Self(m);
            let t = DwmQueryThumbnailSourceSize(m).ok()?;
            let p = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE,
                rcDestination: encajar(t.cx, t.cy, r),
                fVisible: true.into(),
                ..Default::default()
            };
            DwmUpdateThumbnailProperties(m, &p).ok()?;
            Some(yo)
        }
    }
}

impl Drop for Miniatura {
    fn drop(&mut self) {
        unsafe { _ = DwmUnregisterThumbnail(self.0) };
    }
}

/// El rectangulo mas grande con la proporcion dada, centrado y sin agrandar.
fn encajar(cx: i32, cy: i32, r: RECT) -> RECT {
    let (w, a) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
    let k = (w / cx.max(1) as f32).min(a / cy.max(1) as f32).min(1.0);
    let (nw, na) = ((cx as f32 * k) as i32, (cy as f32 * k) as i32);
    let (left, top) = (r.left + (w as i32 - nw) / 2, r.top + (a as i32 - na) / 2);
    RECT { left, top, right: left + nw, bottom: top + na }
}

pub fn titulo(v: isize) -> String {
    let mut b = [0u16; 512];
    let n = unsafe { GetWindowTextW(h(v), &mut b) } as usize;
    String::from_utf16_lossy(&b[..n])
}

/// Los procesos de una app: los de sus ventanas y, si no tiene o son de otro archivo, los que esten abiertos con el suyo.
fn procesos_de(ventanas: &[isize], exe: &str, mismo: fn(&str, &str) -> bool) -> Vec<u32> {
    unsafe extern "system" fn cada(v: HWND, pid: LPARAM) -> BOOL {
        let pid = unsafe { &mut *(pid.0 as *mut u32) };
        let marco = *pid;
        unsafe { GetWindowThreadProcessId(v, Some(pid)) };
        (*pid == marco).into()
    }
    let archivo = |ruta: &str| ruta.to_lowercase().rsplit('\\').next().unwrap_or_default().to_string();
    let mut v = Vec::new();
    let mut suyo = false;
    for w in ventanas {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(h(*w), Some(&mut pid)) };
        let mut de = exe_de(pid);
        suyo |= mismo(exe, &de);
        if archivo(&de) == "applicationframehost.exe" {
            // El marco es uno solo para todas las apps de la Tienda: la app es la de adentro.
            unsafe { _ = EnumChildWindows(Some(h(*w)), Some(cada), LPARAM(&mut pid as *mut _ as isize)) };
            de = exe_de(pid);
        }
        // Sin el Explorador no hay escritorio, y a los juegos con Vanguard no se los toca.
        let a = archivo(&de);
        if a.is_empty() || ["explorer.exe", "applicationframehost.exe"].contains(&&*a) || JUEGOS.contains(&&*a) {
            return Vec::new();
        }
        v.push(pid);
    }
    // Con estos archivos corren cosas que no tienen que ver entre si.
    const COMPARTIDOS: [&str; 5] = ["java.exe", "javaw.exe", "python.exe", "pythonw.exe", "node.exe"];
    let a = archivo(exe);
    let windows = std::env::var("SystemRoot").unwrap_or_default().to_lowercase();
    if !suyo && !a.is_empty() && !COMPARTIDOS.contains(&&*a) && !JUEGOS.contains(&&*a) && !exe.to_lowercase().starts_with(&windows) {
        v.extend(procesos().unwrap_or_default().into_iter().filter(|(n, p)| *n == a && mismo(exe, &exe_de(*p))).map(|(_, p)| p));
    }
    v.retain(|p| *p != 0 && *p != std::process::id());
    v.sort();
    v.dedup();
    v
}

fn abrir_para_finalizar(pid: u32) -> Option<HANDLE> {
    unsafe { OpenProcess(PROCESS_TERMINATE, false, pid) }.ok()
}

/// Falso si no esta abierta o corre como administrador, que Windows no deja.
pub fn se_puede_finalizar(ventanas: &[isize], exe: &str, mismo: fn(&str, &str) -> bool) -> bool {
    procesos_de(ventanas, exe, mismo).into_iter().filter_map(abrir_para_finalizar).map(|p| unsafe { _ = CloseHandle(p) }).count() > 0
}

/// Como "Finalizar tarea" de Windows: la app no llega a guardar nada.
pub fn finalizar(ventanas: &[isize], exe: &str, mismo: fn(&str, &str) -> bool) {
    for p in procesos_de(ventanas, exe, mismo).into_iter().filter_map(abrir_para_finalizar) {
        unsafe {
            _ = TerminateProcess(p, 1);
            _ = CloseHandle(p);
        }
    }
}

pub fn cerrar_ventana(v: isize) {
    unsafe { _ = PostMessageW(Some(h(v)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
}

pub fn cursor() -> POINT {
    let mut p = POINT::default();
    unsafe { _ = GetCursorPos(&mut p) };
    p
}

// ---------- sonido por app ----------

fn sesiones(flujo: EDataFlow) -> Result<Vec<(String, bool, ISimpleAudioVolume)>> {
    unsafe {
        let g: IAudioSessionManager2 = dispositivos()?.GetDefaultAudioEndpoint(flujo, eMultimedia)?.Activate(CLSCTX_ALL, None)?;
        let lista = g.GetSessionEnumerator()?;
        let mut v = Vec::new();
        for i in 0..lista.GetCount()? {
            let s: IAudioSessionControl2 = lista.GetSession(i)?.cast()?;
            let pid = s.GetProcessId().unwrap_or(0);
            let estado = s.GetState()?;
            if pid == 0 || estado == AudioSessionStateExpired {
                continue;
            }
            let exe = exe_de(pid);
            if !exe.is_empty() {
                v.push((exe, estado == AudioSessionStateActive, s.cast()?));
            }
        }
        Ok(v)
    }
}

/// Ejecutable y volumen de cada app con sonido, sin repetir.
pub fn sonidos() -> Vec<(String, i32)> {
    let mut v: Vec<(String, i32)> = Vec::new();
    for (exe, _, s) in sesiones(eRender).unwrap_or_default() {
        if !v.iter().any(|(x, _)| *x == exe) {
            v.push((exe, (unsafe { s.GetMasterVolume() }.unwrap_or(0.0) * 100.0).round() as i32));
        }
    }
    v.sort();
    v
}

pub fn fijar_sonido(exe: &str, porcentaje: i32) {
    for (_, _, s) in sesiones(eRender).unwrap_or_default().iter().filter(|(x, _, _)| x == exe) {
        unsafe { _ = s.SetMasterVolume(porcentaje.clamp(0, 100) as f32 / 100.0, std::ptr::null()) };
    }
}

// ---------- medidores ----------

#[derive(Default)]
pub struct Gpu(PDH_HQUERY, PDH_HCOUNTER);

impl Gpu {
    pub fn nuevo() -> Option<Self> {
        unsafe {
            let mut yo = Self::default();
            if PdhOpenQueryW(None, 0, &mut yo.0) != 0
                || PdhAddEnglishCounterW(yo.0, w!(r"\GPU Engine(*engtype_3D)\Utilization Percentage"), 0, &mut yo.1) != 0
            {
                return None;
            }
            PdhCollectQueryData(yo.0);
            Some(yo)
        }
    }

    pub fn medir(&self) -> i32 {
        unsafe {
            PdhCollectQueryData(self.0);
            let (mut bytes, mut n) = (0, 0);
            PdhGetFormattedCounterArrayW(self.1, PDH_FMT_DOUBLE, &mut bytes, &mut n, None);
            let tam = size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            // Los nombres van despues de los valores, en la misma memoria.
            let mut b = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); (bytes as usize).div_ceil(tam)];
            if b.is_empty() || PdhGetFormattedCounterArrayW(self.1, PDH_FMT_DOUBLE, &mut bytes, &mut n, Some(b.as_mut_ptr())) != 0 {
                return 0;
            }
            b[..n as usize].iter().map(|v| v.FmtValue.Anonymous.doubleValue).sum::<f64>().clamp(0.0, 100.0) as i32
        }
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe { _ = PdhCloseQuery(self.0) };
    }
}

/// Bytes recibidos y enviados por la conexion a internet desde que arranco.
pub fn trafico() -> Option<(u64, u64)> {
    unsafe {
        let mut i = MIB_IF_ROW2::default();
        if GetBestInterface(u32::from_ne_bytes([8, 8, 8, 8]), &mut i.InterfaceIndex) != 0 || GetIfEntry2(&mut i).is_err() {
            return None;
        }
        Some((i.InOctets, i.OutOctets))
    }
}

// ---------- privacidad ----------

fn subclaves(base: &str) -> Vec<String> {
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(base), None, KEY_READ, &mut k).is_err() {
            return Vec::new();
        }
        let mut v = Vec::new();
        loop {
            let mut b = [0u16; 256];
            let mut n = 256;
            if RegEnumKeyExW(k, v.len() as u32, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None).is_err() {
                break;
            }
            v.push(String::from_utf16_lossy(&b[..n as usize]));
        }
        _ = RegCloseKey(k);
        v
    }
}

fn numero(clave: &str, valor: PCWSTR) -> Option<u64> {
    let (mut v, mut n) = (0u64, 8u32);
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(clave), valor, RRF_RT_REG_QWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)) };
    r.is_ok().then_some(v)
}

/// "C:#Apps#Discord.exe" o "Fabricante.App_abc123" a un nombre corto.
fn nombre_de_clave(k: &str) -> String {
    let n = k.rsplit('#').next().unwrap_or(k);
    let n = n.strip_suffix(".exe").unwrap_or(n);
    n.split('_').next().unwrap_or(n).rsplit('.').next().unwrap_or(n).to_string()
}

/// Apps que ahora usan "microphone", "webcam" o "location", segun el registro de permisos de Windows.
pub fn usando(permiso: &str) -> String {
    let base = format!(r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\{permiso}");
    let clasicas = format!(r"{base}\NonPackaged");
    let mut v: Vec<_> = [&base, &clasicas]
        .into_iter()
        .flat_map(|b| subclaves(b).into_iter().map(move |k| (format!(r"{b}\{k}"), k)))
        .filter(|(c, _)| numero(c, w!("LastUsedTimeStart")).is_some_and(|x| x > 0) && numero(c, w!("LastUsedTimeStop")) == Some(0))
        .map(|(_, k)| nombre_de_clave(&k))
        .collect();
    if permiso == "microphone" {
        // Las grabadoras de Windows no quedan en ese registro: se ven porque estan grabando.
        v.extend(sesiones(eCapture).unwrap_or_default().into_iter().filter(|(_, activa, _)| *activa).map(|(exe, _, _)| nombre_de_exe(&exe)));
    }
    v.sort();
    v.dedup();
    v.join(", ")
}

// ---------- iniciar con Windows ----------

const CLAVE_INICIO: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");

pub fn inicia_con_windows() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, CLAVE_INICIO, w!("BarraShitakoi"), RRF_RT_REG_SZ, None, None, None) }.is_ok()
}

/// La tarea programada arranca apenas se inicia sesion, antes que los demas programas.
/// La clave de siempre queda de respaldo; si las dos la abren, la segunda copia se cierra sola.
/// La tarea se crea o se borra en otro hilo: tarda un poco.
pub fn iniciar_con_windows(si: bool) -> Option<std::thread::JoinHandle<()>> {
    let exe = std::env::current_exe().ok()?;
    unsafe {
        if si {
            let t = HSTRING::from(format!("\"{}\"", exe.display()));
            _ = RegSetKeyValueW(HKEY_CURRENT_USER, CLAVE_INICIO, w!("BarraShitakoi"), REG_SZ.0, Some(t.as_ptr() as _), (t.len() as u32 + 1) * 2);
        } else {
            _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, CLAVE_INICIO, w!("BarraShitakoi"));
        }
    }
    Some(std::thread::spawn(move || {
        use std::os::windows::process::CommandExt;
        let tarea = |a: &[&std::ffi::OsStr]| {
            _ = std::process::Command::new("schtasks.exe").args(a).creation_flags(CREATE_NO_WINDOW.0).output();
        };
        if !si {
            return tarea(&["/Delete", "/TN", "BarraShitakoi", "/F"].map(AsRef::as_ref));
        }
        let de = |k| std::env::var(k).unwrap_or_default();
        let xml = xml_de_tarea(&format!(r"{}\{}", de("USERDOMAIN"), de("USERNAME")), &exe.to_string_lossy());
        let archivo = std::env::temp_dir().join("barra-shitakoi-tarea.xml");
        // schtasks lo pide en UTF-16 con marca de orden.
        let datos: Vec<u8> = std::iter::once(0xFEFF).chain(xml.encode_utf16()).flat_map(u16::to_le_bytes).collect();
        if std::fs::write(&archivo, datos).is_ok() {
            tarea(&["/Create".as_ref(), "/TN".as_ref(), "BarraShitakoi".as_ref(), "/F".as_ref(), "/XML".as_ref(), archivo.as_os_str()]);
            _ = std::fs::remove_file(archivo);
        }
    }))
}

fn xml_de_tarea(usuario: &str, exe: &str) -> String {
    let e = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let (usuario, exe) = (e(usuario), e(exe));
    // Prioridad 4: la que trae por defecto una tarea es mas baja que la de un programa comun.
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?><Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task"><Triggers><LogonTrigger><UserId>{usuario}</UserId></LogonTrigger></Triggers><Principals><Principal id="A"><UserId>{usuario}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals><Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>4</Priority></Settings><Actions Context="A"><Exec><Command>{exe}</Command></Exec></Actions></Task>"#
    )
}

/// Anio, mes y dia de hoy.
pub fn hoy() -> (i32, i32, i32) {
    let t = unsafe { GetLocalTime() };
    (t.wYear as i32, t.wMonth as i32, t.wDay as i32)
}

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn miniatura_conserva_proporcion() {
        let r = RECT { left: 10, top: 10, right: 190, bottom: 114 };
        assert_eq!(encajar(1920, 1080, r), RECT { left: 10, top: 11, right: 190, bottom: 112 });
        assert_eq!(encajar(100, 50, r), RECT { left: 50, top: 37, right: 150, bottom: 87 });
    }

    #[test]
    fn la_tarea_escapa_la_ruta() {
        let x = xml_de_tarea(r"PC\Ana", r"C:\A & B\barra.exe");
        assert!(x.contains(r"<Command>C:\A &amp; B\barra.exe</Command>") && x.matches(r"<UserId>PC\Ana</UserId>").count() == 2);
    }

    #[test]
    fn familia_de_las_apps_de_la_store() {
        let r = r"C:\Program Files\WindowsApps\Microsoft.ScreenSketch_11.2_x64__8wekyb3d8bbwe\SnippingTool\SnippingTool.exe";
        assert_eq!(familia_de_exe(r).as_deref(), Some("Microsoft.ScreenSketch_8wekyb3d8bbwe!"));
        assert_eq!(familia_de_exe(r"C:\zen.exe"), None);
    }

    #[test]
    fn nombres_de_permisos() {
        assert_eq!(nombre_de_clave("C:#Apps#Discord.exe"), "Discord");
        assert_eq!(nombre_de_clave("Microsoft.WindowsCamera_8wekyb3d8bbwe"), "WindowsCamera");
    }

    #[test]
    fn iconos_quedan_premultiplicados() {
        let mut directo = [200, 100, 50, 128];
        super::corregir_pixeles(&mut directo);
        assert_eq!(directo, [25, 50, 100, 128]);
        let mut listo = [10, 20, 30, 128];
        super::corregir_pixeles(&mut listo);
        assert_eq!(listo, [30, 20, 10, 128]);
        let mut sin_alfa = [1, 2, 3, 0];
        super::corregir_pixeles(&mut sin_alfa);
        assert_eq!(sin_alfa, [3, 2, 1, 255]);
    }

    #[test]
    fn finaliza_solo_lo_suyo() {
        let igual: fn(&str, &str) -> bool = |a, b| a.eq_ignore_ascii_case(b);
        let dir = std::env::temp_dir().join(format!("shitakoi-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let de_windows = format!(r"{}\System32\ping.exe", std::env::var("SystemRoot").unwrap());
        let abrir = |exe: &str| std::process::Command::new(exe).args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let [uno, otro] = ["shitakoi-uno.exe", "shitakoi-otro.exe"].map(|n| dir.join(n).to_str().unwrap().to_string());
        std::fs::copy(&de_windows, &uno).unwrap();
        std::fs::copy(&de_windows, &otro).unwrap();
        assert!(!se_puede_finalizar(&[], &uno, igual));
        let (mut a, mut b, mut c) = (abrir(&uno), abrir(&otro), abrir(&de_windows));
        assert!(se_puede_finalizar(&[], &uno, igual));
        assert!(!se_puede_finalizar(&[], &de_windows, igual) && !se_puede_finalizar(&[], "", igual));
        finalizar(&[], &uno, igual);
        a.wait().unwrap();
        let siguen = b.try_wait().unwrap().is_none() && c.try_wait().unwrap().is_none();
        (_, _) = (b.kill(), c.kill());
        (_, _) = (b.wait(), c.wait());
        _ = std::fs::remove_dir_all(&dir);
        assert!(siguen);
    }

    #[test]
    fn finaliza_por_su_ventana() {
        let titulo = format!("Prueba Shitakoi {}", std::process::id());
        // Una ventana que nunca se muestra.
        let orden = format!("Add-Type -AssemblyName System.Windows.Forms; $f=New-Object Windows.Forms.Form; $f.Text='{titulo}'; $null=$f.Handle; [Windows.Forms.Application]::Run()");
        let mut p = std::process::Command::new("powershell").args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &orden]).spawn().unwrap();
        let v = (0..150).find_map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(100));
            unsafe { FindWindowW(None, &HSTRING::from(&*titulo)) }.ok()
        });
        let Some(v) = v else {
            _ = p.kill();
            panic!("no aparecio la ventana");
        };
        let igual: fn(&str, &str) -> bool = |a, b| a.eq_ignore_ascii_case(b);
        assert!(se_puede_finalizar(&[v.0 as isize], "", igual));
        finalizar(&[v.0 as isize], "", igual);
        assert_eq!(p.wait().unwrap().code(), Some(1));
        // El escritorio es del Explorador: nunca se ofrece.
        if let Ok(e) = unsafe { FindWindowW(w!("Progman"), None) } {
            assert!(!se_puede_finalizar(&[e.0 as isize], "", igual));
        }
    }

    #[test]
    fn pagina_del_administrador() {
        let p = |j, v| con_pagina(j, v).unwrap();
        assert_eq!(p(r#"{"A":{"B":1},"C":2}"#, Some("1")), (r#"{"DefaultStartPage":1,"A":{"B":1},"C":2}"#.into(), None));
        assert_eq!(p(r#"{"DefaultStartPage":1,"A":{"B":1}}"#, None), (r#"{"A":{"B":1}}"#.into(), Some("1".into())));
        assert_eq!(p(r#"{"A":1,"DefaultStartPage":5,"C":2}"#, Some("1")), (r#"{"DefaultStartPage":1,"A":1,"C":2}"#.into(), Some("5".into())));
        assert_eq!(p(r#"{"A":1,"DefaultStartPage":1}"#, None).0, r#"{"A":1}"#);
        assert_eq!(p("{}", Some("1")).0, r#"{"DefaultStartPage":1}"#);
        assert!(con_pagina("roto", None).is_none());
    }
}
