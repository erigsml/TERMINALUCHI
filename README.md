<div align="center">

<img src="assets/terminaluchi.svg" width="128" alt="Logo de Terminaluchi">

# Terminaluchi

### Todos tus agentes de código en una sola terminal.<br>En unos 30 MB de RAM. 🪶

Hecha en Rust para trabajar con Claude Code, Codex, Gemini y compañía<br>
sin que la terminal se coma la memoria que necesitan ellos.

![Linux](https://img.shields.io/badge/Linux-Wayland%20%7C%20X11-1793d1?style=for-the-badge&logo=linux&logoColor=white)
![Windows](https://img.shields.io/badge/Windows-en%20pruebas-0078d4?style=for-the-badge)
![Rust](https://img.shields.io/badge/Rust-2024-f74c00?style=for-the-badge&logo=rust&logoColor=white)

![Memoria](https://img.shields.io/badge/memoria-~30%20MB-5fd07a)
![Telemetría](https://img.shields.io/badge/telemetría-ninguna-4cb4ff)
![Cuenta](https://img.shields.io/badge/cuenta-no%20hace%20falta-b48cff)
[![Licencia MIT](https://img.shields.io/badge/licencia-MIT-f0c052)](LICENSE)

[![Pruebas en Linux](https://github.com/erigsml/TERMINALUCHI/actions/workflows/linux.yml/badge.svg?branch=main)](https://github.com/erigsml/TERMINALUCHI/actions/workflows/linux.yml)
[![Pruebas en Windows](https://github.com/erigsml/TERMINALUCHI/actions/workflows/windows.yml/badge.svg?branch=main)](https://github.com/erigsml/TERMINALUCHI/actions/workflows/windows.yml)

**[⬇️ Descargar](https://github.com/erigsml/TERMINALUCHI/releases)** · [Qué trae](#-qué-trae) · [Comparación con Warp](#%EF%B8%8F-comparación-con-warp) · [Instalar](#-instalación) · [Atajos](#%EF%B8%8F-atajos)

<img src="docs/principal.png" alt="Terminaluchi con tres agentes: uno trabajando y dos listos, y una terminal al lado">

</div>

| 🤖 **Tus agentes a la vista** | ⌨️ **Historial con ↑** | 🪶 **Ligera de verdad** | 🔒 **Tuya y de nadie más** |
|:---:|:---:|:---:|:---:|
| Quién trabaja, quién terminó y quién te espera | Todos tus comandos en una lista que se filtra al escribir | Unas 10 veces menos memoria que Warp | Sin cuenta, sin nube y sin telemetría |

## 💡 Por qué existe

Warp me gustaba mucho: los bloques, las pestañas, lo cuidado que se ve. Pero en una laptop con 8 GB de RAM,
con varios agentes y el navegador abiertos, cada mega cuenta, y la terminal se llevaba cientos.

Terminaluchi se queda con lo que más usaba, le suma lo que necesito para trabajar con agentes y lo hace
con **unas 10 veces menos memoria**.

## ✨ Qué trae

### 🤖 Sabes qué hace cada agente sin ir a mirar

La barra los ordena por lo que importa: **te esperan**, **trabajando** y **listos**. Si uno termina o te
necesita mientras estás en otra cosa, te avisa, y con un clic vuelves a su sesión.

Reconoce Claude Code, Codex, Gemini, Copilot, Cursor, Antigravity, Grok y opencode.

### ⌨️ Tu historial, con una flecha

Pulsa <kbd>↑</kbd> y sale todo lo que has usado: en qué carpeta, hace cuánto y si falló. Escribe para filtrar,
<kbd>Enter</kbd> lo ejecuta y <kbd>Tab</kbd> lo deja en el prompt para editarlo.

<img src="docs/historial.png" alt="Historial de comandos abierto con la flecha arriba">

### 🌿 Cambia de carpeta o de rama con un clic

La versión de Node, la carpeta, la rama y los cambios están a la vista en el prompt. Haz clic en la carpeta o
en la rama, escribe para filtrar y <kbd>Enter</kbd>.

<img src="docs/ramas.png" alt="Lista de ramas abierta desde el prompt, con pestañas agrupadas por proyecto">

### 🧱 Cada comando es un bloque

Con su duración, su error en rojo y un botón para copiar solo la salida. Mientras escribes, te sugiere
comandos de tu historial según la carpeta en la que estás.

### 🔍 Revisa los cambios sin salir

Lo que tocó el agente, con colores y por archivo. También los commits, el historial y los autores.

<img src="docs/cambios.png" alt="Cambios sin confirmar de un proyecto">

### 🖼️ Abre lo que haga falta

Código, imágenes y SVG se ven ahí mismo, y el texto se puede editar. Los PDF, documentos de Office, videos
y comprimidos se abren con tu aplicación predeterminada.

<img src="docs/visor.png" alt="Un SVG abierto en el visor">

### ⚡ Todo a un atajo

<kbd>Ctrl</kbd>+<kbd>Mayús</kbd>+<kbd>P</kbd> abre la paleta: acciones, sesiones, temas y comandos.

<img src="docs/paleta.png" alt="Paleta de comandos">

### 🎨 A tu gusto

Temas incluidos como Tokyo Night, Catppuccin, Dracula, Gruvbox y Nord. También acepta los temas `.yaml` de Warp, con su foto.

Pon **tu foto de fondo** y regula su intensidad y su desenfoque. Terminaluchi baja el brillo solo donde haga falta para que el texto siempre se lea.

<img src="docs/ajustes.png" alt="Ajustes de apariencia con los temas">

### ➕ Y además

- Pestañas, grupos y paneles divididos, con terminales abajo; si cierras una pestaña sin querer, `Ctrl+Mayús+Z` la reabre
- Proyectos de varias carpetas que se abren juntos; lee las *launch configurations* de Warp
- Puertos en uso por tus proyectos, para abrirlos o detenerlos
- Estadísticas de uso de tus agentes
- Al volver a abrirla, tus pestañas y sesiones siguen ahí

## ⚖️ Comparación con Warp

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

## 🔒 Privada y cuidadosa

- **Sin cuenta, sin nube y sin telemetría.** La aplicación no hace conexiones de red.
- Tu historial queda en tu equipo, en archivos que solo tú puedes leer.
- Mirar un repositorio ajeno no ejecuta sus filtros ni sus programas de git.
- Lo que pegas llega sin caracteres de control escondidos.

## 📦 Instalación

### 🐧 Linux

**Con el paquete** (x86_64; Ubuntu 22.04, Debian 12, Fedora 36 o más nuevos). Baja `Terminaluchi-Linux.tar.gz` de
[**Releases**](https://github.com/erigsml/TERMINALUCHI/releases) y, en la carpeta donde quedó:

```bash
tar xzf Terminaluchi-Linux.tar.gz
bash Terminaluchi-Linux/instalar.sh
```

**Desde el código.** Necesitas [Rust](https://rustup.rs), un compilador de C y fontconfig:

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

### 🪟 Windows (en pruebas)

1. Baja `Terminaluchi-Windows.zip` de [**Releases**](https://github.com/erigsml/TERMINALUCHI/releases).
2. Descomprímelo donde quieras, con sus archivos juntos.
3. Abre `terminaluchi.exe`. No instala nada ni pide ser administrador.

Trae **PowerShell, Git Bash y WSL**, cada una con su historial: se eligen en la flechita junto al `+`. La de siempre
se cambia con `shell` en `~/.config/terminaluchi/config.toml`. Pide Windows 10 (1809) o más nuevo.

Como el programa no está firmado, Windows puede avisarte al abrirlo.

<details>
<summary><b>Lo que todavía falta en Windows</b></summary>

<br>

- Avisos del escritorio: por ahora parpadea el botón de la barra de tareas.
- Reconocer los agentes que corren dentro de WSL.
- Las mediciones de memoria de arriba son de Linux.
- No abras carpetas descomprimidas de alguien en quien no confías: un repositorio preparado podría hacer que git
  se conecte a otro equipo con tu usuario de Windows. Clonar con `git clone` no tiene ese problema.

</details>

## ⌨️ Atajos

| Acción | Atajo |
|---|---|
| Historial de comandos | `↑` |
| Paleta de comandos | `Ctrl+Mayús+P` |
| Nueva pestaña | `Ctrl+Mayús+T` |
| Reabrir la pestaña cerrada | `Ctrl+Mayús+Z` |
| Nueva sesión de Claude Code | `Ctrl+Mayús+N` |
| Dividir a la derecha / abajo | `Ctrl+Mayús+D` / `Ctrl+Mayús+E` |
| Terminales de abajo | `Ctrl+Ñ` |
| Abrir un proyecto | `Ctrl+Mayús+L` |
| Buscar en la terminal | `Ctrl+Mayús+F` |
| Bloque anterior / siguiente | `Ctrl+Mayús+↑` / `Ctrl+Mayús+↓` |
| Ajustes | `Ctrl+,` |

Todos se cambian desde Ajustes o en `~/.config/terminaluchi/config.toml`.

## Configuración

`Ctrl+,` abre los Ajustes, con secciones y un buscador. `Ctrl +`, `Ctrl −`, `Ctrl 0` y Ctrl + rueda cambian el zoom de **toda** la ventana; el tamaño del texto de la terminal va aparte.

Todo se guarda en `~/.config/terminaluchi/config.toml`, que también puedes editar a mano: los cambios se aplican al guardar, sin reiniciar, y si algo está mal te dice en qué línea.

```toml
zoom = 110
tamano = 13
tema_sistema = true        # claro u oscuro, según tu escritorio
fondo = "~/Imágenes/galaxia.jpg"
fondo_intensidad = 40
copiar_al_seleccionar = true
atajo.barra = "ctrl+b"
```

## 🤝 Ayudar

¿Algo falla o tienes una idea? Abre un [issue](https://github.com/erigsml/TERMINALUCHI/issues/new/choose). Para cambiar el código, mira [CONTRIBUTING.md](CONTRIBUTING.md). Lo nuevo de cada versión está en [CHANGELOG.md](CHANGELOG.md).

## 📄 Licencia

[MIT](LICENSE) © 2026 Soerig. Puedes usarla, cambiarla y compartirla; solo conserva el aviso de la licencia.

## 💜 Créditos

- Inspirada en [midudev](https://midu.dev) y en lo bien que se siente [Warp](https://www.warp.dev).
- El motor de terminal es [`alacritty_terminal`](https://github.com/alacritty/alacritty).
- Iconos de marcas de [Simple Icons](https://simpleicons.org) y emojis de [Noto](https://github.com/googlefonts/noto-emoji).

Los nombres y logos de otros productos son de sus dueños. Este proyecto no está afiliado a ninguno. Las capturas usan proyectos de ejemplo.
