<p align="center">
  <img src="docs/portada.jpg" alt="Terminaluchi con tres agentes: uno trabajando y dos listos, y una terminal al lado">
</p>

<p align="center">
  <a href="https://apps.microsoft.com/detail/9PBQ6D9SZJW9"><img src="https://get.microsoft.com/images/es%20dark.svg" height="52" alt="Descargar Terminaluchi en Microsoft Store"></a>
</p>

<p align="center">
  <a href="https://github.com/erigsml/TERMINALUCHI/releases/latest">Descargar</a>
  ·
  <a href="#instalación">Instalación</a>
  ·
  <a href="#el-baúl-tus-agentes-usan-tus-claves-con-tu-permiso">El Baúl</a>
  ·
  <a href="#atajos">Atajos</a>
  ·
  <a href="#comparación-con-warp">Comparación con Warp</a>
  ·
  <a href="CHANGELOG.md">Cambios</a>
  ·
  <a href="CONTRIBUTING.md">Contribuir</a>
</p>

<p align="center">
  <a href="https://github.com/erigsml/TERMINALUCHI/blob/main/LICENSE"><img src="https://img.shields.io/badge/licencia-MIT-666?labelColor=333" alt="Licencia MIT"></a>
  <a href="https://github.com/erigsml/TERMINALUCHI/releases"><img src="https://img.shields.io/github/downloads/erigsml/TERMINALUCHI/total?label=descargas&amp;labelColor=333&amp;color=666" alt="Descargas"></a>
  <a href="https://github.com/erigsml/TERMINALUCHI/stargazers"><img src="https://img.shields.io/github/stars/erigsml/TERMINALUCHI?style=social&amp;label=Estrellas" alt="Estrellas"></a>
  <a href="https://github.com/erigsml/TERMINALUCHI/releases/latest"><img src="https://img.shields.io/github/v/release/erigsml/TERMINALUCHI?label=versi%C3%B3n&amp;labelColor=333&amp;color=666" alt="Última versión"></a>
  <a href="#instalación"><img src="https://img.shields.io/badge/sistemas-Linux%20%7C%20Windows-666?labelColor=333" alt="Linux y Windows"></a>
</p>

# Terminaluchi

**Todos tus agentes de código en una sola terminal, en unos 30 MB de RAM.**

Ves cuál trabaja, cuál terminó y cuál te necesita. Y con **el Baúl**, pueden entrar a tus cuentas y usar tus API keys sin que les pegues una clave en el chat: ellos piden, tú decides.

Hecha en Rust. Funciona en Linux y, en pruebas, en Windows.

## Por qué existe

Warp me gustaba mucho: los bloques, las pestañas, lo cuidado que se ve. Pero en una laptop con 8 GB de RAM,
con varios agentes y el navegador abiertos, cada mega cuenta, y la terminal se llevaba cientos.

Terminaluchi se queda con lo que más usaba, le suma lo que necesito para trabajar con agentes y lo hace
con **unas 10 veces menos memoria**.

**El objetivo:** que los agentes hagan más por ti y que el control siga siendo tuyo. Por eso te muestra qué hace
cada uno, qué cambió en tu código y, ahora, qué clave quiere usar y para qué.

## Qué trae

### Sabes qué hace cada agente, sin ir a mirar

La barra los ordena por lo que importa: **te esperan**, **trabajando** y **listos**. Si uno termina o te
necesita mientras estás en otra cosa, te avisa, y con un clic vuelves a su sesión.

Reconoce Claude Code, Codex, Gemini, Copilot, Cursor, Antigravity, Grok y opencode.

### El Baúl: tus agentes usan tus claves, con tu permiso

Tarde o temprano un agente necesita entrar a un sitio o usar una API key, y terminas pegándola en el chat o
dejándola en un archivo. El Baúl la guarda cifrada en tu equipo, detrás de una clave maestra.

<img src="docs/baul.png" alt="El Baúl abierto, con cuentas y API keys por categorías y el detalle de una de ellas">

Se lo pides con tus palabras: «entra a mi campus y dime qué tareas tengo» o «transcribe este audio con Groq».
Antes de usar nada, ves **qué agente lo pide y qué va a hacer**. Respondes una vez, 15 minutos o no.

<img src="docs/permiso.png" alt="Claude Code pide permiso para usar la API key de Groq y se ve el comando completo">

- **Cuentas:** Terminaluchi escribe la contraseña por el agente, y solo en el sitio que guardaste. El agente no la recibe.
- **API keys:** se le entregan solo al comando que autorizaste y se tapan en lo que responde.
- **Actividad:** queda anotado qué pidió cada uno y qué le respondiste, nunca la clave.
- **Se cierra solo** tras 10 minutos sin usarlo.

Conectar un agente es un clic. Con Claude Code, Antigravity, Codex y Gemini se hace solo; para los demás, copias una guía.

<img src="docs/agentes.png" alt="Pantalla para conectar agentes al Baúl, con dos ya conectados">

<details>
<summary><b>Qué protege y qué no</b></summary>

<br>

