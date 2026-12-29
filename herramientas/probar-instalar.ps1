# Prueba el comando de instalar en Windows, con una clave de usar y tirar y una web local. Solo para GitHub.
if (-not $env:GITHUB_ACTIONS) { throw 'Esta prueba solo corre en GitHub' }
$ErrorActionPreference = 'Stop'
$dir = "$env:LOCALAPPDATA\Programs\Terminaluchi"
$web = Join-Path $env:RUNNER_TEMP 'web-instalar'
function Exigir($que, $si) { if (-not $si) { throw "MAL: $que" }; "bien: $que" }

New-Item -ItemType Directory -Force "$web\mala" | Out-Null
copy Terminaluchi-Instalador.exe $web
$suma = (Get-FileHash "$web\Terminaluchi-Instalador.exe" -Algorithm SHA256).Hash.ToLower()
[IO.File]::WriteAllText("$web\SHA256SUMS.txt", "$suma  Terminaluchi-Instalador.exe`n")
$rsa = [Security.Cryptography.RSACryptoServiceProvider]::new(3072)
[IO.File]::WriteAllBytes("$web\SHA256SUMS.txt.firma", $rsa.SignData([IO.File]::ReadAllBytes("$web\SHA256SUMS.txt"), 'SHA256'))
$modulo = [Convert]::ToBase64String($rsa.ExportParameters($false).Modulus)
copy "$web\Terminaluchi-Instalador.exe", "$web\SHA256SUMS.txt", "$web\SHA256SUMS.txt.firma" "$web\mala"
[IO.File]::AppendAllText("$web\mala\Terminaluchi-Instalador.exe", 'x')
$t = [IO.File]::ReadAllText("$PWD\web\instalar.ps1").Replace('@VERSION@', $env:VERSION).Replace('@MODULO@', $modulo)
[IO.File]::WriteAllText("$web\instalar.ps1", $t.Replace('@BAJAR@', 'http://127.0.0.1:8791'))
[IO.File]::WriteAllText("$web\mala.ps1", $t.Replace('@BAJAR@', 'http://127.0.0.1:8791/mala'))

$servidor = Start-Process python -ArgumentList '-m', 'http.server', '8791', '--bind', '127.0.0.1', '-d', $web -PassThru -WindowStyle Hidden
try {
    Start-Sleep 3
    # Con el PowerShell que trae Windows y con el nuevo.
    foreach ($ps in 'powershell', 'pwsh') {
        & $ps -NoProfile -Command 'irm http://127.0.0.1:8791/mala.ps1 | iex' 2>&1 | Out-String | Write-Host
        Exigir "$ps rechaza una descarga cambiada" ($LASTEXITCODE -ne 0 -and -not (Test-Path "$dir\terminaluchi.exe"))
        & $ps -NoProfile -Command 'irm http://127.0.0.1:8791/instalar.ps1 | iex' | Out-String | Write-Host
        Exigir "$ps instala" ($LASTEXITCODE -eq 0 -and (Test-Path "$dir\terminaluchi.exe"))
        & $ps -NoProfile -Command 'irm http://127.0.0.1:8791/instalar.ps1 | iex' | Out-Null
        Exigir "$ps actualiza encima" ($LASTEXITCODE -eq 0)
        Start-Process "$dir\unins000.exe" '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait
        Start-Sleep 3
    }
} finally { Stop-Process -Id $servidor.Id -Force }
