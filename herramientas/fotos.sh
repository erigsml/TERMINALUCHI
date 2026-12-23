#!/bin/bash
# Retoma las capturas del README con proyectos y agentes de mentira. Necesita Linux, Xvfb, node y:
#   cargo build --release --features pruebas
# Uso: bash herramientas/fotos.sh carpeta-de-salida
set -e
cd "$(dirname "$0")/.."
app=$PWD/target/release/terminaluchi
mkdir -p "$1"; salida=$(cd "$1" && pwd)
export HOME=$(mktemp -d)
unset XDG_CONFIG_HOME XDG_DATA_HOME XDG_STATE_HOME XDG_CACHE_HOME
mkdir -p "$HOME"/{agentes,proyectos/{tienda,api}/src,.config/terminaluchi/espacios}
export PATH=$HOME/agentes:$PATH LANG=es_ES.UTF-8 LC_ALL=es_ES.UTF-8

agente() { { echo '#!/usr/bin/env node'; cat; } > "$HOME/agentes/$1"; chmod +x "$HOME/agentes/$1"; }
agente codex <<'FIN'
console.log('\n\x1b[1mCodex\x1b[0m\n\n\x1b[32m●\x1b[0m Endpoint de cupones listo.\n'); setInterval(() => {}, 1e6);
FIN
agente gemini <<'FIN'
console.log('\n\x1b[1mGemini\x1b[0m\n\n\x1b[32m●\x1b[0m Documentación al día.\n'); setInterval(() => {}, 1e6);
FIN
agente claude <<'FIN'
const g = '\x1b[32m●\x1b[0m', t = '\x1b[90m', n = '\x1b[0m', b = '\x1b[1m';
console.log(`
\x1b[38;5;173m●${n} Voy a agregar el cupón de descuento al carrito.

${g} ${b}Leer${n}(src/carrito.ts)
  ${t}└  148 líneas${n}

${g} ${b}Editar${n}(src/carrito.ts)
  ${t}└  2 líneas agregadas, 1 quitada${n}
     \x1b[48;5;52m 12 -  return suma(items);                     ${n}
     \x1b[48;5;22m 12 +  const total = suma(items);              ${n}
     \x1b[48;5;22m 13 +  return total * (1 - (cupon?.pct ?? 0)); ${n}

${g} ${b}Bash${n}(npm test)
  ${t}└  12 pruebas pasan${n}
`);
let s = 0;
setInterval(() => process.stdout.write(`\r\x1b[38;5;173m${'✻✽✶'[s++ % 3]} Revisando los casos límite… (${Math.floor(s / 4)}s)${n} `), 250);
FIN

for p in tienda api; do
  cd "$HOME/proyectos/$p"
  git init -q -b main
  printf 'export function total(items) {\n  return suma(items);\n}\n' > src/carrito.ts
  echo "{\"name\":\"$p\"}" > package.json
  git add . && git -c user.name=Ana -c user.email=ana@example.com commit -qm "Primera versión"
  for r in arreglo-pago feature/buscador feature/cupones; do git branch $r; done
  printf 'export function total(items, cupon) {\n  const total = suma(items);\n  return total * (1 - (cupon?.pct ?? 0));\n}\n' > src/carrito.ts
done
cat > "$HOME/.config/terminaluchi/espacios/tienda.yaml" <<'FIN'
nombre: Tienda
color: verde
agente: ninguno
carpetas:
  - "~/proyectos/api"
  - "~/proyectos/tienda"
FIN

tomar() {
  printf '%s\nsale\n' "$2" > "$HOME/guion.txt"
  rm -rf "$HOME/.local/state/terminaluchi"
  # El doble de puntos, para que el texto se lea nítido.
  WINIT_X11_SCALE_FACTOR=2 TLU_GUION=$HOME/guion.txt timeout 90 xvfb-run -a -s "-screen 0 ${3}x24" "$app" "$HOME/proyectos/$1"
}
tomar api "espera 4000
escribe codex\\n
espera 1500
tecla ctrl+shift+t
espera 2500
escribe gemini\\n
espera 1500
tecla ctrl+shift+t
espera 2500
escribe cd ../tienda\\n
espera 800
tecla ctrl+shift+k
espera 300
escribe claude\\n
espera 1500
tecla ctrl+shift+d
espera 3000
escribe git status --short\\n
espera 900
escribe ls src\\n
espera 900
escribe cat noexiste.txt\\n
espera 900
escribe echo \"listo para desplegar\"\\n
espera 5000
foto $salida/principal.png" 3556x2112
tomar tienda "espera 4000
tecla ctrl+shift+l
escribe_ed Tienda
tecla enter
espera 6000
clic_en rama
espera 600
foto $salida/ramas.png" 3000x1800
