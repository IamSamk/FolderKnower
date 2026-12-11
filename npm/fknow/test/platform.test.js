"use strict";
const test = require("node:test");
const assert = require("node:assert");
const { targetFor, assetName, checksumFor } = require("../lib/platform");

test("maps the platforms we ship binaries for", () => {
  assert.equal(targetFor("win32", "x64").triple, "x86_64-pc-windows-msvc");
  assert.equal(targetFor("win32", "arm64").triple, "x86_64-pc-windows-msvc");
  assert.equal(targetFor("darwin", "arm64").triple, "aarch64-apple-darwin");
  assert.equal(targetFor("linux", "x64").triple, "x86_64-unknown-linux-gnu");
});

test("has no build for the rest", () => {
  assert.equal(targetFor("darwin", "x64"), null);
  assert.equal(targetFor("linux", "arm64"), null);
  assert.equal(targetFor("freebsd", "x64"), null);
});

test("asset names match what the release workflow uploads", () => {
  assert.equal(
    assetName("0.15.1", targetFor("linux", "x64")),
    "fknow-cli-v0.15.1-x86_64-unknown-linux-gnu.tar.gz",
  );
  assert.equal(
    assetName("0.15.1", targetFor("win32", "x64")),
    "fknow-cli-v0.15.1-x86_64-pc-windows-msvc.zip",
  );
});

test("reads sha256sum listings, text and binary mode", () => {
  const h1 = "a".repeat(64);
  const h2 = "B".repeat(64);
  const listing = `${h1}  one.zip\r\n${h2} *two.tar.gz\n`;
  assert.equal(checksumFor(listing, "one.zip"), h1);
  assert.equal(checksumFor(listing, "two.tar.gz"), "b".repeat(64));
  assert.equal(checksumFor(listing, "three"), null);
});
