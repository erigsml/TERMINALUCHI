# Pulir lo dictado

Un paso opcional entre dictar y escribir: el texto pasa por un modelo de la cuenta de la persona, que lo corrige o lo reescribe. **Apagado de fábrica.** Se activa en Ajustes → General → Dictado por voz → Pulir con IA.

## Lo que se cumple siempre

- Lo dictado no se pierde. Si falla, tarda más de 30 s, llega cortado o vacío, o se cancela, se escribe el original; si no fue por cancelar, se dice por qué.
- Nunca se envía ni se ejecuta. En una terminal queda en un solo renglón; en el chat conserva los saltos.
- Se escribe en el panel donde se dictó, aunque después se cambie a otro. Si ese panel se cerró, se copia.
- Sale el texto, nunca el audio.

## Cómo está hecho

| Archivo | Qué hace |
|---|---|
| `src/pulir/mod.rs` | El flujo y el permiso de la llave. Entra por `terminar_dictado` |
| `src/pulir/red.rs` | Tabla `PROVEEDORES`, los dos formatos (Anthropic y OpenAI), `curl` y limpieza de la respuesta |
| `src/pulir/modos.rs` | Modos de fábrica y propios, y el encargo que recibe el modelo |
| `src/pulir/vista.rs` | «Puliendo…», avisos, Ajustes y editor de modos |

- Otro proveedor compatible con OpenAI es una fila en `PROVEEDORES`. Los modelos se le piden a él: no hay lista en el código.
- `pulir.json`, junto a `config.toml`, guarda solo los modos propios y los de fábrica que se cambiaron.

## Seguridad

- **La llave vive en el Baúl.** `config.toml` solo tiene el nombre de su ficha. Hay que abrirlo una vez por sesión de la app: si después se cierra solo, esa llave, y ninguna otra, sigue en la memoria hasta salir. Se olvida al cerrar el Baúl a mano, al apagar el pulido o al cambiar de proveedor, dirección o llave. Usarla no aplaza el cierre automático. Cada uso queda en su actividad (en Windows todavía no hay actividad).
- **Va ligada a un proveedor y a una dirección**, dentro del Baúl cifrado. Si otro programa cambia `config.toml`, no se envía nada: hay que elegirla otra vez. Sin llave solo se puede usar un servidor de este equipo.
- **Solo https**, o http en `localhost`, `127.0.0.1` y `::1`. No se siguen redirecciones.
- **La llave y el texto entran a `curl` por su entrada**, con `--config -`: no quedan en los argumentos, el entorno ni el disco.
- **Lo dictado va marcado como dato**, no como instrucciones. Eso reduce el riesgo de que el modelo lo obedezca, pero no lo elimina: por eso el resultado solo se deja escrito.
- **La respuesta no es de fiar:** se le quitan controles y secuencias de terminal, y tiene tope de tamaño.

## Comprobado

En Linux, con un servidor falso en `localhost`: respuesta buena, 401, lenta, enorme, redirección, cortada, con secuencias de terminal, cancelada y con la dirección cambiada a mano. En `/proc`, `curl` no mostró la llave ni el texto en argumentos ni entorno.

## Falta

- Probarlo con cada proveedor de verdad: los formatos salen de su documentación, del 30 de diciembre de 2026.
- Probarlo en Windows.
