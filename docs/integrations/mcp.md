# MCP server: FolderKnower for IDEs and AI agents

`fknow mcp <repo>` runs a Model Context Protocol server over stdio. An agent can read the
architecture, rate it, see what a change would break, and hand you a proposal to review as
green/red boxes instead of editing your files.

- Speaks MCP 2026-07-28 (stateless, `server/discover`) and answers 2025-11-25 clients.
- Never writes source files, never runs project code, never opens a socket. The only
  thing it writes is `.fknow/proposals/<id>.json` (with a `.fknow/.gitignore` of `*`).
- Paths outside the repository, and anything under `.git` or `.fknow`, are refused.

Install the CLI first (`curl -fsSL folderknower.vercel.app/i | sh`, Windows:
`irm folderknower.vercel.app/i.ps1 | iex`) so `fknow` is on your PATH.

## Tools

| Tool             | Use it to                                                           |
| ---------------- | ------------------------------------------------------------------- |
| `overview`       | learn what the project is: tiers, features, routes, models, grade   |
| `find`           | get the id and `path:line` of a function, file or route            |
| `impact`         | see callers and callees, two hops, before you change a function    |
| `integrity`      | get the 0-100 score, the worst offenders and the files to fix first |
| `check`          | list problems found without running anything                       |
| `propose_change` | submit an edit for review; returns its parsed effect              |
| `list_proposals` | list saved proposals                                               |
| `get_proposal`   | read one proposal in full                                          |
| `list_requests`  | read changes the user asked for on a Code map box (Ctrl+K)         |
| `expectations`   | check the project's saved expectations against the code now        |
| `check_expectation` | test one sentence about the code without saving it             |
| `where_would_this_go` | rank the files where a new feature belongs, with the nearest function |

`propose_change` takes `title`, optional `intent`, `anchor` (a Code map node id) and
`request` (the id of the change request it answers; saving the proposal closes it), and
`edits`. Each edit has a `path` and exactly one of `content` (the whole new file),
`replacements` (`[{oldText, newText}]`, each `oldText` must match exactly once) or
`delete: true`. The same edit on the same code always gets the same id.

## Setup

Use an absolute repository path, or `.` where the client starts servers in the project.

Claude Code:

```sh
claude mcp add fknow -- fknow mcp .
```

or commit a project `.mcp.json`:

```json
{ "mcpServers": { "fknow": { "command": "fknow", "args": ["mcp", "."] } } }
```

Cursor (`.cursor/mcp.json`) and Windsurf (`~/.codeium/windsurf/mcp_config.json`):

```json
{ "mcpServers": { "fknow": { "command": "fknow", "args": ["mcp", "/abs/path/to/repo"] } } }
```

VS Code (`.vscode/mcp.json`):

```json
{ "servers": { "fknow": { "type": "stdio", "command": "fknow", "args": ["mcp", "${workspaceFolder}"] } } }
```

Zed (`settings.json`):

```json
{ "context_servers": { "fknow": { "command": "fknow", "args": ["mcp", "/abs/path/to/repo"] } } }
```

## Agent skill

[`agent-skill/SKILL.md`](agent-skill/SKILL.md) tells an agent when to call which tool.
Copy it into `.claude/skills/folderknower/SKILL.md` (Claude Code) or your agent's rules
file.

## Try it by hand

```sh
printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"integrity","arguments":{}}}' \
  | fknow mcp .
```

## Expectations

`.fknow/expectations.json` holds sentences the code must keep true. Commit it.

```json
[
  {"text": "UI never imports the database", "kind": "neverImports", "from": "src/ui/", "to": "src/db/"},
  {"text": "Save reaches the store", "kind": "reaches", "from": "save", "to": "src/db/store.ts"},
  {"text": "The API stays simple", "kind": "maxComplexity", "target": "src/api/", "cyclomatic": 15}
]
```

`fknow expect <repo>` checks them (exit 1 on a failure, for CI). Every `propose_change`
reports each one before and after the edit.