- **Cifrado:** Argon2id y XChaCha20-Poly1305. Si olvidas la clave maestra, nadie puede recuperar lo guardado.
- **La sesión abierta:** el agente no recibe tu contraseña, pero sí puede actuar dentro de la cuenta a la que lo dejaste entrar.
- **Las API keys:** el comando que autorizas recibe la llave. Lee la orden antes de aceptar: un programa malicioso de tu usuario podría leerla mientras corre.
- **Para iniciar sesión** hace falta el navegador [Obscura](https://github.com/h4ckf0r0day/obscura): si ya lo usas con Claude Code, el Baúl toma su configuración al conectar. Las API keys funcionan sin él.
- **En Windows** el Baúl guarda y copia tus claves; los agentes todavía no pueden usarlas.

</details>

### Tu historial, con una flecha

Pulsa <kbd>↑</kbd> y sale todo lo que has usado: en qué carpeta, hace cuánto y si falló. Escribe para filtrar,
<kbd>Enter</kbd> lo ejecuta y <kbd>Tab</kbd> lo deja en el prompt para editarlo.

<img src="docs/historial.png" alt="Historial de comandos abierto con la flecha arriba">

### Cambia de carpeta o de rama con un clic

La versión de Node, la carpeta, la rama y los cambios están a la vista en el prompt. Haz clic en la carpeta o
en la rama, escribe para filtrar y <kbd>Enter</kbd>.

<img src="docs/ramas.png" alt="Lista de ramas abierta desde el prompt, con pestañas agrupadas por proyecto">

### Cada comando es un bloque

Con su duración, su error en rojo y un botón para copiar solo la salida. Mientras escribes, te sugiere
comandos de tu historial según la carpeta en la que estás.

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

Temas incluidos como Tokyo Night, Catppuccin, Dracula, Gruvbox y Nord. También acepta los temas `.yaml` de Warp, con su foto.

Pon **tu foto de fondo** y regula su intensidad y su desenfoque. Terminaluchi baja el brillo solo donde haga falta para que el texto siempre se lea.

<img src="docs/ajustes.png" alt="Ajustes de apariencia con los temas">

### Y además

- Pestañas, grupos y paneles divididos, con terminales abajo; si cierras una pestaña sin querer, `Ctrl+Mayús+Z` la reabre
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

- **Sin cuenta, sin nube y sin telemetría.** La aplicación no hace conexiones de red; si un agente entra a un sitio, lo hace con el navegador Obscura.
- Tu historial queda en tu equipo, en archivos que solo tú puedes leer.
- Mirar un repositorio ajeno no ejecuta sus filtros ni sus programas de git.
- Lo que pegas llega sin caracteres de control escondidos.

## Instalación

### Linux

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

### Windows (en pruebas)

<a href="https://apps.microsoft.com/detail/9PBQ6D9SZJW9"><img src="https://get.microsoft.com/images/es%20dark.svg" height="44" alt="Descargar Terminaluchi en Microsoft Store"></a>

Desde la Store se instala sin avisos y se actualiza sola, aunque las versiones nuevas llegan antes a GitHub: hoy ahí está la 0.5.0, sin el Baúl.

O con el instalador:

1. Baja `Terminaluchi-Instalador.exe` de [**Releases**](https://github.com/erigsml/TERMINALUCHI/releases/latest).
2. Ábrelo y sigue los pasos. No pide ser administrador.
3. Abre Terminaluchi desde el menú Inicio.

Para actualizar, cierra Terminaluchi e instala la versión nueva encima: tu configuración se conserva.

**Sin instalar:** baja `Terminaluchi-Windows.zip`, descomprímelo con sus archivos juntos y abre `terminaluchi.exe`.

Trae **PowerShell, Git Bash y WSL**, cada una con su historial: se eligen en la flechita junto al `+`. La de siempre
se cambia con `shell` en `~/.config/terminaluchi/config.toml`. Pide Windows 10 (1809) o más nuevo.

Como las descargas no están firmadas, Windows puede avisarte al abrirlas.

<details>
<summary><b>Lo que todavía falta en Windows</b></summary>

<br>

- Avisos del escritorio: por ahora parpadea el botón de la barra de tareas.
- Reconocer los agentes que corren dentro de WSL.
- Que los agentes usen el Baúl.
- Las mediciones de memoria de arriba son de Linux.
- No abras carpetas descomprimidas de alguien en quien no confías: un repositorio preparado podría hacer que git
  se conecte a otro equipo con tu usuario de Windows. Clonar con `git clone` no tiene ese problema.

</details>

## Atajos

| Acción | Atajo |
|---|---|
| Historial de comandos | `↑` |
| Paleta de comandos | `Ctrl+Mayús+P` |
| Nueva pestaña | `Ctrl+Mayús+T` |
| Reabrir la pestaña cerrada | `Ctrl+Mayús+Z` |
| Baúl de claves | `Ctrl+Mayús+A` |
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

## Ayudar

¿Algo falla o tienes una idea? Abre un [issue](https://github.com/erigsml/TERMINALUCHI/issues/new/choose). Para cambiar el código, mira [CONTRIBUTING.md](CONTRIBUTING.md). Lo nuevo de cada versión está en [CHANGELOG.md](CHANGELOG.md).

## Privacidad

Terminaluchi no recopila ni envía tus datos. Los detalles están en [PRIVACIDAD.md](PRIVACIDAD.md).

## Licencia

[MIT](LICENSE) © 2026 Soerig. Puedes usarla, cambiarla y compartirla; solo conserva el aviso de la licencia.

## Créditos

- Inspirada en [midudev](https://midu.dev) y en lo bien que se siente [Warp](https://www.warp.dev).
- El motor de terminal es [`alacritty_terminal`](https://github.com/alacritty/alacritty).
- Iconos de marcas de [Simple Icons](https://simpleicons.org) y emojis de [Noto](https://github.com/googlefonts/noto-emoji).
- El fondo de la portada se hizo con Gemini.

Los nombres y logos de otros productos son de sus dueños. Este proyecto no está afiliado a ninguno. Las capturas usan proyectos de ejemplo.
