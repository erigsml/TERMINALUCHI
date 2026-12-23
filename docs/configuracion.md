# Atajos y configuración

## Atajos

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

## Programas opcionales en Linux

`git` para ver cambios, `bat` para colorear código, `notify-send` para los avisos, y las fuentes [JetBrains Mono](https://www.jetbrains.com/lp/mono/) e [Inter](https://rsms.me/inter/), que son las que usa de fábrica.

## Shells en Windows

PowerShell, Git Bash y WSL tienen cada una su historial. Se eligen en la flecha junto al `+`; la predeterminada se cambia con `shell` en `config.toml`.

## Limitaciones en Windows

- Los avisos del escritorio no están listos: por ahora parpadea el botón de la barra de tareas.
- No reconoce los agentes que corren dentro de WSL.
- Git Bash a veces pierde la primera tecla justo después de cambiar el tamaño de la ventana.
- No abras carpetas descomprimidas de alguien en quien no confías: un repositorio preparado podría hacer que git se conecte a otro equipo con tu usuario de Windows. Clonar con `git clone` no tiene ese problema.
