# Instala, abre y desinstala de verdad. Solo para GitHub: en tu equipo tocaria tu propia instalacion.
if (-not $env:GITHUB_ACTIONS) { throw 'Esta prueba solo corre en GitHub' }
$ErrorActionPreference = 'Stop'
$inst = (Resolve-Path 'Terminaluchi-Instalador.exe').Path
$dir = "$env:LOCALAPPDATA\Programs\Terminaluchi"
$exe = "$dir\terminaluchi.exe"
$menu = [Environment]::GetFolderPath('Programs') + '\Terminaluchi.lnk'
$callado = '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART'
function Correr($p, $a) { $x = Start-Process $p -ArgumentList $a -PassThru; if (-not $x.WaitForExit(60000)) { $x.Kill(); throw "$p no termina" }; $x.ExitCode }
function Exigir($que, $si) { if (-not $si) { throw "MAL: $que" }; "bien: $que" }
function Foto($n) {
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    $r = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $b = New-Object Drawing.Bitmap $r.Width, $r.Height
    [Drawing.Graphics]::FromImage($b).CopyFromScreen($r.Location, [Drawing.Point]::Empty, $r.Size)
    New-Item -ItemType Directory -Force fotos | Out-Null
    $b.Save("$PWD\fotos\$n.png")
}

# El asistente, tal como se ve.
$x = Start-Process $inst -ArgumentList '/LANG=es' -PassThru
Start-Sleep 5; Foto 'instalador'
Stop-Process -Name 'Terminaluchi-Instalador*' -Force; Start-Sleep 1

Exigir 'instala' ((Correr $inst $callado) -eq 0)
Exigir 'el programa esta en su sitio' (Test-Path $exe)
Exigir 'esta en el menu Inicio' (Test-Path $menu)
$v = (& $exe --version | Out-String).Trim()
Exigir "es la version que toca ($v)" ($v -eq "terminaluchi $env:VERSION")

$app = Start-Process $exe -PassThru
Start-Sleep 6; Foto 'abierta'
Exigir 'se abre' (-not $app.HasExited)
Exigir 'con ella abierta no se actualiza' ((Correr $inst $callado) -ne 0)
Exigir 'y sigue abierta' (-not $app.HasExited)
Stop-Process -Id $app.Id -Force; $app.WaitForExit()

Exigir 'cerrada, se actualiza encima' ((Correr $inst $callado) -eq 0)
Exigir 'desinstala' ((Correr "$dir\unins000.exe" $callado) -eq 0)
Start-Sleep 3
Exigir 'no deja el programa ni el acceso' (-not (Test-Path $exe) -and -not (Test-Path $menu))
Exigir 'conserva tu configuracion' (Test-Path "$env:USERPROFILE\.config\terminaluchi")
