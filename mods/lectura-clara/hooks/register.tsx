import { atom, read, update } from 'claude-code'
import type { EngineInterface, Register } from 'claude-code'

import { elegir } from './paletas'
import type { Paleta } from './paletas'
import { enMarcha, partir } from './partes'

const GUARDADAS = 100

/** Cada cuánto se mira si cambiaron los colores de Ajustes o el tema de Claude Code. */
const CADA_MS = 1000
const clave = atom({ plugin: 'lectura-clara', key: 'colores' } as const, '')
const tema = atom({ plugin: 'lectura-clara', key: 'tema' } as const, '')
/** Terminaluchi deja lo elegido junto a la carpeta del mod, no dentro: ahí Claude Code lo recargaría entero. */
const elegida = ($: EngineInterface) => $.fs.read(`${$.plugin.root}/../colores.txt`).then(t => t.trim(), () => '').then(t => t || 'dracula')
const temaPuesto = ($: EngineInterface) => $.settings.read({ key: 'theme' }).then(String, () => '')
const colores = async ($: EngineInterface): Promise<Paleta> =>
  elegir((await read($, clave)) || await elegida($), (await read($, tema)) || await temaPuesto($))

/** Las respuestas que cerraron un turno con trabajo, por su comienzo. */
const finales = atom({ plugin: 'lectura-clara', key: 'finales' } as const, [])
const huella = (t: string) => t.trim().slice(0, 300)

// Los comandos, los cambios y sus resultados no se tocan: salen como siempre.
export const register: Register = on => {
  // Al cambiar los colores se vuelve a pintar lo que ya está en pantalla.
  on('session.start', async ($, e, next) => {
    let puesta = ''
    let puesto = ''
    const mirar = async () => {
      const [c, t] = await Promise.all([elegida($), temaPuesto($)])
      if (c !== puesta) { puesta = c; await update($, clave, () => c) }
      if (t !== puesto) { puesto = t; await update($, tema, () => t) }
    }
    await mirar()
    $.clock.every(CADA_MS, mirar)
    return next(e)
  }).catch(($, e, next) => next(e))

  let huboTrabajo = false
  on('tool.call', ($, e, next) => { huboTrabajo = true; return next(e) }).catch(($, e, next) => next(e))
  on('turn.complete', async ($, e, next) => {
    if (e.agentId !== undefined) return next(e)
    const esFinal = huboTrabajo && e.reason === 'answer' && e.answer.trim() !== ''
    huboTrabajo = false
    if (esFinal) await update($, finales, v => [...v, huella(e.answer)].slice(-GUARDADAS))
    return next(e)
  })

  // La respuesta, con colores para títulos, negritas, viñetas y código. La que cierra un trabajo lleva una línea fina encima.
  on('ui.render', { component: 'AssistantMessage' }, async ($, e, next) => {
    if (e.surface !== 'terminal' || e.props.isSummary) return next(e)
    const esFinal = (await read($, finales)).includes(huella(e.props.text))
    const k = await colores($)
    const { Box, Markdown, Text } = $.ui.resolve(e)
    // Sin llegar al borde, para que nunca salte de renglón.
    const raya = Math.max(1, (e.viewport?.columns ?? 60) - 2)
    return (
      <Box flexDirection="column" marginTop={1}>
        {esFinal ? <Box marginBottom={1}><Text color={k.orden}>{'─'.repeat(raya)}</Text></Box> : null}
        <Box flexDirection="row">
          <Box width={2} flexShrink={0}><Text color={esFinal ? k.titulo : k.marca}>{e.props.isFirstOfReply ? '●' : ' '}</Text></Box>
          <Box flexDirection="column" flexGrow={1} flexShrink={1}>
            {partir(e.props.text).map(p =>
              p.tipo === 'hueco' ? <Text> </Text>
              : p.tipo === 'titulo' ? <Text bold color={k.titulo}>{p.t}</Text>
              : p.tipo === 'md' ? <Box paddingLeft={p.sangria}><Markdown text={p.t} /></Box>
              : <Box flexDirection="row" paddingLeft={p.sangria}>
                  {p.marca ? <Box flexShrink={0} marginRight={1}><Text color={k.marca}>{p.marca}</Text></Box> : null}
                  <Box flexShrink={1}><Text color={k.texto}>{p.trozos.map(q => q.tipo === 'fuerte' ? <Text bold color={k.fuerte}>{q.t}</Text> : q.tipo === 'codigo' ? <Text color={k.codigo}>{q.t}</Text> : q.t)}</Text></Box>
                </Box>)}
          </Box>
        </Box>
      </Box>
    )
  })

  // Lo que está corriendo: el título con color y el comando apagado. Al terminar sale como siempre.
  on('ui.render', { component: 'ToolUse' }, async ($, e, next) => {
    const p = e.props
    const m = e.surface === 'terminal' && p.isRunning && !p.isExpanded && (p.tool === 'Bash' || p.tool === 'PowerShell') ? enMarcha(p.input) : undefined
    if (m === undefined) return next(e)
    const k = await colores($)
    const { Box, Text } = $.ui.resolve(e)
    return (
      <Box flexDirection="column" marginTop={1}>
        <Text wrap="truncate-end" color={k.haciendo}>{`● ${m.titulo}…`}</Text>
        {m.orden.map(l => <Box paddingLeft={4}><Text wrap="truncate-end" color={k.orden}>{l}</Text></Box>)}
      </Box>
    )
  })
  on('ui.render', { component: 'ToolGroup' }, async ($, e, next) => {
    const p = e.props
    const cual = p.calls.findLast(q => q.isRunning) ?? p.calls.at(-1)
    const m = e.surface === 'terminal' && p.isActive && !p.isExpanded && p.isCallsOnly ? enMarcha(cual?.input) : undefined
    if (m === undefined) return next(e)
    const k = await colores($)
    const { Box, Text } = $.ui.resolve(e)
    return (
      <Box flexDirection="column" marginTop={1}>
        <Text wrap="truncate-end"><Text color={k.haciendo}>{`● ${m.titulo}…`}</Text>{p.calls.length > 1 ? <Text color={k.orden}>{`  ${p.calls.length} pasos`}</Text> : ''}</Text>
        {m.orden.map(l => <Box paddingLeft={4}><Text wrap="truncate-end" color={k.orden}>{l}</Text></Box>)}
      </Box>
    )
  })

  // Cuánto tardó no hace falta para leer: con ctrl+o se ve.
  on('ui.render', { component: 'TurnDuration' }, ($, e, next) => {
    if (e.surface !== 'terminal' || e.props.isExpanded || e.props.waitingFor !== undefined) return next(e)
    const { Box } = $.ui.resolve(e)
    return <Box />
  })
}
