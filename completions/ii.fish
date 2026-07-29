complete -c ii -f
complete -c ii -n '__fish_use_subcommand' -a 'install remove purge run update refresh ri ru history cleanup undo redo repo cross version build search list tar app-config self-uninstall config completions'
complete -c ii -s q -l quiet -d 'Suppress normal stdout output'
complete -c ii -s v -l verbose -d 'Enable verbose output'
complete -c ii -l output-style -xa 'polished compact'
complete -c ii -n '__fish_seen_subcommand_from completions' -xa 'bash zsh fish tlsh'
complete -c ii -n '__fish_seen_subcommand_from completions; and __fish_seen_subcommand_from tlsh' -l workspace -r -F -d 'Install in a tlsh workspace'
complete -c ii -n '__fish_seen_subcommand_from completions; and __fish_seen_subcommand_from tlsh' -l force -d 'Replace a different tlsh completion'
complete -c ii -n '__fish_seen_subcommand_from config' -xa check
