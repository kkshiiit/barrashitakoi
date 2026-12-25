fn main() {
    slint_build::compile("ui/barra.slint").unwrap();
    // El icono y los datos que muestra Windows en Propiedades.
    let mut r = winresource::WindowsResource::new();
    r.set_icon("dibujos/barra.ico").set("ProductName", "Barra Shitakoi").set("FileDescription", "Barra Shitakoi").set("LegalCopyright", "2026 kkshiiit, licencia MIT");
    r.compile().unwrap();
}
