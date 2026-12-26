//! Iconos de la bandeja. Las apps le hablan a la ventana "Shell_TrayWnd" que encuentran primero:
//! ponemos una propia adelante, anotamos cada icono y reenviamos todo a la de Windows, que sigue completa.
use crate::sistema::{self, Icono};
use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, GUID, w};

#[derive(Clone, Default)]
pub struct Registro {
    ventana: isize,
    id: u32,
    guid: Option<[u8; 16]>,
    mensaje: u32,
    version: u32,
    oculto: bool,
    pub nombre: String,
    pub icono: Option<Icono>,
    /// Solo en los que encontro `buscar_faltantes`: no se sabe que mensaje espera la app.
    exe: String,
    /// Archivo del programa, para recordar cuales quedan a la vista.
    pub app: String,
}

/// Lo que manda Shell_NotifyIcon, ya leido.
#[derive(Debug, Default, PartialEq)]
struct Aviso {
    accion: u32,
    ventana: isize,
    id: u32,
    banderas: u32,
    mensaje: u32,
    icono: isize,
    nombre: String,
    estado: u32,
    mascara: u32,
    version: u32,
    guid: [u8; 16],
}

/// Volumen, red y bateria de Windows: la barra ya tiene los suyos.
const REPETIDOS: [GUID; 3] = [
    GUID::from_u128(0x7820ae73_23e3_4229_82c1_e41cb67d5b9c),
    GUID::from_u128(0x7820ae74_23e3_4229_82c1_e41cb67d5b9c),
    GUID::from_u128(0x7820ae75_23e3_4229_82c1_e41cb67d5b9c),
];

static ICONOS: Mutex<Vec<Registro>> = Mutex::new(Vec::new());
static PROPIA: AtomicIsize = AtomicIsize::new(0);
static AL_CAMBIAR: OnceLock<fn()> = OnceLock::new();

/// Los datos vienen de otros programas: se lee solo lo que entra en el bloque recibido.
fn leer(b: &[u8]) -> Option<Aviso> {
    let n = |p: usize| b.get(p..p + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()));
    if n(0)? != 0x3475_3423 {
        return None;
    }
    // El resto es NOTIFYICONDATAW con identificadores de 32 bits, a partir del byte 8.
    let c = |p: usize| n(8 + p).unwrap_or(0);
    let tip: Vec<u16> = b.get(32..288).unwrap_or(&[]).chunks_exact(2).map(|x| u16::from_le_bytes([x[0], x[1]])).take_while(|x| *x != 0).collect();
    Some(Aviso {
        accion: n(4)?,
        ventana: n(12)? as i32 as isize,
        id: n(16)?,
        banderas: n(20)?,
        mensaje: c(16),
        icono: c(20) as i32 as isize,
        nombre: String::from_utf16_lossy(&tip),
        estado: c(280),
        mascara: c(284),
        version: c(800),
        guid: b.get(944..960).and_then(|g| g.try_into().ok()).unwrap_or_default(),
    })
}

fn anotar(lista: &mut Vec<Registro>, a: Aviso, dibujar: impl Fn(isize) -> Option<Icono>) {
    let tiene = |f: NOTIFY_ICON_DATA_FLAGS| a.banderas & f.0 != 0;
    let guid = tiene(NIF_GUID).then_some(a.guid);
    let lugar = lista.iter().position(|r| if guid.is_some() { r.guid == guid } else { r.ventana == a.ventana && r.id == a.id });
    if guid.is_some() && lugar.is_none() {
        // El mismo icono que se habia encontrado sin saber su identificador.
        lista.retain(|r| r.exe.is_empty() || r.ventana != a.ventana);
    }
    match NOTIFY_ICON_MESSAGE(a.accion) {
        NIM_ADD | NIM_MODIFY => {
            let i = lugar.unwrap_or_else(|| {
                lista.push(Registro { guid, ..Default::default() });
                lista.len() - 1
            });
            let r = &mut lista[i];
            (r.ventana, r.id) = (a.ventana, a.id);
            if tiene(NIF_MESSAGE) {
                r.mensaje = a.mensaje;
            }
            if tiene(NIF_ICON) {
                r.icono = dibujar(a.icono);
            }
            if tiene(NIF_TIP) {
                r.nombre = a.nombre;
            }
            if tiene(NIF_STATE) && a.mascara & NIS_HIDDEN.0 != 0 {
                r.oculto = a.estado & NIS_HIDDEN.0 != 0;
            }
        }
        NIM_DELETE => _ = lugar.map(|i| lista.remove(i)),
        NIM_SETVERSION => {
            if let Some(i) = lugar {
                lista[i].version = a.version;
            }
        }
        _ => {}
    }
}

