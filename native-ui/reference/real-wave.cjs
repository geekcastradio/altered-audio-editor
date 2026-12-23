// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Draws the web Waveform editor from the real peak levels of a real file, at a chosen screen scale,
// to look at how the waveform is drawn (see the 2026-12-21 note on comb gaps in docs/decisions.md).
// The levels (`voice.mp3.lvl0` to `lvl3`, blocks 32, 256, 4096, 65536) come from the core's own peak
// builder (`peaks::read_level`) run on a voice like MP3. Usage: node real-wave.cjs <name> <scale>
// Needs Playwright and the web interface served on port 5199 (`npx vite --port 5199`).
const { chromium } = require("playwright");
const fs = require("fs");
const dir = process.env.PEAKS_DIR || "./";
const blocks = [32, 256, 4096, 65536];
const levels = blocks.map((b, i) => ({ block: b, b64: fs.readFileSync(dir + `voice.mp3.lvl${i}`).toString("base64") }));
const out = process.argv[2] || "real";
(async () => {
  const browser = await chromium.launch();
  for (const [name, view] of [["full", {}], ["z24", { spp: 1048, scroll: 30 * 44100 }]]) {
    const page = await browser.newPage({ viewport: { width: 1600, height: 900 }, deviceScaleFactor: Number(process.argv[3] || 1) });
    await page.addInitScript((a) => { window.__AAE_PEAKS__ = a.p; window.__AAE_VIEW__ = a.v; }, { p: { rate: 44100, length: 5292000, levels }, v: view });
    await page.addInitScript({ path: require("path").join(__dirname, "mock-core.js") });
    page.on("pageerror", (e) => console.log("pageerror:", String(e).slice(0, 150)));
    await page.goto("http://localhost:5199", { waitUntil: "networkidle" });
    await page.waitForTimeout(1500);
    await page.getByText("Waveform", { exact: true }).first().click();
    await page.waitForTimeout(600);
    await page.getByRole("button", { name: "OK" }).click();
    await page.waitForTimeout(3000);
    await page.keyboard.press("Escape");
    if (name === "full") { await page.keyboard.press("Shift+Backslash"); await page.waitForTimeout(1500); }
    await page.screenshot({ path: `${process.env.OUT_DIR || "."}/${out}-${name}.png`, clip: { x: 272, y: 130, width: 1056, height: 290 } });
    await page.close();
  }
  await browser.close();
})();
