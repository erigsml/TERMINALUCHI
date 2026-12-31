<p align="center">
  <img src="docs/readme/portada.webp" alt="Terminaluchi. Todos tus agentes, una sola terminal. Debajo, la aplicación con Claude Code trabajando y Codex y Gemini listos">
</p>

<p align="center">
  <a href="https://github.com/erigsml/TERMINALUCHI/releases/latest"><img src="https://img.shields.io/github/v/release/erigsml/TERMINALUCHI?style=flat-square&label=versi%C3%B3n&color=4cb4ff" alt="Última versión"></a>
  <a href="#instalación"><img src="https://img.shields.io/badge/Linux%20%C2%B7%20Windows-1c1c22?style=flat-square" alt="Para Linux y Windows"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licencia-MIT-5fd07a?style=flat-square" alt="Licencia MIT"></a>
</p>

<p align="center">
  <a href="#instalación">Instalación</a>
  &nbsp;·&nbsp; <a href="#atajos">Atajos</a>
  &nbsp;·&nbsp; <a href="CHANGELOG.md">Novedades</a>
  &nbsp;·&nbsp; <a href="https://github.com/erigsml/TERMINALUCHI/releases/latest">Descargas</a>
</p>

Tienes a Claude Code en una pestaña, a Codex en otra y a Gemini en una que ya no encuentras. **Terminaluchi te dice cuál trabaja, cuál terminó y cuál te necesita**, y te lleva a su sesión con un clic.

Es una terminal nativa, hecha en Rust. Reconoce **Claude Code, Codex, Gemini, Copilot, Cursor, Antigravity, Grok y opencode**.

## Instalación

**Linux**

```bash
curl -fsSL https://erigsml.github.io/TERMINALUCHI/instalar.sh | bash
```

**Windows**, en PowerShell y todavía en pruebas

```powershell
irm https://erigsml.github.io/TERMINALUCHI/instalar.ps1 | iex
```

Las descargas van firmadas y se comprueban antes de instalar. En Debian, Ubuntu, Fedora y openSUSE **se actualiza con el resto de tu sistema**; en los demás, repite el comando.

¿Te falta algún agente? Se instala con un clic en **+ → Conectar agentes…**

<details>
<summary><b>Requisitos y otras formas de instalarla</b></summary>

<br>

**Linux:** x86_64 con Ubuntu 22.04, Debian 12, Fedora 36 o más nuevos. Para dejarla solo en tu usuario, sin `sudo`:

```bash
curl -fsSL https://erigsml.github.io/TERMINALUCHI/instalar.sh | bash -s -- --usuario
```

