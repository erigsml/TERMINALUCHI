<div align="center">

<img src="assets/terminaluchi.svg" width="112" alt="Logo de Terminaluchi">

# Terminaluchi

**Todos tus agentes de código en una sola terminal. En unos 30 MB de RAM.**

Una terminal para Linux escrita en Rust, para trabajar con Claude Code, Codex, Gemini y compañía<br>
sin que la terminal se coma la memoria que necesitan ellos.

![Rust](https://img.shields.io/badge/Rust-2024-f74c00?logo=rust&logoColor=white)
![Linux](https://img.shields.io/badge/Linux-Wayland%20%7C%20X11-1793d1?logo=linux&logoColor=white)
![Memoria](https://img.shields.io/badge/memoria-~30%20MB-5fd07a)
![Telemetría](https://img.shields.io/badge/telemetría-ninguna-4cb4ff)

[Instalar](#instalación) · [Qué trae](#qué-trae) · [Comparación con Warp](#comparación-con-warp) · [Atajos](#atajos)

<img src="docs/principal.png" alt="Terminaluchi con tres agentes: uno trabajando y dos listos, y una terminal al lado">

</div>

## Por qué existe

Warp me gustaba mucho: los bloques, las pestañas, lo cuidado que se ve. Pero en una laptop con 8 GB de RAM,
con varios agentes y el navegador abiertos, cada mega cuenta, y la terminal se llevaba cientos.

Terminaluchi se queda con lo que más usaba, le suma lo que necesito para trabajar con agentes y lo hace
con **unas 10 veces menos memoria**.

## Qué trae

### Sabes qué hace cada agente sin ir a mirar

La barra los ordena por lo que importa: **te esperan**, **trabajando** y **listos**. Si uno termina o te
necesita mientras estás en otra cosa, te avisa, y con un clic vuelves a su sesión.

Reconoce Claude Code, Codex, Gemini, Copilot, Cursor, Antigravity, Grok y opencode.

### Cada comando es un bloque

Con su duración, su error en rojo y un botón para copiar solo la salida. Mientras escribes, te sugiere
comandos de tu historial según la carpeta en la que estás.

Con <kbd>↑</kbd> se abre el historial: escribe para filtrar, <kbd>Enter</kbd> ejecuta y <kbd>Tab</kbd> lo deja en el prompt para editarlo.

### Revisa los cambios sin salir

Lo que tocó el agente, con colores y por archivo. También los commits, el historial y los autores.

<img src="docs/cambios.png" alt="Cambios sin confirmar de un proyecto">

### Abre lo que haga falta

Código, imágenes y SVG se ven ahí mismo, y el texto se puede editar. Los PDF, documentos de Office, videos
y comprimidos se abren con tu aplicación predeterminada.

<img src="docs/visor.png" alt="Un SVG abierto en el visor">

### Todo a un atajo

<kbd>Ctrl</kbd>+<kbd>Mayús</kbd>+<kbd>P</kbd> abre la paleta: acciones, sesiones, temas y comandos.

<img src="docs/paleta.png" alt="Paleta de comandos">

### A tu gusto

Temas incluidos como Tokyo Night, Catppuccin, Dracula, Gruvbox y Nord. También acepta los temas `.yaml` de Warp.

<img src="docs/ajustes.png" alt="Ajustes de apariencia con los temas">

### Y además

- Pestañas, grupos y paneles divididos, con terminales abajo
- Proyectos de varias carpetas que se abren juntos; lee las *launch configurations* de Warp
- Puertos en uso por tus proyectos, para abrirlos o detenerlos
- Estadísticas de uso de tus agentes
- Al volver a abrirla, tus pestañas y sesiones siguen ahí

## Comparación con Warp

Medido en la misma laptop (8 núcleos, 8 GB de RAM, Fedora con KDE en Wayland, pantalla de 1366×768):

| | **Terminaluchi** | Warp |
|---|---:|---:|
| Memoria en uso (RAM + swap) | **17 – 33 MB** | 339 MB |
| Hilos | **6** | 57 |
| Espacio en disco | **~22 MB** | 356 MB |

<details>
<summary><b>Cómo se midió</b></summary>

<br>

- **Fecha y versión:** diciembre de 2026, con Warp `v0.2026.12.16`.
- **Memoria:** `Pss` + `SwapPss` de `/proc/<pid>/smaps_rollup`, solo la aplicación, sin las shells ni los programas de adentro.
- **No es un laboratorio.** Las dos estaban en uso real: Warp llevaba más de tres horas abierto; Terminaluchi se midió
  varias veces, entre 1 y 28 minutos después de abrirla, con dos a cuatro pestañas. Tus números van a variar.
- **Disco:** el programa más la fuente de emojis, contra la carpeta de instalación de Warp.

</details>

**¿Cuándo te conviene Warp?** Si usas macOS, o quieres su IA integrada y sus funciones de equipo.
Terminaluchi es para Linux, con Windows en pruebas, y no trae IA propia: le deja ese trabajo a los agentes que ya usas.

### ¿Por qué gasta tan poco?

- **Sin navegador adentro.** Es un solo programa nativo.
- **Repinta solo lo que cambia.** Si un agente mueve una línea, se dibuja esa parte y no la ventana entera.
  En una prueba con 30 cambios por segundo, eso bajó el uso de un núcleo de 16,7 % a 3,7 %.
- **Las pestañas que no ves no se dibujan.**

## Privada y cuidadosa

- **Sin cuenta, sin nube y sin telemetría.** La aplicación no hace conexiones de red.
- Tu historial queda en tu equipo, en archivos que solo tú puedes leer.
- Mirar un repositorio ajeno no ejecuta sus filtros ni sus programas de git.
- Lo que pegas llega sin caracteres de control escondidos.

## Instalación

Necesitas Linux, [Rust](https://rustup.rs), un compilador de C y fontconfig:

```bash
# Fedora
sudo dnf install gcc fontconfig-devel
# Debian y Ubuntu
sudo apt install build-essential libfontconfig-dev
```

Y luego:

```bash
git clone https://github.com/erigsml/TERMINALUCHI.git
cd TERMINALUCHI
bash instalar.sh
```

Queda en el menú de aplicaciones. Se instala solo para tu usuario, sin `sudo`. Para actualizar: `git pull` y otra vez `bash instalar.sh`.

**Opcional:** `git` para ver cambios, `bat` para colorear código, `notify-send` para los avisos, y las fuentes
[JetBrains Mono](https://www.jetbrains.com/lp/mono/) e [Inter](https://rsms.me/inter/), que son las que usa de fábrica.

### Windows (en pruebas)

Abre PowerShell, Git Bash y WSL; se eligen en la flechita junto al `+`. La de siempre se cambia con `shell` en
`~/.config/terminaluchi/config.toml`. Necesitas Windows 10 (1809) o más nuevo.

```powershell
cargo build --release
```

Deja `terminaluchi.exe` y `assets/NotoColorEmoji.ttf` en la misma carpeta. Todavía no están los avisos del escritorio
(parpadea la barra de tareas) ni se reconocen los agentes que corren dentro de WSL.

## Atajos

| Acción | Atajo |
|---|---|
| Paleta de comandos | `Ctrl+Mayús+P` |
| Nueva pestaña | `Ctrl+Mayús+T` |
| Nueva sesión de Claude Code | `Ctrl+Mayús+N` |
| Dividir a la derecha / abajo | `Ctrl+Mayús+D` / `Ctrl+Mayús+E` |
| Terminales de abajo | `Ctrl+Ñ` |
| Abrir un proyecto | `Ctrl+Mayús+L` |
| Buscar en la terminal | `Ctrl+Mayús+F` |
| Bloque anterior / siguiente | `Ctrl+Mayús+↑` / `Ctrl+Mayús+↓` |
| Ajustes | `Ctrl+,` |

Todos se cambian desde Ajustes o en `~/.config/terminaluchi/config.toml`.

## Créditos

- Inspirada en [midudev](https://midu.dev) y en lo bien que se siente [Warp](https://www.warp.dev).
- El motor de terminal es [`alacritty_terminal`](https://github.com/alacritty/alacritty).
- Iconos de marcas de [Simple Icons](https://simpleicons.org) y emojis de [Noto](https://github.com/googlefonts/noto-emoji).

Los nombres y logos de otros productos son de sus dueños. Este proyecto no está afiliado a ninguno. Las capturas usan proyectos de ejemplo.
