#!/bin/bash
# Arma el .deb y el .rpm con la carpeta Terminaluchi-Linux ya lista:
#   bash herramientas/paquetes.sh 0.9.0 Terminaluchi-Linux descargas
# Pide dpkg-deb y rpmbuild (en Ubuntu: apt install rpm).
set -euo pipefail
v=$1 de=$(realpath "$2"); mkdir -p "$3"; a=$(realpath "$3")
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
resumen="Terminal ligera para trabajar con varios agentes de código a la vez"
web=https://github.com/erigsml/TERMINALUCHI

r=$t/raiz
install -Dm755 "$de/terminaluchi" "$r/usr/bin/terminaluchi"
install -Dm644 "$de/assets/NotoColorEmoji.ttf" "$r/usr/share/terminaluchi/NotoColorEmoji.ttf"
install -Dm644 "$de/assets/terminaluchi.svg" "$r/usr/share/icons/hicolor/scalable/apps/terminaluchi.svg"
install -Dm644 "$de/assets/terminaluchi.desktop" "$r/usr/share/applications/terminaluchi.desktop"
install -Dm644 -t "$r/usr/share/doc/terminaluchi" "$de/LICENSE" "$de/LICENCIAS-DE-TERCEROS.txt"

# Las bibliotecas de la ventana se abren al arrancar: ninguna herramienta las detecta sola.
cp -r "$r" "$t/deb"
mkdir "$t/deb/DEBIAN"
cat > "$t/deb/DEBIAN/control" <<FIN
Package: terminaluchi
Version: $v
Architecture: amd64
Maintainer: Soerig <$web>
Homepage: $web
Section: utils
Priority: optional
Installed-Size: $(du -sk "$r" | cut -f1)
Depends: libc6 (>= 2.35), libgcc-s1, libfontconfig1, fontconfig, libwayland-client0, libxkbcommon0, libxkbcommon-x11-0, libx11-6, libx11-xcb1, libxcursor1, libxi6
Description: $resumen
 Dice qué agente trabaja, cuál terminó y cuál te necesita. Reconoce Claude
 Code, Codex, Gemini, Copilot, Cursor, Antigravity, Grok y opencode.
FIN
dpkg-deb --root-owner-group -Zxz --build "$t/deb" "$a/terminaluchi_${v}_amd64.deb" >/dev/null

cat > "$t/terminaluchi.spec" <<FIN
Name: terminaluchi
Version: $v
Release: 1
Summary: $resumen
License: MIT
URL: $web
Requires: fontconfig
Requires: libwayland-client.so.0()(64bit)
Requires: libxkbcommon.so.0()(64bit)
Requires: libxkbcommon-x11.so.0()(64bit)
Requires: libX11.so.6()(64bit)
Requires: libX11-xcb.so.1()(64bit)
Requires: libXcursor.so.1()(64bit)
Requires: libXi.so.6()(64bit)
%description
Dice qué agente trabaja, cuál terminó y cuál te necesita. Reconoce Claude
Code, Codex, Gemini, Copilot, Cursor, Antigravity, Grok y opencode.
%install
cp -a $r/. %{buildroot}/
%files
/usr/bin/terminaluchi
/usr/share/terminaluchi
/usr/share/icons/hicolor/scalable/apps/terminaluchi.svg
/usr/share/applications/terminaluchi.desktop
/usr/share/doc/terminaluchi
FIN
rpmbuild -bb --quiet --target x86_64 --define "_topdir $t/rpm" --define "_binary_payload w6.xzdio" \
  --define "_build_id_links none" --define "debug_package %{nil}" --define "__os_install_post %{nil}" "$t/terminaluchi.spec"
cp "$t"/rpm/RPMS/x86_64/*.rpm "$a/terminaluchi-$v-1.x86_64.rpm"
