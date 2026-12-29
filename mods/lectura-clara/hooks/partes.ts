/** Un trozo de la respuesta: lo que se colorea aquí, y lo que se deja al Markdown de Claude Code. */
export type Trozo = { t: string; tipo: 'normal' | 'fuerte' | 'codigo' }
export type Parte =
  | { tipo: 'titulo'; t: string }
  | { tipo: 'linea'; sangria: number; marca: string; trozos: Trozo[] }
  | { tipo: 'hueco' }
  | { tipo: 'md'; sangria: number; t: string }

/** Enlaces, rutas, tablas, citas, cursivas y HTML: mejor los dibuja Claude Code, que además los hace pulsables. */
const AJENO = /\]\(|https?:|[\\|<>~]|\w\/|\/\w|^\s*(?:[-*_]\s*){3,}$|(?:^|[^*])\*(?!\*|\s)|(?:^|\s)_\S/
/** También en un título o una negrita: aquí saldría sin pulsar. */
const ENLACE = /\]\(|https?:/

function trozos(t: string): Trozo[] | undefined {
  // Una negrita puede llevar código dentro: cada parte con su color.
  const corta = (x: string, tipo: 'normal' | 'fuerte'): Trozo[] => x.split(/(`[^`]+`)/).filter(Boolean).map(y => /^`.+`$/.test(y) ? { t: y.slice(1, -1), tipo: 'codigo' } : { t: y, tipo })
  const v = t.split(/(`[^`]+`|\*\*(?:[^*`]|`[^`]+`)+\*\*)/).filter(Boolean).flatMap(x => /^\*\*.+\*\*$/.test(x) ? corta(x.slice(2, -2), 'fuerte') : corta(x, 'normal'))
  return v.some(x => x.tipo !== 'codigo' && /[*`]/.test(x.t)) ? undefined : v
}

export function partir(texto: string): Parte[] {
  const r: Parte[] = []
  // Dentro de una lista, lo que va con sangría cuelga de su viñeta. Fuera, la sangría es cosa del Markdown.
  let enLista = false
  let valla = ''
  const md = (t: string) => {
    const u = r.at(-1)
    const s = enLista ? t.search(/\S|$/) : 0
    if (u?.tipo === 'md' && (valla !== '' || s >= u.sangria)) u.t += `\n${t.slice(Math.min(s, u.sangria))}`
    else r.push({ tipo: 'md', sangria: s, t: t.slice(s) })
  }
  for (const l of texto.trim().split('\n')) {
    const f = /^\s*(`{3,}|~{3,})/.exec(l)?.[1]
    if (valla) { md(l); if (f?.startsWith(valla)) valla = ''; continue }
    if (l.trim() !== '' && !/^\s/.test(l)) enLista = false
    if (f) { md(l); valla = f; continue }
    if (l.trim() === '') { if (r.at(-1)?.tipo !== 'hueco') r.push({ tipo: 'hueco' }); continue }
    const h = /^#{1,6}\s+(.+?)\s*#*$/.exec(l)?.[1] ?? /^\*\*([^*]{1,60}(?<!\.))\*\*:?$/.exec(l.trim())?.[1]
    if (h && !ENLACE.test(h)) { r.push({ tipo: 'titulo', t: h.replace(/\*\*|`/g, '') }); continue }
    const m = /^(\s*)([-*+]|\d+[.)])\s+(.*)$/.exec(l)
    if (m) enLista = true
    const sinCodigo = (m ? m[3]! : l).replace(/`[^`]+`/g, 'x')
    const v = ENLACE.test(sinCodigo) || AJENO.test(sinCodigo.replace(/\*\*[^*]+\*\*/g, 'x')) ? undefined : trozos(m ? m[3]! : l.trim())
    if (v) r.push({ tipo: 'linea', sangria: m ? m[1]!.length : enLista ? l.search(/\S/) : 0, marca: m ? (/\d/.test(m[2]!) ? m[2]! : '•') : '', trozos: v })
    else md(l)
  }
  return r
}

/** Qué se está haciendo: un título corto y, si es un comando, sus primeros renglones. */
export function enMarcha(input: unknown): { titulo: string; orden: string[] } | undefined {
  if (typeof input !== 'object' || input === null) return undefined
  const d = input as Record<string, unknown>
  const texto = (k: string) => typeof d[k] === 'string' ? (d[k] as string).replace(/[^\P{Cc}\n]+/gu, ' ').trim() : ''
  const orden = texto('command').split('\n').filter(l => l.trim() !== '')
  const titulo = texto('description') || texto('file_path').split(/[\\/]/).pop() || texto('pattern') || texto('query') || texto('url') || orden[0]
  if (!titulo) return undefined
  return { titulo: titulo.split('\n')[0]!, orden: orden.length > 4 ? [...orden.slice(0, 3), `… ${orden.length - 3} más`] : orden }
}
