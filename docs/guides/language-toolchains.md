# Language toolchains

Use `ii lang` to manage language runtimes and their slots. The `lang:` source selector also works with the general install, remove, and update commands.

```bash
ii lang info go --json
ii lang install go --version 1.22.5 --slot 1.22
ii lang install node --version 20.10.0 --slot node20
ii lang default go 1.22
ii lang tool go -- version
ii lang tool node@node20 -- --version
ii lang list --json
ii remove lang:go@1.22
```

The first installed slot becomes the default. Use `ii lang default` to change it. Language toolchains are user-scoped by default. System scope requires root and an explicit `--system`. C and C++ use the system package manager and require system scope.

## Shell setup

`ii lang shell-init bash` prints initialization code. Use `zsh` or `fish` for those shells. Review the output and add it to your shell configuration if desired. ii does not modify shell startup files.

## Providers and components

The catalog reports the available provider names and associated components with `ii lang info <language>`. Provider implementations are still being completed. Go, Node, Rust, .NET, Java vendor distributions, Kotlin, Scala, CPython, PHP, Perl, and Ruby have runtime adapters. Pyenv, Miniconda, Ruby distribution selection, and TulipScript/Garden do not yet have working adapters. Unsupported selections return an error.

Source builds for CPython, PHP, Perl, and Ruby require build dependencies and ask for confirmation before running upstream build scripts. Use the global `--yes` option to confirm noninteractively. Official source downloads are verified before extraction.

Node includes npm. An explicit pnpm selection uses the installed Node slot. Other package-manager installation workflows remain incomplete. Runtime-provided tools can be invoked through `ii lang tool` when present in the slot. Native toolchain updates and the complete dependency and rollback matrix remain unfinished.
