#!/bin/bash
# Una sola vez: crea las claves con que se firman las versiones, se las da a GitHub y enciende la web.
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
gh secret set FIRMA_PAQUETES -R $repo < "$d/paquetes.asc"
gh secret set FIRMA_DESCARGAS -R $repo < "$d/descargas.pem"
# La web se publica con cada versión, desde su etiqueta.
gh api "repos/$repo/pages" >/dev/null 2>&1 || gh api -X POST "repos/$repo/pages" -f build_type=workflow >/dev/null
gh api -X PUT "repos/$repo/environments/github-pages" --input - >/dev/null <<< '{"deployment_branch_policy":{"protected_branches":false,"custom_branch_policies":true}}'
hay=$(gh api "repos/$repo/environments/github-pages/deployment-branch-policies" --jq '.branch_policies[].name')
grep -qxF 'v*' <<< "$hay" || gh api -X POST "repos/$repo/environments/github-pages/deployment-branch-policies" -f name='v*' -f type=tag >/dev/null
echo "Listo. Guarda una copia de $d fuera de este equipo y no la compartas con nadie."
