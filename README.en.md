<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/media/banner-oscuro.png">
  <img src="docs/media/banner.png" alt="Barra Shitakoi, an app by Shitakoi 下恋: another taskbar, Start menu and Alt + Tab for Windows 11" width="100%">
</picture>

<br>

<a href="README.md">Español</a> · <b>English</b>

**Another taskbar, Start menu and Alt + Tab for Windows 11.**<br>
Lightweight, written in Rust. The Windows taskbar comes back by itself when you close this one.

<a href="https://github.com/kkshiiit/barrashitakoi/releases/latest/download/BarraShitakoi-Instalador.exe"><img src="https://img.shields.io/badge/Download-Installer-d7263d?style=for-the-badge" alt="Download the Barra Shitakoi installer" height="44"></a>

<sub>Independent project. Not made or endorsed by Microsoft.</sub><br><br>
<a href="https://slint.dev"><img src="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png" alt="Made with Slint" height="64"></a>

</div>

---

The app itself is in Spanish only.

<p align="center"><img src="docs/media/menu-oscuro.png" alt="Start menu with search and pinned apps" width="46%"></p>

## Install

It needs 64-bit Windows 11. No administrator rights required.

1. Download [`BarraShitakoi-Instalador.exe`](https://github.com/kkshiiit/barrashitakoi/releases/latest/download/BarraShitakoi-Instalador.exe) and open it.
2. **Windows SmartScreen will warn you** because the file is not signed: click "More info", then "Run anyway".
3. Choose whether it opens with Windows and finish.

There is also a portable [`BarraShitakoi.exe`](https://github.com/kkshiiit/barrashitakoi/releases/latest/download/BarraShitakoi.exe). Each release's notes list the SHA-256 of both files.

## What it does

- **Taskbar** on every monitor: pinned and open apps, tray, network, volume and clock, plus optional CPU, RAM, GPU, network speed and current song. Three sizes, instant window previews, and End task on right click.
- **Start menu** with search and pinned apps. It opens with the Windows key.
- **Alt + Tab** with thumbnails.
- **Music panel** with cover and buttons. Drag the line to jump to any minute.
- **Quick settings** you can choose, volume per app and audio output switch.
- **Start icon:** 13 animated drawings, or your own images and GIFs.
- Light, dark or system theme, with the Shitakoi colors or your Windows accent color.

## Games and privacy

The bar asks Windows to notify it about the Windows key and Alt + Tab only. With a full-screen game, or with VALORANT or the Riot client open, that notification turns itself off. It does not inject into other programs, change Windows files, store what you type or connect to the internet. **It does not collect or send any data**: see [PRIVACY.md](PRIVACY.md).

## Uninstall

Windows Settings > Apps > Installed apps > **Barra Shitakoi** > Uninstall. Your settings stay in `%USERPROFILE%\.barra-shitakoi`; delete that folder if you don't want them.

## License

[MIT](LICENSE), provided as is, without warranty. The interface uses [Slint](https://slint.dev) under its royalty-free desktop license. Third-party libraries are listed in [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

Windows is a trademark of Microsoft and VALORANT is a trademark of Riot Games. This independent project is not affiliated with or endorsed by either. Icons in the screenshots belong to their owners.
