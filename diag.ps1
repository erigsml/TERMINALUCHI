if (-not $env:GITHUB_ACTIONS) { throw 'solo GitHub' }
$ErrorActionPreference = "Continue"; $PSStyle.OutputRendering = "PlainText"
New-Item -ItemType Directory -Force fotos | Out-Null
$sdk = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\signtool.exe" | Select-Object -Last 1 -ExpandProperty FullName
$c = New-SelfSignedCertificate -Type CodeSigningCert -Subject 'CN=D566DD46-EC1C-48CF-B458-697139729F20' -CertStoreLocation Cert:\CurrentUser\My -TextExtension '2.5.29.37={text}1.3.6.1.5.5.7.3.3', '2.5.29.19={text}'
Export-Certificate $c -FilePath c.cer | Out-Null; Import-Certificate c.cer -CertStoreLocation Cert:\LocalMachine\TrustedPeople | Out-Null; Import-Certificate c.cer -CertStoreLocation Cert:\LocalMachine\Root | Out-Null
$man = 'herramientas\tienda\AppxManifest.xml'; $orig = [IO.File]::ReadAllText("$PWD\$man")
foreach ($var in 'normal', 'sinvirtual') {
  foreach ($sh in 'powershell', 'gitbash') {
    "===== $var $sh"
    $m = $orig
    if ($var -eq 'sinvirtual') {
      $m = $m.Replace('xmlns:rescap=', "xmlns:desktop6=""http://schemas.microsoft.com/appx/manifest/desktop/windows10/6""`n  xmlns:rescap=").Replace('uap3 desktop rescap', 'uap3 desktop desktop6 rescap').Replace('</Logo>', "</Logo>`n    <desktop6:FileSystemWriteVirtualization>disabled</desktop6:FileSystemWriteVirtualization>`n    <desktop6:RegistryWriteVirtualization>disabled</desktop6:RegistryWriteVirtualization>").Replace('<rescap:Capability Name="runFullTrust" />', '<rescap:Capability Name="runFullTrust" /><rescap:Capability Name="unvirtualizedResources" />')
    }
    [IO.File]::WriteAllText("$PWD\$man", $m)
    ./herramientas/tienda.ps1 0.5.0
    & $sdk sign /q /fd SHA256 /sha1 $c.Thumbprint Terminaluchi.msix
    Remove-Item "$env:LOCALAPPDATA\Terminaluchi", "$env:LOCALAPPDATA\tlu-*", "$env:APPDATA\tlu-*" -Recurse -Force -ErrorAction SilentlyContinue
    Add-AppxPackage Terminaluchi.msix; if (-not $?) { exit 1 }
    $pfn = (Get-AppxPackage Soerig.Terminaluchi).PackageFamilyName; "PFN $pfn"
    $cfg = "$env:USERPROFILE\.config\terminaluchi"; New-Item -ItemType Directory -Force $cfg | Out-Null
    [IO.File]::WriteAllText("$cfg\config.toml", "shell = ""$sh""`n")
    $cmd = if ($sh -eq 'powershell') { 'Set-Content $env:LOCALAPPDATA\tlu-hijo.txt x; Set-Content $env:APPDATA\tlu-roam.txt x; cmd /c "echo x > %LOCALAPPDATA%\tlu-nieto.txt"; New-Item HKCU:\Software\tlu-reg -Force | Out-Null' } else { 'echo x > "$LOCALAPPDATA/tlu-hijo.txt"; echo x > "$APPDATA/tlu-roam.txt"; cmd //c "echo x > %LOCALAPPDATA%\\tlu-nieto.txt"; reg add HKCU\\Software\\tlu-reg //f' }
    $f = "$PWD\fotos\$var-$sh.png"
    [IO.File]::WriteAllText("$PWD\guion.txt", "espera 9000`nescribe $cmd\n`nespera 4000`nfoto $f`nespera 500`nsale`n")
    $env:TLU_GUION = "$PWD\guion.txt"
    $p = Start-Process "$env:LOCALAPPDATA\Microsoft\WindowsApps\terminaluchi.exe" -ArgumentList $PWD -PassThru
    if (-not $p.WaitForExit(40000)) { 'NO TERMINA'; $p.Kill() }
    foreach ($x in "$env:LOCALAPPDATA\tlu-hijo.txt", "$env:APPDATA\tlu-roam.txt", "$env:LOCALAPPDATA\tlu-nieto.txt", "$env:LOCALAPPDATA\Terminaluchi\datos\integracion.ps1", 'HKCU:\Software\tlu-reg') { "visible fuera: $(Test-Path $x)  $x" }
    'dentro del paquete:'; Get-ChildItem "$env:LOCALAPPDATA\Packages\$pfn\LocalCache" -Recurse -File -ErrorAction SilentlyContinue | ForEach-Object FullName | Select-Object -First 12
    Remove-Item HKCU:\Software\tlu-reg -ErrorAction SilentlyContinue
    Get-AppxPackage Soerig.Terminaluchi | Remove-AppxPackage
  }
}
[IO.File]::WriteAllText("$PWD\$man", $orig)
Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\App Certification Kit\appcert.exe" -ErrorAction SilentlyContinue | ForEach-Object FullName
exit 0
