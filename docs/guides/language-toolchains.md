# Language Toolchains

Use `ii lang` to install runtimes, switch between versions, and run tools.
You can keep multiple versions of a language in separate slots.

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
from a Go project. You can also remove a slot with `ii lang remove go@1.22`.

Use `ii lang update go --slot 1.22` or `ii lang update go@1.22` to update a
specific slot. Without a slot, the default is selected. Use `ii lang info go`
or `ii info lang:go` to see installed slots and the default.

## Shell setup

To run installed tools by name, configure your shell. After an interactive
user installation, ii offers to do this for you. The default answer is no.
Installations with `-y`, `--non-interactive`, or `--dry-run` skip the offer.

For existing installations, run the following commands.

```sh
ii lang shell-setup zsh --check
ii lang shell-setup zsh
```

Omit the shell to use the login shell. Bash uses `~/.bashrc`, Zsh uses
`.zshrc` under ZDOTDIR or your home directory, and Fish uses
`fish/config.fish` under the user config directory. Review the path before
confirming. ii preserves your existing settings and refuses to edit linked
files or modified ii setup sections.
Open a new terminal after setup. For the current Zsh session, run
`eval "$(ii lang shell-init zsh)"`.

Shell setup makes ii's launchers and default language tools available on PATH.
For a different version, use `ii lang tool go@1.22 -- version` or change the
default with `ii lang default go 1.22`.

`--check` exits unsuccessfully if the initialization line is missing.
`ii lang shell-setup zsh --remove` removes the setup added by ii.
If you edited that section yourself, remove it manually.
For scripts, explicit `ii lang shell-setup zsh --yes` approves the edit.
For symlinked files or Tlsh workspaces, review `ii lang shell-init <shell>`
and integrate its output manually. This command only prints shell code.

## Available runtimes and providers

Use `ii lang info <language>` to see supported providers and installed versions.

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

Node includes npm. An explicit pnpm selection uses the installed Node slot.
Other package-manager installation workflows are unavailable. Use the
distribution's package manager to update system toolchains. Package-manager
updates are currently unavailable through `ii lang`.

[Documentation index](../README.md)
