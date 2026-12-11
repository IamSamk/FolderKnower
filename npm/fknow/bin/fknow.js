#!/usr/bin/env node
"use strict";
// Thin launcher: run the native fknow binary with the same arguments, stdio passed
// straight through (the MCP server speaks JSON-RPC on stdout, so nothing here may print
// to it). Downloads the binary on first run if the install script was skipped.

const fs = require("node:fs");
const { spawn } = require("node:child_process");
const { install, binaryPath } = require("../lib/install");

async function main() {
  let bin = process.env.FKNOW_BIN || binaryPath();
  if (bin && !fs.existsSync(bin)) bin = await install();
  if (!bin) {
    const { unsupportedMessage } = require("../lib/platform");
    throw new Error(unsupportedMessage(process.platform, process.arch));
  }
  const child = spawn(bin, process.argv.slice(2), { stdio: "inherit" });
  const pass = (sig) => () => child.kill(sig);
  for (const s of ["SIGINT", "SIGTERM"]) process.on(s, pass(s));
  child.on("error", (e) => {
    process.stderr.write(`fknow: ${e.message}\n`);
    process.exit(1);
  });
  child.on("exit", (code, signal) => process.exit(code ?? (signal ? 1 : 0)));
}

main().catch((e) => {
  process.stderr.write(`fknow: ${e.message}\n`);
  process.exit(1);
});
