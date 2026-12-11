"use strict";
// Which release asset belongs to this computer, and where the binary lives once unpacked.

const path = require("node:path");

const OWNER_REPO = "IamSamk/FolderKnower";

/** Rust target triple for a Node platform/arch, or null when there is no build for it. */
function targetFor(platform, arch) {
  if (platform === "win32" && (arch === "x64" || arch === "arm64")) {
    // Windows on Arm runs the x64 build through its built-in emulation.
    return { triple: "x86_64-pc-windows-msvc", exe: "fknow.exe", ext: "zip" };
  }
  if (platform === "darwin" && arch === "arm64") {
    return { triple: "aarch64-apple-darwin", exe: "fknow", ext: "tar.gz" };
  }
  if (platform === "linux" && arch === "x64") {
    return { triple: "x86_64-unknown-linux-gnu", exe: "fknow", ext: "tar.gz" };
  }
  return null;
}

function assetName(version, target) {
  return `fknow-cli-v${version}-${target.triple}.${target.ext}`;
}

function releaseBase(version) {
  return (
    process.env.FKNOW_DOWNLOAD_BASE ||
    `https://github.com/${OWNER_REPO}/releases/download/v${version}`
  );
}

/** Folder the binary is unpacked into, next to the package so uninstalling removes it. */
function vendorDir() {
  return path.join(__dirname, "..", "vendor");
}

function unsupportedMessage(platform, arch) {
  return (
    `fknow has no prebuilt binary for ${platform}/${arch} yet (Windows x64, macOS Apple silicon ` +
    `and Linux x64 are covered).\n` +
    `Build it from source instead: cargo install --git https://github.com/${OWNER_REPO} ark-cli`
  );
}

/** Pick the hash for `name` out of a `sha256sum` style listing. */
function checksumFor(listing, name) {
  for (const line of listing.split(/\r?\n/)) {
    const m = /^([0-9a-fA-F]{64})\s+\*?(.+?)\s*$/.exec(line);
    if (m && m[2] === name) return m[1].toLowerCase();
  }
  return null;
}

module.exports = { OWNER_REPO, targetFor, assetName, releaseBase, vendorDir, unsupportedMessage, checksumFor };
