# Prueba el instalador de punta a punta. Corre en GitHub Actions; en tu PC cerraria tu barra.
$ErrorActionPreference = 'Stop'
$app = "$env:LOCALAPPDATA\Programs\BarraShitakoi\BarraShitakoi.exe"
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
function Assert($ok, $que) { if (-not $ok) { throw "FALLA: $que" }; "ok: $que" }
function Install-Bar {
    $p = Start-Process "$PSScriptRoot\..\salida\BarraShitakoi-Instalador.exe" '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -PassThru
    Assert ($p.WaitForExit(60000) -and $p.ExitCode -eq 0) 'el instalador termina bien'
}
function Test-Task { cmd /c 'schtasks /Query /TN BarraShitakoi >nul 2>nul'; $LASTEXITCODE -eq 0 }
function Get-Bar { @(Get-Process BarraShitakoi -ErrorAction SilentlyContinue) }

Install-Bar
Assert (Test-Path $app) 'copia el programa'
Assert ((Get-ItemProperty $run).BarraShitakoi -eq "`"$app`"") 'queda en el inicio de Windows'

Start-Process $app
Start-Sleep 8
Assert ((Get-Bar).Count -eq 2) 'la barra abre y sigue abierta'
Assert (Test-Task) 'crea la tarea de inicio'

# Actualizar con la barra abierta: se cierra sola y no vuelve a activar el inicio si se habia sacado.
Remove-ItemProperty $run BarraShitakoi
Install-Bar
Assert ((Get-Bar).Count -eq 0) 'actualizar cierra la barra abierta'
Assert (-not (Get-ItemProperty $run).BarraShitakoi) 'actualizar respeta el inicio desactivado'

Start-Process $app
Start-Sleep 5
$p = Start-Process "$env:LOCALAPPDATA\Programs\BarraShitakoi\unins000.exe" '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -PassThru
$null = $p.WaitForExit(60000)
Start-Sleep 3
Assert (-not (Test-Path $app)) 'desinstalar borra el programa'
Assert ((Get-Bar).Count -eq 0) 'desinstalar cierra la barra'
Assert (-not (Test-Task)) 'desinstalar borra la tarea'
