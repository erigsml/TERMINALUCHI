export type Paleta = { texto: string; titulo: string; fuerte: string; codigo: string; marca: string; haciendo: string; orden: string }

/** Las que se eligen en Ajustes → Claude Code → Colores. Las claves son las de `mod_colores`. */
export const PALETAS: Record<string, Paleta> = {
  vscode: { texto: '#e4e4e4', titulo: '#569cd6', fuerte: '#dcdcaa', codigo: '#ce9178', marca: '#c586c0', haciendo: '#4fc1ff', orden: '#808080' },
  dracula: { texto: '#f8f8f2', titulo: '#bd93f9', fuerte: '#ffb86c', codigo: '#50fa7b', marca: '#ff79c6', haciendo: '#8be9fd', orden: '#7383b8' },
  onedark: { texto: '#dcdfe4', titulo: '#61afef', fuerte: '#e5c07b', codigo: '#98c379', marca: '#c678dd', haciendo: '#56b6c2', orden: '#7f848e' },
  monokai: { texto: '#f8f8f2', titulo: '#f92672', fuerte: '#e6db74', codigo: '#a6e22e', marca: '#fd971f', haciendo: '#66d9ef', orden: '#88846f' },
  tokyo: { texto: '#d5daf5', titulo: '#7aa2f7', fuerte: '#ff9e64', codigo: '#9ece6a', marca: '#bb9af7', haciendo: '#7dcfff', orden: '#737aa2' },
  suave: { texto: '#d3d6de', titulo: '#b9b3e3', fuerte: '#e8d5b0', codigo: '#9ccabb', marca: '#8f95b8', haciendo: '#93abc9', orden: '#6f7480' },
}
/** Con un tema claro de Claude Code, la de VS Code claro para todas: las otras no se leerían. */
const CLARA: Paleta = { texto: '#1f1f1f', titulo: '#0451a5', fuerte: '#795e26', codigo: '#a31515', marca: '#af00db', haciendo: '#0070c1', orden: '#6e7681' }

export function elegir(clave: string | undefined, tema: string): Paleta {
  if (tema.includes('light')) return CLARA
  return (clave !== undefined && Object.hasOwn(PALETAS, clave) ? PALETAS[clave] : undefined) ?? PALETAS.dracula!
}
