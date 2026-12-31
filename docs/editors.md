# RungC in Neovim and VS Code

[Home](../README.md) · [Language reference](language.md) · [Example timer](../examples/timer.rc)

Both editors launch the same Rust language server over standard input and output. Use the Linux binary from this version of RungC. Build it from a checkout with `cargo build --locked --release`. Place `target/release/rungc` on PATH or configure the absolute path as shown below. The Linux ZIP already includes a standalone `rungc` executable. Check `rungc lsp --help` to verify the selected binary.

## Neovim

Use Neovim 0.11 or later. For lazy.nvim, add a plugin file such as `lua/plugins/rungc.lua`. Replace both paths with the location of your checkout.

```lua
return {
    dir = "/path/to/RungC/editors/nvim",
    name = "rungc",
    lazy = false,
    init = function()
        -- Omit this setting when rungc is on PATH.
        vim.g.rungc_cmd = { "/path/to/RungC/target/release/rungc", "lsp" }
    end,
}
```

Without a plugin manager, add `vim.opt.runtimepath:prepend("/path/to/RungC/editors/nvim")` in `init.lua` before plugins load. The plugin enables the built-in LSP client. It uses COQ completion capabilities when COQ is configured. No completion plugin is required. Use `Ctrl-X Ctrl-O` in insert mode for Neovim's built-in completion, `K` for hover and `:checkhealth vim.lsp` to check attachment.

The plugin checks the first 40 lines of `.rc` files for a target declaration or a `scan {` or `init {` line. In a blank file or an older unmarked program use `:set filetype=rungc`. For projects that also include Windows resource files, keep the explicit target in PLC files.

## VS Code

On Linux, use Node.js 22 or newer and npm to package the extension. This step needs npm registry access. From the checkout root run

```sh
./tools/package-vscode
code --install-extension build/rungc.vsix
```

The VSIX includes the client and grammar. Set `rungc.executable` in **user settings** if the editor cannot find `rungc` on PATH. Supply the executable path without arguments. Reload the window. The client starts only in trusted workspaces.

For automatic detection put `target "idec.fc6a-c24p1ce";` on the first line. If another extension claims the file or the program starts with comments, choose **RungC** from the language mode menu. For a dedicated PLC workspace, this entry in `.vscode/settings.json` associates every `.rc` file in that workspace with RungC.

```json
{
    "files.associations": { "*.rc": "rungc" }
}
```

## Try the language server

1. Open `examples/timer.rc`. Hover over `ready` in the final assignment to see its type, device M3 and fixed binding. Go to its definition. Automatic globals display their allocated range after a successful compile.
2. Replace `ready` in the assignment with `typo`. The compiler reports the first error in the unsaved document. Undo the edit and the diagnostic clears.
3. Request signature help after the comma in `TIM(done, 50)`. Completion uses the selected controller's source spellings, including `CMP_EQ` and `CC_GE`.
4. Find references or rename `ready`. The server uses parser bindings, including parameters and block-local variables. Rename requires a valid buffer and recompiles the proposed edits to reject errors and changes in binding.

The server compiles the full buffer on open and change. Each document is a separate program. Syntax errors can limit navigation and completions after the first error. The editor displays line-level errors, document symbols and semantic highlighting. Neovim also uses a Vim syntax file and VS Code uses a TextMate grammar. No Tree-sitter parser, Wine installation, network service or PLC is needed for editing.

## Test the clients

The protocol tests run with `cargo test --locked --test lsp`. The editor tests use a debug build and isolated editor sessions. For the VS Code test, run `npm ci --ignore-scripts --prefix editors/vscode` first. Use a graphical session or virtual display and set `VSCODE_BIN` if your VS Code executable is not called `code`.

```sh
./tools/check-editors nvim
./tools/check-editors vscode
```
