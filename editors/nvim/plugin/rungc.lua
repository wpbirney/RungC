-- Detect RungC without stealing Windows resources or other .rc files.
if vim.g.loaded_rungc then return end
vim.g.loaded_rungc = true

vim.filetype.add({
    pattern = {
        [".*%.rc"] = { function(_, buf)
            if not buf then return end
            local lines = vim.api.nvim_buf_get_lines(buf, 0, math.min(40, vim.api.nvim_buf_line_count(buf)), false)
            for _, line in ipairs(lines) do
                if line:match('^%s*target%s+"[%w%._%-]+"%s*;')
                    or line:match("^%s*scan%s*{") or line:match("^%s*init%s*{") then
                    return "rungc"
                end
            end
        end, { priority = 1 } },
    },
})

local config = {
    cmd = vim.g.rungc_cmd or { "rungc", "lsp" },
    filetypes = { "rungc" },
    root_markers = { ".git" },
}

-- Use COQ's completion capabilities when already configured by the user.
if vim.g.coq_settings or package.loaded.coq then
    local ok, coq = pcall(require, "coq")
    if ok then config = coq.lsp_ensure_capabilities(config) end
end
vim.lsp.config("rungc", config)
vim.lsp.enable("rungc")
