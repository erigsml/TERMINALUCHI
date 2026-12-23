<p align="center">
  <img src="docs/principal.png" alt="Terminaluchi con tres agentes: uno trabajando y dos listos, y una terminal al lado">
</p>

<p align="center">
  <a href="https://github.com/erigsml/TERMINALUCHI/releases/latest">Descargar</a>
  ·
  <a href="docs/configuracion.md">Atajos y configuración</a>
  ·
  <a href="docs/comparacion.md">Comparación con Warp</a>
  ·
  <a href="CHANGELOG.md">Cambios</a>
  ·
  <a href="CONTRIBUTING.md">Contribuir</a>
</p>

# Terminaluchi

Una terminal ligera para trabajar con varios agentes de código a la vez. Está hecha en Rust, funciona en Linux y Windows, y usa unos 30 MB de RAM ([medido en Linux](docs/comparacion.md)).

Reconoce Claude Code, Codex, Gemini, Copilot, Cursor, Antigravity, Grok y opencode. No trae IA propia: usa los agentes que ya tienes.

## Qué ofrece

- **Agentes a la vista.** La barra lateral muestra cuáles te esperan, cuáles trabajan y cuáles terminaron, y te avisa cuando cambian.
- **Comandos en bloques.** Cada uno con su duración, su error y un botón para copiar la salida.
- **Historial con la flecha arriba.** Todos tus comandos, con su carpeta y si fallaron. Escribe para filtrar.
- **Git desde el prompt.** La carpeta, la rama y los cambios están a la vista; un clic basta para cambiar de carpeta o de rama, o revisar el diff.
- **Proyectos.** Pestañas agrupadas y paneles divididos que se abren juntos. También lee las *launch configurations* de Warp.
- **Visor y editor.** Código, imágenes y SVG se abren ahí mismo.
- **Temas.** Trae Tokyo Night, Catppuccin, Dracula, Gruvbox y Nord, y acepta los temas de Warp.

## Instalación

### Windows

Descarga `Terminaluchi-Windows.zip` de la [última versión](https://github.com/erigsml/TERMINALUCHI/releases/latest), descomprímelo y abre `terminaluchi.exe`. Requiere Windows 10 (1809) o posterior y funciona con PowerShell, Git Bash y WSL.

El programa todavía no está firmado, así que Windows puede mostrar un aviso al abrirlo. El soporte para Windows está en pruebas; estas son sus [limitaciones](docs/configuracion.md#limitaciones-en-windows).

### Linux

Descarga `Terminaluchi-Linux.tar.gz` de la [última versión](https://github.com/erigsml/TERMINALUCHI/releases/latest) y ejecuta:

```bash
tar xzf Terminaluchi-Linux.tar.gz
bash Terminaluchi-Linux/instalar.sh
```

Es para x86_64, con Ubuntu 22.04, Debian 12, Fedora 36 o posteriores. Se instala solo para tu usuario, sin `sudo`.

### Desde el código

Necesitas [Rust](https://rustup.rs). En Linux, también un compilador de C y fontconfig (`gcc fontconfig-devel` en Fedora, `build-essential libfontconfig-dev` en Debian y Ubuntu).

```bash
git clone https://github.com/erigsml/TERMINALUCHI.git
cd TERMINALUCHI
bash instalar.sh          # Linux
cargo build --release     # Windows: queda en target\release
```

## Privacidad

Sin cuenta, sin nube y sin telemetría. La aplicación no hace conexiones de red y tu historial se queda en tu equipo. Mirar un repositorio ajeno no ejecuta sus filtros ni sus programas de git.

## Contribuir

Los errores y las ideas van en [issues](https://github.com/erigsml/TERMINALUCHI/issues/new/choose). Para cambiar el código, lee [CONTRIBUTING.md](CONTRIBUTING.md). Los problemas de seguridad se informan en privado desde la pestaña [Security](https://github.com/erigsml/TERMINALUCHI/security/advisories/new).

## Licencia

[MIT](LICENSE) © 2026 Soerig.

Inspirada en [Warp](https://www.warp.dev) y en [midudev](https://midu.dev). Usa [`alacritty_terminal`](https://github.com/alacritty/alacritty) como motor, los iconos de [Simple Icons](https://simpleicons.org) y los emojis de [Noto](https://github.com/googlefonts/noto-emoji). Los nombres y logos de otros productos son de sus dueños; este proyecto no está afiliado a ninguno.
