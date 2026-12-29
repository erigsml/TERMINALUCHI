# Pendiente: publicar la 0.9.1

Anotado el 2026-12-29. Borra este archivo al terminar.

**No unas `memoria-windows` a `main` todavía:** la versión final no compila para Windows y la publicación fallaría.

## Qué trae la rama

En Windows, los agentes de la terminal también usan la memoria: buscan, leen y proponen notas, que se guardan solo si las aceptas.

- **Linux:** pasa todo en GitHub, también la prueba con la app abierta (`herramientas/probar-memoria.mjs`).
- **Windows:** pasan las 179 pruebas, y la prueba con la app abierta pasa en una compilación de desarrollo. Falta la versión final.

## Qué falla

`cargo build --release` en Windows termina en `rustc-LLVM ERROR: out of memory`. Con `main` no pasa. Es el mismo error que se esquivó en `83d77b3`, al dejar fuera de Windows «Conectar agentes». Esta rama la activa.

La traza (`-C llvm-args=-opt-bisect-limit=2147483647`, con `lto=off` y `codegen-units=1`) se corta en el paso `x86-isel` de dos funciones de `src/baul_vista.rs`:

1. `pintar_lado`: ahí se arregla recorriendo `b.agentes` por posición y no con `iter().take(7).enumerate().rev()`. También sacando la tarjeta «Conectar agentes» a su propia función.
2. `pintar_union`: **sin resolver.** Al arreglar la primera, se cae en esta.

## Qué ya se probó y no sirve

- Cambiar `lto`, `codegen-units` u `opt-level`, quitar la vectorización o usar Rust 1.100.1.
- En `pintar_union`: recorrer los agentes por posición, incluso junto con el arreglo de `pintar_lado`.
- Separar el collage, los puntos, `chapa` o `circulo` en funciones propias. Se probó sin arreglar `pintar_lado`, así que no descarta que ayude en `pintar_union`.

## Cómo seguir

1. Con `pintar_lado` arreglada, partir `pintar_union`: el collage por un lado y cada fila de la lista por otro. Sin el collage y sin la tarjeta del menú, sí compiló.
2. Si no basta, leer el código intermedio de `pintar_union`. Lo saca la ejecución 52567114070 de GitHub Actions, si terminó bien.
3. Salida rápida: en Windows, mostrar «Conectar agentes» sin collage ni tarjeta en el menú. Compiló con `lto=off` y `codegen-units=1`; falta probarla con el perfil normal. Sin la tarjeta hay que dejar otra entrada a esa pantalla.
4. Cuando compile: correr `windows.yml` y `linux.yml` en la rama, unirla a `main`, subir la versión a 0.9.1 en `Cargo.toml`, `Cargo.lock` y `CHANGELOG.md`, y poner la etiqueta `v0.9.1`.

Compila las variantes en GitHub: en una PC con 16 GB, el compilador pasó de 7 GB. La rama `prueba-llvm` tiene lo necesario (`arreglo.py` y su `windows.yml`). Es temporal: bórrala al terminar y no la unas.

Tampoco está hecho: la memoria desde WSL, y una conversación real con Antigravity usando la memoria.
