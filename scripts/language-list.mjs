// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Lists the words of the Rust interface for a translator, or brings a language file up to date.
//   node scripts/language-list.mjs            writes languages/template.json
//   node scripts/language-list.mjs es         adds what is new to languages/es.json, as empty
// Empty means not translated yet: the program shows it in English.
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const found = new Set();
/** Words somebody reads: starts like a sentence or a label, and is not a name in the code. */
const reads = (/** @type {string} */ s) => /[A-Za-z]{2}/.test(s) && !/^[a-z0-9_.:/#-]+$/.test(s) && s.trim() === s;
/** Whether text from the code is code itself. A sentence may have these marks in it. */
const isCode = (/** @type {string} */ s) => /::|\n|^[A-Z]+_[A-Z_]+$|^[A-Z][a-z]+_[A-Z]/.test(s) || (/[<>=;\\]/.test(s) && !/[a-z]{2,}[,.]? [a-z]{2,} .*[a-z]{2}/.test(s)) || /[<=;]\S|\S>/.test(s);
const add = (/** @type {string} */ s) => {
  const t = s.replace(/^[▾▸] ?/, "").replace(/\{[^{}]*\}/g, "{}").replace(/(\.\.\.|…|:)$/, "");
  // A place in the menus is put together from its parts.
  if (/^[A-Z][^.!?]*( > [A-Z][^.!?>]*)+$/.test(t) && !/[a-z] [a-z]+ [A-Z][^>]* > /.test(t)) return;
  if (reads(t) && !/^(\{\}\W*)+$/.test(t)) found.add(t);
};

const SAYS = ["label", "title", "name", "group", "category", "blurb", "description", "about"];
const labels = (/** @type {any} */ o) => {
  if (Array.isArray(o)) o.forEach(labels);
  else if (o && typeof o === "object") {
    for (const k of SAYS) if (typeof o[k] === "string") add(o[k]);
    Object.values(o).forEach(labels);
  }
};
labels(JSON.parse(readFileSync(join(root, "shared-fixtures/menus.json"), "utf8")));
// Presets, sound types, QuickPass modes and workspaces.
for (const f of ["voice-presets", "effect-presets", "quickpass", "sound-types", "docking", "docking-more"]) {
  labels(JSON.parse(readFileSync(join(root, "src-tauri/data", `${f}.json`), "utf8")));
}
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
const files = readdirSync(src, { recursive: true }).map((f) => join(src, String(f)));
// The parts of the program itself that the interface takes in, and what lies in their folders.
for (const f of files.filter((f) => f.endsWith(".rs"))) {
  for (const m of readFileSync(f, "utf8").matchAll(/#\[path = "[./]*src-tauri\/src\/([^"]+)"/g)) {
    const at = join(root, "src-tauri/src", m[1]);
    files.push(at);
    if (at.endsWith("mod.rs")) files.push(...readdirSync(dirname(at)).map((n) => join(dirname(at), n)));
  }
}
for (const f of new Set(files.filter((f) => f.endsWith(".rs")))) {
  const code = readFileSync(f, "utf8").split(/#\[cfg\(test\)\]\r?\nmod /)[0]
    .replace(/^\s*\/\/.*$/gm, "")
    // A quotation mark as a character would turn what is inside and outside the quotes around.
    .replace(/'\\?"'/g, "' '");
  for (const m of code.matchAll(/"((?:[^"\\]|\\[^])*)"/g)) {
    // Labels and sentences start with a capital; the rest is mostly keys.
    const said = m[1]
      .replace(/\\\r?\n\s*/g, "")
      .replace(/\\u\{([0-9a-fA-F]+)\}/g, (_, h) => String.fromCodePoint(parseInt(h, 16)))
      .replace(/\\(["'\\])/g, "$1");
    if (/^[A-Z▾▸]/.test(said) || /^\{[^{}]*\}\W* [A-Za-z]/.test(said)) if (!isCode(said)) add(said);
  }
}

// Said in the program, but not found by the rules above: short words in small letters, and names that
// are put together or have a mark before them.
for (const s of [
  "minutes", "seconds", "semitones", "copies", "standard", "opposite", "in phase", "top", "off", "on", "slot",
  "no impulse response loaded", "the open file (preview)", "(Choose a preset)", "(No saved presets yet)", "‹ Prev",
  "Save Audio", "Save Audio As", "Close Audio File", "Stretch Selection or File", "{} (add one effect)", "Processing (add one effect)", "{} Undos",
  "1 Undo", "Loop Playback", "repeat the time selection", "Skip Selection", "EQ", "Processing",
  "play around the time selection to hear a cut before you make it", "Clip: {} · Slot {}", "{} · Slot {}",
  "Analyzing... {}%", "Measuring the mix... {}%", "Working... {}%", "Listening... {}%", "{} files · …", "0 files · …",
  "clip \"{}\" plays audio that is not a file yet", "4th order (24 dB/oct)", "2nd order (12 dB/oct)", "6th order (36 dB/oct)", "8th order (48 dB/oct)",
  "60 Hz (Americas)", "50 Hz (most other places)", "7.1.4 (four height speakers)", "5.1.2 (two height speakers)",
  "7.1.2 (two height speakers)", "5.1.4 (four height speakers)", "Editor - Untitled Session *", "{} dB/oct", "+ Range", "+ Cue", "Untitled Session *", "your file manager",
]) found.add(s);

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
