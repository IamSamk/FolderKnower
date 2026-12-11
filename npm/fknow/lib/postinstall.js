"use strict";
// Best effort: fetch the binary at install time so the first `fknow` start is instant.
// Never fails the install. Package managers that skip install scripts (pnpm 10+, or
// --ignore-scripts) get the same download on first run from bin/fknow.js instead.

if (process.env.FKNOW_SKIP_DOWNLOAD || process.env.FKNOW_BIN) process.exit(0);

const { install } = require("./install");
install().catch((e) => {
  process.stderr.write(`fknow: could not download the binary now (${e.message}); it will retry on first run\n`);
});
