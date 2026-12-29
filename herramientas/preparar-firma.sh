#!/bin/bash
# Crea las claves con que se firman las versiones, se las da a GitHub y enciende la web. Se puede repetir.
#   bash herramientas/preparar-firma.sh
# Las claves privadas quedan en ~/.config/terminaluchi-firma. Guarda una copia fuera de este equipo:
# sin ellas, quien ya instaló Terminaluchi tendría que volver a instalarla para recibir versiones nuevas.
set -euo pipefail
umask 077
repo=erigsml/TERMINALUCHI
d=$HOME/.config/terminaluchi-firma
gh auth status >/dev/null 2>&1 || { echo "Primero entra a GitHub: gh auth login" >&2; exit 1; }
if [[ -e $d ]]; then
  echo "Ya hay claves en $d: se usan esas."
else
  mkdir -p "$d/gpg"
  gpg --homedir "$d/gpg" --batch --quiet --passphrase '' --quick-gen-key "Terminaluchi (paquetes)" rsa3072 sign never
  gpg --homedir "$d/gpg" --batch --armor --export-secret-keys > "$d/paquetes.asc"
  openssl genpkey -quiet -algorithm RSA -pkeyopt rsa_keygen_bits:3072 -out "$d/descargas.pem"
  gpgconf --homedir "$d/gpg" --kill all
fi
test -s "$d/paquetes.asc" && test -s "$d/descargas.pem"
# En GitHub quedan en un entorno que solo abre una etiqueta v*, y esas etiquetas solo las pone quien administra el repositorio.
solo_v() { # entorno
  gh api -X PUT "repos/$repo/environments/$1" --input - >/dev/null <<< '{"deployment_branch_policy":{"protected_branches":false,"custom_branch_policies":true}}'
  local hay; hay=$(gh api "repos/$repo/environments/$1/deployment-branch-policies" --jq '.branch_policies[].name')
  grep -qxF 'v*' <<< "$hay" || gh api -X POST "repos/$repo/environments/$1/deployment-branch-policies" -f name='v*' -f type=tag >/dev/null
}
reglas=$(gh api "repos/$repo/rulesets" --jq '.[].name')
grep -qxF 'Versiones' <<< "$reglas" || gh api -X POST "repos/$repo/rulesets" --input - >/dev/null <<< '{"name":"Versiones","target":"tag","enforcement":"active","conditions":{"ref_name":{"include":["refs/tags/v*"],"exclude":[]}},"rules":[{"type":"creation"},{"type":"update"},{"type":"deletion"}],"bypass_actors":[{"actor_id":5,"actor_type":"RepositoryRole","bypass_mode":"always"}]}'
solo_v firma
gh secret set FIRMA_PAQUETES -R $repo --env firma < "$d/paquetes.asc"
gh secret set FIRMA_DESCARGAS -R $repo --env firma < "$d/descargas.pem"
# Donde las vería cualquier rama, no.
sueltas=$(gh secret list -R $repo --json name --jq '.[].name')
for k in FIRMA_PAQUETES FIRMA_DESCARGAS; do if grep -qxF $k <<< "$sueltas"; then gh secret delete $k -R $repo; fi; done
# La web se publica con cada versión, desde su etiqueta.
gh api "repos/$repo/pages" >/dev/null 2>&1 || gh api -X POST "repos/$repo/pages" -f build_type=workflow >/dev/null
solo_v github-pages
echo "Listo. Guarda una copia de $d fuera de este equipo y no la compartas con nadie."
