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
| `src/dictado/mod.rs` | Estado, eventos y dibujo: micrófono, controles de la barra y lista de modelos de Ajustes |
| `src/dictado/previa.rs` | El texto en vivo, dibujado en el cursor; el programa no lo recibe hasta el final |
| `src/dictado/proceso.rs` | `terminaluchi dictar <modelo> <idioma> <micrófono>`: el proceso aparte que oye y transcribe |
| `src/dictado/motor.rs` | El trait `Motor` y el de TinyASR |
| `src/dictado/modelos.rs` | Tabla `MODELOS`, descarga con `curl`, comprobación BLAKE2b, importación y borrado |
| `src/dictado/microfono.rs` | Windows: `waveIn`. Linux: `parec` o `arecord` |
| `terceros/tinyasr` | Copia sin cambios de TinyASR. Ver su `LEEME.md` |

- Va en un proceso aparte para que, al terminar, el sistema recupere toda la RAM. La ventana le manda `fin` para pedir el texto final; si se cierra la entrada, sale sin más.
- Otro modelo de TinyASR es una fila en `MODELOS`. De otra familia, además un valor en `Familia` (que se reconoce por la extensión) y su `Motor` en `con_motor`.
- `dictado_modelo` es `por_idioma` (de fábrica, y lo que vale si falta) o el archivo de un modelo. El proceso manda además `Nivel`, para las barras, y `Firme`, para dejar en tenue lo recién oído, que suele cambiar.
- Un modelo importado no es de fiar. Se copia como `importando.tzf` (tope: 200 MB ya abierto), `dictar --probar` lo abre y le hace oír algo con 1 GB de memoria como máximo, y solo si termina bien pasa a llamarse `mio-<nombre>.tzf`.
- Opciones: `dictado`, `dictado_idioma`, `dictado_microfono` y `dictado_modelo`. Atajo: Ctrl+Mayús+S, que con el dictado apagado le llega al programa.

## Ojo con la licencia

TinyASR en crates.io (0.1.0) es **GPL-3.0** y choca con la MIT de este proyecto. El de GitHub es Apache-2.0 desde el 29 de diciembre de 2026: por eso está copiado en `terceros/`.

## Medido (Windows 11, i7-12700)

- Cargar el modelo: 0,15 a 0,25 s.
- RAM del proceso: 67 a 85 MB mientras dicta. Al terminar desaparece.
- Español normal: sin errores en la frase de prueba con tres voces sintéticas; bastante bien con una voz real.
- Palabras en inglés dentro del español: mal. «Haz un commit» sale «azunkamit» y «pull request», «pool Request».
- La lista de palabras propias de TinyASR (`set_context_phrases`) casi no ayudó, y con más fuerza metió errores nuevos. No se usa.

## Medido (Linux, Fedora 44, compilación de desarrollo)

- Del arranque a oír: 0,6 a 0,9 s. Del `fin` al texto: 1,1 s; con el equipo muy cargado, varios segundos.
- RAM del proceso: 83 MB de pico.
- Voz real en español (LibriVox): casi todo bien. La sintética de espeak-ng, mal.

## Seguridad de los modelos importados

Se leyó el cargador de `terceros/tinyasr` y no se encontró ninguna lectura fuera de límites. Un modelo hecho con mala idea sí puede pedir decenas de GB (`from_tensors`, en `model.rs`, copia las salidas por cada idioma): por eso el límite de memoria.

Además se abrieron y usaron 440 copias estropeadas al azar del modelo español con AddressSanitizer: 342 se rechazaron, 95 funcionaron, 3 desbordaron una multiplicación (`step`, `kernels.rs:5042`; en la app solo da un texto malo) y ninguna leyó fuera de sitio. No se comprobó qué caminos del procesador (AVX2, VNNI, AVX-512) recorrió.

## Comprobado

En Linux, con un audio en lugar del micrófono: descarga real, dictar en la terminal, cancelar, borrar, importar uno bueno y rechazar cinco malos (texto, cabecera falsa, cortado, basura y bomba), y que el proceso muera si matan la ventana.

En Windows, con un audio en lugar del micrófono: descarga real, dictar en la terminal y en el chat, cancelar, cambiar de idioma y borrar el modelo.

## Pendiente

- [ ] **Dictar dentro de la app con un micrófono de verdad.** La captura con `waveIn` compila y lista los micrófonos, pero nadie la ha usado todavía. La prueba con voz real se hizo con un programa aparte que grababa con ffmpeg.
- [ ] **La captura de Linux con `parec`.** Lista los micrófonos con `pactl`, pero nadie ha dictado con uno todavía.
- [ ] Volver a abrirlo en Windows: los cambios de Linux y de los modelos solo se han compilado para ahí, incluido el límite de memoria con un Job Object y elegir el archivo a importar.
- [ ] Probar el paquete de Microsoft Store: ahora declara el permiso `microphone`.
- [ ] Inglés mezclado: decidir si vale la pena un corrector con palabras propias («pool request» → «pull request»). Solo arreglaría errores que se repiten.
- [ ] Probar los idiomas de los otros siete modelos: están en la lista, pero nadie ha dictado en ellos.
- [ ] Con todo eso bien, unir a `main` y publicar según `CONTRIBUTING.md`.

## Probarlo

```bash
cargo run --release
```

Cierra antes la Terminaluchi instalada: comparten configuración. Luego, Ajustes → General → Dictado por voz (beta), actívalo, descarga un modelo (34 MB) y elige el micrófono.

Sin micrófono: compila con `--features pruebas` y pon en `TLU_VOZ` la ruta de un `.wav` mono, de 16 bits y 16 kHz, con cabecera de 44 bytes. `TLU_GUION` maneja la ventana desde un archivo; para no tocar tu perfil, cambia `USERPROFILE` y `LOCALAPPDATA` (en Linux, las `XDG_*_HOME`). `importa RUTA` importa un modelo sin la ventana de elegir.

En las pruebas, lanza los programas con `crate::sistema::orden`. Con `Command::new`, en Windows cada uno puede abrir una ventana de terminal.
