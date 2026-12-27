// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Opens every dialog the web interface's menus can open ("Name..." items), in the Waveform editor
// with a file and in the Multitrack editor with the demo session, and writes what each one looks
// like as a list of drawing steps (boxes, borders, text, check boxes, buttons) to
// `dialogs-<scene>.json`, with a picture of each to `dialog-<scene>-<n>.png`. The native interface
// draws dialogs from these lists. Usage: node dialog-dump.cjs <url> <out-folder>
// Needs Playwright and the web interface served (`npx vite --port 5199`).
const { chromium } = require("playwright");
const fs = require("fs");
const path = require("path");

const [url, out] = process.argv.slice(2);
// With AAE_ONLY="Menu > Sub > Item" only that item is opened (even where the stored menu dump has it
// off), in the Multitrack editor with a few markers, and the result goes to `dialogs-only.json`, so
// the dialogs already dumped are not touched.
const ONLY = process.env.AAE_ONLY || "";
fs.mkdirSync(out, { recursive: true });

// Runs in the page. Walks the dialog's backdrop and returns drawing steps.
function snapshot() {
  const root = document.querySelector(".dlg-backdrop") ?? document.querySelector('[aria-modal="true"]')?.parentElement;
  if (!root) return null;
  const ops = [];
  const num = (v) => Math.round(parseFloat(v) * 100) / 100 || 0;
  const rgba = (c) => {
    const m = c.match(/rgba?\(([^)]+)\)/);
    if (!m) return null;
    const [r, g, b, a = 1] = m[1].split(/[ ,/]+/).filter(Boolean).map(Number);
    return a === 0 ? null : [r, g, b, Math.round(a * 255)];
  };
  const visible = (cs) => cs.display !== "none" && cs.visibility !== "hidden" && cs.opacity !== "0";
  function box(el, cs) {
    const r = el.getBoundingClientRect();
    return { x: num(r.left), y: num(r.top), w: num(r.width), h: num(r.height) };
  }
  function paintBox(el, cs) {
    const b = box(el, cs);
    if (b.w <= 0 || b.h <= 0) return;
    const bg = rgba(cs.backgroundColor);
    const radius = num(cs.borderTopLeftRadius);
    const bw = [cs.borderTopWidth, cs.borderRightWidth, cs.borderBottomWidth, cs.borderLeftWidth].map(num);
    const bc = [cs.borderTopColor, cs.borderRightColor, cs.borderBottomColor, cs.borderLeftColor].map(rgba);
    if (bg) ops.push({ k: "rect", ...b, c: bg, r: radius });
    if (bw.every((w) => w > 0) && bc[0] && bw[0] === bw[1] && bw[1] === bw[2] && bw[2] === bw[3] && bc.every((c) => c && c.join() === bc[0].join())) {
      ops.push({ k: "stroke", ...b, c: bc[0], r: radius, t: bw[0] });
    } else {
      if (bw[0] > 0 && bc[0]) ops.push({ k: "rect", x: b.x, y: b.y, w: b.w, h: bw[0], c: bc[0], r: 0 });
      if (bw[2] > 0 && bc[2]) ops.push({ k: "rect", x: b.x, y: b.y + b.h - bw[2], w: b.w, h: bw[2], c: bc[2], r: 0 });
      if (bw[3] > 0 && bc[3]) ops.push({ k: "rect", x: b.x, y: b.y, w: bw[3], h: b.h, c: bc[3], r: 0 });
      if (bw[1] > 0 && bc[1]) ops.push({ k: "rect", x: b.x + b.w - bw[1], y: b.y, w: bw[1], h: b.h, c: bc[1], r: 0 });
    }
  }
  function textOps(node, cs) {
    const txt = node.nodeValue;
    if (!txt || !txt.trim()) return;
    const color = rgba(cs.color) ?? [255, 255, 255, 255];
    const style = { s: num(cs.fontSize), wt: Number(cs.fontWeight) || 400, it: cs.fontStyle === "italic", mono: /mono|courier|consolas/i.test(cs.fontFamily), c: color, tt: cs.textTransform, ls: num(cs.letterSpacing) };
    // Lines: words grouped by the top of their box.
    const words = [...txt.matchAll(/\S+/g)];
    const lines = [];
    const rng = document.createRange();
    for (const w of words) {
      rng.setStart(node, w.index);
      rng.setEnd(node, w.index + w[0].length);
      const rects = rng.getClientRects();
      if (!rects.length) continue;
      const r = rects[0];
      const last = lines[lines.length - 1];
      if (last && Math.abs(last.y - r.top) < 3) {
        last.text += txt.slice(last.end, w.index) + w[0];
        last.end = w.index + w[0].length;
        last.w = r.right - last.x;
      } else lines.push({ text: w[0], end: w.index + w[0].length, x: r.left, y: r.top, w: r.width, h: r.height });
    }
    for (const l of lines) ops.push({ k: "text", text: style.tt === "uppercase" ? l.text.toUpperCase() : l.text, x: num(l.x), y: num(l.y), w: num(l.w), h: num(l.h), ...style });
  }
  function walk(el) {
    const cs = getComputedStyle(el);
    if (!visible(cs)) return;
    const tag = el.tagName.toLowerCase();
    paintBox(el, cs);
    if (tag === "input" || tag === "select" || tag === "textarea") {
      const b = box(el, cs);
      if (tag === "input" && (el.type === "checkbox" || el.type === "radio")) {
        ops.push({ k: el.type === "radio" ? "radio" : "check", ...b, on: el.checked });
      } else if (tag === "input" && el.type === "range") {
        ops.push({ k: "range", ...b, v: (el.value - el.min) / Math.max(1e-9, el.max - el.min) });
      } else {
        const shown = tag === "select" ? el.selectedOptions[0]?.textContent?.trim() ?? "" : el.value || el.placeholder || "";
        const color = rgba(cs.color) ?? [255, 255, 255, 255];
        const faint = !el.value && tag !== "select";
        ops.push({ k: "text", text: shown, x: b.x + num(cs.paddingLeft) + num(cs.borderLeftWidth), y: b.y, w: b.w, h: b.h, input: tag !== "select", boxw: b.w, boxx: b.x, empty: !el.value, s: num(cs.fontSize), wt: Number(cs.fontWeight) || 400, it: false, mono: /mono/i.test(cs.fontFamily), c: faint ? [color[0], color[1], color[2], 120] : color, center: true, ls: 0, tt: "none" });
        if (tag === "select") ops.push({ k: "arrow", ...b, options: [...el.options].map((o) => o.textContent.trim()), sel: el.selectedIndex });
      }
      return;
    }
    if (tag === "button") ops.push({ k: "button", ...box(el, cs), label: el.textContent.trim(), primary: el.classList.contains("primary"), off: el.disabled });
    if (tag === "canvas" || tag === "img" || tag === "svg") {
      ops.push({ k: "placeholder", ...box(el, cs) });
      return;
    }
    for (const n of el.childNodes) {
      if (n.nodeType === 3) textOps(n, cs);
      else if (n.nodeType === 1) walk(n);
    }
  }
  walk(root);
  const title = root.querySelector("[role=dialog] h1, [role=dialog] h2, [role=dialog] .dlg-title, [role=dialog] header")?.textContent?.trim() ?? "";
  return { title, w: innerWidth, h: innerHeight, ops };
}

