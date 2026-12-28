import { atom, read, update } from 'claude-code'
import type { EngineInterface, Register } from 'claude-code'

import { enMarcha, partir } from './partes'

const GUARDADAS = 100

/** Tonos suaves, de brillo parecido, para que ninguno grite más que el texto. */
const OSCURA = { texto: '#d3d6de', titulo: '#b9b3e3', fuerte: '#e8d5b0', codigo: '#9ccabb', marca: '#8f95b8', haciendo: '#93abc9', orden: '#6f7480' }
const CLARA: typeof OSCURA = { texto: '#33363f', titulo: '#5a4fa3', fuerte: '#7d5a14', codigo: '#23705c', marca: '#6a6f96', haciendo: '#3d628c', orden: '#7d818c' }
let paleta: Promise<typeof OSCURA> | undefined
/** Según el tema de Claude Code. Se mira una vez por sesión. */
const colores = ($: EngineInterface) => paleta ??= $.settings.read({ key: 'theme' }).then(t => String(t).includes('light') ? CLARA : OSCURA, () => OSCURA)

/** Las respuestas que cerraron un turno con trabajo, por su comienzo. */
const finales = atom({ plugin: 'lectura-clara', key: 'finales' } as const, [])
const huella = (t: string) => t.trim().slice(0, 300)

// Los comandos, los cambios y sus resultados no se tocan: salen como siempre.
export const register: Register = on => {
  let huboTrabajo = false
  on('tool.call', ($, e, next) => { huboTrabajo = true; return next(e) }).catch(($, e, next) => next(e))
  on('turn.complete', async ($, e, next) => {
    if (e.agentId !== undefined) return next(e)
    const esFinal = huboTrabajo && e.reason === 'answer' && e.answer.trim() !== ''
    huboTrabajo = false
    if (esFinal) await update($, finales, v => [...v, huella(e.answer)].slice(-GUARDADAS))
    return next(e)
  })

  // La respuesta, con tonos suaves para títulos, negritas, viñetas y código. La que cierra un trabajo lleva una línea fina encima.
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
              : p.tipo === 'md' ? <Markdown text={p.t} />
              : <Box flexDirection="row" paddingLeft={p.sangria}>
                  {p.marca ? <Box flexShrink={0} marginRight={1}><Text color={k.marca}>{p.marca}</Text></Box> : null}
                  <Box flexShrink={1}><Text color={k.texto}>{p.trozos.map(q => q.tipo === 'fuerte' ? <Text bold color={k.fuerte}>{q.t}</Text> : q.tipo === 'codigo' ? <Text color={k.codigo}>{q.t}</Text> : q.t)}</Text></Box>
                </Box>)}
          </Box>
        </Box>
      </Box>
    )
  })

  // Lo que está corriendo: el título en azul suave y el comando apagado. Al terminar sale como siempre.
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
