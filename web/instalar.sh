#!/bin/bash
# Instala Terminaluchi en Linux, o la actualiza:
#   curl -fsSL @WEB@/instalar.sh | bash
# Con apt, dnf o zypper agrega su repositorio, y después se actualiza con el resto del sistema.
# En las demás, o con --usuario, la deja solo para ti y sin sudo:
#   curl -fsSL @WEB@/instalar.sh | bash -s -- --usuario
set -euo pipefail

version='@VERSION@'
web='@WEB@'
bajar='@BAJAR@'
clave_gpg='@CLAVE_GPG@'
clave_pem='@CLAVE_PEM@'

if [[ -t 1 ]]; then verde=$'\e[32m' rojo=$'\e[31m' tenue=$'\e[2m' fuerte=$'\e[1m' fin=$'\e[0m'; else verde='' rojo='' tenue='' fuerte='' fin=''; fi
bien() { printf '  %s✓%s %s\n' "$verde" "$fin" "$1"; }
mal() { printf '\n  %s✗%s %s\n\n' "$rojo" "$fin" "$1" >&2; exit 1; }
hay() { command -v "$1" >/dev/null 2>&1; }
raiz() { if [[ $EUID == 0 ]]; then "$@"; else sudo "$@"; fi; }
# Lo que dicen apt y dnf solo se enseña si algo falla.
callado() { "$@" >"$tmp/salida" 2>&1 </dev/null || { tail -n 20 "$tmp/salida" >&2; return 1; }; }
escribir() { raiz mkdir -p "$(dirname "$1")"; printf '%s\n' "$2" | raiz tee "$1" >/dev/null; raiz chmod 644 "$1"; }

con_apt() {
  escribir /etc/apt/keyrings/terminaluchi.asc "$clave_gpg"
  escribir /etc/apt/sources.list.d/terminaluchi.list "deb [arch=amd64 signed-by=/etc/apt/keyrings/terminaluchi.asc] $web/apt stable main"
  # Si falla otro repositorio del equipo, este puede estar bien: lo dirá la instalación.
  callado raiz apt-get update || true
  callado raiz env DEBIAN_FRONTEND=noninteractive apt-get install -y terminaluchi || mal "apt no pudo instalarla."
}
repo_rpm() {
  escribir /etc/pki/rpm-gpg/RPM-GPG-KEY-terminaluchi "$clave_gpg"
  escribir "$1/terminaluchi.repo" "[terminaluchi]
name=Terminaluchi
baseurl=$web/rpm
enabled=1
gpgcheck=1
repo_gpgcheck=1
gpgkey=file:///etc/pki/rpm-gpg/RPM-GPG-KEY-terminaluchi"
  raiz rpm --import /etc/pki/rpm-gpg/RPM-GPG-KEY-terminaluchi
}
con_dnf() {
  repo_rpm /etc/yum.repos.d
  # «install» no actualiza en todas las versiones de dnf.
  if rpm -q terminaluchi >/dev/null 2>&1; then callado raiz dnf -y --refresh upgrade terminaluchi || mal "dnf no pudo actualizarla."
  else callado raiz dnf -y --refresh install terminaluchi || mal "dnf no pudo instalarla."; fi
}
con_zypper() {
  repo_rpm /etc/zypp/repos.d
  # Solo vale la clave que se acaba de agregar: si el repositorio trae otra, no se acepta.
  callado raiz zypper --non-interactive refresh terminaluchi || mal "zypper no pudo leer el repositorio."
  callado raiz zypper --non-interactive install terminaluchi || mal "zypper no pudo instalarla."
}
solo_para_ti() {
  hay openssl || mal "Falta openssl, que comprueba la firma. Instálalo y repite el comando."
  local f
  for f in Terminaluchi-Linux.tar.gz SHA256SUMS.txt SHA256SUMS.txt.firma; do
    curl -fsSL --retry 3 -o "$tmp/$f" "$bajar/$f" || mal "No se pudo bajar $f. Revisa tu conexión."
  done
  bien "Descargada"
  printf '%s\n' "$clave_pem" > "$tmp/clave.pem"
  openssl dgst -sha256 -verify "$tmp/clave.pem" -signature "$tmp/SHA256SUMS.txt.firma" "$tmp/SHA256SUMS.txt" >/dev/null 2>&1 \
    || mal "La firma no coincide. No se instaló nada."
  (cd "$tmp" && grep ' Terminaluchi-Linux.tar.gz$' SHA256SUMS.txt | sha256sum -c --status) || mal "La descarga no es la que se firmó. No se instaló nada."
  bien "Firma comprobada"
  tar xzf "$tmp/Terminaluchi-Linux.tar.gz" -C "$tmp"
  local falta
  falta=$(ldd "$tmp/Terminaluchi-Linux/terminaluchi" 2>/dev/null | awk '/not found/ { printf "%s%s", c, $1; c = ", " }') || true
  [[ -z $falta ]] || mal "Falta $falta. Instálala con tu gestor de paquetes y repite el comando."
  callado bash "$tmp/Terminaluchi-Linux/instalar.sh" || mal "No se pudo instalar en ~/.local."
}

