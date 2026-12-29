complete -c ii -f
complete -c ii -n __fish_use_subcommand -a 'install i add ri ru up sync rm s ls log clean remove purge run update outdated refresh history cleanup undo redo repo build search list info status fix lang customize test self-info self-rollback self-uninstall config completions'
complete -c ii -n '__fish_seen_subcommand_from update up list ls refresh sync' -a 'all:' -d 'Select all sources'
complete -c ii -n '__fish_seen_subcommand_from outdated' -a 'all:' -d 'Check all sources'
complete -c ii -n '__fish_seen_subcommand_from outdated' -l refresh -d 'Refresh metadata before checking'
complete -c ii -n '__fish_seen_subcommand_from update' -l refresh -d 'Refresh metadata first'
complete -c ii -n '__fish_seen_subcommand_from update' -l checksum -r -d 'SHA256 for one artifact'
complete -c ii -n '__fish_seen_subcommand_from update' -l insecure -l skip-verification -d 'Skip third-party verification (unsafe)'
complete -c ii -s q -l quiet -d 'Suppress normal stdout output'
complete -c ii -s v -l verbose -d 'Enable verbose output'
complete -c ii -l output-style -xa 'polished compact'
complete -c ii -n '__fish_seen_subcommand_from completions' -xa 'bash zsh fish tlsh'
complete -c ii -n '__fish_seen_subcommand_from completions; and __fish_seen_subcommand_from tlsh' -l workspace -r -F -d 'Install in a tlsh workspace'
complete -c ii -n '__fish_seen_subcommand_from completions; and __fish_seen_subcommand_from tlsh' -l force -d 'Replace a different tlsh completion'
complete -c ii -n '__fish_seen_subcommand_from config' -xa check

complete -c ii -n '__fish_seen_subcommand_from lang' -xa 'install remove update list info default tool shell-init shell-setup'
complete -c ii -n '__fish_seen_subcommand_from lang' -xa 'c c++ go rust node python java dotnet csharp ruby php kotlin scala perl tulipscript'
complete -c ii -n '__fish_seen_subcommand_from lang' -l version -r
complete -c ii -n '__fish_seen_subcommand_from lang' -l channel -r
complete -c ii -n '__fish_seen_subcommand_from lang' -l toolchain -r
complete -c ii -n '__fish_seen_subcommand_from lang' -l provider -xa 'go rustup node cpython pyenv miniconda temurin oracle corretto zulu microsoft dotnet ruby ruby-distro php kotlin scala perl native tulipscript'
complete -c ii -n '__fish_seen_subcommand_from lang' -l package-manager -xa 'npm pnpm pip venv conda composer maven gradle coursier sbt cpan rubygems bundler cargo nuget garden'
complete -c ii -n '__fish_seen_subcommand_from lang' -l slot -r
complete -c ii -n '__fish_seen_subcommand_from lang' -l garden
complete -c ii -n '__fish_seen_subcommand_from lang' -l json

complete -c ii -n '__fish_seen_subcommand_from install i add ri' -xa 'sys: native: system: apt: dnf: pac: pacman: zypper: apk: git: deb: rpm: zst: tar: tarball: app: appimage: fpk: flatpak: url: lang:'

complete -c ii -n '__fish_seen_subcommand_from ru update up outdated list ls refresh sync' -xa 'sys: native: system: apt: dnf: pac: pacman: zypper: apk: git: deb: rpm: zst: tar: tarball: app: appimage: fpk: flatpak: lang:'

complete -c ii -n '__fish_seen_subcommand_from update up outdated list ls refresh sync search s' -l all -d 'Select all sources'
complete -c ii -n '__fish_seen_subcommand_from search s' -a 'sys: all:'
complete -c ii -n '__fish_seen_subcommand_from search s' -l repo -d 'Search configured repositories'
complete -c ii -n '__fish_seen_subcommand_from search s' -l json

complete -c ii -n '__fish_seen_subcommand_from cleanup clean' -l full -d 'Clean all entries in selected categories'

complete -c ii -n '__fish_seen_subcommand_from test' -l animation -r
complete -c ii -n '__fish_seen_subcommand_from test' -l process -xa 'fetch install compute'
complete -c ii -n '__fish_seen_subcommand_from test' -l name -r
