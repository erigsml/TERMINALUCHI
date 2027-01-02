# Integracion de Terminaluchi con PowerShell (5.1 y 7). Se carga despues de tu perfil.
# Agrega marcas invisibles para que la terminal sepa donde empieza y termina cada comando.
# Este archivo va sin tildes: PowerShell 5.1 las leeria mal.

# Clave de esta terminal: solo valen las marcas que la llevan. No pasa a los programas que abras.
$global:__tlu_k = if ($env:TLU_CLAVE) { "k=$($env:TLU_CLAVE);" } else { '' }
Remove-Item Env:TLU_CLAVE, Env:TLU_RC -ErrorAction SilentlyContinue

# Un agente recien instalado queda en una carpeta que Terminaluchi aun no mira. Van al final: lo tuyo manda.
foreach ($__tlu_d in '.local\bin', '.grok\bin', '.opencode\bin', 'AppData\Local\agy\bin', 'AppData\Local\Programs\OpenAI\Codex\bin', 'AppData\Local\Microsoft\WinGet\Links') {
    $__tlu_d = "$($env:USERPROFILE)\$__tlu_d"
    if ((Test-Path -LiteralPath $__tlu_d) -and ($env:Path -split ';') -notcontains $__tlu_d) { $env:Path += ";$__tlu_d" }
}

# Rama de git sin lanzar ningun proceso.
function global:__tlu_rama([string]$d) {
    while ($d) {
        $g = "$d\.git"
        if (Test-Path -LiteralPath $g) {
            if (Test-Path -LiteralPath $g -PathType Leaf) {
                if ("$(Get-Content -LiteralPath $g -TotalCount 1)" -notmatch '^gitdir: (.+)$') { return '' }
                $g = $Matches[1].Trim()
                # Una ruta de red haria que Windows mande tus credenciales a ese servidor.
                if ($g -match '^([\\/]{2}|[\\/]\?\?)') { return '' }
                if ($g -notmatch '^([A-Za-z]:|[\\/])') { $g = "$d\$g" }
            }
            $h = "$(Get-Content -LiteralPath "$g\HEAD" -TotalCount 1 -ErrorAction SilentlyContinue)"
            if ($h -match '^ref: refs/heads/(.+)$') { return "  $($Matches[1])" }
            if ($h.Length -ge 7) { return "  $($h.Substring(0, 7))" }
            return ''
        }
        $d = Split-Path -Parent $d
    }
    ''
}

function global:prompt {
    # Lo primero: cualquier otra orden cambiaria el resultado del comando anterior.
    $bien = $global:?
    $cod = $global:LASTEXITCODE
    Set-StrictMode -Off
    $salida = if ($bien) { 0 } elseif ($cod) { $cod } else { 1 }
    $e = [char]27; $b = [char]7; $k = $global:__tlu_k
    $aqui = $ExecutionContext.SessionState.Path.CurrentLocation
    $t = "$e]133;${k}D;$salida$b"
    $rama = ''
    if ($aqui.Provider.Name -eq 'FileSystem') {
        $ruta = $aqui.ProviderPath
        $t += "$e]7;$ruta$b"
        # En una carpeta de red, buscar la rama en cada prompt lo haria lento.
        if ($ruta -notlike '\\*') { try { $rama = __tlu_rama $ruta } catch { } }
    } else { $ruta = $aqui.Path }
    if ($env:VIRTUAL_ENV) { $rama += "  ($(Split-Path -Leaf $env:VIRTUAL_ENV))" }
    if ($HOME -and ($ruta -eq $HOME -or $ruta.StartsWith("$HOME\", [StringComparison]::OrdinalIgnoreCase))) { $ruta = '~' + $ruta.Substring($HOME.Length) }
    $global:LASTEXITCODE = $cod
    $flecha = [char]0x276F
    "$t$e]133;${k}A$b`n$e[0;36m$ruta$e[35m$rama$e[0m`n$e]133;${k}A$b$e[38;5;75m$flecha$e[0m $e]133;${k}B$b"
}

try {
    Import-Module PSReadLine -ErrorAction Stop
    # Terminaluchi vacia la linea con Ctrl+U antes de escribir un comando del historial.
    Set-PSReadLineKeyHandler -Chord Ctrl+u -Function BackwardDeleteLine
    # Con algo escrito, las flechas buscan solo lo que empieza igual.
    Set-PSReadLineKeyHandler -Chord UpArrow -Function HistorySearchBackward
    Set-PSReadLineKeyHandler -Chord DownArrow -Function HistorySearchForward
} catch { }
# Las sugerencias en gris ya las pone la terminal. Las versiones viejas no tienen estas opciones.
try { Set-PSReadLineOption -PredictionSource None -ErrorAction Stop } catch { }
try { Set-PSReadLineOption -PromptText '' -ErrorAction Stop } catch { }

if (Test-Path Function:\PSConsoleHostReadLine) {
    $global:__tlu_leer = $function:PSConsoleHostReadLine
    function global:PSConsoleHostReadLine {
        $l = & $global:__tlu_leer
        if ("$l".Trim()) {
            # El comando va tambien en la marca, por si la consola de Windows redibujo la linea.
            $c = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes("$l"))
            if ($c.Length -gt 3800) { $c = '' }
            [Console]::Write("$([char]27)]133;$($global:__tlu_k)C;$c$([char]7)")
        }
        $l
    }
}

# Shell de reserva: espera aqui, ya cargada, hasta que abras una terminal. Por esta tuberia llega su carpeta.
if ($env:TLU_RESERVA) {
    $__tlu_n = $env:TLU_RESERVA
    Remove-Item Env:TLU_RESERVA -ErrorAction SilentlyContinue
    try {
        # Dibujar un prompt que no se ve deja preparado lo que usa el primero de verdad.
        $null = prompt
        # Solo entra tu usuario: de fabrica, otra cuenta del equipo podria conectarse y dejarla colgada.
        $__tlu_t = if ($PSVersionTable.PSVersion.Major -ge 6) {
            [IO.Pipes.NamedPipeServerStream]::new($__tlu_n, 'InOut', 1, 'Byte', [IO.Pipes.PipeOptions]'Asynchronous, CurrentUserOnly')
        } else {
            $__tlu_s = [IO.Pipes.PipeSecurity]::new()
            $__tlu_s.AddAccessRule([IO.Pipes.PipeAccessRule]::new([Security.Principal.WindowsIdentity]::GetCurrent().User, 'FullControl', 'Allow'))
            [IO.Pipes.NamedPipeServerStream]::new($__tlu_n, 'InOut', 1, 'Byte', 'Asynchronous', 0, 0, $__tlu_s)
        }
        try {
            $__tlu_w = $__tlu_t.WaitForConnectionAsync()
            # Por ratos: una espera sin fin no dejaria cerrar la shell.
            while (-not $__tlu_w.Wait(1000)) { }
            $__tlu_d = [IO.StreamReader]::new($__tlu_t, [Text.UTF8Encoding]::new($false)).ReadLine()
        } finally { $__tlu_t.Dispose() }
        if ($__tlu_d) {
            Microsoft.PowerShell.Management\Set-Location -LiteralPath $__tlu_d -ErrorAction Stop
            [Environment]::CurrentDirectory = $__tlu_d
        }
    } catch { }
    Remove-Variable __tlu_n, __tlu_t, __tlu_w, __tlu_d, __tlu_s -ErrorAction SilentlyContinue
}
