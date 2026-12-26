<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/media/banner-oscuro.png">
  <img src="docs/media/banner.png" alt="Barra Shitakoi, una app de Shitakoi 下恋: otra barra, otro Inicio y otro Alt + Tab para Windows 11" width="100%">
</picture>

<br>

[![Última versión](https://img.shields.io/github/v/release/kkshiiit/barrashitakoi?label=versi%C3%B3n&style=flat-square&color=d7263d)](https://github.com/kkshiiit/barrashitakoi/releases/latest)
[![Descargas](https://img.shields.io/github/downloads/kkshiiit/barrashitakoi/total?label=descargas&style=flat-square&color=1b1b1b)](https://github.com/kkshiiit/barrashitakoi/releases)
[![Pruebas](https://img.shields.io/github/actions/workflow/status/kkshiiit/barrashitakoi/build.yml?branch=main&label=pruebas&style=flat-square)](https://github.com/kkshiiit/barrashitakoi/actions/workflows/build.yml)
[![Windows 11](https://img.shields.io/badge/Windows-11-0078D4?style=flat-square)](#instalar)

<b>Español</b> · <a href="README.en.md">English</a>

**Otra barra de tareas, otro menú Inicio y otro Alt + Tab para Windows 11.**<br>
Livianos, hechos en Rust. La barra de Windows vuelve sola cuando cerrás esta.

<a href="https://github.com/kkshiiit/barrashitakoi/releases/latest/download/BarraShitakoi-Instalador.exe"><img src="https://img.shields.io/badge/Descargar-Instalador-d7263d?style=for-the-badge" alt="Descargar el instalador de Barra Shitakoi" height="44"></a>

<sub>Proyecto independiente. No es de Microsoft ni está aprobado por Microsoft.</sub><br><br>
<a href="https://slint.dev"><img src="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png" alt="Made with Slint" height="64"></a>

</div>

---

<p align="center"><img src="docs/media/barra-oscuro.png" alt="La barra: sello de Inicio, medidores, música, apps, bandeja y hora" width="100%"></p>
<p align="center"><img src="docs/media/menu-oscuro.png" alt="Menú Inicio con buscador y apps ancladas" width="46%"></p>

## Contenido

- [Instalar](#instalar)
- [Uso](#uso)
- [Qué hace](#qué-hace)
- [Juegos](#juegos)
- [Privacidad](#privacidad)
- [Desinstalar](#desinstalar)
- [Para desarrollar](#para-desarrollar)
- [Apoyar](#apoyar)
- [Autor](#autor)
- [Licencia](#licencia)

## Instalar

Necesitás Windows 11 de 64 bits. No hace falta ser administrador.

1. Descargá [`BarraShitakoi-Instalador.exe`](https://github.com/kkshiiit/barrashitakoi/releases/latest/download/BarraShitakoi-Instalador.exe) y abrilo.
2. **Windows SmartScreen va a avisar** porque el archivo no está firmado: tocá "Más información" y "Ejecutar de todas formas".
3. Elegí si querés que se abra al iniciar Windows y terminá la instalación.

¿Preferís no instalar nada? Usá [`BarraShitakoi.exe`](https://github.com/kkshiiit/barrashitakoi/releases/latest/download/BarraShitakoi.exe): se abre y listo. Las notas de cada versión traen el SHA-256 de los dos archivos, para comprobar que son los originales.

Para actualizar, abrí el instalador nuevo. Cierra la barra, la reemplaza y conserva lo que tenías configurado.

## Uso

- **Tecla Windows** o clic en el sello: menú Inicio. Escribí para buscar.
- **Clic derecho** en una app: más acciones, como anclarla, abrirla como administrador o finalizar la tarea.
- **Arrastrar**: ordena las apps de la barra, las ancladas y los ajustes rápidos.
- **Alt + Tab**: cambia de ventana con miniaturas.
- **Pasar el mouse por una app**: muestra sus ventanas. Clic para ir a una, X para cerrarla.
- **Tapa del disco**: clic para pausar. Con la rueda cambiás el volumen de esa app.
- **Nombre de la canción**: abre el panel de música. Arrastrá la línea para ir al minuto que quieras.
- **CPU, RAM o GPU**: abren el Administrador de tareas en Rendimiento.
- **Íconos ocultos** (la flecha): ahí elegís cuáles quedan siempre en la barra.
- **Editar**, en el menú Inicio: quitá, agregá y ordená las ancladas. En Todas las apps y en la búsqueda, la chinche ancla con un clic.
- **Opciones**: abajo en el menú Inicio.
- **Volver a Windows**: también en el menú Inicio. Cierra esta barra y muestra la original.

## Qué hace

<table>
  <tr>
    <td width="50%" align="center"><img src="docs/media/ajustes-oscuro.png" alt="Ajustes rápidos con volumen por app" width="300"></td>
    <td width="50%" align="center"><img src="docs/media/opciones-oscuro.png" alt="Opciones de la barra" width="300"></td>
  </tr>
  <tr>
    <td><b>Ajustes rápidos.</b> Elegís hasta 9 accesos de 14, y lo prendido se ve de un vistazo. Abajo están el volumen de cada app y la salida de audio.</td>
    <td><b>Opciones.</b> Tema claro, oscuro o el de Windows, con los colores Shitakoi o el acento de tu Windows. Tres tamaños de barra y formato del reloj. Prendés solo lo que querés ver: CPU, RAM, GPU, internet o música.</td>
  </tr>
  <tr>
    <td align="center"><img src="docs/media/musica-oscuro.png" alt="Panel de música" width="300"></td>
    <td align="center"><img src="docs/media/calendario-oscuro.png" alt="Calendario" width="300"></td>
  </tr>
  <tr>
    <td><b>Música.</b> Muestra lo que suena, con tapa y botones. La línea se arrastra para elegir el minuto.</td>
    <td><b>Calendario.</b> Se abre desde la hora.</td>
  </tr>
</table>

### Tu ícono de Inicio

<p align="center"><img src="docs/media/dibujos.gif" alt="Los dibujos animados: sello, koi, shiitake, gato, oni, daruma, kitsune, ramen, sakura, onibi, ola, onigiri y farol" width="88%"></p>

Hay 13 dibujos animados, y también podés usar tus imágenes y GIF, con recorte cuadrado, redondo o completo. Lo que borrás se puede recuperar.

### Tema claro

<p align="center"><img src="docs/media/barra-claro.png" alt="La barra en tema claro" width="100%"></p>
<p align="center"><img src="docs/media/menu-claro.png" alt="Menú Inicio en tema claro" width="46%"></p>

## Juegos

Para usar la tecla Windows y Alt + Tab, la barra le pide a Windows que le avise de esas teclas. Con un juego a pantalla completa, o con VALORANT o el cliente de Riot abiertos, **ese aviso se apaga solo** y las dos teclas vuelven a ser las de Windows.

La barra no entra en otros programas ni cambia archivos de Windows.

## Privacidad

- **No recopila ni envía datos.** No tiene cuenta, publicidad ni estadísticas, y no se conecta a internet, tampoco para buscar actualizaciones.
- La música, la CPU, la RAM y lo demás se leen solo en tu PC, para mostrarlos.
- No guarda lo que escribís. Solo usa la tecla Windows y Alt + Tab.
- Tu configuración y tus imágenes quedan en tu PC, en `%USERPROFILE%\.barra-shitakoi`.

El detalle está en [PRIVACY.md](PRIVACY.md).

## Desinstalar

Configuración de Windows > Aplicaciones > Aplicaciones instaladas > **Barra Shitakoi** > Desinstalar. Se cierra la barra, vuelve la de Windows y se borra el arranque automático.

Tu configuración y tus imágenes no se borran. Si no las querés, borrá la carpeta `%USERPROFILE%\.barra-shitakoi`.

**¿Quedaste sin barra?** No debería pasar: otro proceso vigila y devuelve la original si esta falla. Si pasa igual, abrí el Administrador de tareas con Ctrl + Shift + Esc y reiniciá el Explorador de Windows.

## Para desarrollar

```
src/          Programa en Rust: main (lógica), sistema (llamadas a Windows), bandeja, galería, imagen, colores y config
ui/           Interfaz en Slint
dibujos/      Dibujos animados, sello y el script que los genera
instalador/   Instalador de Inno Setup y su prueba
docs/         Notas de versión e imágenes
```

Hacen falta [Rust](https://rustup.rs) al día y las herramientas de C++ de Visual Studio.

```powershell
cargo test
```

```powershell
cargo build --release
```

GitHub Actions corre las pruebas en cada cambio. También instala, actualiza y desinstala la barra en un Windows limpio.

**Lo que falta probar:** se usó a diario en una sola PC. Si tenés varios monitores u otra escala y algo se ve mal, abrí un [issue](https://github.com/kkshiiit/barrashitakoi/issues).

## Apoyar

Barra Shitakoi es **gratis, sin publicidad y con todo el código a la vista**. Si te sirve, podés invitar un cafecito:

<a href="https://cafecito.app/kkshiiit"><img src="https://img.shields.io/badge/Invitar_un_cafecito-%E2%98%95-ffc93c?style=for-the-badge" alt="Invitar un cafecito" height="40"></a>

También ayuda dejar una ⭐ en el repo.

## Autor

Hecho por **[kkshiiit](https://github.com/kkshiiit)**.

[![TikTok](https://img.shields.io/badge/TikTok-@kkshiiitt-000000?style=for-the-badge&logo=tiktok&logoColor=white)](https://www.tiktok.com/@kkshiiitt)
[![Instagram](https://img.shields.io/badge/Instagram-@kkshiii.t-E4405F?style=for-the-badge&logo=instagram&logoColor=white)](https://www.instagram.com/kkshiii.t)
[![YouTube](https://img.shields.io/badge/YouTube-@kkshiii.t-FF0000?style=for-the-badge&logo=youtube&logoColor=white)](https://www.youtube.com/@kkshiii.t)

Barra Shitakoi es una app de **Shitakoi 下恋**, apps chiquitas hechas con cuidado.

[![Shitakoi en TikTok](https://img.shields.io/badge/TikTok-@shitakoiapps-d7263d?style=for-the-badge&logo=tiktok&logoColor=white)](https://www.tiktok.com/@shitakoiapps)
[![Shitakoi en Instagram](https://img.shields.io/badge/Instagram-@shitakoiapps-d7263d?style=for-the-badge&logo=instagram&logoColor=white)](https://www.instagram.com/shitakoiapps)
[![Shitakoi en X](https://img.shields.io/badge/X-@shitakoiapps-d7263d?style=for-the-badge&logo=x&logoColor=white)](https://x.com/shitakoiapps)

## Licencia

Licencia [MIT](LICENSE): podés usarla, modificarla y compartirla. Se entrega tal cual, sin garantías.

La interfaz usa [Slint](https://slint.dev) con su licencia gratuita para apps de escritorio. Todas las librerías y sus licencias están en [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

Windows es una marca de Microsoft y VALORANT es una marca de Riot Games. Este proyecto es independiente: no tiene relación con esas empresas ni cuenta con su aprobación. Los íconos de las capturas son de sus dueños.

---

<p align="center">
  <b>Por Shitakoi 下恋</b><br>
  <sub>侘び寂び: lo simple e imperfecto también es lindo.</sub>
</p>