fn original() -> Option<HWND> {
    let mut anterior = None;
    while let Ok(v) = unsafe { FindWindowExW(None, anterior, w!("Shell_TrayWnd"), None) } {
        if v.0 as isize != PROPIA.load(Relaxed) {
            return Some(v);
        }
        anterior = Some(v);
    }
    None
}

unsafe extern "system" fn mensajes(v: HWND, m: u32, wp: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let mut agregado = false;
        if m == WM_COPYDATA && l.0 != 0 {
            let c = &*(l.0 as *const COPYDATASTRUCT);
            if c.dwData == 1
                && !c.lpData.is_null()
                && let Some(a) = leer(std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize))
            {
                agregado = a.accion == NIM_ADD.0;
                anotar(&mut ICONOS.lock().unwrap(), a, |h| sistema::icono_de_hicon(HICON(h as _)));
                if let Some(f) = AL_CAMBIAR.get() {
                    f();
                }
            }
        }
        if !matches!(m, WM_COPYDATA | WM_COMMAND | WM_SYSCOMMAND | WM_USER..=0xBFFF) {
            return DefWindowProcW(v, m, wp, l);
        }
        let Some(o) = original() else { return LRESULT(agregado as isize) };
        if !InSendMessage().as_bool() {
            _ = PostMessageW(Some(o), m, wp, l);
            return LRESULT(0);
        }
        let mut r = 0;
        SendMessageTimeoutW(o, m, wp, l, SMTO_ABORTIFHUNG, 2000, Some(&mut r));
        // Windows rechaza un icono que ya tenia. Para la app salio bien.
        LRESULT(if agregado { 1 } else { r as isize })
    }
}

/// Hilo propio. Si el Explorador se cae, quita su ventana y la vuelve a crear cuando regresa.
pub fn escuchar(al_cambiar: fn()) {
    _ = AL_CAMBIAR.set(al_cambiar);
    unsafe {
        let c = WNDCLASSW { lpfnWndProc: Some(mensajes), lpszClassName: w!("Shell_TrayWnd"), ..Default::default() };
        RegisterClassW(&c);
        let creada = RegisterWindowMessageW(w!("TaskbarCreated"));
        SetTimer(None, 0, 250, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
            if m.message != WM_TIMER {
                continue;
            }
            let propia = HWND(PROPIA.load(Relaxed) as _);
            match (original().is_some(), propia.is_invalid()) {
                (true, true) => {
                    let Ok(v) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST, c.lpszClassName, None, WS_POPUP, 0, 0, 0, 0, None, None, None, None)
                    else {
                        continue;
                    };
                    PROPIA.store(v.0 as isize, Relaxed);
                    _ = ChangeWindowMessageFilterEx(v, WM_COPYDATA, MSGFLT_ALLOW, None);
                    adelante(v);
                    // Las apps responden a este aviso volviendo a mandar sus iconos.
                    _ = SendNotifyMessageW(HWND_BROADCAST, creada, WPARAM(0), LPARAM(0));
                }
                (false, false) => {
                    PROPIA.store(0, Relaxed);
                    ICONOS.lock().unwrap().clear();
                    _ = DestroyWindow(propia);
                }
                (true, false) if FindWindowW(c.lpszClassName, None).ok() != Some(propia) => adelante(propia),
                _ => {}
            }
        }
    }
}

