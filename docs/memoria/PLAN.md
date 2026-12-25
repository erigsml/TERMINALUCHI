# Memoria compartida: plan

Lo que la persona le enseña a un agente lo saben todos. Son notas `.md` normales, con el formato de Obsidian, y Terminaluchi las muestra, las edita y dibuja su grafo sin depender de Obsidian.

## Cómo se guarda

```
Documentos/Memoria/           visible y propia; se cambia en Ajustes, Chat
  Persona/                    quién es y cómo le gusta trabajar
    Sin coautor en los commits.md
  Metodologías/               cómo se hacen las cosas
  Skills/                     los pasos de una tarea, para cualquier agente
  Proyectos/
    mi-tienda/                decisiones de un proyecto
```

- «Documentos» es la carpeta que diga el sistema (XDG). Si ahí ya hay una «Memoria» con cosas de otro, no se mezcla: se usa «Memoria de Terminaluchi» y se avisa.
- Persona, Metodologías y Skills valen en todas partes; lo de Proyectos, solo en el suyo.
- El nombre del archivo es el título, y con él se enlaza: `[[Sin coautor en los commits]]`. También valen `[[nota|otro texto]]`, `[[nota#sección]]` y `[[Proyectos/mi-tienda/nota]]`.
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

- Para guardar, el agente cita las palabras de la persona y la app comprueba que estén en ese chat. Frena lo que venga de una web o de un archivo ajeno; no es infalible, y por eso lo guardado se ve en el chat con «Deshacer».
- Actualizar pide la `version` que se leyó: si otro la cambió entretanto, no se pisa. Un título parecido a otro se avisa antes de crear un duplicado.
- Lo que parezca contraseña, API key o token se rechaza y se manda al Baúl. Si aparece en una nota escrita a mano, no se entrega a los agentes.
- Una nota informa, y una skill explica pasos: ninguna da permisos. Los permisos del chat los sigue llevando la app.
- Nada de `..`, rutas absolutas ni enlaces simbólicos.

## Etapas

1. Almacén y pruebas (`src/memoria/`).
2. Que los tres agentes la reciban.
3. Lista, lectura y edición, con el editor que ya existe.
4. Grafo: color por tipo, tamaño según sus enlaces y vecinos resaltados al pasar por encima. Las carpetas salen como centros suaves, para que con una sola nota ya se vea algo. Se mueve hasta acomodarse y entonces deja de gastar.
