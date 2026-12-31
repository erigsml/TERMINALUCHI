# tinyasr

Transcribe la voz para el dictado (`src/dictado`). Es una copia sin cambios de `src`, `include`, `Cargo.toml` y `LICENSE` de
[dkaraush/tinyasr](https://github.com/dkaraush/tinyasr), en el commit `c2e03f26442ab2e4b9e14c3919a85eede2f86d84`.

Está aquí y no como dependencia normal por dos motivos:

- La única versión publicada en crates.io (0.1.0) es GPL-3.0. Desde el 29 de diciembre de 2026 el proyecto es Apache-2.0, que sí se puede incluir en un programa MIT. **No la cambies por la de crates.io** sin mirar su licencia.
- El repositorio lleva dentro más de 1 GB de modelos, y Cargo lo bajaría entero.

Para actualizarla, copia esas mismas rutas de otro commit, cambia el de arriba y comprueba que sigue leyendo los modelos de `src/dictado/modelos.rs`.
