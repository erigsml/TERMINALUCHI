# Cambios

Lo que cambia en cada versión. Los números siguen el [versionado semántico](https://semver.org/lang/es/).

## [0.11.2] - 2027-01-01

### Cambios

- El borde de color sale solo donde hay varios paneles juntos. Un archivo, un agente o una terminal que está solo arriba o abajo ocupa toda su parte, sin borde. Entre paneles queda menos espacio.
- En Windows, las terminales nuevas con PowerShell se abren al instante, como ya pasaba en Linux: siempre hay una cargada de antemano. La primera al abrir Terminaluchi tarda lo de siempre. Ocupa la memoria de un PowerShell más, y se apaga en Ajustes → Terminal → Tener una terminal lista.

## [0.11.1] - 2027-01-01

### Cambios

- Los bloques de código del chat, de los Markdown ya dibujados y de las notas de la Memoria también llevan colores, si dicen de qué lenguaje son.

## [0.11.0] - 2026-12-31

### Novedades

- Los archivos Markdown (`.md`) se abren ya dibujados, para leerlos cómodo: títulos, listas, tablas, código, imágenes del proyecto y enlaces. Arriba a la derecha pasas al texto sin formato, donde se editan, y de vuelta. Las imágenes de internet no se cargan: quedan como enlace.
- Barra de desplazamiento también en los programas que ocupan toda la terminal, como Claude Code a pantalla completa o `less`. Jálala hacia arriba o hacia abajo para moverte sin la rueda: cuanto más lejos, más rápido, y al soltarla vuelve al centro.
- El código se ve con colores en cualquier equipo, sin instalar nada: antes hacía falta tener `bat`. Reconoce más de 180 lenguajes, también Astro y Prisma, y vale para los archivos y para los cambios de Git.

### Cambios

- En el código, los comentarios van en gris para no confundirse con los textos, y se distinguen las funciones, los tipos y las propiedades. Los archivos con líneas de más de 20 000 caracteres van sin colores.
- Los botones que solo tienen icono, arriba, en la barra lateral y abajo, dicen qué son al pasar el ratón, con su atajo.
- La barra de desplazamiento de la terminal ya no se esconde al llegar abajo: se ve siempre que haya algo que subir.

## [0.10.0] - 2026-12-31

### Novedades

- Varias terminales en mosaico: Ctrl+Mayús+Enter suma otra partiendo la más grande (a la cuarta quedan cuatro iguales), Alt+flechas te lleva a la de al lado y Alt+Mayús+flechas mueve su borde. La activa lleva un borde de color, que pasa de una a otra con un fundido, y con Ctrl+Mayús+X ocupa toda la pestaña hasta que la devuelves a su sitio. Las teclas se cambian en Ajustes → Atajos.
- En el panel de abajo puedes ver varias terminales a la vez, una al lado de otra. Divide una, o haz clic derecho en la lista para juntarla con otra o separarla.
- Dictado por voz, en beta y apagado de fábrica. Actívalo en Ajustes → General → Dictado por voz y sale un micrófono abajo, que vale para la terminal y para el chat, también con Ctrl+Mayús+S. Lo que dices va saliendo donde está el cursor, también en Claude Code y otros programas, y al terminar queda escrito; nunca lo envía ni lo ejecuta. Tu voz se procesa en tu equipo: solo se baja una vez el modelo, de unos 34 MB. Un idioma por dictado: las palabras en otro pueden salir mal. Usa TinyASR, el modelo de Telegram.
- Modelos de dictado a elegir: en Ajustes hay ocho para bajar, usar o borrar, que cubren 20 idiomas, y puedes importar otros de TinyASR (`.tzf` o `.tzf.gz`). En Linux también se elige el micrófono.
- Pulir lo dictado con IA, opcional y apagado de fábrica: antes de escribirlo, un modelo de tu cuenta lo corrige, lo convierte en un prompt bien estructurado, lo traduce al inglés o hace lo que digas en tus propios modos. Funciona con Anthropic, OpenAI, Google Gemini, Groq, xAI, OpenRouter, Ollama en tu equipo o cualquier servicio compatible con OpenAI. La API key se queda en el Baúl y solo va al proveedor para el que la elegiste. Se envía el texto, no el audio, y si algo falla queda escrito lo que dictaste. Abres el Baúl una vez y esa llave queda lista hasta que cierres Terminaluchi, aunque el Baúl se cierre solo; si lo cierras a mano, se olvida.

### Cambios

- El panel «Terminal» de abajo ya no sale en una pestaña que solo tiene terminales. Sigue con los agentes, los chats y los archivos, y mientras te queden terminales abiertas en él.
- Un proyecto sin agente abre sus terminales en mosaico.
- En la lista de terminales de abajo, Ctrl+clic marca varias y el clic derecho las junta o las separa de una vez.
- El campo del chat se desplaza con la rueda cuando el texto es largo.
- Los paneles que no usas ya no se oscurecen de fábrica. Si ya tenías Terminaluchi, se queda como estaba: se cambia en Ajustes → Pestañas y paneles → Atenuar paneles.

## [0.9.2] - 2026-12-29

### Arreglos

- En Windows, otro programa del equipo ya no puede hacerse pasar por uno de tus agentes para leer tu memoria.
- En la versión de Microsoft Store, los agentes siguen conectados a tu memoria después de una actualización. Si ya los habías conectado, vuelve a hacerlo una vez en Baúl → Conectar agentes.

## [0.9.1] - 2026-12-29

### Novedades

- En Windows, los agentes que abres en la terminal también usan tu memoria, como en Linux: buscan, leen y te proponen notas, que se guardan solo si las aceptas. Se conectan con un clic en Baúl → Conectar agentes. Desde WSL todavía no.

## [0.9.0] - 2026-12-29

### Novedades

- La memoria se gestiona como en Obsidian: escribes las notas ahí mismo, creas carpetas, mueves, renombras, copias y les pones color. Al mover o renombrar una nota, sus enlaces se corrigen solos.
- Página «Agentes»: instala Claude Code, Antigravity, Grok, opencode, Codex y Copilot con un clic, en una terminal a la vista, y trae ejemplos de cómo pedirles trabajo. En Windows, opencode se instala con su guía.
- En la terminal, los agentes que levanta otro agente salen debajo de su sesión, con lo que hacen y lo que contestaron.
- En Linux, Claude Code puede abrir desde la terminal sesiones de otros agentes, y los permisos te los piden a ti. Fuera de su carpeta empiezan preguntando, salvo que en Ajustes → Chat hayas elegido «Total».
- Terminaluchi se instala con un solo comando en Linux y en Windows, que comprueba la firma de lo que baja.
- En Debian, Ubuntu, Fedora y openSUSE se actualiza con el resto del sistema: `apt upgrade`, `dnf upgrade` o `zypper update`.

## [0.8.8] - 2026-12-28

### Novedades

- Encima de donde escribes en Claude Code se ve cuánto va lleno el contexto: amarillo desde 50 %, rojo desde 75 %. Se apaga en Ajustes → Claude Code → Contexto de la conversación. Es un mod de midudev.

### Arreglos

- Los enlaces dentro de un título o una negrita se pueden pulsar, y ya no salen con sus corchetes.
- Los párrafos y el código que van dentro de una lista se quedan debajo de su viñeta.
- Al cambiar Claude Code entre claro y oscuro, los colores cambian también en lo que ya está abierto.

## [0.8.7] - 2026-12-28

### Novedades

- Al elegir los colores de Claude Code se ve una muestra debajo. Basta pasar el ratón por cada uno para ver cómo queda antes de elegirlo.
- Los colores cambian al momento en lo que ya está abierto, también en lo ya escrito, sin abrir otra terminal.

## [0.8.6] - 2026-12-28

### Novedades

- Los colores de Claude Code se eligen en Ajustes → Claude Code → Colores: Dracula, VS Code, One Dark, Monokai, Tokyo Night o Suave. De fábrica viene Dracula, con más contraste que los de antes.

### Arreglos

- Una frase entera en negrita ya no sale con el color de un título.

## [0.8.5] - 2026-12-28

### Novedades

- Claude Code tiene colores suaves en la terminal: títulos, negritas, viñetas y código se distinguen de un vistazo. Se apagan en Ajustes → Claude Code → Lectura clara.
- Lo que Claude Code está corriendo sale en azul suave y su comando en gris, para que no compita con la respuesta.
- En el chat, una foto pegada se ve como `35ef56.png` y no con toda su dirección. El agente la sigue recibiendo completa.

## [0.8.4] - 2026-12-28

### Novedades

- Claude Code se lee mejor en la terminal: una línea fina marca dónde empieza la respuesta final.
- Pasa el ratón por una foto pegada, `[Image #1]`, y se abre. Pide la pantalla completa de Claude Code.
- Abajo a la derecha de Claude Code se ve lo gastado de tu suscripción en 5 horas y en la semana.
- Las tres se apagan en Ajustes → Claude Code. Solo funcionan en las terminales de Terminaluchi y no tocan tu configuración de Claude Code. Las dos últimas son de midudev.

## [0.8.3] - 2026-12-28

### Arreglos

- Mientras una página HTML o una imagen carga, el chat enseña un recuadro de su tamaño en vez del texto `![…]`, y nada salta cuando llega.
- Si un agente enseña varias páginas, se preparan hasta tres a la vez.
- Una imagen que no se puede abrir queda como un enlace normal.

## [0.8.2] - 2026-12-28

### Novedades

- En Windows, las páginas HTML que enseña un agente ya se ven dentro del chat, como en Linux. Hace falta Chrome, Edge o Brave. Se dibujan sin internet y sin poder leer archivos de otros equipos.

### Arreglos

- La barra de la derecha del chat ya se puede arrastrar, y al tocarla salta a ese punto de la conversación.
- Una pestaña fuera de un grupo ya no parece de él: va separada y su raya es gris, no del color del grupo.
- En Windows, una carpeta escrita con otras mayúsculas ya cuenta como la misma para saber de qué proyecto es una pestaña.
- «Quitar del grupo» sale siempre que haya grupos; si la pestaña no está en ninguno, apagado.

## [0.8.0] - 2026-12-28

### Novedades

- **Fotos en su sitio**: al pegar o adjuntar una foto en el chat, su dirección sale en azul donde estás escribiendo y su miniatura arriba, en el mismo orden. Si borras una, se va la otra.
- **La memoria también en las terminales**: Claude Code, Antigravity y los demás agentes conectados al Baúl buscan y leen tus notas aunque no uses el chat. Para guardar una, te la enseñan en la ventana y tú la aceptas. Si ya los tenías conectados, solo hay que abrirlos de nuevo.
- **Git en el árbol de carpetas**, como en VS Code: `U` es nuevo, `M` cambiado, `A` agregado y `!` en conflicto. Las carpetas llevan un punto si algo de dentro cambió, y cada repositorio dice cuántos cambios tiene y cuántos commits faltan por subir (`↑`) o bajar (`↓`).
- Un archivo abierto con cambios sin guardar lleva un punto en el árbol.
- Al abrir un archivo se ve qué líneas cambiaron desde el último commit: verde lo nuevo, ámbar lo cambiado y un triángulo rojo donde se borró algo. También mientras escribes.
- **Miniatura del archivo** a la derecha, con los cambios marcados: haz clic o arrástrala para moverte.
- **Ir a la definición**: con `Ctrl` apretado, haz clic en una función, un tipo o una variable y se abre donde está escrita. Si hay varias, eliges. Busca por texto en el repositorio, sin instalar nada.
- Un número en el botón de carpetas dice cuántos archivos tienes sin guardar.
- Al pasar el ratón por una marca de git, dice qué significa.

- **opencode en el chat**, con los proveedores y modelos que tengas conectados. Si conectas otro, sale solo en la lista, bajo su nombre. Pide permiso igual que los demás, aunque en su configuración lo tenga todo permitido.
- **Uso** tiene su propia página, aparte de Estadísticas: lo que te queda en cada agente (5 horas, semana, mes), cuándo vuelve y los tokens de hoy, de 7 días y de 30. Se abre con el medidor de arriba o tocando el porcentaje debajo del chat.
- En el chat, clic derecho en un archivo o una carpeta para abrirlo, verlo en el explorador, copiarlo o copiar su ruta. También se puede arrastrar a otra aplicación.
- Las rutas que un agente escribe como código se pueden tocar si existen: una carpeta se abre en el explorador.

### Arreglos

- En Windows, `Ctrl+V` en el chat ya pega capturas e imágenes copiadas. También «Pegar aquí» en el árbol de carpetas.
- opencode ya no avisa que terminó cuando solo le pasaste el ratón por encima, por ejemplo al ir a Estadísticas.
- opencode aparece junto a los demás agentes aunque su carpeta no esté en el PATH con que se abrió la ventana.
- El Baúl también responde a los agentes del chat: antes los rechazaba aunque estuviera abierto.
- La barra de la derecha de una terminal ya se puede arrastrar. Si estás al final, sale al acercar el ratón.
- «Conectar agentes» ya conecta Grok, y lo muestra como conectado si usa la configuración de Claude Code.
- En Windows, minimizar la ventana dejaba lo que escribía un agente en una columna muy angosta.
- Con muchas pestañas, la flecha del «+» ya no se monta sobre los botones de la derecha.
- La barra de la derecha de un archivo ya se puede arrastrar; también en los cambios de un commit.
- Una pestaña que se va a una carpeta de fuera del proyecto sale sola de su grupo. Si entra en la de otro proyecto abierto, se une a él. Los grupos hechos a mano no cambian.

## [0.7.1] - 2026-12-25

### Novedades

- Las fotos y las páginas del chat se abren encima, sin otra pestaña: acerca con la rueda, muévela arrastrando y pasa a la siguiente con las flechas. Con clic derecho se abren en otra pestaña o en el navegador.

### Arreglos

- Si una imagen del chat cambiaba con el mismo nombre, se seguía viendo la anterior.
- Los agentes que tienen su propia memoria saben que lo que les enseñas va también a la compartida.

## [0.7.0] - 2026-12-25

### Novedades

- **Chat**: una conversación en la que eliges el agente de cada mensaje (Claude Code, Grok o Antigravity), con las suscripciones que ya tienes abiertas en tu equipo. Al cambiar de agente, el nuevo recibe lo hablado. La primera vez, una bienvenida te muestra lo que puedes hacer y por dónde empezar; se vuelve a ver desde Ajustes, Acerca de.
- El chat dice siempre en qué proyecto, carpeta y rama estás. Toca el nombre para cambiar. El agente conoce todas las carpetas del proyecto.
- Escribe `!` y un comando para ejecutarlo ahí mismo, en la carpeta del chat. El agente ve la salida con tu siguiente mensaje.
- **Que otro lo revise**: bajo la última respuesta, elige otro agente para que la compruebe sin cambiar nada. Lo que encuentre vuelve al chat. Nunca se lanza solo.
- Un mensaje en cola se puede enviar ya: pulsa Intro otra vez. Claude lo lee a mitad del trabajo, sin pararse; a Grok y Antigravity se les interrumpe y siguen con él. Un agente también puede hacerlo con las sesiones que abrió.
- Si un agente detiene una sesión suya, lo que tenías ahí en cola vuelve al campo en vez de perderse.
- Cambia de carpeta sin salir del chat: toca la carpeta, debajo del campo, o escribe `!cd carpeta`. La conversación sigue.
- Las sesiones que levanta un agente se quedan en la barra al cerrarlas, con cómo terminaron. Un clic las vuelve a abrir.
- Proyecto nuevo desde cero: con solo ponerle nombre se crea su carpeta, y lo que nazca dentro ya es del proyecto.
- Un solo botón para elegir quién contesta: todos los modelos en una lista, con filtro por agente y buscador.
- Permisos del chat, en cuatro niveles: pregunta todo, acepta cambios, automático y acceso total. Se cambian en cualquier momento, y en Ajustes se elige con cuál empiezan los chats nuevos.
- **Delegar**: pídele a cualquier agente del chat que levante otra sesión, con el motor y el modelo que digas. Sale en la barra bajo la suya, y al terminar le cuenta el resultado.
- Las sesiones que Claude tiene en segundo plano salen en la barra; al tocarlas se abren.
- En el chat: fotos y archivos adjuntos, tablas y código con copiar, permisos a la vista, mensajes en cola, `@` para mencionar archivos, `/` para los comandos del agente y las conversaciones recientes.
- Pide un mockup y míralo en el mismo mensaje: el chat dibuja los `.html` del equipo con el navegador que ya tienes, sin internet y sin tus sesiones. Tócalo para abrirlo de verdad. Por ahora, solo en Linux.
- Claude puede usar tu Chrome desde el chat, con la extensión Claude in Chrome. Se activa en Ajustes, Chat, y las sesiones delegadas no lo reciben.
- **Tareas en una copia aparte**: el agente trabaja en su propio worktree y su propia rama. Ves los cambios y, si te gustan, «Aceptar y unir» los lleva a tu rama. Si algo choca no se toca nada, y lo descartado queda en un commit por si te arrepientes. Todo es local.
- **Suscripciones** en Estadísticas: cuánto te queda en cada ventana, cuándo vuelve y si vas más rápido de la cuenta. Debajo del chat, lo que ocupa la conversación y la ventana más apretada.
- **Memoria compartida**: lo que le enseñas a un agente lo saben todos, también al cambiar de agente y en las sesiones delegadas. Son notas `.md` normales en Documentos, en «Memoria», que también se abren con Obsidian. La carpeta se cambia en Ajustes, Chat.
- Cuando un agente quiere guardar algo, te enseña la nota y tú decides, también con acceso total. Lo guardado se puede deshacer. Las contraseñas y las claves no entran: para eso está el Baúl.
- La página Memoria (`Ctrl+Mayús+M`): tus notas por carpetas, con buscador, su formato y quién las enlaza. Se editan ahí mismo, y al borrarlas van a la papelera.
- **El grafo de tu memoria**: un punto por nota y una línea por enlace. Arrastra, acerca con la rueda y toca un punto para abrir su nota.
- Ajustes, Chat: tamaño, ancho, con qué se envía, permisos, tareas y cuándo se apaga un agente sin uso.
- Si Claude se queda parado esperando tu respuesta, arriba a la derecha queda un aviso naranja que late cada medio minuto hasta que le contestes. Al tocarlo vas a esa terminal.
- Los subagentes de Claude, bajo su sesión en la barra izquierda: un numerito avisa cuántos hay y al tocarlo se despliegan. Toca uno para ver su conversación en una pestaña, como en Claude Code.
- Las secciones de la barra izquierda se pliegan al tocar su título, y así se quedan al volver a abrir.
- Llévate tus archivos a otro programa: arrástralos desde el árbol, o clic derecho y «Copiar». Una foto llega tal cual es, y también se puede arrastrar o copiar con `Ctrl+C` cuando la tienes abierta. En Linux hace falta Wayland.
- En Wayland, soltar un archivo sobre la terminal escribe su ruta, como ya pasaba en los demás.
- Clic derecho en un archivo o carpeta del árbol: crear, renombrar, duplicar, pegar, mover a la papelera, verlo en el explorador, copiar su ruta desde el proyecto y usar una foto de fondo. Nada pisa lo que ya existe.
- «Pegar aquí» guarda en esa carpeta los archivos que copiaste o, en Linux, también una captura de pantalla.
- Elige varios archivos con `Ctrl` o `Mayús` para copiarlos, arrastrarlos, duplicarlos o tirarlos juntos.
- Un SVG abierto trae su barra: cambia cada color (o todos) con la paleta, una rueda de colores o su código, cópialo como imagen o guárdalo en PNG, JPG o SVG, de 256 a 4096 px. El original no se toca. Cualquier foto también se puede guardar como PNG o JPG con clic derecho.
- Clic derecho en una pestaña: duplicarla, reabrir la última cerrada, abrir su carpeta, copiar la ruta y «Cerrar las de la derecha».

- En el menú del `+`, pasa el ratón por un proyecto y elige cómo abrirlo: terminal, chat o cualquiera de tus agentes. Con un clic se abre como siempre.
### Cambios

- El Baúl, más sobrio: iconos sueltos, sin cuadros de colores, y filas con borde. Pasa el ratón por una fila para copiar su clave sin abrirla.

- El menú de proyectos del chat ocupa menos de la mitad: una línea por proyecto. Al pasar el ratón salen al lado sus carpetas, y junto a «Otra carpeta…», las que usas sin agrupar.
### Arreglos

- El explorador enseña todas las carpetas del proyecto también en un chat o una terminal sueltos, no solo en sus pestañas agrupadas.
- En el chat se marca el texto que está bajo el ratón, no uno corrido a la derecha.
- Arrastrar archivos del árbol fuera de la ventana y soltarlos después desde otro programa los copia, también si aquel arrastre se canceló. Devolver varios al árbol en Windows ya no crea copias, y llevar una carpeta junto con algo de dentro no lo repite.
- Al abrir una terminal ya no salen dos líneas pegadas bajo las pestañas.
- El desenfoque de la foto de fondo se ve igual de fuerte en pantallas con escala.
- La lista de sesiones ya no deja un hueco cuando se acorta estando desplazada.
- En una ventana angosta, «Terminal» y «Baúl» ya no se enciman en la barra de abajo.
- Tras Ctrl+C o un Enter vacío, las etiquetas de la carpeta pasan al prompt nuevo en vez de quedarse en el viejo.

## [0.6.0] - 2026-12-24

### Novedades

- El Baúl: guarda tus cuentas y API keys cifradas en tu equipo, detrás de una clave maestra. Botón «Baúl» abajo o `Ctrl+Mayús+A`. Se cierra solo tras 10 minutos sin usarlo; el tiempo se cambia en Ajustes.
- En Linux, tus agentes pueden usar lo que guardas en el Baúl: pulsa «Conectar agentes», elige Claude Code, Antigravity, Codex o Gemini, y pídeselo con tus palabras. Una tarjeta te muestra quién lo pide y qué va a hacer, y tú decides: una vez, 15 minutos o no. Queda anotado en el registro.
  - Cuentas: inicia sesión en el sitio guardado, y solo en ese, con el navegador [Obscura](https://github.com/h4ckf0r0day/obscura). La contraseña no pasa por el agente.
  - API keys: ejecuta un comando con la llave y la tapa en la salida. Los demás agentes pueden hacerlo con `terminaluchi baul usar NOMBRE -- comando`.

### Arreglos

- Un menú abierto sobre la terminal ya no parpadea ni queda tapado a trozos.
- Un agente recién instalado aparece en «Nueva sesión» sin reiniciar Terminaluchi.
- Las etiquetas de carpeta y rama ya no quedan pegadas a la línea de arriba ni a lo que escribes.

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
