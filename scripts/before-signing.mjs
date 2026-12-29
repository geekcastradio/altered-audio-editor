// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * Makes a built Windows program ready to be signed. The packager writes one word into the program
 * as it makes an installer (which kind of installer it is), and a change after signing breaks the
 * signature. Written here first, the packager finds nothing left to change.
 *
 *   node scripts/before-signing.mjs src-tauri/target/release/altered-audio-editor.exe
 */

import { readFileSync, writeFileSync } from "node:fs";

const MARK = "__TAURI_BUNDLE_TYPE_VAR_";
for (const file of process.argv.slice(2)) {
  const data = readFileSync(file);
  const at = data.indexOf(`${MARK}UNK`, 0, "latin1");
  if (at < 0) {
    // The program without the web view has no such word.
    console.log(`${file}: nothing to write.`);
    continue;
  }
  data.write("NSS", at + MARK.length, "latin1");
  writeFileSync(file, data);
  console.log(`${file}: ready to sign.`);
}
