import { expect, test } from 'claude-code/testing'

import { PALETAS, elegir } from './paletas'
import { partir } from './partes'

test('lo terminado sale como siempre', async ($, on) => {
  on('ui.render', ($, e) => { const { Text } = $.ui.resolve(e); return <Text>motor</Text> })
  for (const tool of ['Bash', 'Read', 'Edit']) for (const isRunning of [false]) {
    const c = { tool_use_id: 't1', tool, input: { command: 'ls' }, isRunning, isErrored: false, isInterrupted: false }
    for (const sitio of [{ component: 'ToolUse', props: c }, { component: 'ToolGroup', props: { calls: [c], isActive: isRunning, isExpanded: false, isCallsOnly: true } }] as any[]) {
      const ui = await $.ui.mount({ plugin: 'lectura-clara', surface: 'terminal', requestId: 't1', ...sitio })
      expect((await ui.find({ type: 'Text' }))?.text).toBe('motor')
      await ui.unmount()
    }
  }
})

test('separa lo que se colorea de lo que dibuja Claude Code', () => {
  const tipos = (t: string) => partir(t).map(p => p.tipo).join(' ')
  expect(tipos('# Uno\n\n**Dos**\n- **a:** b `c`\n1. d')).toBe('titulo hueco titulo linea linea')
  expect(tipos('```rs\n# no\n\n- no\n```\n| a | b |\n[x](https://e.com)')).toBe('md')
  // Lo dudoso se deja como está.
  for (const t of ['src/app.rs:12', 'un *poco* raro', 'suelto ** aquí', '> cita', '---', 'C:\\Users']) expect(tipos(t)).toBe('md')
  const q = partir('- **`src/a.rs` nuevo:** trae `x*y`')[0]!
  expect(q.tipo === 'linea' ? q.trozos : []).toEqual([{ t: 'src/a.rs', tipo: 'codigo' }, { t: ' nuevo:', tipo: 'fuerte' }, { t: ' trae ', tipo: 'normal' }, { t: 'x*y', tipo: 'codigo' }])
  // Unos asteriscos dentro del código no son una negrita.
  expect(partir('- da `**a**` y **b**')[0]).toMatchObject({ trozos: [{ t: 'da ' }, { t: '**a**', tipo: 'codigo' }, { t: ' y ' }, { t: 'b', tipo: 'fuerte' }] })
  // Una frase entera en negrita no es un título.
  expect(partir('**Pasos**')[0]).toEqual({ tipo: 'titulo', t: 'Pasos' })
  expect(partir('**Ya quedó.**')[0]).toMatchObject({ tipo: 'linea', trozos: [{ t: 'Ya quedó.', tipo: 'fuerte' }] })
  // Nada de texto se pierde.
  const p = partir('hola **b** y `c`')[0]!
  expect(p.tipo === 'linea' ? p.trozos.map(q => q.t).join('') : '').toBe('hola b y c')
})

test('lo que corre lleva su título y el comando recortado', async ($, on) => {
  on('ui.render', ($, e) => { const { Text } = $.ui.resolve(e); return <Text>motor</Text> })
  const c = { tool_use_id: 't1', tool: 'Bash', input: { command: 'a\nb\nc\nd\ne', description: 'Probar' }, isRunning: true, isErrored: false, isInterrupted: false }
  for (const sitio of [{ component: 'ToolUse', props: c }, { component: 'ToolGroup', props: { calls: [c], isActive: true, isExpanded: false, isCallsOnly: true } }] as any[]) {
    const ui = await $.ui.mount({ plugin: 'lectura-clara', surface: 'terminal', requestId: 't1', ...sitio })
    expect(await ui.find({ type: 'Text', text: /Probar…/ })).toBeDefined()
    expect(await ui.find({ type: 'Text', text: /… 2 más/ })).toBeDefined()
    await ui.unmount()
  }
})

test('la paleta es la elegida, y con un tema claro la clara', () => {
  expect(elegir('vscode', 'dark')).toBe(PALETAS.vscode)
  for (const c of [undefined, 'otra', 'toString']) expect(elegir(c, 'custom:orca')).toBe(PALETAS.dracula)
  expect(elegir('dracula', 'light-ansi').texto).toBe('#1f1f1f')
})
