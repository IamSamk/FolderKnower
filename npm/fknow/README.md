# fknow

[FolderKnower](https://folderknower.vercel.app) on the command line, and its MCP server for AI tools.
Reads a codebase offline and shows its architecture; your AI tool can then read it, rate it, and send
you changes to review. It never edits your files and never runs your project's code.

## Connect it to your AI tool

```sh
npx -y fknow connect claude-desktop --path /path/to/your/project
```

Tools: `claude-desktop`, `claude-code`, `cursor`, `vscode`, `windsurf`, `zed`. Run `npx -y fknow connect`
for the list. Add `--global` (Cursor, VS Code) to set it up for every project, and `--dry-run` to see
what would be written first. Other servers in the config file are kept and a `.bak` copy is made.

Or paste this into any MCP client by hand:

```json
{ "mcpServers": { "fknow": { "command": "npx", "args": ["-y", "fknow", "mcp", "/path/to/your/project"] } } }
```

## Other commands

```sh
npx -y fknow integrity .     # 0-100 score for the codebase
npx -y fknow where . "add a CSV export"
npx -y fknow --help
```

## How it installs

This package is a small launcher. On install it downloads the matching prebuilt binary from the
[GitHub release](https://github.com/IamSamk/FolderKnower/releases) with the same version number,
checks it against the release's `SHA256SUMS.txt`, and unpacks it next to the package. If your
package manager skips install scripts, the same download happens the first time you run `fknow`.

Prebuilt for Windows x64 (and Arm through emulation), macOS Apple silicon and Linux x64.
Elsewhere: `cargo install --git https://github.com/IamSamk/FolderKnower ark-cli`.

Environment: `FKNOW_BIN` uses a binary you already have; `FKNOW_SKIP_DOWNLOAD=1` skips the install-time download.

Dual-licensed MIT or Apache-2.0.
