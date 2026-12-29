# Cómo ayudar

Gracias por querer mejorar Terminaluchi.

## Avisar de un error o proponer algo

Abre un [issue](https://github.com/erigsml/TERMINALUCHI/issues/new/choose). Antes de pegar una captura o la salida de un comando, revisa que no tenga contraseñas ni datos privados.

Si es un problema de seguridad, no lo publiques: infórmalo en privado desde la pestaña [Security](https://github.com/erigsml/TERMINALUCHI/security/advisories/new).

## Cambiar el código

Necesitas lo mismo que para [instalar desde el código](README.md#instalación).

```bash
cargo run --release      # abrirla
cargo test --release     # probarla
```

- Un cambio por *pull request*, lo más pequeño posible. Si es grande, abre antes un issue para hablarlo.
- Tiene que funcionar en Linux y en Windows. GitHub la compila y prueba en los dos.
- El código, los comentarios y los commits van en español. Los commits empiezan con `feat:`, `fix:`, `docs:`, `test:` o `ci:`.
- Cuida la memoria: antes de sumar una biblioteca, mira si de verdad hace falta.
- No copies código de Warp ni de otros proyectos con una licencia incompatible con la MIT.
- Anota lo que se note al usarla en `CHANGELOG.md`, bajo «Sin publicar».

Lo que envíes queda bajo la [licencia MIT](LICENSE).

## Publicar una versión

1. Pon el número nuevo en `Cargo.toml` y corre `cargo build` para que cambie también `Cargo.lock`.
2. En `CHANGELOG.md`, cambia «Sin publicar» por el número y la fecha.
3. Súbelo a `main` y crea la etiqueta: `git tag v0.5.0` y `git push origin v0.5.0`. El último commit no puede llevar `[skip ci]`: GitHub tampoco publicaría la etiqueta.

GitHub prueba, empaqueta, firma y publica las descargas, los comandos de instalar y los repositorios de apt y dnf. Las claves se preparan una sola vez con `bash herramientas/preparar-firma.sh`. El paquete para Microsoft Store queda como «Tienda» en esa misma ejecución y se sube a mano en Partner Center. Para ensayarlo sin publicar nada, abre **Actions → Publicar → Run workflow**.
