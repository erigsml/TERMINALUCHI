#!/bin/bash
# Escribe lo que dice CHANGELOG.md de una versión: bash herramientas/notas.sh 0.4.0
set -e
cd "$(dirname "$0")/.."
notas=$(tr -d '\r' < CHANGELOG.md | awk -v v="## [$1]" 'index($0, "## [") == 1 { si = index($0, v) == 1; next } si')
[[ -n ${notas//[[:space:]]/} ]] || { echo "CHANGELOG.md no dice nada de la versión $1" >&2; exit 1; }
echo "$notas"
