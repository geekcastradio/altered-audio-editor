// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Builds src/assets/third-party.json, the list shown in Help > About >
// Open source notices: every Rust crate and npm package that ends up in the
// app, with its version and licence. Run it before a release:
//   node scripts/gen-notices.mjs
// It needs `cargo metadata`, which may fetch crate manifests, so it is not
// part of the offline checks. A test checks the saved file's shape.

import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");

/** @typedef {{ name: string, version: string, license: string, kind: "rust" | "npm" }} Entry */

/**
 * Rust crates reached from the workspace through normal (not dev or build) dependencies.
 * @returns {Entry[]}
 */
function crates() {
  const raw = execFileSync("cargo", ["metadata", "--format-version", "1", "--locked"], {
    cwd: join(root, "src-tauri"),
    maxBuffer: 512 * 1024 * 1024,
  });
  const meta = JSON.parse(raw.toString());
  /** @type {Map<string, any>} */
  const byId = new Map(meta.packages.map((/** @type {any} */ p) => [p.id, p]));
  /** @type {Map<string, any>} */
  const nodes = new Map(meta.resolve.nodes.map((/** @type {any} */ n) => [n.id, n]));
  /** @type {Set<string>} */
  const own = new Set(meta.workspace_members);
  /** @type {Set<string>} */
  const seen = new Set();
  const stack = [...own];
  while (stack.length) {
    const id = /** @type {string} */ (stack.pop());
    if (seen.has(id)) continue;
    seen.add(id);
    for (const d of nodes.get(id)?.deps ?? []) {
      if (d.dep_kinds.some((/** @type {any} */ k) => k.kind === null)) stack.push(d.pkg);
    }
  }
  return [...seen]
    .filter((id) => !own.has(id))
    .map((id) => byId.get(id))
    .map((p) => ({ name: p.name, version: p.version, license: p.license ?? p.license_file ?? "see crate", kind: "rust" }));
}

/**
 * npm packages reached from package.json "dependencies" (the ones bundled into the app).
 * @returns {Entry[]}
 */
function packages() {
  const pkg = JSON.parse(readFileSync(join(root, "package.json"), "utf8"));
  const lock = JSON.parse(readFileSync(join(root, "package-lock.json"), "utf8")).packages;
  /** @type {Map<string, Entry>} */
  const out = new Map();
  /** @type {(name: string, from: string) => void} */
  const walk = (name, from) => {
    // Node resolution: nearest node_modules up the path, then the top level.
    let base = from;
    for (;;) {
      const key = `${base}node_modules/${name}`;
      if (lock[key]) return visit(key);
      if (!base) return;
      base = base.replace(/[^/]*\/node_modules\/$/, "").replace(/^node_modules\/$/, "");
      if (base && !base.endsWith("node_modules/")) base = "";
    }
  };
  /** @type {(key: string) => void} */
  const visit = (key) => {
    if (out.has(key)) return;
    const p = lock[key];
    out.set(key, { name: key.replace(/^.*node_modules\//, ""), version: p.version, license: p.license ?? "see package", kind: "npm" });
    for (const dep of Object.keys({ ...p.dependencies, ...p.optionalDependencies })) walk(dep, key + "/node_modules/");
  };
  for (const dep of Object.keys(pkg.dependencies ?? {})) walk(dep, "");
  return [...out.values()];
}

const all = [...crates(), ...packages()];
const seen = new Set();
const list = all
  .filter((p) => !seen.has(`${p.kind}:${p.name}@${p.version}`) && seen.add(`${p.kind}:${p.name}@${p.version}`))
  .sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version));
writeFileSync(join(root, "src/assets/third-party.json"), JSON.stringify(list) + "\n");
console.log(`${list.length} entries (${list.filter((p) => p.kind === "rust").length} Rust, ${list.filter((p) => p.kind === "npm").length} npm)`);
