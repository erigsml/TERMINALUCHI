# Memoria compartida: plan

Lo que la persona le enseña a un agente lo saben todos. Son notas `.md` normales, con el formato de Obsidian, y Terminaluchi las muestra, las edita y dibuja su grafo sin depender de Obsidian.

## Cómo se guarda

```
Documentos/Memoria/           visible y propia; se cambia en Ajustes, Chat
  Persona/                    quién es y cómo le gusta trabajar
    Textos sin tecnicismos.md
  Metodologías/               cómo se hacen las cosas
  Skills/                     los pasos de una tarea, para cualquier agente
  Proyectos/
    mi-tienda/                decisiones de un proyecto
```

- Nace vacía: las notas las pones tú o las guarda un agente cuando se lo dices. Las de arriba son un ejemplo.
- «Documentos» es la carpeta que diga el sistema (XDG). Si ahí ya hay una «Memoria» con cosas de otro, no se mezcla: se usa «Memoria de Terminaluchi» y se avisa.
- Persona, Metodologías y Skills valen en todas partes; lo de Proyectos, solo en el suyo.
- El nombre del archivo es el título, y con él se enlaza: `[[Textos sin tecnicismos]]`. También valen `[[nota|otro texto]]`, `[[nota#sección]]` y `[[Proyectos/mi-tienda/nota]]`.
- Arriba van las propiedades, en YAML: `resumen`, `creada` y `origen`. Lo que añadas desde Obsidian se respeta al actualizar la nota.
- Si eliges una carpeta que ya tiene cosas, como tu propio vault, la memoria usa solo una subcarpeta suya, «Memoria de Terminaluchi», y no lee lo demás.
- Una skill es una nota con pasos. En el índice van su nombre y cuándo usarla; los pasos se leen al hacer falta. Vive solo aquí: no se escribe en las carpetas de cada agente ni se importan las que ya tengas.

## Cómo llega a los agentes

| Quién | Índice breve | Notas enteras | Guardar |
|---|---|---|---|
| Claude Code y Grok | con el primer mensaje, y otra vez si cambió | herramientas `memoria_buscar` y `memoria_leer` | `memoria_guardar` |
| Antigravity | igual | la orden `terminaluchi-chat memoria …` | la misma orden |
| Sesiones delegadas | igual | igual que su motor | no: ahí quien pide es otro agente, no la persona |

El índice lo pone la app dentro del mensaje, así que no depende de MCP. Tiene un tope de letras que se cambia en Ajustes.

## Reglas

- Para guardar, el agente cita las palabras de la persona y la app comprueba que estén en ese chat. Si la nota dice algo más que esas palabras, no se guarda sola: queda propuesta en el chat, entera, con «Guardar» y «No». Lo guardado se ve en el chat con «Deshacer». Con «Acceso total» no se pregunta.
- Actualizar pide la `version` que se leyó: si otro la cambió entretanto, no se pisa. Un título parecido a otro se avisa antes de crear un duplicado.
- Lo que parezca contraseña, API key o token se rechaza y se manda al Baúl. Si aparece en una nota escrita a mano, no se entrega a los agentes.
- Una nota informa, y una skill explica pasos: ninguna da permisos. Los permisos del chat los sigue llevando la app.
- Nada de `..`, rutas absolutas ni enlaces simbólicos.
- Una nota no carga imágenes ni abre nada por su cuenta. Sus enlaces solo llevan a otra nota o, con un clic, a una página `http(s)`.

## Etapas

1. Almacén y pruebas (`src/memoria/`).
2. Que los tres agentes la reciban.
3. Lista, lectura y edición, con el editor que ya existe.
4. Grafo.

## La página

El mockup es `docs/memoria/mockup.html`. Tres columnas: las carpetas, la nota con su formato y el grafo.

- Un punto por nota, con el color de su tipo y más grande cuantos más enlaces tenga. Un anillo marca la abierta. Una nota que se enlaza pero no existe sale tenue, y al tocarla se ofrece crearla.
- Los nombres nunca se enciman: si dos chocan, se ve el del punto con más enlaces. Al acercarse aparecen los demás.
- Pasar por un punto, por un enlace o por una fila de las carpetas resalta esa nota y sus vecinas.
- Se acomoda antes de mostrarse. Solo se mueve al arrastrar un punto; quieto no gasta nada.
- Sin sitio, primero se esconde el grafo, que queda en un botón, y después las carpetas.
