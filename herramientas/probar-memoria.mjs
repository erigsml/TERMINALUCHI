// Abre la ventana de verdad y, desde su terminal, un agente de mentira usa la memoria: busca, lee, y propone dos notas.
// A una se le dice que sí y a la otra que no. Corre igual en Linux y en Windows, con carpetas aparte: no toca tu memoria.
// Necesita: cargo build --release --locked --features pruebas     Uso: node herramientas/probar-memoria.mjs [programa] [carpeta-de-fotos]
import { spawn, spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const windows = process.platform === 'win32'
const barra = (r) => r.replaceAll('\\', '/')

async function agente(app, sale) {
  const p = spawn(app, ['baul', 'mcp'], { stdio: ['pipe', 'pipe', 'inherit'] })
  const esperan = new Map()
  let b = ''
  p.stdout.on('data', (d) => {
    b += d
    for (let i; (i = b.indexOf('\n')) >= 0; b = b.slice(i + 1)) { const v = JSON.parse(b.slice(0, i)); esperan.get(v.id)?.(v.result) }
  })
  let id = 0
  const di = (method, params = {}) => new Promise((si) => { esperan.set(++id, si); p.stdin.write(JSON.stringify({ jsonrpc: '2.0', id, method, params }) + '\n') })
  const usa = async (name, args) => { const r = await di('tools/call', { name, arguments: args }); return { mal: !!r.isError, texto: r.content[0].text } }
  const nota = (titulo) => ({ titulo, resumen: `Resumen de ${titulo}`, texto: `Texto de ${titulo}`, tipo: 'proyecto', cita: 'guárdalo así' })
  const r = { guia: (await di('initialize', { protocolVersion: '2025-06-18' })).instructions }
  r.herramientas = (await di('tools/list')).tools.map((t) => t.name)
  r.busca = await usa('memoria_buscar', {})
  r.lee = await usa('memoria_leer', { titulo: 'Precios' })
  r.guarda = await usa('memoria_guardar', nota('Envíos'))
  r.rechaza = await usa('memoria_guardar', nota('Regalos'))
  writeFileSync(sale, JSON.stringify(r))
  p.stdin.end()
}

function probar(app, fotos) {
  const d = mkdtempSync(join(tmpdir(), 'tlu-memoria-'))
  const en = (...r) => join(d, ...r)
  for (const c of ['casa/.config/terminaluchi', 'local', 'memoria/Persona', 'memoria/Proyectos/tienda', 'memoria/Proyectos/otra', 'tienda/.git']) mkdirSync(en(c), { recursive: true })
  mkdirSync(fotos, { recursive: true })
  writeFileSync(en('memoria/.terminaluchi'), 'prueba\n')
  const nota = (r, resumen, texto) => writeFileSync(en('memoria', r), `---\nresumen: "${resumen}"\n---\n\n${texto}\n`)
  nota('Persona/Bebida.md', 'Prefiere el té', 'Sin azúcar')
  nota('Proyectos/tienda/Precios.md', 'Van sin IVA', 'El número es 4182')
  nota('Proyectos/otra/Ajena.md', 'De otro proyecto', 'No se ve')
  writeFileSync(en('casa/.config/terminaluchi/config.toml'), `${windows ? 'shell = "powershell"\n' : ''}memoria_carpeta = "${barra(en('memoria'))}"\n`)
  const orden = `${windows ? '& ' : ''}'${barra(process.execPath)}' '${barra(fileURLToPath(import.meta.url))}' --agente '${barra(app)}' '${barra(en('sale.json'))}'`
  const foto = barra(join(fotos, 'nota-propuesta.png'))
  writeFileSync(en('guion.txt'), ['espera 5000', 'tecla esc', 'espera 500', `escribe ${orden}\\n`, 'espera 7000', `foto ${foto}`, 'espera 500', 'baul_en Pedido(1, Una)', 'espera 3000', 'baul_en Pedido(2, No)', 'espera 3000', 'sale', ''].join('\n'))
  const env = { ...process.env, HOME: en('casa'), USERPROFILE: en('casa'), LOCALAPPDATA: en('local'), TLU_GUION: en('guion.txt') }
  for (const k of ['XDG_CONFIG_HOME', 'XDG_DATA_HOME', 'XDG_STATE_HOME', 'XDG_CACHE_HOME', 'TERMINALUCHI_CHAT']) delete env[k]
  const [prog, args] = windows ? [app, []] : ['xvfb-run', ['-a', '-s', '-screen 0 1366x768x24', app]]
  const v = spawnSync(prog, [...args, en('tienda')], { env, stdio: 'inherit', timeout: 60_000 })
  let mal = 0
  const exigir = (que, si) => { console.log(`${si ? 'bien' : 'MAL'}: ${que}`); if (!si) mal++ }
  exigir('la ventana termina sola', v.status === 0)
  const r = existsSync(en('sale.json')) ? JSON.parse(readFileSync(en('sale.json'), 'utf8')) : null
  exigir('el agente recibe sus respuestas', r)
  if (r) {
    exigir('le llega la guía de la memoria', r.guia.includes('memoria compartida'))
    exigir('tiene las tres herramientas', ['memoria_buscar', 'memoria_leer', 'memoria_guardar'].every((h) => r.herramientas.includes(h)))
    exigir('al buscar ve lo suyo y no lo de otro proyecto', r.busca.texto.includes('Bebida') && r.busca.texto.includes('Precios') && !r.busca.texto.includes('Ajena'))
    exigir('al buscar solo llegan resúmenes', !r.busca.texto.includes('4182'))
    exigir('lee la nota entera', r.lee.texto.includes('4182'))
    exigir('la que se acepta queda guardada', !r.guarda.mal && existsSync(en('memoria/Proyectos/tienda/Envíos.md')))
    exigir('la que se rechaza no', r.rechaza.mal && !existsSync(en('memoria/Proyectos/tienda/Regalos.md')))
  }
  const fuera = spawnSync(app, ['baul', 'mcp'], { env, input: '{"jsonrpc":"2.0","id":1,"method":"tools/list"}\n', encoding: 'utf8', timeout: 10_000 })
  exigir('fuera de una terminal suya no entrega nada', !fuera.stdout.includes('memoria_'))
  if (mal) { console.log(r); process.exit(1) }
  rmSync(d, { recursive: true, force: true })
}

const [a, b, c] = process.argv.slice(2)
if (a === '--agente') await agente(b, c)
else probar(resolve(a ?? `target/release/terminaluchi${windows ? '.exe' : ''}`), resolve(b ?? 'fotos'))
