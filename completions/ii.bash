_ii() {
    local cur="${COMP_WORDS[COMP_CWORD]}"
    local commands="install remove purge run update refresh ri ru history cleanup undo redo repo cross version build search list tar app-config config completions"
    local globals="--quiet -q --verbose -v --output-style --theme --user --system --yes --no-confirm --help --version"
    case "${COMP_WORDS[1]}" in
        completions) COMPREPLY=( $(compgen -W "bash zsh fish" -- "$cur") ) ;;
        config) COMPREPLY=( $(compgen -W "check" -- "$cur") ) ;;
        *) COMPREPLY=( $(compgen -W "$commands $globals" -- "$cur") ) ;;
    esac
}
complete -F _ii ii
