#!/bin/bash
# Compila Terminaluchi y la deja instalada en tu usuario (no necesita sudo).
set -e
cd "$(dirname "$0")"
cargo build --release -j4
d="$HOME/.local/share"
mkdir -p "$HOME/.local/bin" "$d/terminaluchi" "$d/applications" "$d/icons/hicolor/scalable/apps"
install -m755 target/release/terminaluchi "$HOME/.local/bin/terminaluchi.nueva"
mv -f "$HOME/.local/bin/terminaluchi.nueva" "$HOME/.local/bin/terminaluchi"   # se puede actualizar con ella abierta
cp assets/NotoColorEmoji.ttf "$d/terminaluchi/"
cp assets/terminaluchi.svg "$d/icons/hicolor/scalable/apps/"
# Con la ruta completa funciona aunque ~/.local/bin no esté en el PATH del escritorio.
sed "s|^Exec=.*|Exec=$HOME/.local/bin/terminaluchi|" assets/terminaluchi.desktop > "$d/applications/terminaluchi.desktop"
command -v kbuildsycoca6 >/dev/null && kbuildsycoca6 >/dev/null 2>&1
echo "Listo: Terminaluchi está en el menú de aplicaciones."
