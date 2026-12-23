#!/bin/bash
# Deja Terminaluchi instalada en tu usuario (no necesita sudo). Desde el código, primero la compila;
# el paquete de Releases ya trae el programa.
set -e
cd "$(dirname "$0")"
if [[ -f Cargo.toml ]]; then cargo build --release -j4; programa=target/release/terminaluchi; else programa=terminaluchi; fi
d="$HOME/.local/share"
mkdir -p "$HOME/.local/bin" "$d/terminaluchi" "$d/applications" "$d/icons/hicolor/scalable/apps"
install -m755 "$programa" "$HOME/.local/bin/terminaluchi.nueva"
mv -f "$HOME/.local/bin/terminaluchi.nueva" "$HOME/.local/bin/terminaluchi"   # se puede actualizar con ella abierta
cp assets/NotoColorEmoji.ttf "$d/terminaluchi/"
cp assets/terminaluchi.svg "$d/icons/hicolor/scalable/apps/"
# Con la ruta completa funciona aunque ~/.local/bin no esté en el PATH del escritorio.
sed "s|^Exec=.*|Exec=$HOME/.local/bin/terminaluchi|" assets/terminaluchi.desktop > "$d/applications/terminaluchi.desktop"
command -v kbuildsycoca6 >/dev/null && kbuildsycoca6 >/dev/null 2>&1 || true
echo "Listo: Terminaluchi está en el menú de aplicaciones."
