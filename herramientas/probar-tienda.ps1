# Instala el paquete de la tienda y mira que las shells trabajen como siempre. Solo para GitHub: confia en un certificado de prueba.
if (-not $env:GITHUB_ACTIONS) { throw 'Esta prueba solo corre en GitHub' }
$ErrorActionPreference = 'Stop'
function Exigir($que, $si) { if (-not $si) { throw "MAL: $que" }; "bien: $que" }
New-Item -ItemType Directory -Force fotos | Out-Null
Copy-Item target\release\terminaluchi.exe Terminaluchi\ -Force
./herramientas/tienda.ps1 $env:VERSION
$firma = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\signtool.exe" | Select-Object -Last 1 -ExpandProperty FullName
$c = New-SelfSignedCertificate -Type CodeSigningCert -Subject 'CN=D566DD46-EC1C-48CF-B458-697139729F20' -CertStoreLocation Cert:\CurrentUser\My -TextExtension '2.5.29.37={text}1.3.6.1.5.5.7.3.3', '2.5.29.19={text}'
Export-Certificate -Cert $c -FilePath prueba.cer | Out-Null
Import-Certificate prueba.cer -CertStoreLocation Cert:\LocalMachine\TrustedPeople | Out-Null
& $firma sign /q /fd SHA256 /sha1 $c.Thumbprint Terminaluchi.msix
Exigir 'se firma para la prueba' ($LASTEXITCODE -eq 0)
Add-AppxPackage Terminaluchi.msix
Exigir 'se instala con la identidad de la tienda' ((Get-AppxPackage Soerig.Terminaluchi).PackageFamilyName -eq 'Soerig.Terminaluchi_yxyhj7maxvy3t')

$conf = "$env:USERPROFILE\.config\terminaluchi"
New-Item -ItemType Directory -Force $conf | Out-Null
# Cada shell deja un archivo en AppData, otro desde un programa suyo, y dice si cargo nuestra integracion.
$ordenes = @{
    powershell = 'Set-Content $env:LOCALAPPDATA\tlu-hijo.txt x; cmd /c "echo x > %LOCALAPPDATA%\tlu-nieto.txt"; if (Test-Path function:__tlu_rama) { Set-Content $env:LOCALAPPDATA\tlu-integra.txt x }'
    gitbash    = 'cd "$LOCALAPPDATA"; echo x > tlu-hijo.txt; cmd //c "echo x > tlu-nieto.txt"; type __tlu_rama > /dev/null && echo x > tlu-integra.txt'
}
foreach ($s in 'powershell', 'gitbash') {
    Remove-Item "$env:LOCALAPPDATA\tlu-*" -ErrorAction SilentlyContinue
    [IO.File]::WriteAllText("$conf\config.toml", "shell = ""$s""`n")
    [IO.File]::WriteAllText("$PWD\guion.txt", "espera 8000`nescribe $($ordenes[$s])\n`nespera 4000`nfoto $PWD\fotos\tienda-$s.png`nespera 500`nsale`n")
    $env:TLU_GUION = "$PWD\guion.txt"
    $p = Start-Process "$env:LOCALAPPDATA\Microsoft\WindowsApps\terminaluchi.exe" -ArgumentList $env:USERPROFILE -PassThru
    if (-not $p.WaitForExit(60000)) { $p.Kill(); throw "$s no termina" }
    foreach ($f in 'hijo', 'nieto', 'integra') { Exigir "${s}: $f" (Test-Path "$env:LOCALAPPDATA\tlu-$f.txt") }
}
# Los agentes abren Terminaluchi por su alias, que no cambia al actualizar: la memoria tiene que funcionar igual por ahi.
Remove-Item Env:TLU_GUION
node herramientas/probar-memoria.mjs "$env:LOCALAPPDATA\Microsoft\WindowsApps\terminaluchi.exe" fotos\tienda
Exigir 'la memoria funciona por el alias' ($LASTEXITCODE -eq 0)
Get-AppxPackage Soerig.Terminaluchi | Remove-AppxPackage
Exigir 'se desinstala' (-not (Get-AppxPackage Soerig.Terminaluchi))
