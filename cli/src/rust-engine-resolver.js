// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

const fs = require("fs");
const path = require("path");
const { spawnSync } = require("child_process");

let cachedBin = null;

function works(binPath, env = process.env) {
  if (!binPath) return false;
  if (path.isAbsolute(binPath) && !fs.existsSync(binPath)) return false;

  const res = spawnSync(binPath, ["--version"], {
    encoding: "utf-8",
    env,
    stdio: "ignore",
    windowsHide: true,
  });
  return !res.error && res.status === 0;
}

/**
 * Localiza el binario nativo `titofy-server` compilado en Rust (cero Python).
 */
function resolveTitofyServer(extraEnv = {}) {
  if (cachedBin) return cachedBin;

  const env = { ...process.env, ...extraEnv };
  const exe = process.platform === "win32" ? "titofy-server.exe" : "titofy-server";
  const cliRoot = path.join(__dirname, "..");
  const projectRoot = path.join(__dirname, "..", "..");

  const candidates = [
    process.env.TITOFY_SERVER_BIN,
    path.join(projectRoot, "rust", "target", "release", exe),
    path.join(projectRoot, "rust", "target", "debug", exe),
    path.join(cliRoot, "bin", exe),
    exe,
  ].filter(Boolean);

  cachedBin = candidates.find((cand) => works(cand, env)) || null;
  return cachedBin;
}

module.exports = { resolveTitofyServer };
