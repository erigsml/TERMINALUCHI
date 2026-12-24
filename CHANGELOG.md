# Cambios

Lo que cambia en cada versión. Los números siguen el [versionado semántico](https://semver.org/lang/es/).

## [Sin publicar]

### Novedades

- El Baúl: guarda tus cuentas y API keys cifradas en tu equipo, detrás de una clave maestra. Botón «Baúl» abajo o `Ctrl+Mayús+A`. Se cierra solo tras 10 minutos sin usarlo; el tiempo se cambia en Ajustes.
- En Linux, tus agentes pueden usar las API keys del Baúl sin verlas: `terminaluchi baul usar NOMBRE -- comando`. Una tarjeta te muestra quién la pide y la orden completa, y tú decides: una vez, 15 minutos o no. Queda anotado en el registro.

### Arreglos

- Un menú abierto sobre la terminal ya no parpadea ni queda tapado a trozos.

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
