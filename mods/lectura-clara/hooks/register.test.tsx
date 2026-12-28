import { expect, test } from 'claude-code/testing'

test('los comandos y los cambios salen como siempre', async ($, on) => {
  on('ui.render', ($, e) => { const { Text } = $.ui.resolve(e); return <Text>motor</Text> })
  for (const tool of ['Bash', 'Read', 'Edit']) for (const isRunning of [true, false]) {
    const c = { tool_use_id: 't1', tool, input: { command: 'ls' }, isRunning, isErrored: false, isInterrupted: false }
    for (const sitio of [{ component: 'ToolUse', props: c }, { component: 'ToolGroup', props: { calls: [c], isActive: isRunning, isExpanded: false, isCallsOnly: true } }] as any[]) {
      const ui = await $.ui.mount({ plugin: 'lectura-clara', surface: 'terminal', requestId: 't1', ...sitio })
      expect((await ui.find({ type: 'Text' }))?.text).toBe('motor')
      await ui.unmount()
    }
  }
})
