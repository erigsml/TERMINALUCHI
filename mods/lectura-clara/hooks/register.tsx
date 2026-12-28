import { atom, read, update } from 'claude-code'
import type { Register } from 'claude-code'

const GUARDADAS = 100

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

  // La respuesta final de un trabajo lleva una línea fina encima.
  on('ui.render', { component: 'AssistantMessage' }, async ($, e, next) => {
    if (e.surface !== 'terminal' || !(await read($, finales)).includes(huella(e.props.text))) return next(e)
    const { Box, Text } = $.ui.resolve(e)
    // Sin llegar al borde, para que nunca salte de renglón.
    const raya = Math.max(1, (e.viewport?.columns ?? 60) - 2)
    return (
      <Box flexDirection="column" marginTop={1}>
        <Text color="subtle">{'─'.repeat(raya)}</Text>
        {await next(e)}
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
