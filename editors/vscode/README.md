# RungC

Edit PLC programs using [RungC](https://github.com/wpbirney/RungC). The extension provides syntax highlighting, diagnostics, instruction completion, signature help, address hover, navigation and rename.

Install the Linux `rungc` binary separately and make it available on PATH, or set `rungc.executable` to its absolute path in user settings. Reload VS Code. Open a trusted RungC file starting with `target "idec.fc6a-c24p1ce";` or select **RungC** as its language mode. Use a workspace file association for other `.rc` files that belong to your PLC project.

The extension runs `rungc lsp` locally. It does not build projects or communicate with a PLC. See the [setup guide](https://github.com/wpbirney/RungC/blob/main/docs/editors.md).
