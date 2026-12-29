// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Lists the words of the Rust interface for a translator, or brings a language file up to date.
//   node scripts/language-list.mjs            writes languages/template.json
//   node scripts/language-list.mjs es         adds what is new to languages/es.json, as empty
// Empty means not translated yet: the program shows it in English.
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const found = new Set();
/** Words somebody reads: starts like a sentence or a label, and is not a name in the code. */
const reads = (/** @type {string} */ s) => /[A-Za-z]{2}/.test(s) && !/^[a-z0-9_.:/#-]+$/.test(s) && !/[<>=;]|::|\\/.test(s) && s.trim() === s;
const add = (/** @type {string} */ s) => {
  const t = s.replace(/^[▾▸] ?/, "").replace(/\{[^{}]*\}/g, "{}").replace(/(\.\.\.|…|:)$/, "");
  if (reads(t) && !/^(\{\}\W*)+$/.test(t)) found.add(t);
};

const labels = (/** @type {any} */ o) => {
  if (Array.isArray(o)) o.forEach(labels);
  else if (o && typeof o === "object") {
    for (const k of ["label", "title"]) if (typeof o[k] === "string") add(o[k]);
    Object.values(o).forEach(labels);
  }
};
labels(JSON.parse(readFileSync(join(root, "shared-fixtures/menus.json"), "utf8")));
// The lines of a paragraph are one phrase, put together as native-ui/src/dialog_lang.rs does it.
for (const f of ["dialogs-multitrack.json", "dialogs-waveform.json"]) {
  const all = JSON.parse(readFileSync(join(root, "native-ui/data", f), "utf8"));
  // The log's own lines and the guide's text are not part of the interface.
  for (const [name, d] of Object.entries(all).filter(([k]) => !/Show Log|User Guide/.test(k))) {
    /** @type {any} */
    let last = null;
    let words = "";
    const done = () => words && add(words);
    for (const o of [...d.ops, {}]) {
      const text = o.k === "text" && !o.input;
      const down = text && last ? o.y - last.y : 0;
      if (text && last && Math.abs(o.x - last.x) < 0.6 && o.s === last.s && o.wt === last.wt && `${o.c}` === `${last.c}` && down > 0 && down <= last.s * 1.6) {
        words += ` ${o.text}`;
      } else {
        done();
        words = text ? o.text : "";
      }
      last = text ? o : null;
      if (o.k === "text" && o.empty) add(o.text);
      for (const t of o.options ?? []) add(t);
    }
    void name;
  }
}
const src = join(root, "native-ui/src");
for (const f of readdirSync(src, { recursive: true }).filter((f) => String(f).endsWith(".rs"))) {
  const code = readFileSync(join(src, String(f)), "utf8").split("#[cfg(test)]")[0].replace(/^\s*\/\/.*$/gm, "");
  for (const m of code.matchAll(/"((?:[^"\\]|\\[^])*)"/g)) {
    // Labels and sentences start with a capital; the rest is mostly keys.
    const said = m[1]
      .replace(/\\\r?\n\s*/g, "")
      .replace(/\\u\{([0-9a-fA-F]+)\}/g, (_, h) => String.fromCodePoint(parseInt(h, 16)))
      .replace(/\\(["'\\])/g, "$1");
    if (/^[A-Z▾▸]/.test(said) || /^\{[^{}]*\} [a-z]/.test(said)) add(said);
  }
}

const code = process.argv[2];
if (code && !/^[A-Za-z0-9-]+$/.test(code)) throw new Error("Give the language's code, such as es or pt-BR.");
const dir = join(root, "languages");
mkdirSync(dir, { recursive: true });
const file = join(dir, `${code ?? "template"}.json`);
const was = code && existsSync(file) ? JSON.parse(readFileSync(file, "utf8")) : {};
const list = Object.fromEntries([...found].sort().map((s) => [s, was[s] ?? ""]));
writeFileSync(file, JSON.stringify(list, null, 2) + "\n");
const done = Object.values(list).filter(Boolean).length;
console.log(`${file}: ${found.size} phrases, ${done} translated, ${Object.keys(was).filter((k) => !(k in list)).length} no longer used`);
