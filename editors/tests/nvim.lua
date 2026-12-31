-- Run from the repo root with a built rungc on PATH. No user config required.
vim.opt.runtimepath:prepend(vim.fn.getcwd() .. "/editors/nvim")
vim.cmd("filetype plugin on")
vim.cmd("syntax enable")
vim.cmd("runtime plugin/rungc.lua")
local function check_type(path, lines, expected)
    local b = vim.api.nvim_create_buf(false, true)
    vim.api.nvim_buf_set_lines(b, 0, -1, false, lines)
    assert(vim.filetype.match({ filename = path, buf = b }) == expected, path)
    vim.api.nvim_buf_delete(b, { force = true })
end

for _, path in ipairs(vim.fn.glob("examples/**/*.rc", false, true)) do
    check_type(path, vim.fn.readfile(path), "rungc")
end
check_type("windows.rc", { '#include "resource.h"', '1 ICON "app.ico"' }, "rc")
vim.cmd("edit examples/timer.rc")
assert(vim.bo.filetype == "rungc")
assert(vim.b.current_syntax == "rungc")
local client
assert(vim.wait(5000, function()
    client = vim.lsp.get_clients({ bufnr = 0, name = "rungc" })[1]
    return client and client.initialized
end), "rungc failed to attach")
local function request(method, line, column)
    local params = { textDocument = { uri = vim.uri_from_bufnr(0) },
        position = { line = line, character = column } }
    local response = assert(client:request_sync("textDocument/" .. method, params, 3000, 0))
    assert(not response.err, vim.inspect(response.err))
    return response.result
end

assert(request("hover", 12, 11).contents.value:find("M3"))
assert(request("definition", 12, 11).range.start.line == 5)
assert(request("signatureHelp", 8, 36).activeParameter == 1)
assert(vim.iter(request("completion", 12, 9)):any(function(item) return item.label == "TIM" end))
vim.api.nvim_buf_set_lines(0, 12, 13, false, { "    M4 = typo;" })
assert(vim.wait(3000, function() return #vim.diagnostic.get(0) > 0 end))
assert(vim.diagnostic.get(0)[1].lnum == 12)
vim.api.nvim_buf_set_lines(0, 12, 13, false, { "    M4 = ready;" })
assert(vim.wait(3000, function() return #vim.diagnostic.get(0) == 0 end))
client:stop()
print("RungC Neovim checks passed")
vim.cmd("qa!")
