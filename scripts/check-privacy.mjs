// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * Privacy guard. Fails the build if code that could reach the network,
 * track people or ask for accounts creeps in. See PRIVACY.md.
 *
 * Checks the interface sources, the core sources, the Rust dependency
 * list and the Tauri config. A real need can be discussed in a pull
 * request; it is never added quietly.
 */

import { readFileSync, readdirSync, statSync } from "node:fs";
import { join, relative } from "node:path";

const root = new URL("..", import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1");
/** @type {string[]} */
const problems = [];

/**
 * @param {string} dir
 * @param {string[]} exts
 * @param {string[]} [out]
 * @returns {string[]}
 */
function walk(dir, exts, out = []) {
  for (const name of readdirSync(dir)) {
    if (name === "node_modules" || name === "target" || name.startsWith(".")) continue;
    const p = join(dir, name);
    if (statSync(p).isDirectory()) walk(p, exts, out);
    else if (exts.some((e) => name.endsWith(e)) && !/\.test\.ts$/.test(name)) out.push(p);
  }
  return out;
}

// Interface: no network APIs and no tracking or analytics libraries.
/** @type {[RegExp, string][]} */
const webBanned = [
  [/\bfetch\s*\(/, "fetch()"],
  [/\bXMLHttpRequest\b/, "XMLHttpRequest"],
  [/\bnew\s+WebSocket\b/, "WebSocket"],
  [/\bsendBeacon\s*\(/, "navigator.sendBeacon"],
  [/\bnew\s+EventSource\b/, "EventSource"],
  [/from\s+["'][^"']*(sentry|posthog|mixpanel|amplitude|segment|analytics|telemetry)[^"']*["']/i, "a tracking or analytics library"],
  [/\bgtag\s*\(/, "Google Analytics"],
];
// One file may call fetch(): the Video panel's fast picture route. It fetches from the app's own
// `altvideo` address (answered inside the program, nothing leaves the computer). The file must
// build its address only through convertFileSrc(..., "altvideo") and hold no other address.
const FAST_ROUTE_FILE = "src/app/video-fast.ts";
for (const f of walk(join(root, "src"), [".ts", ".svelte"])) {
  const text = readFileSync(f, "utf8");
  const rel = relative(root, f).split("\\").join("/");
  for (const [re, what] of webBanned) {
    if (what === "fetch()" && rel === FAST_ROUTE_FILE) {
      if (!/convertFileSrc\(\s*"frame"\s*,\s*"altvideo"\s*\)/.test(text) || /https?:\/\/|wss?:\/\//.test(text.replace(/^\s*(\/\/|\*|\/\*).*$/gm, ""))) {
        problems.push(`${rel}: fetch() is allowed here only for the app's own altvideo address`);
      }
      continue;
    }
    if (re.test(text)) problems.push(`${rel}: uses ${what}`);
  }
}

// Core: no HTTP client crates, no telemetry crates.
const crateBanned = /^\s*(reqwest|ureq|hyper|isahc|surf|attohttpc|curl|tauri-plugin-http|sentry[\w-]*|opentelemetry[\w-]*)\s*=/m;
const cargo = readFileSync(join(root, "src-tauri", "Cargo.toml"), "utf8");
const m = cargo.match(crateBanned);
if (m) problems.push(`src-tauri/Cargo.toml: depends on ${m[1]}`);
for (const f of walk(join(root, "src-tauri", "src"), [".rs"])) {
  const text = readFileSync(f, "utf8");
  if (/std::net::|TcpStream|UdpSocket/.test(text)) problems.push(`${relative(root, f)}: opens network sockets`);
}

// The native interface ships beside the program, so it is held to the same rule.
const nativeCargo = readFileSync(join(root, "native-ui", "Cargo.toml"), "utf8").match(crateBanned);
if (nativeCargo) problems.push(`native-ui/Cargo.toml: depends on ${nativeCargo[1]}`);
for (const f of walk(join(root, "native-ui", "src"), [".rs"])) {
  const text = readFileSync(f, "utf8");
  if (/std::net::|TcpStream|UdpSocket/.test(text)) problems.push(`${relative(root, f)}: opens network sockets`);
}

// The program without the web view is held to it too.
const appCargo = readFileSync(join(root, "app", "Cargo.toml"), "utf8").match(crateBanned);
if (appCargo) problems.push(`app/Cargo.toml: depends on ${appCargo[1]}`);
const openCargo = readFileSync(join(root, "src-tauri", "os-open", "Cargo.toml"), "utf8").match(crateBanned);
if (openCargo) problems.push(`src-tauri/os-open/Cargo.toml: depends on ${openCargo[1]}`);

// The one part that may go online: our own updater. It is a crate of its own, it may ask for
// nothing but this project's releases, and what it installs must be signed with our key. The list
// of allowed addresses is checked by reading every address in its source.
const updaterDir = join(root, "src-tauri", "updater", "src");
const updaterText = walk(updaterDir, [".rs"]).map((f) => readFileSync(f, "utf8").split("#[cfg(test)]")[0]).join("\n");
for (const address of updaterText.match(/https?:\/\/[^"\s)]+/g) ?? []) {
  if (!/^https:\/\/github\.com\/geekcastradio\/altered-audio-editor\/releases\//.test(address)) {
    problems.push(`src-tauri/updater: names another address, ${address}`);
  }
}
if ((updaterText.match(/\.get\(url\)/g) ?? []).length !== 1 || /\.(post|put|patch|delete|send)\s*\(/.test(updaterText)) {
  problems.push("src-tauri/updater: it may fetch in one place only, and send nothing");
}
if (!/starts_with\(downloads\)/.test(updaterText) || !/signed\(&data, &found\.signature, &from\.key/.test(updaterText)) {
  problems.push("src-tauri/updater: the address check and the signature check must stay");
}

// The updater plugin is allowed for one purpose: reading the project's own
// signed latest.json from GitHub releases when the user asks (or has
// turned on the weekly check). It must stay pointed at that one place and
// must keep a public key so only our signed installers are accepted.
const confText = readFileSync(join(root, "src-tauri", "tauri.conf.json"), "utf8");
const updater = JSON.parse(confText)?.plugins?.updater;
const OWN_RELEASES = /^https:\/\/github\.com\/geekcastradio\/altered-audio-editor\/releases\//;
if (updater) {
  const ends = Array.isArray(updater.endpoints) ? updater.endpoints : [];
  if (ends.length === 0 || !ends.every((/** @type {string} */ e) => OWN_RELEASES.test(e))) {
    problems.push("src-tauri/tauri.conf.json: updater endpoints must be this project's GitHub releases only");
  }
  if (typeof updater.pubkey !== "string" || updater.pubkey.length < 40 || /PASTE_PUBLIC_KEY_HERE/.test(updater.pubkey)) {
    problems.push("src-tauri/tauri.conf.json: the updater needs the real public key (npm run tauri signer generate)");
  }
  if (!updaterText.includes(updater.pubkey)) {
    problems.push("src-tauri/updater: its key is not the one in tauri.conf.json");
  }
}

// Tauri config: the page may only load the app's own files.
const conf = JSON.parse(confText);
const csp = conf?.app?.security?.csp ?? "";
// `http://asset.localhost` is how Windows and Linux hand a local file to the web view (the Video
// panel's player). It never leaves the computer, so it is the one address allowed; anything else
// with http or https is still refused.
const cspRemote = csp.replace(/ http:\/\/asset\.localhost(?=[;\s"]|$)/g, "");
// connect-src may name only the program's own addresses: the command route and the picture route.
const OWN_CONNECT = new Set(["'self'", "ipc:", "http://ipc.localhost", "altvideo:", "http://altvideo.localhost"]);
const connect = (csp.match(/connect-src([^;]*)/)?.[1] ?? "").split(/\s+/).filter(Boolean);
const connectOk = connect.every((/** @type {string} */ t) => OWN_CONNECT.has(t));
const cspNoConnect = cspRemote.replace(/connect-src[^;]*;?/, "");
if (!/default-src 'self'/.test(csp) || !connectOk || /https?:/.test(cspNoConnect)) {
  problems.push("src-tauri/tauri.conf.json: the content security policy must stay default-src 'self' with no remote hosts");
}

if (problems.length) {
  console.error("Privacy check failed. See PRIVACY.md.\n" + problems.map((p) => `  - ${p}`).join("\n"));
  process.exit(1);
}
console.log("Privacy check OK: no network, tracking or account code.");
