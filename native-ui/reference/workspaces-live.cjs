// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Goes through the built-in workspaces of the web interface and writes where every group of panels
// is and which tabs it has. `tests/workspaces_live.rs` compares the native window with it.
const { chromium } = require("playwright"); const fs=require("fs");
(async()=>{const b=await chromium.launch();const p=await b.newPage({viewport:{width:1600,height:900}});
await p.addInitScript(()=>{window.__AAE_MULTITRACK__=true});await p.addInitScript({path:require("path").join(__dirname, "mock-core.js")});
await p.goto(process.argv[2],{waitUntil:"networkidle"});await p.waitForTimeout(1200);await p.keyboard.press("Escape");await p.waitForTimeout(300);
const ws=await p.evaluate(()=>[...document.querySelector(".wsswitch select").options].map(o=>[o.value,o.textContent]));const out={};
for(const [v,n] of ws){await p.selectOption(".wsswitch select",v);await p.waitForTimeout(700);
 out[n]=await p.evaluate(()=>{const g=[...document.querySelectorAll(".dv-groupview")].map(g=>{const r=g.getBoundingClientRect();return{x:Math.round(r.left),y:Math.round(r.top),w:Math.round(r.width),h:Math.round(r.height),tabs:[...g.querySelectorAll(".aa-tab-title")].map(t=>t.textContent)}});return g});}
fs.writeFileSync(process.argv[3],JSON.stringify(out));for(const[k,g] of Object.entries(out))console.log(k,JSON.stringify(g.map(x=>[x.x,x.y,x.w,x.h,x.tabs.join("|")])));await b.close();})();
