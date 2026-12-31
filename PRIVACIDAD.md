# Privacidad

Última actualización: 30 de diciembre de 2026.

**Terminaluchi no recopila ni envía tus datos.** No pide cuenta, no tiene anuncios ni estadísticas de uso, y su autor no recibe nada de lo que haces en ella.

## Lo que lee y guarda en tu equipo

- **Lo suyo:** tu configuración, las pestañas y carpetas que tenías abiertas, el historial de comandos, tus espacios de trabajo y las fotos de fondo que elijas.
- **Tus carpetas:** muestra los archivos y los cambios de git de las carpetas que abres.
- **Tus agentes:** si usas Claude Code u otro agente, lee las sesiones que este ya guarda en tu equipo para mostrarte el historial y el uso, y conserva un índice para buscar más rápido.
- **El chat:** si lo usas, tus conversaciones se guardan en tu equipo. Cada mensaje llega al agente que eliges, junto con lo hablado antes si cambias de uno a otro.
- **La memoria:** tus notas son archivos en tu carpeta de documentos. Los agentes del chat reciben la lista y leen las que necesitan; los de tus terminales conectados al Baúl también pueden buscarlas y leerlas. Así que lo que escribas ahí puede llegar a sus servicios. Se apaga en Ajustes, Chat.
- **El dictado:** si lo activas, tu voz se transcribe en tu equipo. El audio no se guarda ni se envía. El texto queda donde estés escribiendo y, si se lo mandas a un agente, le llega como cualquier mensaje.
- **El Baúl:** si lo usas, las cuentas y API keys que guardes, cifradas con tu clave maestra. La clave no se guarda en ningún lado, así que nadie puede recuperarla. Si tus agentes piden usar algo, se anota la fecha, quién lo pidió, su nombre, la orden o la página y tu respuesta, nunca la clave.

Todo se queda en tu equipo. Para borrarlo, elimina estas carpetas:

- **Windows:** `%USERPROFILE%\.config\terminaluchi` y `%LOCALAPPDATA%\Terminaluchi`. Si la instalaste desde Microsoft Store, la segunda está dentro de los datos de la aplicación y Windows la borra al desinstalarla.
- **Linux:** `terminaluchi` dentro de `~/.config`, `~/.cache`, `~/.local/state` y `~/.local/share`.

Tus notas de la memoria están aparte, en `Memoria`, dentro de tu carpeta de documentos.

## Los programas que abres tú

PowerShell, Git Bash, git, los agentes y cualquier otro programa que ejecutes dentro de la terminal pueden conectarse a internet por su cuenta. De esos datos se encarga cada programa, con su propia política de privacidad.

Si instalas Terminaluchi desde Microsoft Store o GitHub, esos servicios tratan los datos de la descarga según sus políticas. Lo mismo pasa con Hugging Face si descargas un modelo para el dictado.

## Cambios y contacto

Si esto cambia, se actualizará esta página. ¿Dudas? Abre un [issue](https://github.com/erigsml/TERMINALUCHI/issues). Es público: no pongas datos personales.

---

## Privacy (English)

**Terminaluchi does not collect or send your data.** It has no accounts, ads or usage tracking, and its author receives nothing about what you do in it. Your settings, open tabs, command history and workspaces, and an index of the agent sessions already stored on your computer, stay on your computer. If you use the chat, your messages and the shared memory notes the agent needs are sent to the agent you choose. If you turn on voice dictation, your speech is transcribed on your computer and the audio is never stored or sent; its model is downloaded once from Hugging Face. If you use the vault (Baúl), your credentials are stored encrypted with your master password, which is never saved. Programs you run inside the terminal may connect to the internet on their own, under their own privacy policies. Questions: open an [issue](https://github.com/erigsml/TERMINALUCHI/issues) (public, so please leave out personal data).
