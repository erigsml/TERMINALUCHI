# Cambios

Lo que cambia en cada versión. Los números siguen el [versionado semántico](https://semver.org/lang/es/).

## Sin publicar

### Novedades

- Si Claude se queda parado esperando tu respuesta, arriba a la derecha queda un aviso naranja que late cada medio minuto hasta que le contestes. Al tocarlo vas a esa terminal.
- Los subagentes de Claude, bajo su sesión en la barra izquierda: un numerito avisa cuántos hay y al tocarlo se despliegan. Toca uno para ver su conversación en una pestaña, como en Claude Code.
- Las secciones de la barra izquierda se pliegan al tocar su título, y así se quedan al volver a abrir.
- Llévate tus archivos a otro programa: arrástralos desde el árbol, o clic derecho y «Copiar». Una foto llega tal cual es, y también se puede arrastrar o copiar con `Ctrl+C` cuando la tienes abierta. En Linux hace falta Wayland.
- En Wayland, soltar un archivo sobre la terminal escribe su ruta, como ya pasaba en los demás.
- Clic derecho en un archivo o carpeta del árbol: crear, renombrar, duplicar, pegar, mover a la papelera, verlo en el explorador, copiar su ruta desde el proyecto y usar una foto de fondo. Nada pisa lo que ya existe.
- «Pegar aquí» guarda en esa carpeta los archivos que copiaste o, en Linux, también una captura de pantalla.
- Elige varios archivos con `Ctrl` o `Mayús` para copiarlos, arrastrarlos, duplicarlos o tirarlos juntos.
- Un SVG abierto trae su barra: cambia cada color (o todos) con la paleta, una rueda de colores o su código, cópialo como imagen o guárdalo en PNG, JPG o SVG, de 256 a 4096 px. El original no se toca. Cualquier foto también se puede guardar como PNG o JPG con clic derecho.
- Clic derecho en una pestaña: duplicarla, reabrir la última cerrada, abrir su carpeta, copiar la ruta y «Cerrar las de la derecha».

### Cambios

- El Baúl, más sobrio: iconos sueltos, sin cuadros de colores, y filas con borde. Pasa el ratón por una fila para copiar su clave sin abrirla.

### Arreglos

- Al abrir una terminal ya no salen dos líneas pegadas bajo las pestañas.
- El desenfoque de la foto de fondo se ve igual de fuerte en pantallas con escala.
- La lista de sesiones ya no deja un hueco cuando se acorta estando desplazada.
- En una ventana angosta, «Terminal» y «Baúl» ya no se enciman en la barra de abajo.
- Tras Ctrl+C o un Enter vacío, las etiquetas de la carpeta pasan al prompt nuevo en vez de quedarse en el viejo.

## [0.6.0] - 2026-12-24

### Novedades

- El Baúl: guarda tus cuentas y API keys cifradas en tu equipo, detrás de una clave maestra. Botón «Baúl» abajo o `Ctrl+Mayús+A`. Se cierra solo tras 10 minutos sin usarlo; el tiempo se cambia en Ajustes.
- En Linux, tus agentes pueden usar lo que guardas en el Baúl: pulsa «Conectar agentes», elige Claude Code, Antigravity, Codex o Gemini, y pídeselo con tus palabras. Una tarjeta te muestra quién lo pide y qué va a hacer, y tú decides: una vez, 15 minutos o no. Queda anotado en el registro.
  - Cuentas: inicia sesión en el sitio guardado, y solo en ese, con el navegador [Obscura](https://github.com/h4ckf0r0day/obscura). La contraseña no pasa por el agente.
  - API keys: ejecuta un comando con la llave y la tapa en la salida. Los demás agentes pueden hacerlo con `terminaluchi baul usar NOMBRE -- comando`.

### Arreglos

- Un menú abierto sobre la terminal ya no parpadea ni queda tapado a trozos.
- Un agente recién instalado aparece en «Nueva sesión» sin reiniciar Terminaluchi.
- Las etiquetas de carpeta y rama ya no quedan pegadas a la línea de arriba ni a lo que escribes.

## [0.5.1] - 2026-12-23

### Arreglos

- Linux: sin JetBrains Mono instalada, las letras de la terminal salían separadas. Ahora usa la de ancho fijo de tu sistema.

## [0.5.0] - 2026-12-23

### Novedades

- Instalador para Windows: la deja en el menú Inicio, no pide ser administrador y se desinstala como cualquier programa.
- Preparada para Microsoft Store.
- [Página de privacidad](https://github.com/erigsml/TERMINALUCHI/blob/main/PRIVACIDAD.md): Terminaluchi no recopila ni envía tus datos.

## [0.4.1] - 2026-12-23

### Novedades

- Terminaluchi ahora tiene licencia MIT. Las descargas traen la suya y las de los proyectos que usa.

## [0.4.0] - 2026-12-23

### Novedades

- Botones en el prompt: versión de Node, carpeta, rama y cambios de git. Clic en la carpeta o en la rama para ir a otra.
- Reabrir la pestaña cerrada, en el menú del `+` o con `Ctrl+Mayús+Z`.
- La pestaña activa se distingue mejor.
- Iconos en el menú del `+`.
- Paquete para Linux, sin compilar.

### Arreglos

- Windows: el icono ya sale en la barra de tareas.
- Al cambiar el tamaño de la ventana, las pestañas ya no se ven dobles.
- Git Bash: la línea que escribías podía verse corrida.

## [0.3.0] - 2026-12-23

### Novedades

- Ajustes rediseñados, con secciones, buscador y muestra al momento.
- Foto de fondo, con intensidad y desenfoque.
- Zoom de toda la ventana.
- `config.toml` se aplica al guardar y dice en qué línea hay un error.
- Tema claro u oscuro según el sistema.

### Arreglos

- Windows: al cambiar el tamaño de la ventana, un comando anterior podía confundirse con el actual.

## [0.2.0] - 2026-12-22

### Novedades

- Primera versión para Windows, en pruebas, con PowerShell, Git Bash y WSL.
- Historial de comandos con `↑`.
