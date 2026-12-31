const assert = require("node:assert/strict");
const vscode = require("vscode");

async function waitFor(test) {
    for (let n = 0; n < 100; n++) {
        if (await test()) return;
        await new Promise(resolve => setTimeout(resolve, 100));
    }
    throw new Error("Timed out: " + test);
}

exports.run = async function () {
    const root = vscode.workspace.workspaceFolders[0].uri;
    const open = name => vscode.workspace.openTextDocument(vscode.Uri.joinPath(root, name));
    assert.notEqual((await open("windows.rc")).languageId, "rungc");
    const doc = await open("timer.rc");
    await vscode.window.showTextDocument(doc);
    assert.equal(doc.languageId, "rungc");
    await vscode.extensions.getExtension("wpbirney.rungc").activate();
    const request = (method, line, column) => vscode.commands.executeCommand(
        "vscode.execute" + method + "Provider", doc.uri, new vscode.Position(line, column));
    await waitFor(async () => (await request("Hover", 12, 11)).length > 0);
    assert.match((await request("Hover", 12, 11))[0].contents[0].value, /M3/);
    assert.equal((await request("Definition", 12, 11))[0].range.start.line, 5);
    assert((await request("CompletionItem", 12, 9)).items.some(item => item.label === "TIM"));
    assert.equal((await request("SignatureHelp", 8, 36)).activeParameter, 1);
    async function change(line) {
        const edit = new vscode.WorkspaceEdit();
        edit.replace(doc.uri, doc.lineAt(12).range, line);
        assert(await vscode.workspace.applyEdit(edit));
    }
    const errors = () => vscode.languages.getDiagnostics(doc.uri).filter(d => d.source === "rungc");
    await change("    M4 = typo;");
    await waitFor(() => errors().some(d => d.range.start.line === 12));
    await change("    M4 = ready;");
    await waitFor(() => errors().length === 0);
    // The code CLI can mask a failed test host. Let the launcher verify completion.
    require("node:fs").writeFileSync(require("node:path").join(root.fsPath, ".passed"), "", { flag: "wx" });
    console.log("RungC VS Code checks passed");
};
