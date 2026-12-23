// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Settings search. The text each page shows is read straight from the dialog's own markup, so the
// search can never list a setting the page does not have, and a new setting is found without
// anyone updating a list.

import { PAGES, type Page } from "./pages";
import { twinShadow } from "../twin";

export interface PageText {
  page: Page;
  /** Everything the page says: labels, notes and the hover help. */
  text: string;
}

export interface Hit {
  page: Page;
  /** A short stretch of the page's text around the first match. */
  snippet: string;
}

const MARK = /\{(?:#if|:else if) page === "([^"]+)"\}/g;

/** The words a stretch of Svelte markup shows (and the text of its hover help). */
export function visibleText(markup: string): string {
  const help = [...markup.matchAll(/\stitle="([^"]*)"/g)].map((m) => m[1]).join(" ");
  let s = markup;
  // Expressions and blocks, innermost first.
  for (let i = 0; i < 6 && /\{[^{}]*\}/.test(s); i++) s = s.replace(/\{[^{}]*\}/g, " ");
  s = s.replace(/<[^>]*>/g, " ");
  const all = `${s} ${help.replace(/\{[^{}]*\}/g, " ")}`;
  return all
    .replace(/&nbsp;/g, " ")
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&amp;/g, "&")
    .replace(/\s+/g, " ")
    .trim();
}

/** The text of each page, cut from the dialog's source at its page branches. A page that is its
 * own component takes the text of that component's source (`parts`, by page name). */
export function pageTexts(dialog: string, parts: Partial<Record<Page, string>> = {}): PageText[] {
  const marks = [...dialog.matchAll(MARK)];
  const endOfSection = dialog.indexOf("</section>", marks.at(-1)?.index ?? 0);
  const out: PageText[] = [];
  for (const page of PAGES) {
    const i = marks.findIndex((m) => m[1] === page);
    const mark = marks[i];
    let text = "";
    if (mark) {
      const from = (mark.index ?? 0) + mark[0].length;
      const to = marks[i + 1]?.index ?? (endOfSection < 0 ? dialog.length : endOfSection);
      text = visibleText(dialog.slice(from, to));
    }
    const extra = parts[page];
    if (extra) text = `${text} ${visibleText(extra.replace(/<script[\s\S]*?<\/script>/g, "").replace(/<style[\s\S]*?<\/style>/g, ""))}`.trim();
    out.push({ page, text });
  }
  return out;
}

/** The words of a query, lower case. */
export function words(query: string): string[] {
  return query.toLowerCase().split(/\s+/).filter(Boolean);
}

/** The pages that have every word of the query, in the list's order, each with a snippet. */
export function searchSettings(index: PageText[], query: string): Hit[] {
  const out = searchSettingsTs(index, query);
  twinShadow("settings.search", { index, query }, out);
  return out;
}

function searchSettingsTs(index: PageText[], query: string): Hit[] {
  const ws = words(query);
  if (ws.length === 0) return [];
  const hits: Hit[] = [];
  for (const { page, text } of index) {
    const low = text.toLowerCase();
    const name = page.toLowerCase();
    if (!ws.every((w) => low.includes(w) || name.includes(w))) continue;
    hits.push({ page, snippet: snippetAround(text, ws) });
  }
  return hits;
}

/** A short stretch of `text` around the first of the words found in it. */
export function snippetAround(text: string, ws: string[]): string {
  const low = text.toLowerCase();
  const at = ws.map((w) => low.indexOf(w)).filter((i) => i >= 0);
  if (at.length === 0) return "";
  const first = Math.min(...at);
  let from = Math.max(0, first - 28);
  let to = Math.min(text.length, first + 84);
  // Start and end on word breaks.
  if (from > 0) {
    const sp = text.indexOf(" ", from);
    if (sp >= 0 && sp < first) from = sp + 1;
  }
  if (to < text.length) {
    const sp = text.lastIndexOf(" ", to);
    if (sp > first) to = sp;
  }
  return `${from > 0 ? "…" : ""}${text.slice(from, to).trim()}${to < text.length ? "…" : ""}`;
}

type HighlightApi = { highlights?: { set(name: string, h: unknown): void; delete(name: string): void } };
type HighlightCtor = new (...ranges: Range[]) => unknown;

/** The name the page's matches are painted under (see the dialog's `::highlight` rule). */
export const FIND_HIGHLIGHT = "settings-find";

/** Paints every match of the words inside `root` and brings the first into view. Where the browser
 * has no text highlights, the page just stays as it is. */
export function markMatches(root: HTMLElement | null, ws: string[]): void {
  const api = (globalThis as unknown as { CSS?: HighlightApi }).CSS?.highlights;
  const Highlight = (globalThis as unknown as { Highlight?: HighlightCtor }).Highlight;
  if (!api || !Highlight) return;
  api.delete(FIND_HIGHLIGHT);
  if (!root || ws.length === 0) return;
  const ranges: Range[] = [];
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const low = (node.textContent ?? "").toLowerCase();
    for (const w of ws) {
      for (let at = low.indexOf(w); at >= 0; at = low.indexOf(w, at + w.length)) {
        const r = document.createRange();
        r.setStart(node, at);
        r.setEnd(node, at + w.length);
        ranges.push(r);
      }
    }
  }
  if (ranges.length === 0) return;
  api.set(FIND_HIGHLIGHT, new Highlight(...ranges));
  ranges[0]?.startContainer.parentElement?.scrollIntoView({ block: "nearest" });
}

/** Takes the matches off the page. */
export function clearMatches(): void {
  (globalThis as unknown as { CSS?: HighlightApi }).CSS?.highlights?.delete(FIND_HIGHLIGHT);
}
