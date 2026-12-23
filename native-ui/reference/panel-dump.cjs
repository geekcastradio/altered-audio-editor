// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Brings each tab of the left bottom panel group (Batch Convert, QuickPass) to the front in the
// web interface and writes what its body looks like as drawing steps (the same steps
// `dialog-dump.cjs` writes for dialogs) to `panels-<scene>.json`. The native interface replays them.
// Usage: node panel-dump.cjs <url> <out-folder>   (needs the web interface served on that url)
const { chromium } = require("playwright");
const fs = require("fs");
const path = require("path");

const [url, out] = process.argv.slice(2);
fs.mkdirSync(out, { recursive: true });

// Reuse the dialog dump's page-side walker; only the root differs.
const src = fs.readFileSync(path.join(__dirname, "dialog-dump.cjs"), "utf8");
const start = src.indexOf("function snapshot()");
const end = src.indexOf("async function openScene");
const walker = src
  .slice(start, end)
  .replace(/const root = [^\n]*\n\s*if \(!root\) return null;/, "const root = document.querySelector(window.__PANEL__);\n  if (!root) return null;");

const PANELS = { "Batch Convert": 'section[aria-label="Batch Convert"]', QuickPass: 'section[aria-label="QuickPass"]' };

(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1600, height: 900 }, deviceScaleFactor: 1 });
  await page.addInitScript(() => { window.__AAE_MULTITRACK__ = true; });
  await page.addInitScript({ path: path.join(__dirname, "mock-core.js") });
  page.on("pageerror", () => {});
  await page.goto(url, { waitUntil: "networkidle", timeout: 60000 });
  await page.waitForTimeout(2000);
  await page.keyboard.press("Escape");
  const found = {};
  for (const [name, sel] of Object.entries(PANELS)) {
    try {
      await page.locator(".dv-tab", { hasText: name }).first().click({ timeout: 4000 });
      await page.waitForTimeout(800);
      const snap = await page.evaluate(`window.__PANEL__ = ${JSON.stringify(sel)}; (${walker})()`);
      if (snap && snap.ops.length) {
        found[name] = snap;
        await page.screenshot({ path: path.join(out, `panel-${name.replace(/ /g, "-")}.png`) });
      }
    } catch (e) {
      console.log("failed", name, String(e).slice(0, 200));
    }
  }
  fs.writeFileSync(path.join(out, "panels-multitrack.json"), JSON.stringify(found));
  console.log(Object.keys(found).join(", "));
  await browser.close();
})();
