<p align="center">
  <img src="docs/readme/portada.webp" alt="Terminaluchi. Todos tus agentes, una sola terminal. Debajo, la aplicación con Claude Code trabajando y Codex y Gemini listos">
</p>

<p align="center">
  <b><a href="https://github.com/erigsml/TERMINALUCHI/releases/latest">Descargar</a></b>
  &nbsp;·&nbsp; <a href="#instalación">Instalación</a>
  &nbsp;·&nbsp; <a href="#atajos">Atajos</a>
  &nbsp;·&nbsp; <a href="CHANGELOG.md">Novedades</a>
</p>

Tienes a Claude Code en una pestaña, a Codex en otra y a Gemini en una que ya no encuentras. **Terminaluchi te dice cuál trabaja, cuál terminó y cuál te necesita**, y te lleva a su sesión con un clic.

Es una terminal nativa hecha en Rust, para Linux y, en pruebas, para Windows. Reconoce **Claude Code, Codex, Gemini, Copilot, Cursor, Antigravity, Grok y opencode**.

## Una conversación, varios agentes

> **En pruebas.** El chat y la memoria son nuevos y pueden fallar. La terminal funciona igual sin ellos.

<p align="center">
  <img src="docs/readme/chat.png" alt="Pregúntale a uno, que otro lo revise. Un chat donde Claude Code agrega cupones, Grok encuentra un caso sin cubrir y Antigravity lo corrige">
</p>

Elige quién responde cada mensaje: **Claude Code, Grok, Antigravity u opencode**, con las suscripciones que ya tienes. El nuevo recibe lo hablado y sigue donde quedó el otro.

- **Que otro lo revise:** un segundo agente comprueba la respuesta sin cambiar nada.
- **Una copia aparte:** el agente trabaja en su propia rama. Si te gusta, la unes; si no, la descartas.
- **Delega:** pídele que abra otras sesiones y te traiga el resultado.

## Enséñaselo una vez

<p align="center">
  <img src="docs/readme/grafo.png" alt="Una memoria para todos tus agentes. El grafo de notas enlazadas: cómo trabajas, tus metodologías y tus proyectos">
</p>

Lo que le enseñas a un agente **lo saben todos**: cómo trabajas, qué te gusta y qué se decidió en cada proyecto. Antes de guardar algo, te muestra la nota y tú decides.

Son archivos `.md` en tu carpeta de documentos. Puedes editarlos, ver cómo se conectan en el grafo o abrirlos con Obsidian. La usan los agentes del chat y, en Linux, los que abres en una terminal de Terminaluchi si están conectados al Baúl (`Ctrl+Mayús+A`, «Conectar agentes»).

## Tus claves no van en el chat

<p align="center">
  <img src="docs/readme/baul.png" alt="Ellos piden, tú decides. Tarjeta donde Claude Code pide usar la API key de Groq, con la orden completa y los botones No, 15 minutos y Una vez">
</p>

Guárdalas en **el Baúl**, cifradas en tu equipo. Después pide las cosas con tus palabras: «entra a mi campus y dime qué tareas tengo».

- **Tus contraseñas** las escribe Terminaluchi, solo en el sitio que guardaste. El agente no las recibe.
- **Tus API keys** llegan solo al comando que autorizaste, y se tapan en su respuesta.
- **Todo queda anotado:** quién pidió qué y qué le respondiste. La clave, nunca.

<details>
<summary><b>Qué protege el Baúl y qué no</b></summary>

<br>

