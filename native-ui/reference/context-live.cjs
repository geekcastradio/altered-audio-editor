// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Opens the right-click menus of the web interface with every submenu, and writes what is in them.
// `tests/context_live.rs` presses the same places in the native window and compares.
// Usage: node context-live.cjs <url> <out-file> [case ...]
const { chromium } = require("playwright");
const fs = require("fs");
const path = require("path");
const [url, out, ...only] = process.argv.slice(2);

// The state it starts from, presses before, and where the right press goes.
const CASES = {
  clip: { at: [620, 225] },
  clips: { first: [[620, 225], [860, 325, "Control"]], at: [620, 225] },
  "clip in time": { time: [600, 760, 225], first: [[620, 225]], at: [620, 225] },
  header: { at: [300, 225] },
  "last header": { at: [300, 417] },
  lane: { at: [500, 325] },
  "lane in time": { time: [600, 760, 225], at: [650, 325] },
  "under the tracks": { at: [700, 600] },
  ruler: { at: [900, 140] },
  "ruler in time": { time: [600, 760, 225], at: [650, 140] },
  master: { at: [330, 455] },
  "master lane": { at: [800, 455] },
  snap: { at: [447, 144] },
  "session row": { at: [60, 140] },
  "files blank": { at: [100, 300] },
  levels: { at: [800, 800] },
  clock: { at: [320, 736] },
  "nothing open": { empty: true, at: [600, 300] },
  wave: { wave: true, at: [700, 400] },
  "wave in time": { wave: true, drag: [600, 760, 300], at: [680, 400] },
  "wave ruler": { wave: true, at: [700, 125] },
  "file row": { wave: true, at: [60, 140] },
};

const read = (depth) => {
  const menus = [...document.querySelectorAll(".context")];
  const m = menus[depth];
  if (!m) return null;
  return [...m.children].map((el) => {
    if (el.matches(".search")) return ["search"];
    if (el.matches(".sep")) return ["sep"];
    const row = el.matches("button") ? el : el.querySelector(":scope > button");
    const t = (c) => row.querySelector(`:scope > ${c}`)?.textContent?.trim() ?? "";
    return [row.getAttribute("aria-haspopup") ? "sub" : "item", t(".label"), t(".key"), t(".check"), row.disabled];
  });
};

async function walk(page, depth, into, name) {
  const rows = await page.evaluate(read, depth);
  if (!rows) return;
  into[name] = rows;
  for (const [i, r] of rows.entries()) {
    if (r[0] !== "sub" || r[4]) continue;
    await page.locator(".context").nth(depth).locator(":scope > *").nth(i).locator(":scope > button").hover();
    await page.waitForTimeout(90);
    await walk(page, depth + 1, into, name ? `${name} > ${r[1]}` : r[1]);
  }
}

(async () => {
  const browser = await chromium.launch();
  const all = {};
  for (const [name, c] of Object.entries(CASES)) {
    if (only.length && !only.includes(name)) continue;
    const page = await browser.newPage({ viewport: { width: 1600, height: 900 } });
    if (!c.wave && !c.empty) await page.addInitScript(() => { window.__AAE_MULTITRACK__ = true; });
    if (c.markers) await page.addInitScript(() => { window.__AAE_MARKERS__ = true; });
    await page.addInitScript({ path: path.join(__dirname, "mock-core.js") });
    await page.goto(url, { waitUntil: "networkidle" });
    await page.waitForTimeout(1000);
    if (c.wave) {
      await page.getByText("Waveform", { exact: true }).first().click();
      await page.waitForTimeout(500);
      await page.getByRole("button", { name: "OK" }).click();
      await page.waitForTimeout(1800);
    }
    await page.keyboard.press("Escape");
    await page.waitForTimeout(250);
    if (c.tab) await page.getByText(c.tab, { exact: true }).first().click();
    const pull = async ([a, b, y]) => {
      await page.mouse.move(a, y);
      await page.mouse.down();
      await page.mouse.move(b, y, { steps: 5 });
      await page.mouse.up();
      await page.waitForTimeout(200);
    };
    if (c.time) {
      await page.keyboard.press("t");
      await pull(c.time);
      await page.keyboard.press("v");
    }
    if (c.drag) await pull(c.drag);
    for (const [x, y, key] of c.first ?? []) {
      if (key) await page.keyboard.down(key);
      await page.mouse.click(x, y);
      if (key) await page.keyboard.up(key);
      await page.waitForTimeout(150);
    }
    await page.mouse.click(c.at[0], c.at[1], { button: "right" });
    await page.waitForTimeout(350);
    if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/ctx-${name}.png` });
    const got = {};
    await walk(page, 0, got, "");
    all[name] = got;
    console.log(name, Object.keys(got).length, (got[""] ?? []).length);
    await page.close();
  }
  fs.writeFileSync(out, JSON.stringify(all));
  await browser.close();
})();
