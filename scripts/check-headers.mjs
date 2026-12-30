// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Fails if any source file is missing the GPLv3 copyright header.
// Run with: node scripts/check-headers.mjs

import { readdirSync, readFileSync, statSync } from "node:fs";
import { extname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
const SCAN = ["src-tauri/src", "src-tauri/tests", "native-ui/src", "native-ui/tests", "app", "scripts"];
const EXTENSIONS = new Set([".rs", ".js", ".mjs"]);
const SKIP_DIRS = new Set(["node_modules", "target", "gen", "fixtures", "dist"]);
const REQUIRED = [
  "SPDX-License-Identifier: GPL-3.0-or-later",
  "Copyright (c) The GeekCast Radio Network, LLC.",
];

/**
 * @param {string} dir
 * @returns {Generator<string>}
 */
function* walk(dir) {
  for (const name of readdirSync(dir)) {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) {
      if (!SKIP_DIRS.has(name)) yield* walk(path);
    } else if (EXTENSIONS.has(extname(name))) {
      yield path;
    }
  }
}

/** @type {string[]} */
const missing = [];
for (const top of SCAN) {
  for (const file of walk(join(ROOT, top))) {
    const head = readFileSync(file, "utf8").slice(0, 600);
    if (!REQUIRED.every((line) => head.includes(line))) {
      missing.push(relative(ROOT, file));
    }
  }
}

if (missing.length > 0) {
  console.error("Missing GPLv3 header in:\n  " + missing.join("\n  "));
  process.exit(1);
}
console.log("License headers OK.");
