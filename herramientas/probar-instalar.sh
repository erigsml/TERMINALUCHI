#!/bin/bash
# Prueba el instalador de Linux en distros limpias, con claves de usar y tirar y una web local:
#   bash herramientas/probar-instalar.sh Terminaluchi-Linux
# Pide podman o docker. En cada una instala, actualiza a una versión inventada y rechaza una descarga cambiada.
set -euo pipefail
de=$(realpath "$1"); cd "$(dirname "$0")/.."
motor=${MOTOR:-$(command -v podman || command -v docker)}; puerto=${PUERTO:-8791}
t=$(mktemp -d); trap 'kill $servidor 2>/dev/null || true; $motor run --rm -v "$t:/t:z" ubuntu:22.04 rm -rf /t/s >/dev/null 2>&1 || true; rm -rf "$t"' EXIT
servidor=''
$motor build -q -t terminaluchi-empaca - >/dev/null <<'FIN'
FROM ubuntu:22.04
RUN apt-get update -q && apt-get install -yq apt-utils createrepo-c rpm gnupg openssl python3 >/dev/null
FIN
mkdir "$t/s"
$motor run --rm -v "$PWD:/r:ro,z" -v "$de:/de/Terminaluchi-Linux:ro,z" -v "$t/s:/s:z" -e W="http://localhost:$puerto" terminaluchi-empaca bash -euc '
  export GNUPGHOME=/root/g; mkdir -m700 $GNUPGHOME
  gpg --batch --quiet --passphrase "" --quick-gen-key Prueba rsa3072 sign never
  openssl genpkey -quiet -algorithm RSA -pkeyopt rsa_keygen_bits:3072 -out /root/k.pem 2>/dev/null || openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:3072 -out /root/k.pem 2>/dev/null
  for v in 9.0.0 9.0.1; do
    d=/s/$v/descargas; mkdir -p $d
    tar czf $d/Terminaluchi-Linux.tar.gz -C /de Terminaluchi-Linux
    bash /r/herramientas/paquetes.sh $v /de/Terminaluchi-Linux $d & a+=($!)
  done
  for p in "${a[@]}"; do wait $p; done
  for v in 9.0.0 9.0.1; do
    d=/s/$v/descargas
    bash /r/herramientas/sitio.sh $v $d /s/$v/web /root/k.pem $W/web $W/descargas
  done
  # Los mismos repositorios, firmados por otro.
  mkdir /s/otra; cp -r /s/9.0.0/web /s/otra/web; export GNUPGHOME=/root/g2; mkdir -m700 $GNUPGHOME
  gpg --batch --quiet --passphrase "" --quick-gen-key Otro rsa3072 sign never
  cd /s/otra/web/rpm; rm repodata/repomd.xml.asc; gpg --batch --armor --detach-sign repodata/repomd.xml
  gpg --batch --armor --export > repodata/repomd.xml.key
  chmod -R a+rwX /s'
# La web cambia de versión como en la vida real: la misma dirección, otro contenido.
ln -sfn 9.0.0/web "$t/s/web"; ln -sfn 9.0.0/descargas "$t/s/descargas"
python3 -m http.server "$puerto" --bind 127.0.0.1 -d "$t/s" >/dev/null 2>&1 & servidor=$!
sleep 1

