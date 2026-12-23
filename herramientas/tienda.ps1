# Arma el paquete para Microsoft Store con la carpeta Terminaluchi ya lista. Va sin firmar: lo firma Microsoft.
#   ./herramientas/tienda.ps1 0.5.0
param([Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version)
$ErrorActionPreference = 'Stop'
$raiz = Split-Path $PSScriptRoot
$sdk = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\makeappx.exe" | Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1 -ExpandProperty DirectoryName
if (-not $sdk) { throw 'Falta el SDK de Windows (makeappx)' }
# La tienda no admite versiones que empiecen en 0: la 0.5.0 va como 1.5.0.0, y la 1.0.0 ira como 2.0.0.0.
$p = $Version.Split('.')
$v = "$([int]$p[0] + 1).$($p[1]).$($p[2]).0"

$d = Join-Path ([IO.Path]::GetTempPath()) "terminaluchi-tienda-$PID"
New-Item -ItemType Directory $d | Out-Null
try {
    Copy-Item "$raiz\Terminaluchi\*" $d
    Copy-Item "$PSScriptRoot\tienda\iconos" $d -Recurse
    $m = [IO.File]::ReadAllText("$PSScriptRoot\tienda\AppxManifest.xml").Replace('Version="0.0.0.0"', "Version=""$v""")
    [IO.File]::WriteAllText("$d\AppxManifest.xml", $m)
    & "$sdk\makepri.exe" createconfig /cf "$d.xml" /dq es /pv 10.0.0 /o | Out-Null
    & "$sdk\makepri.exe" new /pr $d /cf "$d.xml" /mn "$d\AppxManifest.xml" /of "$d\resources.pri" /o | Out-Null
    if ($LASTEXITCODE) { throw 'makepri fallo' }
    & "$sdk\makeappx.exe" pack /d $d /p "$raiz\Terminaluchi.msix" /o | Select-Object -Last 2
    if ($LASTEXITCODE) { throw 'makeappx fallo' }
    "Terminaluchi.msix, version $v"
} finally { Remove-Item $d, "$d.xml" -Recurse -Force -ErrorAction SilentlyContinue }
