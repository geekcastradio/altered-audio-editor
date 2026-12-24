// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Finds out what each control of the web interface's Settings pages saves, by changing one at a
// time, pressing OK and looking at the settings before and after. The native interface shows the
// same pages from `dialogs-*.json` and sets the same settings from `data/settings-map.json`, which
// is this list boiled down by hand: one saved place for each control. Controls count in the
// order they are on the page. Usage: node settings-map.cjs <url> <out-file>
// Needs Playwright and the web interface served (`npx vite --port 5199`).
const { chromium } = require("playwright");
const fs = require("fs");
const path = require("path");
const [url, out] = process.argv.slice(2);

const PAGES = ["General", "Appearance", "Time Display", "Audio Devices", "Channel Routing", "Playback and Recording", "Video", "Multitrack", "Effects", "Loudness", "Music Remover", "Network Library", "Autosave", "Session Media", "Cache and Files", "Backup and Restore", "Privacy", "MCP and Tools"];

(async () => {
  const b = await chromium.launch();
  const p = await b.newPage({ viewport: { width: 1600, height: 900 } });
  await p.addInitScript(() => {
    window.__AAE_MULTITRACK__ = true;
  });
  await p.addInitScript({ path: path.join(__dirname, "mock-core.js") });
  await p.goto(url, { waitUntil: "networkidle" });
  await p.waitForTimeout(1500);
  await p.keyboard.press("Escape");
  const open = async (page) => {
    await p.keyboard.press("Escape");
    await p.waitForTimeout(60);
    await p.keyboard.press("Control+Comma");
    await p.waitForTimeout(250);
    const row = p.locator(".dlg-backdrop button, [aria-modal=true] button").filter({ hasText: new RegExp(`^${page}$`) }).first();
    await row.click({ timeout: 3000 });
    await p.waitForTimeout(120);
  };
  const controls = () =>
    p.evaluate(() => {
      const root = document.querySelector(".dlg-backdrop") ?? document.querySelector('[aria-modal="true"]');
      return [...root.querySelectorAll("input, select, textarea")]
        .filter((e) => {
          const r = e.getBoundingClientRect();
          return r.width > 0 && r.height > 0;
        })
        .map((e, i) => ((e.dataset.n = String(i)), { i, tag: e.tagName, type: e.type, off: e.disabled, value: e.value, checked: e.checked, options: e.tagName === "SELECT" ? [...e.options].map((o) => o.value) : null, min: e.min, max: e.max }));
    });
  // Everything saved: the app's settings under their own names, the other preferences as they are.
  const now = () =>
    p.evaluate(async () => {
      const app = (await import("/src/stores/settings.ts")).settings.current;
      const all = { ...(await import("/src/stores/prefs.ts")).prefs.values };
      delete all["app.settings"];
      return JSON.parse(JSON.stringify({ app, other: all }));
    });
  const reset = () =>
    p.evaluate(async () => {
      const m = await import("/src/stores/settings.ts");
      m.settings.set(JSON.parse(JSON.stringify(m.DEFAULT_SETTINGS)));
    });
  const flat = (o, at = "", into = {}) => {
    for (const [k, v] of Object.entries(o ?? {})) {
      const key = at ? `${at}/${k}` : k;
      if (v && typeof v === "object" && !Array.isArray(v)) flat(v, key, into);
      else into[key] = JSON.stringify(v);
    }
    return into;
  };
  const diff = (a, c) => {
    const [x, y] = [flat(a), flat(c)];
    const all = {};
    for (const k of new Set([...Object.keys(x), ...Object.keys(y)])) if (x[k] !== y[k]) all[k] = y[k] === undefined ? null : JSON.parse(y[k]);
    return all;
  };
  const map = {};
  await reset();
  const base = await now();
  for (const page of PAGES) {
    try {
      await open(page);
    } catch (e) {
      console.error(page, String(e).slice(0, 100));
      continue;
    }
    const list = await controls();
    map[page] = [];
    for (const c of list) {
      const tries = c.options ? c.options : c.type === "checkbox" ? ["toggle"] : c.type === "radio" ? ["on"] : c.type === "range" ? [c.min, c.max] : c.type === "search" ? [] : c.type === "number" ? ["7", "12"] : c.type === "color" ? ["#123456"] : ["abc"];
      const got = [];
      if (!c.off)
        for (const v of tries) {
          await reset();
          await open(page);
          await controls();
          const before = await now();
          const el = p.locator(`[data-n="${c.i}"]`);
          try {
            if (v === "toggle" || v === "on") await el.click({ timeout: 1000, force: true });
            else if (c.options) await el.selectOption(v, { timeout: 1000 });
            else
              await el.evaluate((e, v) => {
                e.value = v;
                e.dispatchEvent(new Event("input", { bubbles: true }));
                e.dispatchEvent(new Event("change", { bubbles: true }));
              }, v);
          } catch (e) {
            got.push({ value: v, error: String(e).slice(0, 80) });
            continue;
          }
          await p.locator(".dlg-backdrop button, [aria-modal=true] button").filter({ hasText: /^OK$/ }).last().click({ timeout: 1500 }).catch(() => {});
          await p.waitForTimeout(40);
          const after = await now();
          got.push({ value: v, changed: Object.keys(diff(before, after)), after: flat(after) });
        }
      // Only what this control ever changed is kept, with what each choice left it as.
      const keys = [...new Set(got.flatMap((g) => g.changed ?? []))];
      for (const g of got) {
        g.set = Object.fromEntries(keys.map((k) => [k, g.after?.[k] === undefined ? null : JSON.parse(g.after[k])]));
        delete g.after;
        delete g.changed;
      }
      map[page].push({ n: c.i, type: c.options ? "select" : c.type, min: c.min || undefined, max: c.max || undefined, start: c.type === "checkbox" || c.type === "radio" ? c.checked : c.value, got });
    }
    console.error(page, list.length);
  }
  fs.writeFileSync(out, JSON.stringify({ defaults: base, pages: map }, null, 1));
  await b.close();
})().catch((e) => {
  console.error(String(e).slice(0, 800));
  process.exit(1);
});
