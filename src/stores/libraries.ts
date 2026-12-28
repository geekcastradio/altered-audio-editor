// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * Open libraries for the Libraries panel.
 *
 * Every change to a library (add, remove, rename, tag, collections) is
 * an undoable command that saves the whole index. Undo saves the index
 * as it was before. Copied files are never deleted by undo or remove;
 * Clean Up Library deletes files no item uses.
 *
 * Which libraries are open, and which one is showing, is a preference,
 * not an edit. So is the list of every library the app has met: closing
 * a library keeps it in that list so it can be reopened in one click, and
 * only Remove from List forgets it. No files are ever deleted by either.
 */

import type { Library, LibraryCollection, LibraryImportResult, LibraryItem } from "../app/core";
import type { Command } from "../commands";
import { lastSegment, sameDir, type KnownLibrary } from "./library-list";
import type { CommandRunner } from "./media-pool";
import type { NetworkUpdate } from "./network-library";

export interface LibraryBackend {
  defaultRoot(): Promise<string>;
  create(dir: string, name: string): Promise<Library>;
  open(dir: string): Promise<Library>;
  save(dir: string, lib: Library): Promise<void>;
  import(dir: string, paths: string[], copy: boolean): Promise<LibraryImportResult>;
}

export interface OpenLibrary {
  readonly dir: string;
  readonly lib: Library;
}

export interface LibrariesState {
  readonly libs: readonly OpenLibrary[];
  readonly active: OpenLibrary | null;
  /** Collection id being shown, or null for all items. */
  readonly collection: string | null;
  readonly selected: ReadonlySet<string>;
  /** Every library the app knows, open or closed, in the order they were met. */
  readonly known: readonly KnownLibrary[];
}

/** Keeps open libraries and the shown one across restarts. */
export interface LibraryPrefs {
  get(): { open: string[]; active: string | null };
  set(open: string[], active: string | null): void;
  getKnown(): KnownLibrary[];
  setKnown(known: KnownLibrary[]): void;
}

type Listener = (s: LibrariesState) => void;

/** Path separator style of a folder path. */
function sepOf(dir: string): string {
  return dir.includes("\\") ? "\\" : "/";
}

/** Whether two paths name the same file, ignoring slash direction and, on Windows-style paths, case. */
function sameFile(a: string, b: string): boolean {
  const norm = (p: string) => p.replace(/\\/g, "/");
  const x = norm(a);
  const y = norm(b);
  return x === y || (/^[A-Za-z]:/.test(x) && x.toLowerCase() === y.toLowerCase());
}

export function isAbsolutePath(p: string): boolean {
  return p.startsWith("/") || p.startsWith("\\\\") || /^[A-Za-z]:[\\/]/.test(p);
}

export function joinPath(dir: string, rel: string): string {
  const sep = sepOf(dir);
  const cleanRel = rel.replace(/[\\/]/g, sep);
  return dir.endsWith(sep) ? dir + cleanRel : dir + sep + cleanRel;
}

/** Absolute path of an item's audio file. */
export function itemPath(dir: string, item: LibraryItem): string {
  return isAbsolutePath(item.file) ? item.file : joinPath(dir, item.file);
}

/** Folder-safe version of a library name. */
/** Tags from a comma separated box: trimmed, without blanks, and without repeats (ignoring case). */
export function parseTags(raw: string): string[] {
  const seen = new Set<string>();
  const out: string[] = [];
  for (const part of raw.split(",")) {
    const t = part.trim();
    if (!t || seen.has(t.toLowerCase())) continue;
    seen.add(t.toLowerCase());
    out.push(t);
  }
  return out;
}

/** `tags` with `add` put on the end (unless already there) and `remove` taken off, matching ignoring case. */
export function retag(tags: readonly string[], add: readonly string[], remove: readonly string[]): string[] {
  const gone = new Set(remove.map((t) => t.toLowerCase()));
  const out = tags.filter((t) => !gone.has(t.toLowerCase()));
  const have = new Set(out.map((t) => t.toLowerCase()));
  for (const t of add) {
    if (gone.has(t.toLowerCase()) || have.has(t.toLowerCase())) continue;
    have.add(t.toLowerCase());
    out.push(t);
  }
  return out;
}

