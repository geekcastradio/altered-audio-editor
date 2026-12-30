// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Builds native-ui/assets/third-party.json, the list shown in Help > About >
// Open source notices: every Rust crate that ends up in the program, with its
// version and licence. Run it before a release:
//   node scripts/gen-notices.mjs
// It needs `cargo metadata`, which may fetch crate manifests, so it is not
// part of the offline checks. A test checks the saved file's shape.

import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");

/** @typedef {{ name: string, version: string, license: string, kind: "rust" }} Entry */

/**
 * Rust crates reached from the workspace through normal (not dev or build) dependencies.
 * @returns {Entry[]}
 */
function crates() {
  const raw = execFileSync("cargo", ["metadata", "--format-version", "1", "--locked"], {
    cwd: join(root, "app"),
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

const all = crates();
const seen = new Set();
const list = all
  .filter((p) => !seen.has(`${p.kind}:${p.name}@${p.version}`) && seen.add(`${p.kind}:${p.name}@${p.version}`))
  .sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version));
writeFileSync(join(root, "native-ui/assets/third-party.json"), JSON.stringify(list) + "\n");
console.log(`${list.length} entries`);
