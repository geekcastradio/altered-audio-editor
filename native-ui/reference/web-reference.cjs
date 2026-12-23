// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Takes reference pictures of the web interface: the empty default workspace (no core behind it)
// and the Waveform editor with one synthetic file, using a pretend core (`mock-core.js`).
// Usage: node web-reference.cjs <url> <out-folder> [width,height ...]
// Needs Playwright (`npm i -g playwright`, then `playwright install chromium`). The app itself is
// not changed.
const { chromium } = require("playwright");
const fs = require("fs");
const path = require("path");

async function shoot(browser, url, w, h, withMock, file, multitrack = false) {
  const page = await browser.newPage({ viewport: { width: w, height: h }, deviceScaleFactor: 1 });
  if (multitrack) await page.addInitScript(() => { window.__AAE_MULTITRACK__ = true; });
  if (withMock) await page.addInitScript({ path: path.join(__dirname, "mock-core.js") });
  page.on("pageerror", (e) => console.log("pageerror:", String(e).slice(0, 200)));
  await page.goto(url, { waitUntil: "networkidle", timeout: 60000 });
  await page.waitForTimeout(2000);
  if (withMock && !multitrack) {
    // Waveform editor: the toggle opens the New Audio File dialog; OK opens the (pretend) file.
    await page.getByText("Waveform", { exact: true }).first().click();
    await page.waitForTimeout(800);
    await page.getByRole("button", { name: "OK" }).click();
    await page.waitForTimeout(2500);
  }
  if (multitrack) {
    await page.keyboard.press("Escape");
    await page.waitForTimeout(500);
  }
  await page.screenshot({ path: file });
  if (multitrack) {
    // The Mixer tab of the same session.
    await page.getByText("Mixer", { exact: true }).first().click();
    await page.waitForTimeout(800);
    await page.screenshot({ path: file.replace("multitrack-", "mixer-") });
  }
  await page.close();
  console.log("wrote", file);
}

(async () => {
  const [url, out, ...sizes] = process.argv.slice(2);
  fs.mkdirSync(out, { recursive: true });
  const list = (sizes.length ? sizes : ["1600,900", "1366,768", "1280,720"]).map((s) => s.split(",").map(Number));
  const browser = await chromium.launch();
  for (const [w, h] of list) {
    await shoot(browser, url, w, h, false, path.join(out, `default-${w}x${h}.png`));
    await shoot(browser, url, w, h, true, path.join(out, `waveform-${w}x${h}.png`));
    await shoot(browser, url, w, h, true, path.join(out, `multitrack-${w}x${h}.png`), true);
  }
  await browser.close();
})();