**Windows:** 10 (1809) o más nuevo. Funciona con PowerShell, Git Bash y WSL, y no pide ser administrador. También está en [Microsoft Store](https://apps.microsoft.com/detail/9PBQ6D9SZJW9), donde las versiones nuevas llegan más tarde.

**A mano:** en [Releases](https://github.com/erigsml/TERMINALUCHI/releases/latest) están el `.deb`, el `.rpm`, el `.tar.gz` y el instalador de Windows. Como ese no lleva un certificado de Windows, puede salirte un aviso.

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

## Un agente llama a otro

<p align="center">
  <img src="docs/readme/chat.png" alt="Pregúntale a uno, que otro lo revise. Un chat donde Claude Code agrega cupones, Grok encuentra un caso sin cubrir y Antigravity lo corrige">
</p>

Pídelo con tus palabras: «levanta Grok y que revise los tests».

- **Elige quién responde** cada mensaje: Claude Code, Grok, Antigravity u opencode, con las suscripciones que ya tienes. El nuevo sigue donde quedó el otro.
- **Que otro lo revise**, sin cambiar nada.
- **Delega:** cada agente sale debajo del que lo llamó, y los permisos te los pide a ti.
- **Una copia aparte:** trabaja en su propia rama. Si te gusta, la unes; si no, la descartas.

Funciona en el chat y, en Linux, también con Claude Code en la terminal, si está conectado al Baúl.

## Háblale y lo escribe

<p align="center">
  <img src="docs/readme/dictado.webp" alt="Habla. Aparece donde escribes. Cuatro terminales en mosaico y, en la de Claude Code, un pedido dictado por voz">
</p>

Pulsa <kbd>Ctrl</kbd> <kbd>Mayús</kbd> <kbd>S</kbd> y habla. Lo transcribe en tu equipo [TinyASR](https://huggingface.co/TelegramMessenger/TinyASR), el modelo abierto de Telegram, y si quieres una IA lo pule antes de escribirlo.

Está en beta: actívalo en **Ajustes → General → Dictado por voz**.

## Enséñaselo una vez

<p align="center">
  <img src="docs/readme/grafo.png" alt="Una memoria para todos tus agentes. El grafo de notas enlazadas: cómo trabajas, tus metodologías y tus proyectos">
</p>

Lo que le enseñas a un agente **lo saben todos**: cómo trabajas y qué se decidió en cada proyecto. Antes de guardar algo, te muestra la nota y tú decides.

En el chat funciona sola. Para los agentes de la terminal, conéctalos una vez en **Baúl → Conectar agentes**. Reciben solo los resúmenes y abren una nota entera cuando la necesitan.

Son archivos `.md` en tu carpeta. Escríbelos ahí mismo, ordénalos en carpetas y míralos en el grafo, o ábrelos con Obsidian. Si cambias una nota de nombre, sus enlaces se corrigen solos.

> El chat y la memoria siguen en pruebas y pueden fallar. La terminal funciona igual sin ellos.

## Tus claves no van en el chat

<p align="center">
  <img src="docs/readme/baul.png" alt="Ellos piden, tú decides. Tarjeta donde Claude Code pide usar la API key de Groq, con la orden completa y los botones No, 15 minutos y Una vez">
</p>

Guárdalas en **el Baúl**, cifradas en tu equipo. El agente pide usarlas, tú decides, y él nunca las ve: las contraseñas las escribe Terminaluchi en su sitio, y las API keys llegan solo al comando que autorizaste. Todo uso queda anotado.

<details>
<summary><b>Qué protege el Baúl y qué no</b></summary>

<br>

- Cifra con Argon2id y XChaCha20-Poly1305. Si olvidas la clave maestra, nadie puede recuperar lo guardado.
- El agente no ve tu contraseña, pero sí puede actuar dentro de la cuenta a la que lo dejaste entrar.
- El comando que autorizas recibe la API key. Lee la orden antes de aceptar.
- Para iniciar sesión en sitios hace falta el navegador [Obscura](https://github.com/h4ckf0r0day/obscura). Las API keys funcionan sin él.
- En Windows guarda y copia tus claves, pero los agentes todavía no pueden usarlas. Tu memoria sí.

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

- **Historial, ramas y cambios de Git** sin salir del prompt.
- **Terminales en mosaico:** la pantalla se reparte sola y <kbd>Alt</kbd> con las flechas te lleva de una a otra.
- **Proyectos, editor de archivos, lector de Markdown y puertos en uso.**
- **Claude Code más claro:** colores a tu gusto y cuánto va lleno el contexto.
- **Todo sigue ahí** cuando la vuelves a abrir: pestañas y sesiones.

## Deja la RAM para lo demás

<p align="center">
  <img src="docs/readme/memoria.png" alt="Memoria en uso, RAM más swap: Terminaluchi entre 17 y 33 MB, Warp 339 MB">
</p>

No lleva un navegador adentro y repinta solo lo que cambia.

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

Sin cuenta, sin nube y sin telemetría. Los agentes que ejecutas sí se conectan a sus propios servicios. [Lee los detalles](PRIVACIDAD.md).

## Atajos

| Para | Pulsa |
|---|---|
| Buscar en tu historial | <kbd>↑</kbd> |
| Abrir la paleta de comandos | <kbd>Ctrl</kbd> <kbd>Mayús</kbd> <kbd>P</kbd> |
| Empezar con Claude Code | <kbd>Ctrl</kbd> <kbd>Mayús</kbd> <kbd>N</kbd> |
| Abrir tu memoria | <kbd>Ctrl</kbd> <kbd>Mayús</kbd> <kbd>M</kbd> |
| Abrir el Baúl | <kbd>Ctrl</kbd> <kbd>Mayús</kbd> <kbd>A</kbd> |
| Dictar por voz | <kbd>Ctrl</kbd> <kbd>Mayús</kbd> <kbd>S</kbd> |
| Sumar otra terminal | <kbd>Ctrl</kbd> <kbd>Mayús</kbd> <kbd>Enter</kbd> |
| Ir a la terminal de al lado | <kbd>Alt</kbd> <kbd>←</kbd> <kbd>↑</kbd> <kbd>↓</kbd> <kbd>→</kbd> |
| Ampliar la terminal, y volver | <kbd>Ctrl</kbd> <kbd>Mayús</kbd> <kbd>X</kbd> |
| Cambiar su tamaño | <kbd>Alt</kbd> <kbd>Mayús</kbd> <kbd>←</kbd> <kbd>↑</kbd> <kbd>↓</kbd> <kbd>→</kbd> |
| Recuperar una pestaña cerrada | <kbd>Ctrl</kbd> <kbd>Mayús</kbd> <kbd>Z</kbd> |
| Ver y cambiar los demás | <kbd>Ctrl</kbd> <kbd>,</kbd> |

## Participa

¿Algo falla o tienes una idea? [Abre un issue](https://github.com/erigsml/TERMINALUCHI/issues/new/choose). Para tocar el código, empieza por [CONTRIBUTING.md](CONTRIBUTING.md).

<sub>[MIT](LICENSE) © 2026 Soerig. Inspirada en [midudev](https://midu.dev) y en [Warp](https://www.warp.dev). Usa [`alacritty_terminal`](https://github.com/alacritty/alacritty), iconos de [Simple Icons](https://simpleicons.org) y emojis de [Noto](https://github.com/googlefonts/noto-emoji) y tres mods de [better-claude](https://github.com/midudev/better-claude), de midudev. El dictado usa [TinyASR](https://github.com/dkaraush/tinyasr) y [Silero VAD](https://github.com/snakers4/silero-vad). Los nombres y logos de otros productos son de sus dueños; este proyecto no está afiliado a ninguno. El fondo de la portada y del dictado se hizo con Nano Banana. Las capturas usan proyectos de ejemplo.</sub>
