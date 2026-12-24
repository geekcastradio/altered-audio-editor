// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Opens every menu and submenu of the web interface in three states (no session, the Waveform
// editor with a file, the Multitrack editor with the demo session) and writes what is in them
// (labels, shortcuts, checks, disabled, geometry) to `menu-dump-<scene>.json` and a picture of each
// open menu to `menu-<scene>-<menu>.png`. The native menus are drawn from the dumps and compared
// with the pictures. Usage: node menu-dump.cjs <url> <out-folder>
// Needs Playwright and the web interface served (`npx vite --port 5199`).
const { chromium } = require("playwright");
const fs = require("fs");
const path = require("path");

const [url, out] = process.argv.slice(2);
fs.mkdirSync(out, { recursive: true });

async function openScene(browser, scene) {
  const page = await browser.newPage({ viewport: { width: 1600, height: 900 }, deviceScaleFactor: 1 });
  if (scene !== "empty") {
    if (scene === "multitrack") await page.addInitScript(() => { window.__AAE_MULTITRACK__ = true; });
    await page.addInitScript({ path: path.join(__dirname, "mock-core.js") });
  }
  await page.goto(url, { waitUntil: "networkidle", timeout: 60000 });
  await page.waitForTimeout(1500);
  if (scene === "waveform") {
    await page.getByText("Waveform", { exact: true }).first().click();
    await page.waitForTimeout(600);
    await page.getByRole("button", { name: "OK" }).click();
    await page.waitForTimeout(2500);
  }
  await page.keyboard.press("Escape");
  await page.waitForTimeout(400);
  return page;
}

// Runs in the page: what the rows of a dropdown hold, with their boxes relative to the dropdown.
function readDropdown(sel, parentSel) {
  const dd = parentSel ? document.querySelector(parentSel).querySelector(sel) : document.querySelector(sel);
  if (!dd) return null;
  const box = dd.getBoundingClientRect();
  const rel = (r) => ({ x: r.left - box.left, y: r.top - box.top, w: r.width, h: r.height });
  const rows = [];
  for (const el of dd.children) {
    if (el.matches(".dropdown")) continue;
    if (el.matches(".search")) {
      rows.push({ kind: "search", ...rel(el.getBoundingClientRect()), placeholder: el.querySelector("input")?.placeholder ?? "" });
      continue;
    }
    const row = el.matches(".row") ? el : el.querySelector(":scope > .row");
    if (row) {
      const text = (c) => row.querySelector(c)?.textContent?.trim() ?? "";
      rows.push({
        kind: row.getAttribute("aria-haspopup") ? "submenu" : "item",
        label: text(".label"),
        shortcut: text(".shortcut"),
        check: text(".check"),
        disabled: row.classList.contains("disabled"),
        ...rel(row.getBoundingClientRect()),
      });
    } else {
      rows.push({ kind: "sep", ...rel(el.getBoundingClientRect()) });
    }
  }
  return { x: box.left, y: box.top, w: box.width, h: box.height, rows };
}

(async () => {
  const browser = await chromium.launch();
  for (const scene of ["empty", "waveform", "multitrack"]) {
    const page = await openScene(browser, scene);
    const tops = await page.locator("nav.menubar button.top").all();
    const dump = [];
    for (let m = 0; m < tops.length; m++) {
      const label = (await tops[m].textContent()).trim();
      const tb = await tops[m].boundingBox();
      let dd = null;
      for (let attempt = 0; attempt < 4 && !dd; attempt++) {
        await page.mouse.move(800, 500);
        await page.keyboard.press("Escape");
        await page.waitForTimeout(150);
        await tops[m].click();
        await page.waitForTimeout(350);
        dd = await page.evaluate(readDropdown, ".dropdown");
      }
      const entry = { label, bar: tb, ...dd, subs: {} };
      await page.screenshot({ path: path.join(out, `menu-${scene}-${m}.png`) });
      const subRows = (dd?.rows ?? []).map((r, i) => [r, i]).filter(([r]) => r.kind === "submenu");
      for (const [r, i] of subRows) {
        const row = page.locator("nav.menubar .dropdown:not(.sub) .row[aria-haspopup]").filter({ hasText: r.label }).first();
        await row.hover();
        await page.waitForTimeout(200);
        const sub = await page.evaluate(readDropdown, ".dropdown.sub");
        if (sub) {
          entry.subs[i] = sub;
          await page.screenshot({ path: path.join(out, `menu-${scene}-${m}-sub${i}.png`) });
          // A submenu's own submenus, under "row/row".
          for (const [k, d] of sub.rows.entries()) {
            if (d.kind !== "submenu") continue;
            await page.locator("nav.menubar .dropdown.sub:not(.deep) > .row[aria-haspopup]").filter({ hasText: d.label }).first().hover();
            await page.waitForTimeout(200);
            const deep = await page.evaluate(readDropdown, ".dropdown.deep");
            if (deep) entry.subs[`${i}/${k}`] = deep;
          }
        }
      }
      dump.push(entry);
      await page.keyboard.press("Escape");
      await page.waitForTimeout(150);
    }
    fs.writeFileSync(path.join(out, `menu-dump-${scene}.json`), JSON.stringify(dump));
    console.log(scene, dump.map((d) => `${d.label}:${d.rows?.length}`).join(" "));
    await page.close();
  }
  await browser.close();
})();