- Cifra con Argon2id y XChaCha20-Poly1305. Si olvidas la clave maestra, nadie puede recuperar lo guardado.
- El agente no ve tu contraseña, pero sí puede actuar dentro de la cuenta a la que lo dejaste entrar.
- El comando que autorizas recibe la API key. Lee la orden antes de aceptar.
- Para iniciar sesión en sitios hace falta el navegador [Obscura](https://github.com/h4ckf0r0day/obscura). Las API keys funcionan sin él.
- En Windows guarda y copia tus claves, pero los agentes todavía no pueden usarlas.

</details>

## Hecha para que no salgas de ella

<p align="center">
  <img src="docs/readme/historial.png" width="49%" alt="Tu historial con la flecha arriba: carpeta, antigüedad y comandos que fallaron">
  <img src="docs/readme/ramas.png" width="49%" alt="Lista de ramas abierta desde el prompt">
</p>
<p align="center">
  <img src="docs/readme/cambios.png" width="49%" alt="Cambios sin confirmar de un archivo, con líneas añadidas y quitadas">
  <img src="docs/readme/temas.png" width="49%" alt="Temas incluidos: Medianoche, Tokyo Night, Catppuccin, Gruvbox, Nord y otros">
</p>

También trae paneles divididos, proyectos de varias carpetas, visor y editor de archivos, puertos en uso y una paleta de comandos. Y cuando vuelves a abrirla, tus pestañas y sesiones siguen ahí.

## Deja la RAM para lo demás

<p align="center">
  <img src="docs/readme/memoria.png" alt="Memoria en uso, RAM más swap: Terminaluchi entre 17 y 33 MB, Warp 339 MB">
</p>

No lleva un navegador adentro, repinta solo lo que cambia y no dibuja las pestañas que no ves. El chat no enciende ningún agente hasta que le escribes.

<details>
<summary><b>Cómo se midió, y cuándo te conviene Warp</b></summary>

<br>

| | Terminaluchi | Warp |
|---|---:|---:|
| Memoria (RAM + swap) | 17 – 33 MB | 339 MB |
| Hilos | 6 | 57 |
| Disco | ~22 MB | 356 MB |

Diciembre de 2026, con Warp `v0.2026.12.16`, en una laptop de 8 núcleos y 8 GB de RAM con Fedora y KDE en Wayland. Se sumó `Pss` + `SwapPss` de cada aplicación, sin las shells ni los programas de adentro.

No es un laboratorio: las dos estaban en uso real. Warp llevaba más de tres horas abierto; Terminaluchi, entre 1 y 28 minutos, con dos a cuatro pestañas. Tus números van a variar.

**Elige Warp** si usas macOS o quieres su IA integrada y sus funciones de equipo.

</details>

## Lo tuyo se queda contigo

Sin cuenta, sin nube y sin telemetría. Tu historial, tus sesiones y tus claves viven en tu equipo. Los agentes que ejecutas sí se conectan a sus propios servicios. [Lee los detalles](PRIVACIDAD.md).

## Instalación

### Linux

```bash
curl -fsSL https://erigsml.github.io/TERMINALUCHI/instalar.sh | bash
```

En Debian, Ubuntu, Fedora y openSUSE agrega su repositorio firmado, y después **se actualiza con el resto de tu sistema**: `sudo apt upgrade`, `sudo dnf upgrade` o `sudo zypper update`. En las demás queda solo para tu usuario, sin `sudo`; para actualizarla, repite el comando.

Funciona en x86_64 con Ubuntu 22.04, Debian 12, Fedora 36 o más nuevos.

<details>
<summary><b>Sin sudo, o a mano</b></summary>

<br>

Solo para tu usuario, en cualquier distro:

```bash
curl -fsSL https://erigsml.github.io/TERMINALUCHI/instalar.sh | bash -s -- --usuario
```

O baja `Terminaluchi-Linux.tar.gz`, el `.deb` o el `.rpm` de [Releases](https://github.com/erigsml/TERMINALUCHI/releases/latest). El primero se instala así:

```bash
tar xzf Terminaluchi-Linux.tar.gz
bash Terminaluchi-Linux/instalar.sh
```

</details>

<details>
<summary><b>Compilar desde el código</b></summary>

<br>

Necesitas [Rust](https://rustup.rs), un compilador de C y fontconfig:

```bash
# Fedora
sudo dnf install gcc fontconfig-devel
# Debian y Ubuntu
sudo apt install build-essential libfontconfig-dev
```

```bash
git clone https://github.com/erigsml/TERMINALUCHI.git
cd TERMINALUCHI
bash instalar.sh
```

</details>

### Windows (en pruebas)

En PowerShell:

```powershell
irm https://erigsml.github.io/TERMINALUCHI/instalar.ps1 | iex
```

Comprueba la firma de la descarga y la instala solo para tu usuario. Para actualizarla, ciérrala y repite el comando.

También puedes bajar `Terminaluchi-Instalador.exe` de [Releases](https://github.com/erigsml/TERMINALUCHI/releases/latest) y abrirlo. No pide ser administrador. Como no lleva un certificado de Windows, puede salirte un aviso.

También está en [Microsoft Store](https://apps.microsoft.com/detail/9PBQ6D9SZJW9), donde las versiones nuevas llegan más tarde. Pide Windows 10 (1809) o más nuevo, y trae PowerShell, Git Bash y WSL.

## Atajos

| Para | Pulsa |
|---|---|
| Buscar en tu historial | <kbd>↑</kbd> |
| Abrir la paleta de comandos | <kbd>Ctrl</kbd> <kbd>Mayús</kbd> <kbd>P</kbd> |
| Empezar con Claude Code | <kbd>Ctrl</kbd> <kbd>Mayús</kbd> <kbd>N</kbd> |
| Abrir tu memoria | <kbd>Ctrl</kbd> <kbd>Mayús</kbd> <kbd>M</kbd> |
| Abrir el Baúl | <kbd>Ctrl</kbd> <kbd>Mayús</kbd> <kbd>A</kbd> |
| Dividir a la derecha | <kbd>Ctrl</kbd> <kbd>Mayús</kbd> <kbd>D</kbd> |
| Recuperar una pestaña cerrada | <kbd>Ctrl</kbd> <kbd>Mayús</kbd> <kbd>Z</kbd> |
| Ver y cambiar los demás | <kbd>Ctrl</kbd> <kbd>,</kbd> |

## Participa

¿Algo falla o tienes una idea? [Abre un issue](https://github.com/erigsml/TERMINALUCHI/issues/new/choose). Para tocar el código, empieza por [CONTRIBUTING.md](CONTRIBUTING.md).

<sub>[MIT](LICENSE) © 2026 Soerig. Inspirada en [midudev](https://midu.dev) y en [Warp](https://www.warp.dev). Usa [`alacritty_terminal`](https://github.com/alacritty/alacritty), iconos de [Simple Icons](https://simpleicons.org) y emojis de [Noto](https://github.com/googlefonts/noto-emoji) y tres mods de [better-claude](https://github.com/midudev/better-claude), de midudev. Los nombres y logos de otros productos son de sus dueños; este proyecto no está afiliado a ninguno. El fondo de la portada se hizo con Nano Banana. Las capturas usan proyectos de ejemplo.</sub>
