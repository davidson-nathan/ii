_ii() {
    local cur="${COMP_WORDS[COMP_CWORD]}"
    local prev="${COMP_WORDS[COMP_CWORD-1]}"
    local commands="install i add ri ru up sync rm s ls log clean remove purge run update outdated refresh history cleanup undo redo repo build search list info status fix lang customize test self-info self-rollback self-uninstall config completions"
    local selectors="sys: native: system: apt: dnf: pac: pacman: zypper: apk: git: deb: rpm: zst: tar: tarball: app: appimage: fpk: flatpak: url: lang:"
    local globals="--quiet -q --verbose -v --output-style --theme --user --system --yes --non-interactive --dry-run --help --version"
    case "${COMP_WORDS[1]}" in
        test) mapfile -t COMPREPLY < <(compgen -W "--animation --process --name $globals" -- "$cur") ;;
        refresh|sync) mapfile -t COMPREPLY < <(compgen -W "--all all: sys: native: system: apt: dnf: pac: pacman: zypper: apk: deb: rpm: zst: tar: tarball: $globals" -- "$cur") ;;
        list|ls) mapfile -t COMPREPLY < <(compgen -W "--all all: $selectors $globals" -- "$cur") ;;
        install|i|add|ri|ru) mapfile -t COMPREPLY < <(compgen -W "$selectors $globals" -- "$cur") ;;
        completions)
            if [[ "$prev" == "--workspace" ]]; then
                mapfile -t COMPREPLY < <(compgen -d -- "$cur")
            elif [[ "${COMP_WORDS[2]}" == "tlsh" ]]; then
                mapfile -t COMPREPLY < <(compgen -W "--workspace --force" -- "$cur")
            else
                mapfile -t COMPREPLY < <(compgen -W "bash zsh fish tlsh" -- "$cur")
            fi
            ;;
        lang)
            if (( COMP_CWORD == 2 )); then
                mapfile -t COMPREPLY < <(compgen -W "install remove update list info default tool shell-init shell-setup" -- "$cur")
            elif [[ "$prev" == "--provider" ]]; then
                mapfile -t COMPREPLY < <(compgen -W "go rustup node cpython pyenv miniconda temurin oracle corretto zulu microsoft dotnet ruby ruby-distro php kotlin scala perl native tulipscript" -- "$cur")
            elif [[ "$prev" == "--package-manager" ]]; then
                mapfile -t COMPREPLY < <(compgen -W "npm pnpm pip venv conda composer maven gradle coursier sbt cpan rubygems bundler cargo nuget garden" -- "$cur")
            elif [[ "${COMP_WORDS[2]}" == "shell-setup" ]]; then
                mapfile -t COMPREPLY < <(compgen -W "bash zsh fish --check --remove" -- "$cur")
            elif [[ "${COMP_WORDS[2]}" == "shell-init" ]]; then
                mapfile -t COMPREPLY < <(compgen -W "bash zsh fish tlsh" -- "$cur")
            else
                mapfile -t COMPREPLY < <(compgen -W "c c++ go rust node python java dotnet csharp ruby php kotlin scala perl tulipscript --version --channel --toolchain --provider --package-manager --slot --garden --json $globals" -- "$cur")
            fi ;;
        cleanup|clean) mapfile -t COMPREPLY < <(compgen -W "--all --expired --full --downloads --git --repo $globals" -- "$cur") ;;
        search|s) mapfile -t COMPREPLY < <(compgen -W "--all --repo --json sys: all: $globals" -- "$cur") ;;
        config) mapfile -t COMPREPLY < <(compgen -W "check" -- "$cur") ;;
        outdated) mapfile -t COMPREPLY < <(compgen -W "--all --refresh all: $selectors $globals" -- "$cur") ;;
        update|up) mapfile -t COMPREPLY < <(compgen -W "--all all: --refresh --checksum --insecure --skip-verification sys: native: system: apt: dnf: pac: pacman: zypper: apk: git: deb: rpm: zst: tar: tarball: app: appimage: fpk: flatpak: lang: $globals" -- "$cur") ;;
        *) mapfile -t COMPREPLY < <(compgen -W "$commands $globals" -- "$cur") ;;
    esac
}
complete -F _ii ii
