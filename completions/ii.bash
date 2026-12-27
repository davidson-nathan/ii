_ii() {
    local cur="${COMP_WORDS[COMP_CWORD]}"
    local prev="${COMP_WORDS[COMP_CWORD-1]}"
    local commands="install remove purge run update refresh history cleanup undo redo repo build search list info status fix tool customize self-uninstall config completions"
    local globals="--quiet -q --verbose -v --output-style --theme --user --system --yes --non-interactive --dry-run --help --version"
    case "${COMP_WORDS[1]}" in
        completions)
            if [[ "$prev" == "--workspace" ]]; then
                mapfile -t COMPREPLY < <(compgen -d -- "$cur")
            elif [[ "${COMP_WORDS[2]}" == "tlsh" ]]; then
                mapfile -t COMPREPLY < <(compgen -W "--workspace --force" -- "$cur")
            else
                mapfile -t COMPREPLY < <(compgen -W "bash zsh fish tlsh" -- "$cur")
            fi
            ;;
        config) mapfile -t COMPREPLY < <(compgen -W "check" -- "$cur") ;;
        update) mapfile -t COMPREPLY < <(compgen -W "--all --check --refresh sys: git: deb: rpm: zst: tar: app: fpk: $globals" -- "$cur") ;;
        *) mapfile -t COMPREPLY < <(compgen -W "$commands $globals" -- "$cur") ;;
    esac
}
complete -F _ii ii
