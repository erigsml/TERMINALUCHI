#!/bin/bash
# Firma los paquetes y arma la web con los repositorios de apt y dnf y los instaladores:
#   bash herramientas/sitio.sh 0.9.0 descargas sitio firma.pem [web] [descargas de esa versión]
# «descargas» trae los paquetes y sale con SHA256SUMS.txt firmado. La clave GPG es la única del llavero.
# Pide apt-ftparchive, createrepo_c, rpmsign, gpg y openssl (en Ubuntu: apt install apt-utils createrepo-c rpm).
set -euo pipefail
v=$1 d=$(realpath "$2") pem=$(realpath "$4")
web=${5:-https://erigsml.github.io/TERMINALUCHI}
bajar=${6:-https://github.com/erigsml/TERMINALUCHI/releases/download/v$v}
mkdir -p "$3"; s=$(realpath "$3")
cd "$(dirname "$0")/.."
quien=$(gpg --batch --list-secret-keys --with-colons | awk -F: '$1 == "fpr" { print $10; exit }')
[[ -n $quien ]] || { echo "No hay una clave GPG para firmar" >&2; exit 1; }
firmar() { gpg --batch --yes --local-user "$quien" --digest-algo SHA256 "$@"; }

deb=terminaluchi_${v}_amd64.deb rpm=terminaluchi-$v-1.x86_64.rpm
rpmsign --define "__gpg $(command -v gpg)" --define "_gpg_name $quien" --define "_gpg_digest_algo sha256" --addsign "$d/$rpm" >/dev/null

mkdir -p "$s/apt/pool" "$s/apt/dists/stable/main/binary-amd64" "$s/rpm"
cp "$d/$deb" "$s/apt/pool/"
(
  cd "$s/apt"
  apt-ftparchive packages pool > dists/stable/main/binary-amd64/Packages
  gzip -9nk dists/stable/main/binary-amd64/Packages
  apt-ftparchive -o APT::FTPArchive::Release::Origin=Terminaluchi -o APT::FTPArchive::Release::Label=Terminaluchi \
    -o APT::FTPArchive::Release::Suite=stable -o APT::FTPArchive::Release::Codename=stable \
    -o APT::FTPArchive::Release::Architectures=amd64 -o APT::FTPArchive::Release::Components=main release dists/stable > "$s/Release"
  mv "$s/Release" dists/stable/Release
  firmar --clearsign -o dists/stable/InRelease dists/stable/Release
  firmar --armor --detach-sign -o dists/stable/Release.gpg dists/stable/Release
)
cp "$d/$rpm" "$s/rpm/"
createrepo_c --quiet "$s/rpm"
firmar --armor --detach-sign -o "$s/rpm/repodata/repomd.xml.asc" "$s/rpm/repodata/repomd.xml"
gpg --batch --armor --export "$quien" > "$s/terminaluchi.asc"
cp "$s/terminaluchi.asc" "$s/rpm/repodata/repomd.xml.key"

(cd "$d" && rm -f SHA256SUMS.txt* && sha256sum [Tt]erminaluchi* > SHA256SUMS.txt && openssl dgst -sha256 -sign "$pem" -out SHA256SUMS.txt.firma SHA256SUMS.txt)

# Las claves públicas van dentro de los instaladores: no hay que bajarlas de ningún lado.
V=$v WEB=$web BAJAR=$bajar GPG=$(cat "$s/terminaluchi.asc") PEM=$(openssl pkey -in "$pem" -pubout) \
MODULO=$(openssl rsa -in "$pem" -noout -modulus | sed 's/^Modulus=//') python3 - "$s" <<'FIN'
import base64, os, sys
e = os.environ
pon = {"@VERSION@": e["V"], "@WEB@": e["WEB"], "@BAJAR@": e["BAJAR"], "@CLAVE_GPG@": e["GPG"], "@CLAVE_PEM@": e["PEM"],
       "@MODULO@": base64.b64encode(bytes.fromhex(e["MODULO"])).decode()}
for f in ("instalar.sh", "instalar.ps1", "index.html"):
    t = open(f"web/{f}", encoding="utf-8").read()
    for k, x in pon.items(): t = t.replace(k, x)
    open(f"{sys.argv[1]}/{f}", "w", encoding="utf-8", newline="\n").write(t)
FIN
touch "$s/.nojekyll"
