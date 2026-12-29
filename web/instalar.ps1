# Instala Terminaluchi en Windows, o la actualiza, solo para tu usuario:
#   irm @WEB@/instalar.ps1 | iex
# Solo lleva ASCII: PowerShell 5 lee mal los acentos de lo que baja. Los textos los escriben con \u.
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'   # con la barra, PowerShell 5 baja mucho mas lento
    $version = '@VERSION@'
    $bajar = '@BAJAR@'
    $modulo = '@MODULO@'

    function Texto($t) { [regex]::Unescape($t) }
    function Bien($t) { Write-Host '  ' -NoNewline; Write-Host (Texto '\u221a ') -ForegroundColor Green -NoNewline; Write-Host (Texto $t) }
    $tmp = Join-Path ([IO.Path]::GetTempPath()) ('terminaluchi-' + [guid]::NewGuid().ToString('N'))
    try {
        Write-Host "`n  Terminaluchi $version`n"
        $so = [Environment]::OSVersion.Version
        if ([Environment]::OSVersion.Platform -ne 'Win32NT') { throw 'Este instalador es para Windows.' }
        if ($so.Build -lt 17763) { throw 'Pide Windows 10 (1809) o m\u00e1s nuevo.' }
        if (-not [Environment]::Is64BitOperatingSystem) { throw 'Pide un Windows de 64 bits.' }
        # Cerrarla por su cuenta cortaria a los agentes que esten trabajando.
        if (Get-Process terminaluchi -ErrorAction SilentlyContinue) { throw 'Terminaluchi est\u00e1 abierta. Ci\u00e9rrala y repite el comando desde otra terminal.' }
        Bien "Windows, compilaci\u00f3n $($so.Build)"

        [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
        New-Item -ItemType Directory $tmp | Out-Null
        foreach ($f in 'Terminaluchi-Instalador.exe', 'SHA256SUMS.txt', 'SHA256SUMS.txt.firma') {
            try { Invoke-WebRequest "$bajar/$f" -OutFile (Join-Path $tmp $f) -UseBasicParsing } catch { throw "No se pudo bajar $f. Revisa tu conexi\u00f3n." }
        }
        Bien 'Descargada'

        $rsa = New-Object Security.Cryptography.RSACryptoServiceProvider
        $rsa.FromXmlString("<RSAKeyValue><Modulus>$modulo</Modulus><Exponent>AQAB</Exponent></RSAKeyValue>")
        $sumas = [IO.File]::ReadAllBytes((Join-Path $tmp 'SHA256SUMS.txt'))
        $firma = [IO.File]::ReadAllBytes((Join-Path $tmp 'SHA256SUMS.txt.firma'))
        if (-not $rsa.VerifyData($sumas, 'SHA256', $firma)) { throw 'La firma no coincide. No se instal\u00f3 nada.' }
        $exe = Join-Path $tmp 'Terminaluchi-Instalador.exe'
        $suma = (Get-FileHash $exe -Algorithm SHA256).Hash
        if ([Text.Encoding]::ASCII.GetString($sumas) -notmatch "(?mi)^$suma\s+\*?Terminaluchi-Instalador\.exe\r?$") { throw 'La descarga no es la que se firm\u00f3. No se instal\u00f3 nada.' }
        Bien 'Firma comprobada'

        $p = Start-Process $exe '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait -PassThru
        if ($p.ExitCode) { throw "El instalador termin\u00f3 con el c\u00f3digo $($p.ExitCode)." }
        Bien 'Instalada para tu usuario'
        Write-Host (Texto "`n  \u00c1brela desde el men\u00fa Inicio.`n  Para actualizarla, repite este comando.`n")
    } catch {
        # Con exit se cerraria la ventana de quien la instala.
        $m = $_.Exception.Message
        if ($m -match '\\u[0-9a-f]{4}') { $m = Texto $m }
        throw "Terminaluchi: $m"
    } finally {
        Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
    }
}