/// Deja que Windows reciba de primera mano lo que pide esta misma app: a traves de la ventana propia no le llega.
pub fn sin_intermediario(f: impl FnOnce()) {
    let v = HWND(PROPIA.load(Relaxed) as _);
    if v.is_invalid() {
        return f();
    }
    unsafe { _ = SetWindowPos(v, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
    f();
    adelante(v);
}

fn adelante(v: HWND) {
    unsafe { _ = SetWindowPos(v, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
}

fn guid(b: &[u8; 16]) -> GUID {
    GUID::from_values(
        u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
        u16::from_le_bytes([b[4], b[5]]),
        u16::from_le_bytes([b[6], b[7]]),
        b[8..].try_into().unwrap(),
    )
}

/// Algunas apps, como Spotify, no repiten su icono cuando la barra arranca despues que ellas.
/// Windows si los recuerda: se le pregunta ventana por ventana. Tarda unos 100 ms, usar en un hilo propio.
pub fn buscar_faltantes(lado: i32) {
    unsafe extern "system" fn cada(v: HWND, salida: LPARAM) -> BOOL {
        unsafe { (*(salida.0 as *mut Vec<HWND>)).push(v) };
        true.into()
    }
    let pid = |v: HWND| {
        let mut p = 0;
        unsafe { GetWindowThreadProcessId(v, Some(&mut p)) };
        p
    };
    let mut ventanas: Vec<HWND> = Vec::new();
    unsafe { _ = EnumWindows(Some(cada), LPARAM(&mut ventanas as *mut _ as isize)) };
    let mut listos: Vec<u32> = ICONOS.lock().unwrap().iter().map(|r| pid(HWND(r.ventana as _))).collect();
    listos.push(std::process::id());
    listos.extend(original().map(pid));
    for v in ventanas {
        let p = pid(v);
        if listos.contains(&p) {
            continue;
        }
        // shortcut: prueba los numeros de icono 0 a 12, ampliar si falta alguna app
        let id = (0..=12).find(|&id| {
            let n = NOTIFYICONIDENTIFIER { cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32, hWnd: v, uID: id, ..Default::default() };
            unsafe { Shell_NotifyIconGetRect(&n) }.is_ok()
        });
        let Some(id) = id else { continue };
        let exe = sistema::exe_de(p);
        let icono = sistema::icono(&exe, lado);
        let mut l = ICONOS.lock().unwrap();
        // Mientras se buscaba pudo llegar solo.
        if !exe.is_empty() && !l.iter().any(|r| r.ventana == v.0 as isize) {
            l.push(Registro { ventana: v.0 as isize, id, nombre: sistema::nombre_de_exe(&exe), icono, exe, ..Default::default() });
            listos.push(p);
        }
    }
    if let Some(f) = AL_CAMBIAR.get() {
        f();
    }
}

/// Los que se pueden mostrar ahora. Quita los de programas que ya se cerraron.
pub fn iconos() -> Vec<Registro> {
    let mut l = ICONOS.lock().unwrap();
    l.retain(|r| unsafe { IsWindow(Some(HWND(r.ventana as _))) }.as_bool());
    for r in l.iter_mut().filter(|r| r.app.is_empty()) {
        let mut p = 0;
        unsafe { GetWindowThreadProcessId(HWND(r.ventana as _), Some(&mut p)) };
        r.app = sistema::exe_de(p).rsplit('\\').next().unwrap_or_default().to_lowercase();
    }
    l.iter().filter(|r| !r.oculto && r.icono.is_some() && !r.guid.is_some_and(|g| REPETIDOS.contains(&guid(&g)))).cloned().collect()
}

/// Repite para la app lo que mandaria Windows con un clic en su icono.
pub fn clic(r: &Registro, derecho: bool) {
    if r.mensaje == 0 {
        // Abrir de nuevo una app que ya esta en marcha le hace mostrar su ventana.
        if !r.exe.is_empty() {
            sistema::abrir(&r.exe);
        }
        return;
    }
    let p = sistema::cursor();
    let v = HWND(r.ventana as _);
    let mandar = |evento: u32| {
        let (wp, l) = if r.version >= NOTIFYICON_VERSION_4 {
            ((p.x as u16 as usize) | (p.y as u16 as usize) << 16, (evento & 0xFFFF) | r.id << 16)
        } else {
            (r.id as usize, evento)
        };
        unsafe { _ = SendNotifyMessageW(v, r.mensaje, WPARAM(wp), LPARAM(l as isize)) };
    };
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(v, Some(&mut pid));
        // Sin este permiso, el menu de la app se abre atras o no se cierra.
        _ = AllowSetForegroundWindow(pid);
    }
    if derecho {
        mandar(WM_RBUTTONDOWN);
        mandar(WM_RBUTTONUP);
        if r.version >= NOTIFYICON_VERSION {
            mandar(WM_CONTEXTMENU);
        }
    } else {
        mandar(WM_LBUTTONDOWN);
        mandar(WM_LBUTTONUP);
        if r.version >= NOTIFYICON_VERSION {
            mandar(NIN_SELECT);
        }
    }
}

pub fn doble_clic(r: &Registro) {
    if r.mensaje == 0 {
        return;
    }
    let l = if r.version >= NOTIFYICON_VERSION_4 { WM_LBUTTONDBLCLK | r.id << 16 } else { WM_LBUTTONDBLCLK };
    unsafe { _ = SendNotifyMessageW(HWND(r.ventana as _), r.mensaje, WPARAM(r.id as usize), LPARAM(l as isize)) };
}

/// Cuanto esperar un segundo clic: algunas apps solo se abren con doble clic.
pub fn espera_doble() -> Duration {
    Duration::from_millis(unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() } as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bloque(accion: u32, banderas: u32) -> Vec<u8> {
        let mut b = vec![0u8; 964];
        let mut pon = |p: usize, v: u32| b[p..p + 4].copy_from_slice(&v.to_le_bytes());
        pon(0, 0x3475_3423);
        pon(4, accion);
        pon(12, 77);
        pon(16, 5);
        pon(20, banderas);
        pon(24, 0x401);
        pon(808, 4);
        b[32..36].copy_from_slice(&[b'H', 0, b'i', 0]);
        b
    }

    #[test]
    fn anota_iconos_y_soporta_datos_cortados() {
        let mut l = Vec::new();
        let todo = (NIF_MESSAGE | NIF_ICON | NIF_TIP).0;
        let mut va = |b: &[u8]| {
            if let Some(a) = leer(b) {
                anotar(&mut l, a, |_| Some(Icono::new(1, 1)));
            }
            l.iter().map(|r| (r.ventana, r.id, r.mensaje, r.version, r.nombre.clone())).collect::<Vec<_>>()
        };
        assert_eq!(va(&bloque(NIM_ADD.0, todo)), [(77, 5, 0x401, 0, "Hi".into())]);
        assert_eq!(va(&bloque(NIM_SETVERSION.0, 0))[0].3, 4);
        assert_eq!(va(&bloque(NIM_ADD.0, todo)).len(), 1);
        for n in 0..964 {
            leer(&bloque(NIM_ADD.0, todo)[..n]);
        }
        assert_eq!(leer(&[0; 964]), None);
        assert!(va(&bloque(NIM_DELETE.0, 0)).is_empty());
        // Uno encontrado por su cuenta se completa con lo que mande la app, sin repetirse.
        l.push(Registro { ventana: 77, id: 5, exe: "x.exe".into(), ..Default::default() });
        anotar(&mut l, leer(&bloque(NIM_MODIFY.0, NIF_MESSAGE.0)).unwrap(), |_| None);
        assert_eq!((l.len(), l[0].mensaje), (1, 0x401));
        anotar(&mut l, leer(&bloque(NIM_ADD.0, NIF_GUID.0)).unwrap(), |_| None);
        assert_eq!((l.len(), l[0].exe.as_str()), (1, ""));
    }
}
