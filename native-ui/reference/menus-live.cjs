// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Opens every menu and submenu of the web interface in eight states and writes each row: its name,
// shortcut, tick and whether it is greyed. `tests/menus_live.rs` compares the native window.
// Usage: node menus-live.cjs [state ...], with the web interface served on port 5199
const { chromium } = require("playwright"); const fs=require("fs");
const url="http://127.0.0.1:5199/", D=require("path").join(__dirname,"/");
const clip=(p,n,i=0)=>p.locator(".clip").nth(n);
const states={
 empty:{scene:"empty"},
 mt:{scene:"multitrack"},
 mt_track:{scene:"multitrack",act:async p=>{await p.mouse.click(300,255);}},
 mt_clip:{scene:"multitrack",act:async p=>{await p.mouse.click(620,225);}},
 mt_clips:{scene:"multitrack",act:async p=>{await p.mouse.click(620,225);await p.keyboard.down("Control");await p.mouse.click(860,325);await p.keyboard.up("Control");}},
 mt_time:{scene:"multitrack",act:async p=>{await p.keyboard.press("t");await p.mouse.move(600,225);await p.mouse.down();await p.mouse.move(760,225,{steps:5});await p.mouse.up();}},
 wave:{scene:"waveform"},
 wave_sel:{scene:"waveform",act:async p=>{await p.mouse.move(600,300);await p.mouse.down();await p.mouse.move(760,300,{steps:5});await p.mouse.up();}},
};
function read(){const out={};const dd=document.querySelector(".dropdown");const f=(d)=>[...d.children].filter(e=>!e.matches(".dropdown")).map(el=>{if(el.matches(".search"))return["search"];const row=el.matches(".row")?el:el.querySelector(":scope > .row");if(!row)return["sep"];const t=c=>row.querySelector(c)?.textContent?.trim()??"";return[row.getAttribute("aria-haspopup")?"sub":"item",t(".label"),t(".shortcut"),t(".check"),row.classList.contains("disabled")]});return f;}
fs.mkdirSync("menus-live",{recursive:true});
(async()=>{const b=await chromium.launch();const only=process.argv.slice(2);
for(const [name,s] of Object.entries(states)){ if(only.length&&!only.includes(name))continue;
 const page=await b.newPage({viewport:{width:1600,height:900}});
 if(s.scene!=="empty"){ if(s.scene==="multitrack")await page.addInitScript(()=>{window.__AAE_MULTITRACK__=true}); await page.addInitScript({path:D+"mock-core.js"});}
 await page.goto(url,{waitUntil:"networkidle"});await page.waitForTimeout(1200);
 if(s.scene==="waveform"){await page.getByText("Waveform",{exact:true}).first().click();await page.waitForTimeout(500);await page.getByRole("button",{name:"OK"}).click();await page.waitForTimeout(2000);}
 await page.keyboard.press("Escape");await page.waitForTimeout(300);
 if(s.act){await s.act(page);await page.waitForTimeout(400);} await page.screenshot({path:`menus-live/state-${name}.png`});
 const rd=(sel)=>page.evaluate((sel)=>{const d=document.querySelector(sel);if(!d)return null;return [...d.children].filter(e=>!e.matches(".dropdown")).map(el=>{if(el.matches(".search"))return["search"];const row=el.matches(".row")?el:el.querySelector(":scope > .row");if(!row)return["sep"];const t=c=>row.querySelector(c)?.textContent?.trim()??"";return[row.getAttribute("aria-haspopup")?"sub":"item",t(".label"),t(".shortcut"),t(".check"),row.classList.contains("disabled")]})},sel);
 const out={};const tops=await page.locator("nav.menubar button.top").all();
 for(const t of tops){const label=(await t.textContent()).trim();
  let rows=null;for(let k=0;k<4&&!rows;k++){await page.mouse.move(1000,880);if(k)await page.keyboard.press("Escape");await t.click();await page.waitForTimeout(120);rows=await rd(".dropdown");}
  out[label]=rows;
  for(const r of rows.filter(r=>r[0]==="sub")){await page.locator("nav.menubar .dropdown:not(.sub) .row[aria-haspopup]").filter({hasText:r[1]}).first().hover();await page.waitForTimeout(80);const sub=await rd(".dropdown.sub");if(sub){out[label+" > "+r[1]]=sub;
   for(const d of sub.filter(d=>d[0]==="sub")){await page.locator("nav.menubar .dropdown.sub:not(.deep) > .row[aria-haspopup]").filter({hasText:d[1]}).first().hover();await page.waitForTimeout(80);const deep=await rd(".dropdown.deep");if(deep)out[label+" > "+r[1]+" > "+d[1]]=deep;}}}
  await t.click();await page.waitForTimeout(60);
  if(await page.locator(".dropdown").count())await page.keyboard.press("Escape");
 }
 fs.writeFileSync(`menus-live/live-${name}.json`,JSON.stringify(out));console.log(name,Object.keys(out).length);await page.close();}
await b.close();})();
