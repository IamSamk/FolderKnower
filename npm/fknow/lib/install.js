"use strict";
// Download the prebuilt fknow binary for this computer from the GitHub release that has
// the same version as this package, check it against the release's SHA256SUMS.txt, and
// unpack it. Node built-ins only: no dependencies to audit.

const crypto = require("node:crypto");
const fs = require("node:fs");
const https = require("node:https");
const os = require("node:os");
const path = require("node:path");
const { spawnSync } = require("node:child_process");
const {
  targetFor,
  assetName,
  releaseBase,
  vendorDir,
  unsupportedMessage,
  checksumFor,
} = require("./platform");

const version = require("../package.json").version;

function get(url, hops = 0) {
  return new Promise((resolve, reject) => {
    https
      .get(url, { headers: { "user-agent": "fknow-npm" } }, (res) => {
        if ([301, 302, 303, 307, 308].includes(res.statusCode) && res.headers.location) {
          res.resume();
          if (hops > 5) return reject(new Error("too many redirects"));
          return resolve(get(new URL(res.headers.location, url).toString(), hops + 1));
        }
        if (res.statusCode !== 200) {
          res.resume();
          return reject(new Error(`${url} answered ${res.statusCode}`));
        }
        const chunks = [];
        res.on("data", (c) => chunks.push(c));
        res.on("end", () => resolve(Buffer.concat(chunks)));
        res.on("error", reject);
      })
      .on("error", reject);
  });
}

/** Where the unpacked binary should be, or null when this platform has no build. */
function binaryPath() {
  const target = targetFor(process.platform, process.arch);
  return target ? path.join(vendorDir(), target.exe) : null;
}

async function install(log = (m) => process.stderr.write(`${m}\n`)) {
  const target = targetFor(process.platform, process.arch);
  if (!target) throw new Error(unsupportedMessage(process.platform, process.arch));
  if (version === "0.0.0") {
    throw new Error("this is an unpublished checkout of the fknow package; set FKNOW_BIN to a built binary");
  }
  const dest = path.join(vendorDir(), target.exe);
  const base = releaseBase(version);
  const asset = assetName(version, target);

  log(`fknow: downloading ${asset}`);
  const archive = await get(`${base}/${asset}`);
  const sums = (await get(`${base}/SHA256SUMS.txt`)).toString("utf8");
  const want = checksumFor(sums, asset);
  if (!want) throw new Error(`${asset} is not listed in the release's SHA256SUMS.txt`);
  const got = crypto.createHash("sha256").update(archive).digest("hex");
  if (got !== want) throw new Error(`checksum mismatch for ${asset}: expected ${want}, got ${got}`);

  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "fknow-"));
  try {
    const file = path.join(tmp, asset);
    fs.writeFileSync(file, archive);
    const out = path.join(tmp, "out");
    fs.mkdirSync(out);
    // tar reads .tar.gz everywhere, and .zip on Windows 10+ (bsdtar).
    const r = spawnSync("tar", ["-xf", file, "-C", out, "--strip-components=1"], { stdio: "pipe" });
    if (r.status !== 0) {
      throw new Error(`could not unpack ${asset}: ${r.stderr ? r.stderr.toString().trim() : r.error}`);
    }
    fs.mkdirSync(vendorDir(), { recursive: true });
    const staged = path.join(out, target.exe);
    if (!fs.existsSync(staged)) throw new Error(`${asset} does not contain ${target.exe}`);
    fs.copyFileSync(staged, `${dest}.part`);
    fs.chmodSync(`${dest}.part`, 0o755);
    fs.renameSync(`${dest}.part`, dest);
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
  log(`fknow: ready (${version}, checksum verified)`);
  return dest;
}

module.exports = { install, binaryPath };
