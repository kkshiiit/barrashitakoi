; Instalador para un solo usuario: no pide permisos de administrador.
#ifndef Version
  #define Version "0.0.0"
#endif
#define Exe "BarraShitakoi.exe"

[Setup]
AppId={{6B0B7C0E-6E0F-4B7E-9C53-5B1C9A0E51D2}
AppName=Barra Shitakoi
AppVersion={#Version}
AppVerName=Barra Shitakoi {#Version}
AppPublisher=Shitakoi
AppPublisherURL=https://github.com/kkshiiit/barrashitakoi
VersionInfoVersion={#Version}
DefaultDirName={localappdata}\Programs\BarraShitakoi
DisableDirPage=yes
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; Windows 11
MinVersion=10.0.22000
LicenseFile=..\LICENSE
SetupIconFile=..\dibujos\barra.ico
UninstallDisplayIcon={app}\{#Exe}
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
CloseApplications=no
OutputDir=..\salida
OutputBaseFilename=BarraShitakoi-Instalador

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
es.Inicio=Abrir la barra al iniciar Windows
en.Inicio=Open the bar when Windows starts
es.Abrir=Abrir Barra Shitakoi ahora
en.Abrir=Open Barra Shitakoi now

[Tasks]
; Solo la primera vez: al actualizar se respeta lo elegido en Opciones.
Name: inicio; Description: "{cm:Inicio}"; Check: EsPrimeraVez

[Files]
Source: "{#Exe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "Licencia.txt"; Flags: ignoreversion
Source: "..\PRIVACY.md"; DestDir: "{app}"; DestName: "Privacidad.txt"; Flags: ignoreversion
Source: "..\THIRD_PARTY_LICENSES.md"; DestDir: "{app}"; DestName: "Licencias de terceros.txt"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Barra Shitakoi"; Filename: "{app}\{#Exe}"

[Registry]
; La barra lee esta clave al abrirse y crea su tarea de inicio.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "BarraShitakoi"; ValueData: """{app}\{#Exe}"""; Tasks: inicio

[Run]
Filename: "{app}\{#Exe}"; Description: "{cm:Abrir}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
; Cierra la barra, devuelve la de Windows y saca el arranque automatico.
Filename: "{app}\{#Exe}"; Parameters: "--desinstalar"; RunOnceId: "Desinstalar"; Flags: waituntilterminated

[Code]
function EsPrimeraVez: Boolean;
begin
  Result := not FileExists(ExpandConstant('{localappdata}\Programs\BarraShitakoi\{#Exe}'));
end;

{ La copia nueva cierra la que este abierta, este donde este, antes de reemplazarla. }
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Codigo: Integer;
begin
  Result := '';
  ExtractTemporaryFile('{#Exe}');
  if not Exec(ExpandConstant('{tmp}\{#Exe}'), '--cerrar', '', SW_HIDE, ewWaitUntilTerminated, Codigo) then
    Result := SysErrorMessage(Codigo);
end;
