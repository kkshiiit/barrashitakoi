# Privacidad

*Vale para Barra Shitakoi 1.1.0 en adelante. Última revisión: 25 de diciembre de 2026.*

**Barra Shitakoi no recopila ni envía datos.** No tiene cuentas, publicidad, estadísticas de uso ni informes de errores. No se conecta a internet, tampoco para buscar actualizaciones: **Buscar una versión nueva** solo abre la página de descargas en tu navegador, cuando lo tocás.

## Qué lee en tu PC

Lo lee para mostrarlo en pantalla:

- Ventanas abiertas, programas instalados y sus íconos.
- Uso de CPU, RAM, GPU y red, batería, volumen y dispositivos de audio.
- La canción que suena, con su tapa, según lo que la app de música le informa a Windows.
- Si alguna app está usando el micrófono o la ubicación. No accede al micrófono ni a la ubicación.
- Las teclas Windows y Alt + Tab, para abrir Inicio y cambiar de ventana. Con ese fin Windows le avisa de cada tecla; las demás se dejan pasar sin guardarlas. El aviso se apaga con juegos.

## Qué guarda

Queda en tu PC, en `%USERPROFILE%\.barra-shitakoi`: opciones, orden, apps ancladas, qué íconos de la bandeja quedan a la vista y las imágenes que elegiste para el ícono de Inicio. Las imágenes borradas pasan a la carpeta `borradas`, para poder recuperarlas.

Si activás el inicio automático, también crea una tarea programada y una entrada de inicio de Windows con tu nombre de usuario de Windows. Al desactivarlo o desinstalar se borran.

Al tocar CPU, RAM o GPU, la barra cambia la página inicial del Administrador de tareas para que abra en Rendimiento, y la repone cuando lo cerrás.

La versión 1.0.0 también contaba, solo en tu PC, cuántas veces abrías cada app. La 1.1.0 ya no lo hace; si venís de esa versión, podés borrar `uso.txt` de esa carpeta.

## Cómo borrar todo

Desinstalá la barra y borrá la carpeta `%USERPROFILE%\.barra-shitakoi`.

## Fuera de la barra

La descarga la hace GitHub, que tiene [su propia política](https://docs.github.com/es/site-policy/privacy-policies/github-general-privacy-statement). Los programas que abrís desde la barra siguen las suyas.

## English

Barra Shitakoi does not collect or send any data. It has no accounts, ads, analytics or crash reports, and it does not connect to the internet, not even for updates. Everything it reads (windows, installed apps, system usage, current song) is shown on screen only. Your settings and chosen images stay in `%USERPROFILE%\.barra-shitakoi`; delete that folder to erase them. Version 1.0.0 also counted, only on your PC, how often you opened each app; 1.1.0 no longer does, and you can delete the leftover `uso.txt`.
