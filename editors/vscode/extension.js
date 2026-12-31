const vscode = require("vscode");
const { LanguageClient } = require("vscode-languageclient/node");

let client;

async function activate() {
    const command = vscode.workspace.getConfiguration("rungc").get("executable");
    client = new LanguageClient("rungc", "RungC",
        { command, args: ["lsp"] },
        { documentSelector: [{ scheme: "file", language: "rungc" }, { scheme: "untitled", language: "rungc" }] });
    await client.start();
}

async function deactivate() {
    if (client) await client.stop();
}

module.exports = { activate, deactivate };
