# Comparación con Warp

Medido en la misma laptop (8 núcleos, 8 GB de RAM, Fedora con KDE en Wayland, pantalla de 1366×768):

| | **Terminaluchi** | Warp |
|---|---:|---:|
| Memoria en uso (RAM + swap) | **17 – 33 MB** | 339 MB |
| Hilos | **6** | 57 |
| Espacio en disco | **~22 MB** | 356 MB |

## Cómo se midió

- **Fecha y versión:** diciembre de 2026, con Warp `v0.2026.12.16`.
- **Memoria:** `Pss` + `SwapPss` de `/proc/<pid>/smaps_rollup`, solo la aplicación, sin las shells ni los programas de adentro.
- **No es un laboratorio.** Las dos estaban en uso real: Warp llevaba más de tres horas abierto; Terminaluchi se midió
  varias veces, entre 1 y 28 minutos después de abrirla, con dos a cuatro pestañas. Tus números van a variar.
- **Disco:** el programa más la fuente de emojis, contra la carpeta de instalación de Warp.

## Cuándo te conviene Warp

Si usas macOS, o quieres su IA integrada y sus funciones de equipo.
Terminaluchi es para Linux, con Windows en pruebas, y no trae IA propia: le deja ese trabajo a los agentes que ya usas.

## Por qué gasta tan poco

- **Sin navegador adentro.** Es un solo programa nativo.
- **Repinta solo lo que cambia.** Si un agente mueve una línea, se dibuja esa parte y no la ventana entera.
  En una prueba con 30 cambios por segundo, eso bajó el uso de un núcleo de 16,7 % a 3,7 %.
- **Las pestañas que no ves no se dibujan.**

