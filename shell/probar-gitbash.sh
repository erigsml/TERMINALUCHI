# Prueba rápida de integracion.bash en Git Bash. La usa GitHub antes de compilar.
echo "OSTYPE=$OSTYPE MSYSTEM=$MSYSTEM bash=$BASH_VERSION"
. "${BASH_SOURCE[0]%/*}/integracion.bash"
mal=0
es() { if [[ $2 == $3 ]]; then echo "bien: $1: $2"; else echo "MAL: $1: «$2», se esperaba «$3»"; mal=1; fi; }
flecha='❯ñ'; es "cuenta letras y no bytes" "${#flecha}" 2
cd /tmp && __tlu_lugar; es "carpeta de /tmp" "$__tlu_pwd" '[A-Za-z]:/*'
cd /c && __tlu_lugar; es "carpeta de /c" "$__tlu_pwd" '/c'
d=$(mktemp -d) && mkdir "$d/a" "$d/r" && echo "ref: refs/heads/buena" >"$d/r/HEAD" && cd "$d/a" || exit 1
echo "gitdir: ../r" >.git; __tlu_rama; es "rama normal" "$__tlu_git" '  buena'
r=$(cd ../r && pwd -W)
echo "gitdir: $r" >.git; __tlu_rama; es "rama con ruta de Windows" "$__tlu_git" '  buena'
# La ruta de red apunta a este mismo equipo y sí existe: si se leyera, saldría la rama.
echo "gitdir: //localhost/${r:0:1}\$${r:2}" >.git; __tlu_rama; es "ruta de red" "$__tlu_git" ''
for p in "/proc/sys/Device/Mup/localhost" "../../../../../../proc/sys/Device/Mup/localhost" "/proc/sys/GLOBAL??/UNC/localhost" '..\..\..\..\proc\sys\Device\Mup\localhost'; do
    echo "gitdir: $p/${r:0:1}\$${r:2}" >.git; __tlu_rama; es "red por $p" "$__tlu_git" ''
done
exit $mal