en() { $motor run --rm --network host -v "$t:/t:ro,z" -e I="curl -fsSL http://localhost:$puerto/web/instalar.sh" "$@"; }
# Cada una con un usuario normal, que puede usar sudo.
declare -A prepara=(
  [debian:12]='apt-get update -q && apt-get install -yq curl sudo'
  [ubuntu:22.04]='apt-get update -q && apt-get install -yq curl sudo'
  [fedora:43]='dnf -yq install sudo'
  [opensuse/leap:15.6]='zypper -nq install curl sudo'
  [archlinux:latest]='pacman -Sy --noconfirm sudo fontconfig'
)
declare -A ver=([apt]='dpkg-query -Wf "\${Version}" terminaluchi' [rpm]='rpm -q --qf "%{VERSION}" terminaluchi')
declare -A sube=([debian:12]='apt-get update -q && apt-get upgrade -yq' [ubuntu:22.04]='apt-get update -q && apt-get upgrade -yq' [fedora:43]='dnf -y --refresh upgrade' [opensuse/leap:15.6]='zypper -n refresh && zypper -n update')
limpia() { echo "terminaluchi-prueba-${1//[\/:]/-}"; }
preparar() {
  printf 'FROM docker.io/%s\nRUN %s\nRUN useradd -m ana && echo "ana ALL=(ALL) NOPASSWD: ALL" >> /etc/sudoers\n' "$([[ $1 == */* ]] || echo library/)$1" "${prepara[$1]}" | $motor build -q -t "$(limpia "$1")" - >/dev/null
}
como_ana() { printf 'sudo -u ana -H I="$I" bash -euo pipefail -c %q\n' "$1"; }
probar() {
  local i=$1 q
  case $i in debian*|ubuntu*) q=${ver[apt]} ;; *) q=${ver[rpm]} ;; esac
  if [[ $i == arch* ]]; then
    en "$(limpia "$i")" bash -euc "$(como_ana 'eval "$I" | bash; ~/.local/bin/terminaluchi --version; test -s ~/.local/share/terminaluchi/NotoColorEmoji.ttf')"
  else
    # Con una instalación anterior en su carpeta.
    en "$(limpia "$i")" bash -euc "$(como_ana 'mkdir -p ~/.local/bin; echo vieja > ~/.local/bin/terminaluchi; eval "$I" | bash; ~/.local/bin/terminaluchi --version; test "$(readlink ~/.local/bin/terminaluchi)" = /usr/bin/terminaluchi')
      test \"\$($q)\" = 9.0.0; test -s /usr/share/terminaluchi/NotoColorEmoji.ttf
      sed -i 's#/web/#/nueva/web/#; s#/web\$#/nueva/web#' \$(ls /etc/apt/sources.list.d/terminaluchi.list /etc/yum.repos.d/terminaluchi.repo /etc/zypp/repos.d/terminaluchi.repo 2>/dev/null)
      (${sube[$i]}) >/tmp/o 2>&1 || { cat /tmp/o; exit 1; }
      test \"\$($q)\" = 9.0.1; echo '  actualizada a 9.0.1'"
  fi
}
mkdir "$t/s/nueva"; ln -sfn ../9.0.1/web "$t/s/nueva/web"
fallo=0; declare -A pid
for i in "${!prepara[@]}"; do { preparar "$i" && probar "$i"; } > "$t/${i//[\/:]/-}.txt" 2>&1 & pid[$i]=$!; done
for i in "${!prepara[@]}"; do if wait "${pid[$i]}"; then echo "== $i: bien"; else echo "== $i: FALLA"; fallo=1; fi; cat "$t/${i//[\/:]/-}.txt"; done

# Una descarga cambiada después de firmarla no se instala.
mkdir "$t/s/mala"; cp -r "$t/s/9.0.0/descargas" "$t/s/mala/"; echo x >> "$t/s/mala/descargas/Terminaluchi-Linux.tar.gz"
rechaza() { # qué, dónde, cambio
  if en "$2" bash -euc "useradd -m eva; exec setpriv --reuid eva --regid eva --clear-groups env HOME=/home/eva bash -c 'set -o pipefail; eval \"\$I\" | sed s#/descargas#$3# | bash -s -- --usuario; r=\$?; test ! -e ~/.local/bin/terminaluchi || exit 0; exit \$r'"; then echo "== $1: FALLA, se instaló"; fallo=1; else echo "== $1: bien, rechazada"; fi
}
arch=$(limpia archlinux:latest)
rechaza "descarga cambiada" "$arch" /mala/descargas
(cd "$t/s/mala/descargas" && sha256sum Terminaluchi-Linux.tar.gz > SHA256SUMS.txt)
rechaza "sumas cambiadas" "$arch" /mala/descargas
for i in fedora:43 opensuse/leap:15.6; do
  if en "$(limpia "$i")" bash -euc "eval \"\$I\" | sed 's#^baseurl=.*#baseurl=http://localhost:$puerto/otra/web/rpm#' | bash || true
    cat /etc/yum.repos.d/terminaluchi.repo /etc/zypp/repos.d/terminaluchi.repo 2>/dev/null | grep -q /otra/ || exit 1
    if rpm -q terminaluchi; then exit 1; fi" > "$t/otro.txt" 2>&1; then echo "== $i, repositorio de otro: bien, rechazado"; else echo "== $i, repositorio de otro: FALLA"; fallo=1; fi
  sed 's/^/  /' "$t/otro.txt"
done
rechaza "sin fontconfig" archlinux:latest /descargas
exit $fallo
