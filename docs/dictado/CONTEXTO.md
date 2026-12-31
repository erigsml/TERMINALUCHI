# Dictado por voz: dónde quedó

Última actualización: 30 de diciembre de 2026. Rama `feat/dictado`. Sin unir a `main` y sin publicar.

Para seguir en otra sesión: «Lee `docs/dictado/CONTEXTO.md` y sigamos con lo pendiente».

## Qué es

Un micrófono en la barra de abajo que escribe lo que dices, en la terminal y en el chat. **Beta y apagado de fábrica.** El modelo es TinyASR, de Telegram, y corre en el equipo.

Decidido con el autor:

- Opcional: quien no lo active no descarga nada ni gasta RAM.
- Nunca envía ni ejecuta lo dictado: solo lo deja escrito.
- Preparado para sumar otros modelos. Por ahora solo el de Telegram; Whisper quedó descartado por lento.

## Cómo está hecho

| Archivo | Qué hace |
|---|---|
| `src/dictado/mod.rs` | Estado, eventos y dibujo: micrófono, recuadro con el texto en vivo y tarjeta de Ajustes |
| `src/dictado/proceso.rs` | `terminaluchi dictar <idioma> <micrófono>`: el proceso aparte que oye y transcribe |
| `src/dictado/motor.rs` | El trait `Motor` y el de TinyASR |
| `src/dictado/modelos.rs` | Tabla `MODELOS`, descarga con `curl`, comprobación BLAKE2b y borrado |
| `src/dictado/microfono.rs` | Windows: `waveIn`. Linux: `parec` o `arecord` |
| `terceros/tinyasr` | Copia sin cambios de TinyASR. Ver su `LEEME.md` |

- Va en un proceso aparte para que, al terminar, el sistema recupere toda la RAM. La ventana le manda `fin` para pedir el texto final; si se cierra la entrada, sale sin más.
- Otro modelo de TinyASR es una fila en `MODELOS`. De otra familia, además un valor en `Familia` y su `Motor`.
- Opciones: `dictado`, `dictado_idioma` y `dictado_microfono`. Atajo: Ctrl+Mayús+S, que con el dictado apagado le llega al programa.

## Ojo con la licencia

TinyASR en crates.io (0.1.0) es **GPL-3.0** y choca con la MIT de este proyecto. El de GitHub es Apache-2.0 desde el 29 de diciembre de 2026: por eso está copiado en `terceros/`.

## Medido (Windows 11, i7-12700)

- Cargar el modelo: 0,15 a 0,25 s.
- RAM del proceso: 67 a 85 MB mientras dicta. Al terminar desaparece.
- Español normal: sin errores en la frase de prueba con tres voces sintéticas; bastante bien con una voz real.
- Palabras en inglés dentro del español: mal. «Haz un commit» sale «azunkamit» y «pull request», «pool Request».
- La lista de palabras propias de TinyASR (`set_context_phrases`) casi no ayudó, y con más fuerza metió errores nuevos. No se usa.

## Comprobado

Con un audio en lugar del micrófono: descarga real, dictar en la terminal y en el chat, cancelar, cambiar de idioma y borrar el modelo.

## Pendiente

- [ ] **Dictar dentro de la app con un micrófono de verdad.** La captura con `waveIn` compila y lista los micrófonos, pero nadie la ha usado todavía. La prueba con voz real se hizo con un programa aparte que grababa con ffmpeg.
- [ ] Probarlo en Linux. `microfono.rs` se compiló suelto en Windows; la app entera no se ha compilado ahí con esto.
- [ ] Probar el paquete de Microsoft Store: ahora declara el permiso `microphone`.
- [ ] Inglés mezclado: decidir si vale la pena un corrector con palabras propias («pool request» → «pull request»). Solo arreglaría errores que se repiten.
- [ ] Probar francés y alemán: están en la lista, pero no se han usado.
- [ ] Con todo eso bien, unir a `main` y publicar según `CONTRIBUTING.md`.

## Probarlo

```bash
cargo run --release
```

Cierra antes la Terminaluchi instalada: comparten configuración. Luego, Ajustes → General → Dictado por voz (beta), actívalo, descarga el modelo (34 MB) y elige el micrófono.

Sin micrófono: compila con `--features pruebas` y pon en `TLU_VOZ` la ruta de un `.wav` mono, de 16 bits y 16 kHz, con cabecera de 44 bytes. `TLU_GUION` maneja la ventana desde un archivo; para no tocar tu perfil, cambia `USERPROFILE` y `LOCALAPPDATA`.

En las pruebas, lanza los programas con `crate::sistema::orden`. Con `Command::new`, en Windows cada uno puede abrir una ventana de terminal.