async function openScene(browser, scene) {
  const page = await browser.newPage({ viewport: { width: 1600, height: 900 }, deviceScaleFactor: 1 });
  if (scene === "multitrack") await page.addInitScript(() => { window.__AAE_MULTITRACK__ = true; });
  if (ONLY) await page.addInitScript(() => { window.__AAE_MARKERS__ = true; });
  await page.addInitScript({ path: path.join(__dirname, "mock-core.js") });
  page.on("pageerror", () => {});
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

(async () => {
  const browser = await chromium.launch();
  for (const scene of ONLY ? ["multitrack"] : ["waveform", "multitrack"]) {
    const menus = JSON.parse(fs.readFileSync(path.join(__dirname, "..", "data", `menu-dump-${scene}.json`), "utf8"));
    const page = await openScene(browser, scene);
    const found = {};
    for (let m = 0; m < menus.length; m++) {
      const menu = menus[m];
      const items = [];
      // Items that open a dialog without "..." in their name, and the Settings pages.
      const EXTRA = new Set(["Help > About Altered Audio Editor", "Help > Keyboard Shortcuts", "Help > User Guide"]);
      const opens = (r, sub) => r.kind === "item" && (ONLY ? true : !r.disabled) && (r.label.endsWith("...") || EXTRA.has(`${menu.label} > ${r.label}`) || (menu.label === "Edit" && sub === "Settings"));
      menu.rows.forEach((r) => { if (opens(r, null)) items.push({ label: r.label, sub: null }); });
      for (const [k, sub] of Object.entries(menu.subs ?? {})) {
        if (k.includes("/")) continue;
        sub.rows.forEach((r) => { if (opens(r, menu.rows[Number(k)].label)) items.push({ label: r.label, sub: menu.rows[Number(k)].label }); });
      }
      for (const it of items) {
        const key = `${menu.label} > ${it.sub ? it.sub + " > " : ""}${it.label}`;
        if (ONLY && key !== ONLY) continue;
        try {
          await page.mouse.move(800, 600);
          await page.keyboard.press("Escape");
          await page.waitForTimeout(120);
          await page.locator("nav.menubar button.top").nth(m).click();
          await page.waitForTimeout(250);
          if (it.sub) {
            await page.locator("nav.menubar .dropdown:not(.sub) .row[aria-haspopup]").filter({ hasText: it.sub }).first().hover();
            await page.waitForTimeout(250);
            await page.locator("nav.menubar .dropdown.sub .row").filter({ hasText: it.label }).first().click({ timeout: 2000 });
          } else {
            await page.locator("nav.menubar .dropdown:not(.sub) .row").filter({ hasText: it.label }).first().click({ timeout: 2000 });
          }
          await page.waitForTimeout(700);
          const snap = await page.evaluate(snapshot);
          if (snap && snap.ops.length) {
            found[key] = snap;
            await page.screenshot({ path: path.join(out, `dialog-${scene}-${Object.keys(found).length}.png`) });
          }
        } catch (e) {
          // This item opened nothing, or something that is not a dialog.
        }
        await page.keyboard.press("Escape");
        await page.waitForTimeout(150);
        await page.keyboard.press("Escape");
      }
    }
    fs.writeFileSync(path.join(out, ONLY ? "dialogs-only.json" : `dialogs-${scene}.json`), JSON.stringify(found));
    console.log(scene, Object.keys(found).length, "dialogs");
    await page.close();
  }
  await browser.close();
})();