main() {
  local modo='' antes=$HOME/.local/bin/terminaluchi distro libc
  case ${1:-} in '') ;; --usuario) modo=usuario ;; *) mal "No conozco «$1». Solo existe --usuario." ;; esac
  printf '\n  %sTerminaluchi %s%s\n\n' "$fuerte" "$version" "$fin"

  [[ $(uname -s) == Linux ]] || mal "Este instalador es para Linux. Para Windows: https://github.com/erigsml/TERMINALUCHI#instalación"
  [[ $(uname -m) == x86_64 ]] || mal "Por ahora solo hay versión para x86_64, y este equipo es $(uname -m)."
  libc=$(getconf GNU_LIBC_VERSION 2>/dev/null | cut -d' ' -f2) || true
  [[ -n $libc && $(printf '2.35\n%s\n' "$libc" | sort -V | head -1) == 2.35 ]] \
    || mal "Tu Linux es muy antiguo o usa otra biblioteca de C. Pide glibc 2.35: Ubuntu 22.04, Debian 12, Fedora 36 o más nuevos."
  distro=$(. /etc/os-release 2>/dev/null && echo "${PRETTY_NAME:-Linux}") || distro=Linux
  bien "$distro, x86_64"

  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' EXIT

  # En Silverblue y parecidas el sistema no se toca: va en tu carpeta.
  if [[ -z $modo && ! -e /run/ostree-booted ]] && { [[ $EUID == 0 ]] || hay sudo; }; then
    if hay apt-get; then modo=apt; elif hay dnf; then modo=dnf; elif hay zypper; then modo=zypper; fi
  fi
  case ${modo:-usuario} in
    usuario)
      solo_para_ti
      bien "Instalada en ~/.local/bin"
      printf '\n  Ábrela desde el menú de aplicaciones.\n  %sPara actualizarla, repite este comando.%s\n\n' "$tenue" "$fin" ;;
    *)
      if [[ $EUID != 0 ]]; then
        printf '  %sSe agrega el repositorio de Terminaluchi con sudo. Puede pedirte tu contraseña.%s\n' "$tenue" "$fin"
        sudo true || mal "Sin sudo no se puede. Para instalarla solo para ti: curl -fsSL $web/instalar.sh | bash -s -- --usuario"
      fi
      "con_$modo"
      bien "Repositorio agregado, con su firma"
      bien "Instalada con $modo"
      # La que ya estaba en tu carpeta taparía a esta. El enlace también sirve a los agentes que la tienen anotada.
      if [[ -f $antes && ! -L $antes ]]; then ln -s /usr/bin/terminaluchi "$antes.nueva" && mv -f "$antes.nueva" "$antes" && bien "La anterior, de ~/.local/bin, ahora lleva a esta"; fi
      printf '\n  Ábrela desde el menú o escribe: %sterminaluchi%s\n  %sSe actualiza con tu sistema: %s%s\n\n' "$fuerte" "$fin" "$tenue" \
        "$(case $modo in apt) echo 'sudo apt update && sudo apt upgrade' ;; dnf) echo 'sudo dnf upgrade' ;; zypper) echo 'sudo zypper update' ;; esac)" "$fin" ;;
  esac
}
# Al final: si la descarga se corta, no se ejecuta nada a medias.
main "$@"
