# Language Toolchains

Use `ii lang` to install and manage runtimes. Language slots have their own
default selection and can be used through `ii lang tool`.

## Install and select a runtime

```bash
ii lang info go --json
ii lang install go --version 1.22.5 --slot 1.22
ii lang install node --version 20.10.0 --slot node20
ii lang default go 1.22
ii lang list
```

The first installed slot becomes the default. Language installs are user-local
by default. C and C++ use the system package manager and require system mode
and root privileges.

## Run tools

```bash
ii lang tool go -- version
ii lang tool go@1.22 -- build ./...
ii lang tool node@node20 -- --version
ii remove lang:go@1.22
```

Arguments after `--` are passed to the selected tool. Run the build example
from a Go project. The `lang:` selector also works with the general install,
remove and update commands where the operation is supported.

Use `ii lang update go --slot 1.22` or `ii lang update go@1.22` to update a
specific slot. Without a slot, the default is selected. Use `ii lang info go`
or `ii info lang:go` to see installed slots and the default.

## Shell setup

`ii lang shell-init bash` prints initialization code. Use `zsh` or `fish` for
those shells. Review the output before adding it to your shell configuration.
ii does not modify shell startup files.

## Providers and components

Use `ii lang info <language>` to see the catalog's providers and components.
A catalog entry may include options that are unavailable for installation.

| Runtime | Available providers |
| --- | --- |
| Go, Node, Rust, .NET | Built-in runtime providers |
| Java | Temurin, Oracle, Corretto, Zulu, Microsoft |
| Kotlin, Scala | Vendor archives |
| Python, PHP, Perl, Ruby | CPython, PHP, Perl and Ruby source builds |
| C, C++ | Distribution packages |

Pyenv, Miniconda, Ruby distribution selection and TulipScript/Garden are
currently unavailable. Unsupported selections return an error.

Source builds require the upstream build dependencies and ask for confirmation
before running upstream build scripts. Use `--yes` to confirm noninteractively.
Source downloads are verified before extraction.

Node includes npm. An explicit pnpm selection uses the installed Node slot.
Other package-manager installation workflows are unavailable. Use the
distribution's package manager to update system toolchains. Package-manager
updates are currently unavailable through `ii lang`.

[Documentation index](../README.md)
