# Integración de Terminaluchi con bash.
# Carga tu ~/.bashrc de siempre y agrega marcas invisibles para que la terminal
# sepa dónde empieza y termina cada comando (los "bloques").

# Clave de esta terminal: solo valen las marcas que la llevan. No pasa a los programas que abras.
__tlu_k=${TLU_CLAVE:+k=$TLU_CLAVE;}
unset TLU_CLAVE TLU_RC
# Git Bash dice msys o cygwin, según su versión.
__tlu_win=
[[ $OSTYPE == msys* || $OSTYPE == cygwin* ]] && __tlu_win=1

# `ng completion script` tarda más de un segundo en cada shell nueva: se guarda en caché
# y se renueva en segundo plano una vez por semana.
ng() {
    if [[ "$*" == "completion script" ]]; then
        local dir="${XDG_CACHE_HOME:-$HOME/.cache}/terminaluchi"
        local f="$dir/ng-completion.bash" fecha=0
        [[ -s $f ]] && { IFS= read -r fecha <"$f"; fecha=${fecha#\# }; }
        if [[ ! $fecha =~ ^[0-9]+$ || $fecha == 0 ]]; then
            mkdir -p "$dir"
            { echo "# $EPOCHSECONDS"; command ng completion script; } >"$f.$BASHPID" 2>/dev/null && mv -f "$f.$BASHPID" "$f"
        elif ((EPOCHSECONDS - fecha > 604800)); then
            ( { { echo "# $EPOCHSECONDS"; command ng completion script; } >"$f.$BASHPID" && mv -f "$f.$BASHPID" "$f"; } >/dev/null 2>&1 & )
        fi
        printf '%s\n' "$(<"$f")"
    else
        command ng "$@"
    fi
}

[[ -f ~/.bashrc ]] && . ~/.bashrc
unset -f ng
# Un agente recién instalado queda en una carpeta que tu sesión aún no mira. Van al final: lo tuyo manda.
for __tlu_dir in ~/.local/bin ~/.grok/bin ~/.opencode/bin; do
    [[ -d $__tlu_dir && ":$PATH:" != *":$__tlu_dir:"* ]] && PATH+=":$__tlu_dir"
done
unset __tlu_dir

# Sin idioma, Git Bash cuenta los bytes y no las letras: con la flecha del prompt o una «ñ»,
# lo que se ve al editar la línea queda corrido. Si ya tienes uno puesto, se respeta.
[[ -n $__tlu_win && -z ${LC_ALL:-${LC_CTYPE:-$LANG}} ]] && export LANG=C.UTF-8

# Rama de git sin lanzar ningún proceso.
__tlu_rama() {
    local d=$PWD h g
    __tlu_git=
    while [[ -n $d ]]; do
        if [[ -e $d/.git ]]; then
            g=$d/.git
            if [[ -f $g ]]; then 
                IFS= read -r h <"$g"; g=${h#gitdir: }
                # En Windows, abrir una ruta de red manda tus credenciales a ese servidor.
                # En Git Bash también se llega a la red por /proc/sys.
                [[ -n $__tlu_win && ( $g == [/\\][/\\]* || $g == [/\\]\?\?* || $g/ == *[/\\][Pp][Rr][Oo][Cc][/\\]* ) ]] && return
                [[ $g == /* || -n $__tlu_win && $g == [a-zA-Z]:* ]] || g=$d/$g
            fi
            if [[ -r $g/HEAD ]] && IFS= read -r h <"$g/HEAD"; then
                if [[ $h == ref:* ]]; then __tlu_git="  ${h#ref: refs/heads/}"; else __tlu_git="  ${h:0:7}"; fi
            fi
            break
        fi
        d=${d%/*}
    done
    [[ -n $VIRTUAL_ENV ]] && __tlu_git+="  (${VIRTUAL_ENV##*/})"
}
# La carpeta, como la entiende la terminal. En Windows, WSL dice en qué distribución está
# y Git Bash da la ruta de Windows cuando la suya es inventada (/tmp, /home).
__tlu_lugar() {
    __tlu_pwd=$PWD
    if [[ -n $__tlu_win ]]; then [[ $PWD == /[a-zA-Z] || $PWD == /[a-zA-Z]/* ]] || __tlu_pwd=$(pwd -W)
    elif [[ -n $WSL_DISTRO_NAME ]]; then __tlu_pwd="wsl://$WSL_DISTRO_NAME$PWD"; fi
}
__tlu_antes() { local s=$?; printf '\e]133;%sD;%s\a' "$__tlu_k" "$s"; return "$s"; }
__tlu_despues() {
    local s=$?
    history -a
    __tlu_rama
    __tlu_lugar
    printf '\e]7;%s\a' "$__tlu_pwd"
    PS1='\[\e]133;${__tlu_k}A\a\]\n\[\e[0;36m\]\w\[\e[35m\]${__tlu_git}\[\e[0m\]\n\[\e]133;${__tlu_k}A\a\e[38;5;75m\]❯\[\e[0m\] \[\e]133;${__tlu_k}B\a\]'
    PS2='\[\e[38;5;240m\]·\[\e[0m\] '
    return "$s"
}
PROMPT_COMMAND=(__tlu_antes "${PROMPT_COMMAND[@]}" __tlu_despues)
PS0="${PS0}"'\e]133;${__tlu_k}C\a'

# Shell de reserva: espera aquí, ya cargada, hasta que abras una pestaña.
if [[ -n $TLU_RESERVA ]]; then
    unset TLU_RESERVA
    IFS= read -r __tlu_dir <&3 || exit 0
    exec 3<&-
    cd -- "$__tlu_dir" 2>/dev/null
    unset __tlu_dir OLDPWD
fi

# Flecha arriba con algo escrito: solo lo que empieza igual. Si la cambiaste en tu inputrc, se respeta.
if [[ $(bind -q previous-history 2>/dev/null) == *'\e[A'* ]]; then
    bind '"\e[A": history-search-backward' '"\eOA": history-search-backward' '"\e[B": history-search-forward' '"\eOB": history-search-forward'
fi
