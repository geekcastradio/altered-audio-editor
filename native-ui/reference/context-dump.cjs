// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Right-clicks things in the web interface's Multitrack editor with the demo session (a clip, a
// track header, empty lane space, the ruler) and writes what the right-click menu holds, with its
// geometry, to `context-dump.json`, and a picture of each to `context-<target>.png`. The native
// interface draws its right-click menus from the dump. Usage: node context-dump.cjs <url> <out>
// Needs Playwright and the web interface served (`npx vite --port 5199`).
const { chromium } = require("playwright");
const fs = require("fs");
const path = require("path");

const [url, out] = process.argv.slice(2);
fs.mkdirSync(out, { recursive: true });

// Runs in the page: the rows of a context list with their boxes relative to it.
function readContext(depth) {
  const lists = [...document.querySelectorAll(".context")];
  const el = lists[depth];
  if (!el) return null;
  const box = el.getBoundingClientRect();
  const rel = (r) => ({ x: r.left - box.left, y: r.top - box.top, w: r.width, h: r.height });
  const rows = [];
  for (const c of el.children) {
    if (c.matches(".sub, .context")) continue;
    if (c.matches(".sep")) { rows.push({ kind: "sep", ...rel(c.getBoundingClientRect()) }); continue; }
    if (c.matches(".search")) { rows.push({ kind: "search", ...rel(c.getBoundingClientRect()) }); continue; }
    const row = c.matches(".row") ? c.querySelector("button") ?? c : c;
    const btn = c.matches("button") ? c : c.querySelector("button");
    const target = btn ?? row;
    const text = (s) => target.querySelector(s)?.textContent?.trim() ?? "";
    rows.push({
      kind: target.getAttribute("aria-haspopup") || target.querySelector(".arrow") ? "submenu" : "item",
      label: text(".label"),
      shortcut: text(".key"),
      check: text(".check"),
      disabled: target.disabled || target.getAttribute("aria-disabled") === "true" || target.classList.contains("disabled"),
      ...rel(c.getBoundingClientRect()),
    });
  }
  return { x: box.left, y: box.top, w: box.width, h: box.height, rows };
}

(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1600, height: 900 }, deviceScaleFactor: 1 });
  await page.addInitScript(() => { window.__AAE_MULTITRACK__ = true; });
  await page.addInitScript({ path: path.join(__dirname, "mock-core.js") });
  await page.goto(url, { waitUntil: "networkidle", timeout: 60000 });
  await page.waitForTimeout(1500);
  await page.keyboard.press("Escape");
  await page.waitForTimeout(400);
  const targets = {
    clip: [640, 200],
    "track-header": [330, 270],
    lane: [560, 280],
    ruler: [700, 140],
    "master-lane": [700, 470],
    files: [135, 138],
    "voice-slot": [100, 600],
  };
  const dump = {};
  for (const [name, [x, y]] of Object.entries(targets)) {
    await page.mouse.move(800, 600);
    await page.keyboard.press("Escape");
    await page.waitForTimeout(150);
    await page.mouse.click(x, y, { button: "right" });
    await page.waitForTimeout(350);
    const main = await page.evaluate(readContext, 0);
    if (!main) { console.log(name, "no menu"); continue; }
    const entry = { at: [x, y], ...main, subs: {} };
    await page.screenshot({ path: path.join(out, `context-${name}.png`) });
    const subRows = main.rows.map((r, i) => [r, i]).filter(([r]) => r.kind === "submenu");
    for (const [r, i] of subRows) {
      await page.mouse.move(main.x + r.x + 30, main.y + r.y + r.h / 2);
      await page.waitForTimeout(250);
      const sub = await page.evaluate(readContext, 1);
      if (sub) {
        entry.subs[i] = sub;
        await page.screenshot({ path: path.join(out, `context-${name}-sub${i}.png`) });
      }
    }
    dump[name] = entry;
    console.log(name, main.rows.length, "rows,", Object.keys(entry.subs).length, "submenus");
  }
  fs.writeFileSync(path.join(out, "context-dump.json"), JSON.stringify(dump));
  await browser.close();
})();