export function folderName(name: string): string {
  const cleaned = name
    .replace(/[<>:"/\\|?*]/g, " ")
    .replace(/\s+/g, " ")
    .trim()
    .replace(/[. ]+$/, "");
  return cleaned || "Library";
}

const samePath = sameDir;

let counter = 0;
const newId = () =>
  typeof crypto !== "undefined" && "randomUUID" in crypto ? crypto.randomUUID() : `c-${++counter}`;

export class LibraryStore {
  private libs: OpenLibrary[] = [];
  private activeDir: string | null = null;
  private collection: string | null = null;
  private selection = new Set<string>();
  private restored = false;
  /** Folders opened from the Network Library setting. They are read only here and never remembered. */
  private networkDirs = new Set<string>();
  private known: KnownLibrary[] = [];
  private readonly listeners = new Set<Listener>();
  private state: LibrariesState = { libs: [], active: null, collection: null, selected: new Set(), known: [] };

  constructor(
    private readonly backend: LibraryBackend,
    private readonly prefs: LibraryPrefs,
  ) {}

  subscribe(fn: Listener): () => void {
    this.listeners.add(fn);
    fn(this.state);
    return () => {
      this.listeners.delete(fn);
    };
  }

  get current(): LibrariesState {
    return this.state;
  }

  /** Reopens the libraries that were open last time. Missing ones are skipped. */
  async restore(): Promise<string[]> {
    if (this.restored) return [];
    this.restored = true;
    const { open, active } = this.prefs.get();
    const saved = this.prefs.getKnown();
    this.known = [...saved, ...this.known.filter((k) => !saved.some((o) => samePath(o.dir, k.dir)))];
    const failed: string[] = [];
    for (const dir of open) {
      if (this.libs.some((l) => samePath(l.dir, dir))) continue;
      try {
        const lib = await this.backend.open(dir);
        this.libs.push({ dir, lib });
        this.note(dir, lib);
      } catch {
        failed.push(dir);
        this.noteMissing(dir);
      }
    }
    this.prefs.setKnown(this.known);
    this.activeDir = this.libs.find((l) => active && samePath(l.dir, active))?.dir ?? this.libs[0]?.dir ?? null;
    this.emit(true);
    return failed;
  }

  /** Creates a library under the default folder, or in `dir` when given. */
  /**
   * Creates a library under the default folder, or in `dir` when given.
   * `bins` are created with it (the starter bins for a show library).
   */
  async create(name: string, dir?: string, bins: readonly { name: string; color: string | null }[] = []): Promise<OpenLibrary> {
    const target = dir ?? joinPath(await this.backend.defaultRoot(), folderName(name));
    const lib = await this.backend.create(target, name.trim() || "Library");
    if (bins.length > 0) {
      lib.collections.push(...bins.map((b) => ({ id: newId(), name: b.name, items: [], color: b.color })));
      await this.backend.save(target, lib);
    }
    return this.add({ dir: target, lib });
  }

  async openDir(dir: string): Promise<OpenLibrary> {
    const existing = this.libs.find((l) => samePath(l.dir, dir));
    if (existing) {
      this.show(existing.dir);
      return existing;
    }
    const lib = await this.backend.open(dir);
    return this.add({ dir, lib });
  }

  /**
   * Shows a scanned network library. It is read only for now, stays off the list of
   * known libraries and is not reopened at start (the Settings page holds the folder).
   */
  openNetwork(dir: string, lib: Library): OpenLibrary {
    this.libs = this.libs.filter((l) => !samePath(l.dir, dir));
    this.networkDirs.add(dir);
    const open = { dir, lib };
    this.libs.push(open);
    this.activeDir = dir;
    this.collection = null;
    this.selection.clear();
    this.emit();
    return open;
  }

  /** Whether a library is a network library shown read only. */
  isNetwork(dir: string): boolean {
    return [...this.networkDirs].some((d) => samePath(d, dir));
  }

  close(dir: string): void {
    this.networkDirs = new Set([...this.networkDirs].filter((d) => !samePath(d, dir)));
    this.libs = this.libs.filter((l) => !samePath(l.dir, dir));
    if (this.activeDir && samePath(this.activeDir, dir)) {
      this.activeDir = this.libs[0]?.dir ?? null;
      this.collection = null;
      this.selection.clear();
    }
    this.emit(true);
  }

  /** Whether a library is open right now. */
  isOpen(dir: string): boolean {
    return this.libs.some((l) => samePath(l.dir, dir));
  }

  /** Closes a library and takes it off the list. The folder and its files stay where they are. */
  forget(dir: string): void {
    this.close(dir);
    this.known = this.known.filter((k) => !samePath(k.dir, dir));
    this.prefs.setKnown(this.known);
    this.emit();
  }

  /**
   * A library that moved: opens the folder `to` and takes the old entry for
   * `from` off the list. Throws when `to` is not a library.
   */
  async locate(from: string, to: string): Promise<OpenLibrary> {
    const opened = await this.openDir(to);
    if (!samePath(from, to)) {
      this.known = this.known.filter((k) => !samePath(k.dir, from));
      this.prefs.setKnown(this.known);
      this.emit();
    }
    return opened;
  }

  /** Adds entries to the list (an imported list, or libraries found in a folder). Returns how many were new. */
  addKnown(entries: readonly KnownLibrary[]): number {
    let added = 0;
    for (const e of entries) {
      if (this.known.some((k) => samePath(k.dir, e.dir))) continue;
      this.known.push({ dir: e.dir, name: e.name, color: e.color });
      added++;
    }
    if (added > 0) {
      this.prefs.setKnown(this.known);
      this.emit();
    }
    return added;
  }

  show(dir: string): void {
    if (this.activeDir === dir) return;
    this.activeDir = dir;
    this.collection = null;
    this.selection.clear();
    this.emit(true);
  }

  showCollection(id: string | null): void {
    this.collection = id;
    this.selection.clear();
    this.emit();
  }

  setSelection(ids: Iterable<string>): void {
    this.selection = new Set(ids);
    this.emit();
  }

  selectedItems(): LibraryItem[] {
    const lib = this.activeLib();
    return lib ? lib.lib.items.filter((i) => this.selection.has(i.id)) : [];
  }

  /** Items in the shown collection, in collection order, or all items. */
  shownItems(): LibraryItem[] {
    const lib = this.activeLib();
    if (!lib) return [];
    if (this.collection === null) return lib.lib.items;
    const c = lib.lib.collections.find((c) => c.id === this.collection);
    if (!c) return lib.lib.items;
    const byId = new Map(lib.lib.items.map((i) => [i.id, i]));
    return c.items.flatMap((id) => {
      const it = byId.get(id);
      return it ? [it] : [];
    });
  }

  // Edits. Each is one undo step.

  /** Copies files into the active library (or links them) and adds them. */
  async importPaths(paths: string[], runner: CommandRunner, copy = true): Promise<LibraryImportResult> {
    const target = this.activeLib();
    if (!target) throw new Error("Open or create a library first.");
    if (this.isNetwork(target.dir)) throw new Error("The Network Library is read only here. Adding items comes in a later update.");
    const result = await this.backend.import(target.dir, paths, copy);
    if (result.items.length > 0) {
      const ids = result.items.map((i) => i.id);
      const label = result.items.length === 1 ? "Add to Library" : `Add ${result.items.length} to Library`;
      await this.edit(
        label,
        (lib) => {
          lib.items.push(...result.items);
          const c = this.collection && lib.collections.find((c) => c.id === this.collection);
          if (c) c.items.push(...ids);
        },
        runner,
        target.dir,
      );
      this.setSelection(ids);
    }
    return result;
  }

  /**
   * Pairs imported items with the items they were copied from, by the path
   * they came from (or by order when every file was imported).
   */
  private pairImported(result: LibraryImportResult, sources: readonly LibraryItem[], netDir: string): [LibraryItem, LibraryItem][] {
    const pairs: [LibraryItem, LibraryItem][] = [];
    result.items.forEach((made, i) => {
      const src =
        sources.find((s) => made.original_path !== null && sameFile(itemPath(netDir, s), made.original_path)) ??
        (result.skipped.length === 0 ? sources[i] : undefined);
      if (src) pairs.push([made, src]);
    });
    return pairs;
  }

  /** Copies Network Library items into the active show library, remembering where they came from. One undo step. */
  async importFromNetwork(sources: readonly LibraryItem[], netDir: string, runner: CommandRunner): Promise<LibraryImportResult> {
    const target = this.activeLib();
    if (!target) throw new Error("Open or create a library first.");
    if (this.isNetwork(target.dir)) throw new Error("Choose a show library to copy into.");
    const result = await this.backend.import(
      target.dir,
      sources.map((s) => itemPath(netDir, s)),
      true,
    );
    const pairs = this.pairImported(result, sources, netDir);
    for (const [made, src] of pairs) if (src.origin) made.origin = src.origin;
    if (result.items.length > 0) {
      const ids = result.items.map((i) => i.id);
      await this.edit(
        result.items.length === 1 ? "Copy from Network Library" : `Copy ${result.items.length} from Network Library`,
        (lib) => lib.items.push(...result.items),
        runner,
        target.dir,
      );
      this.setSelection(ids);
    }
    return result;
  }

  /**
   * Replaces the chosen items with the Network Library's newer versions.
   * Names, tags, notes and bins stay. One undo step.
   */
  async updateFromNetwork(chosen: readonly NetworkUpdate[], netDir: string, runner: CommandRunner): Promise<LibraryImportResult> {
    const target = this.activeLib();
    if (!target) throw new Error("Open or create a library first.");
    if (this.isNetwork(target.dir)) throw new Error("Choose a show library to update.");
    const latest = chosen.map((c) => c.latest);
    const result = await this.backend.import(
      target.dir,
      latest.map((l) => itemPath(netDir, l)),
      true,
    );
    const pairs = this.pairImported(result, latest, netDir);
    if (pairs.length > 0) {
      await this.edit(
        pairs.length === 1 ? "Update from Network Library" : `Update ${pairs.length} from Network Library`,
        (lib) => {
          for (const [made, src] of pairs) {
            const mine = chosen.find((c) => c.latest === src)?.item;
            const it = mine && lib.items.find((i) => i.id === mine.id);
            if (!it) continue;
            Object.assign(it, { file: made.file, copied: true, original_path: made.original_path, sample_rate: made.sample_rate, channels: made.channels, length: made.length, origin: src.origin });
          }
        },
        runner,
        target.dir,
      );
    }
    return result;
  }

  removeItems(ids: readonly string[], runner: CommandRunner): Promise<void> {
    const drop = new Set(ids);
    const n = ids.length;
    return this.edit(
      n === 1 ? "Remove from Library" : `Remove ${n} from Library`,
      (lib) => {
        lib.items = lib.items.filter((i) => !drop.has(i.id));
        for (const c of lib.collections) c.items = c.items.filter((id) => !drop.has(id));
        if (lib.cover && drop.has(lib.cover)) lib.cover = null;
      },
      runner,
    );
  }

  updateItem(id: string, changes: Partial<Pick<LibraryItem, "name" | "tags" | "notes" | "color">>, runner: CommandRunner): Promise<void> {
    const what = changes.name !== undefined ? "Rename" : changes.tags !== undefined ? "Edit Tags" : changes.notes !== undefined ? "Edit Notes" : "Set Color";
    return this.edit(
      `${what} Library Item`,
      (lib) => {
        const it = lib.items.find((i) => i.id === id);
        if (it) Object.assign(it, changes);
      },
      runner,
    );
  }

  /** Adds and removes tags on several items at once, as one undo step. */
  retagItems(ids: readonly string[], add: readonly string[], remove: readonly string[], runner: CommandRunner): Promise<void> {
    const pick = new Set(ids);
    return this.edit(
      ids.length === 1 ? "Edit Tags" : `Edit Tags for ${ids.length} Items`,
      (lib) => {
        for (const it of lib.items) if (pick.has(it.id)) it.tags = retag(it.tags, add, remove);
      },
      runner,
    );
  }

  async addCollection(name: string, runner: CommandRunner, withItems: readonly string[] = [], color: string | null = null): Promise<string> {
    const c: LibraryCollection = { id: newId(), name: name.trim() || "Bin", items: [...withItems], color };
    await this.edit("New Bin", (lib) => void lib.collections.push(c), runner);
    return c.id;
  }

  /** Adds several bins in one step, for example the starter bins. */
  addBins(bins: readonly { name: string; color: string | null }[], runner: CommandRunner): Promise<void> {
    if (bins.length === 0) return Promise.resolve();
    return this.edit(
      bins.length === 1 ? "New Bin" : `Add ${bins.length} Bins`,
      (lib) => void lib.collections.push(...bins.map((b) => ({ id: newId(), name: b.name, items: [], color: b.color }))),
      runner,
    );
  }

  setCollectionColor(id: string, color: string | null, runner: CommandRunner): Promise<void> {
    return this.edit(
      "Bin Color",
      (lib) => {
        const c = lib.collections.find((c) => c.id === id);
        if (c) c.color = color;
      },
      runner,
    );
  }

  /** Moves a bin to a new position in the bin list. */
  moveCollection(id: string, to: number, runner: CommandRunner): Promise<void> {
    return this.edit(
      "Move Bin",
      (lib) => {
        const from = lib.collections.findIndex((c) => c.id === id);
        if (from < 0) return;
        const [c] = lib.collections.splice(from, 1);
        lib.collections.splice(Math.max(0, Math.min(to, lib.collections.length)), 0, c!);
      },
      runner,
    );
  }

  setLibraryColor(color: string | null, runner: CommandRunner): Promise<void> {
    return this.edit("Show Color", (lib) => void (lib.color = color), runner);
  }

  /** Sets the library's cover to one of its pictures, or clears it with null. */
  setLibraryCover(itemId: string | null, runner: CommandRunner): Promise<void> {
    return this.edit(itemId ? "Set Library Cover" : "Remove Library Cover", (lib) => {
      if (itemId === null) lib.cover = null;
      else if (lib.items.some((i) => i.id === itemId && i.kind === "image")) lib.cover = itemId;
    }, runner);
  }

  /** Copies a picture file into the library and makes it the library's own picture, as one step. */
  async importLibraryCover(path: string, runner: CommandRunner): Promise<LibraryImportResult> {
    const target = this.activeLib();
    if (!target) throw new Error("Open or create a library first.");
    if (this.isNetwork(target.dir)) throw new Error("The Network Library is read only here.");
    const result = await this.backend.import(target.dir, [path], true);
    const picture = result.items.find((i) => i.kind === "image");
    if (picture) {
      await this.edit(
        "Set Library Cover",
        (lib) => {
          lib.items.push(picture);
          lib.cover = picture.id;
        },
        runner,
        target.dir,
      );
    }
    return result;
  }

  renameCollection(id: string, name: string, runner: CommandRunner): Promise<void> {
    return this.edit(
      "Rename Bin",
      (lib) => {
        const c = lib.collections.find((c) => c.id === id);
        if (c) c.name = name.trim() || c.name;
      },
      runner,
    );
  }

  deleteCollection(id: string, runner: CommandRunner): Promise<void> {
    if (this.collection === id) this.collection = null;
    return this.edit("Delete Bin", (lib) => void (lib.collections = lib.collections.filter((c) => c.id !== id)), runner);
  }

  addToCollection(id: string, items: readonly string[], runner: CommandRunner): Promise<void> {
    return this.edit(
      "Add to Bin",
      (lib) => {
        const c = lib.collections.find((c) => c.id === id);
        if (!c) return;
        for (const i of items) if (!c.items.includes(i)) c.items.push(i);
      },
      runner,
    );
  }

  removeFromCollection(id: string, items: readonly string[], runner: CommandRunner): Promise<void> {
    const drop = new Set(items);
    return this.edit(
      "Remove from Bin",
      (lib) => {
        const c = lib.collections.find((c) => c.id === id);
        if (c) c.items = c.items.filter((i) => !drop.has(i));
      },
      runner,
    );
  }

  renameLibrary(name: string, runner: CommandRunner): Promise<void> {
    return this.edit("Rename Library", (lib) => void (lib.name = name.trim() || lib.name), runner);
  }

  /** Runs an edit on a copy of a library as one undoable command. */
  async edit(label: string, mutate: (lib: Library) => void, runner: CommandRunner, dir?: string): Promise<void> {
    const target = dir ? this.libs.find((l) => l.dir === dir) : this.activeLib();
    if (!target) throw new Error("Open or create a library first.");
    if (this.isNetwork(target.dir)) throw new Error("The Network Library is read only here. Adding items comes in a later update.");
    const before = target.lib;
    const after = structuredClone(before);
    mutate(after);
    await runner.execute(new LibraryEditCommand(this, target.dir, before, after, label));
  }

  // Used by LibraryEditCommand.

  async apply(dir: string, lib: Library): Promise<void> {
    await this.backend.save(dir, lib);
    const i = this.libs.findIndex((l) => l.dir === dir);
    if (i >= 0) this.libs[i] = { dir, lib };
    if (this.note(dir, lib)) this.prefs.setKnown(this.known);
    const ids = new Set(lib.items.map((it) => it.id));
    for (const id of [...this.selection]) if (!ids.has(id)) this.selection.delete(id);
    if (this.collection && !lib.collections.some((c) => c.id === this.collection)) this.collection = null;
    this.emit();
  }

  private activeLib(): OpenLibrary | null {
    return this.libs.find((l) => l.dir === this.activeDir) ?? null;
  }

  private add(open: OpenLibrary): OpenLibrary {
    this.libs.push(open);
    if (this.note(open.dir, open.lib)) this.prefs.setKnown(this.known);
    this.activeDir = open.dir;
    this.collection = null;
    this.selection.clear();
    this.emit(true);
    return open;
  }

  /** Records a library's folder, name and color in the list. True when the list changed. */
  private note(dir: string, lib: Library): boolean {
    const entry: KnownLibrary = { dir, name: lib.name, color: lib.color ?? null };
    const i = this.known.findIndex((k) => samePath(k.dir, dir));
    if (i < 0) {
      this.known.push(entry);
      return true;
    }
    const old = this.known[i]!;
    if (old.name === entry.name && old.color === entry.color && old.dir === entry.dir) return false;
    this.known[i] = entry;
    return true;
  }

  /** A library that was open last time but cannot be read now stays on the list under its folder name. */
  private noteMissing(dir: string): void {
    if (this.known.some((k) => samePath(k.dir, dir))) return;
    this.known.push({ dir, name: lastSegment(dir), color: null });
  }

  private emit(persist = false): void {
    this.state = {
      libs: [...this.libs],
      active: this.activeLib(),
      collection: this.collection,
      selected: new Set(this.selection),
      known: [...this.known],
    };
    if (persist) {
      const own = this.libs.filter((l) => !this.isNetwork(l.dir)).map((l) => l.dir);
      this.prefs.set(own, this.activeDir && this.isNetwork(this.activeDir) ? (own[0] ?? null) : this.activeDir);
    }
    for (const fn of this.listeners) fn(this.state);
  }
}

class LibraryEditCommand implements Command {
  constructor(
    private readonly store: LibraryStore,
    private readonly dir: string,
    private readonly before: Library,
    private readonly after: Library,
    readonly label: string,
  ) {}

  do(): Promise<void> {
    return this.store.apply(this.dir, this.after);
  }

  undo(): Promise<void> {
    return this.store.apply(this.dir, this.before);
  }
}
