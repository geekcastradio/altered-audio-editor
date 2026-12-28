<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) The GeekCast Radio Network, LLC.
  This file is part of Altered Audio Editor.

  Libraries panel. One library per show holds reusable assets (intros,
  ads, promos, beds, legal reads), sorted into colored bins. Drop files
  here to copy them in; drag items onto a bin to file them, or out to
  the Files panel and onto tracks.
-->
<script lang="ts">
  import { onDestroy } from "svelte";
  import { matchesWords } from "../../app/text-match";
  import ContextMenu, { type ContextItem } from "../../app/ContextMenu.svelte";
  import PromptDialog from "../../app/PromptDialog.svelte";
  import NetworkUpdateDialog from "../../app/NetworkUpdateDialog.svelte";
  import NetworkPullDialog from "../../app/NetworkPullDialog.svelte";
  import { networkUpdates, pullChoices, type NetworkUpdate, type PullChoice } from "../../stores/network-library";
  import ClipColorDialog from "../../app/ClipColorDialog.svelte";
  import ChoiceDialog from "../../app/ChoiceDialog.svelte";
  import type { PeakStore } from "../../stores/peaks";
  import { peakRange, pickLevel } from "../editor/timeline";
  import { binsOf, defaultColor, initials, missingStarterBins, STARTER_BINS } from "./bins";
  import {
    browseList,
    exportText,
    libraryCleanUp,
    libraryImageData,
    libraryOpen,
    networkLibraryAdd,
    networkLibraryDownload,
    networkLibraryExport,
    networkLibraryScan,
    libraryPickFolder,
    libraryPickPictures,
    pathsExist,
    pickMediaFiles,
    previewPlay,
    previewStatus,
    previewStop,
    revealMedia,
    type LibraryItem,
  } from "../../app/core";
  import type { FileDropRouter } from "../../app/filedrop";
  import { beginPathDrag } from "../../app/pathdrag";
  import { revealLabel } from "../../lib/platform";
  import { itemPath, joinPath, parseTags, type LibrariesState, type LibraryStore } from "../../stores/libraries";
  import { packLibraryList, readLibraryList, sameDir, type KnownLibrary } from "../../stores/library-list";
  import type { CommandRunner } from "../../stores/media-pool";
  import { clickSelection, stepSelection } from "../files/selection";
  import { formatChannels } from "../files/format";
  import { prefs } from "../../stores/prefs";
  import { settings } from "../../stores/settings";
  import { listen } from "@tauri-apps/api/event";
  import { arrange, DEFAULT_VIEW, flatIds, foldedIds, sanitizeView, toggleSection, type ViewState } from "./arrange";

  interface Props {
    store: LibraryStore;
    runner: CommandRunner;
    router: FileDropRouter;
    /** Adds files to the session's Files panel. */
    onAddToSession: (paths: string[]) => void;
    onNotice: (text: string) => void;
    onError?: (e: unknown) => void;
    shortcutFor?: (id: string) => string | undefined;
    /** Waveform peaks for the small previews on each row. */
    peaks?: PeakStore | null;
  }

  const {
    store,
    runner,
    router,
    onAddToSession,
    onNotice,
    onError = console.error,
    shortcutFor = () => undefined,
    peaks = null,
  }: Props = $props();

  const COLORS = ["--clip-1", "--clip-2", "--clip-3", "--clip-4", "--clip-5", "--clip-6"];

  let snap = $state<LibrariesState | null>(null);
  $effect(() =>
    store.subscribe((s) => {
      snap = s;
    }),
  );

  let query = $state("");
  let anchor = $state<string | null>(null);
  let dropping = $state(false);
  let busy = $state(false);
  /** Percent done while the Network Library is being exported, or null. */
  let exportPct = $state<number | null>(null);
  let menu = $state<{ x: number; y: number } | null>(null);
  let prompt = $state<{ title: string; label: string; value: string; confirm: string; done: (v: string) => void } | null>(
    null,
  );
  let root = $state<HTMLElement | null>(null);
  let list = $state<HTMLElement | null>(null);

  let playingId = $state<string | null>(null);
  /** Bin under the pointer while dragging items, to show where they will go. */
  let hoverBin = $state<string | null>(null);
  let colorFor = $state<{ kind: "bin"; id: string; current: string | null } | { kind: "show"; current: string | null } | null>(null);
  let confirmClean = $state<{ dir: string; count: number } | null>(null);
  let binMenu = $state<{ x: number; y: number; id: string } | null>(null);
  let libMenu = $state<{ x: number; y: number } | null>(null);
  /** Libraries on the list that are not open. */
  const closedKnown = $derived((snap?.known ?? []).filter((k) => !(snap?.libs ?? []).some((l) => sameDir(l.dir, k.dir))));
  /** Closed libraries whose folder was not there the last time the list was shown. */
  let missing = $state<ReadonlySet<string>>(new Set());
  let confirmForget = $state<{ dir: string; name: string } | null>(null);
  let missingFor = $state<KnownLibrary | null>(null);
  let listInput = $state<HTMLInputElement | null>(null);
  let poll: ReturnType<typeof setInterval> | undefined;

  $effect(() => {
    if (!root) return;
    return router.register({
      element: root,
      // Dropped on a bin's name, the files go into that bin as well as the library.
      // Dropped on the library's picture, a picture takes its place.
      onDrop: (paths, at) => void (artAt(at.x, at.y) ? setArt(paths) : addFiles(paths, binAtPoint(at.x, at.y))),
      onMove: (_paths, at) => (hoverBin = at ? binAtPoint(at.x, at.y) : null),
      onHover: (over) => (dropping = over),
    });
  });

  const VIEW_KEY = "libraries.view";
  let view = $state<ViewState>({ ...DEFAULT_VIEW });
  let viewReady = false;
  /** The details area under the list (name, tags, color) can be hidden to give the list the room. Kept between runs. */
  const DETAILS_KEY = "libraries.details";
  let detailsOpen = $state(true);
  void prefs.load().then(() => {
    view = sanitizeView(prefs.raw(VIEW_KEY));
    detailsOpen = prefs.raw(DETAILS_KEY) !== false;
    viewReady = true;
  });
  function toggleDetails() {
    detailsOpen = !detailsOpen;
    if (viewReady) prefs.set(DETAILS_KEY, detailsOpen);
  }
  function setView(next: ViewState) {
    view = next;
    if (viewReady) prefs.set(VIEW_KEY, next);
  }
  let viewMenu = $state<{ x: number; y: number; kind: "filter" | "group" | "sort" } | null>(null);
  /** Pictures already fetched for thumbnails, by file path. */
  let thumbs = $state<Record<string, string>>({});
  const asked = new Set<string>();
  function thumb(node: HTMLElement, path: string) {
    const load = (pth: string) => {
      if (asked.has(pth)) return;
      asked.add(pth);
      void libraryImageData(pth).then(
        (url) => (thumbs = { ...thumbs, [pth]: url }),
        () => undefined,
      );
    };
    load(path);
    return { update: load };
  }

  // The bins are sections of the list now, so the panel always shows the whole library.
  $effect(() => {
    if (snap && snap.collection !== null) store.showCollection(null);
  });

  const active = $derived(snap?.active ?? null);
  const shown = $derived.by(() => {
    void snap;
    const items = store.shownItems();
    const q = query.trim().toLowerCase();
    if (!q) return items;
    return items.filter((i) => matchesWords(q, i.name, i.notes, ...i.tags));
  });
  const sections = $derived(active ? arrange(active.lib, shown, view) : []);
  /** Bins start folded; the ones opened, and every bin while searching, show their items. */
  const folds = $derived(foldedIds(sections, view, query.trim() !== ""));
  const shownIds = $derived(flatIds(sections, folds));
  const selectedItems = $derived(shown.filter((i) => snap?.selected.has(i.id)));
  const single = $derived(selectedItems.length === 1 ? selectedItems[0]! : null);
  const currentCollection = $derived(active?.lib.collections.find((c) => c.id === snap?.collection) ?? null);

  const FILTERS = [
    ["all", "All Items"],
    ["audio", "Audio Only"],
    ["image", "Pictures Only"],
  ] as const;
  const GROUPS = [
    ["bin", "Bin"],
    ["type", "Type"],
    ["none", "None"],
  ] as const;
  const SORTS = [
    ["custom", "Manual"],
    ["name", "Name"],
    ["date", "Date Added"],
  ] as const;
  const viewMenuItems = $derived.by((): ContextItem[] => {
    if (!viewMenu) return [];
    const k = viewMenu.kind;
    const table = k === "filter" ? FILTERS : k === "group" ? GROUPS : SORTS;
    const key = k === "filter" ? "filter" : k === "group" ? "groupBy" : "sortBy";
    return table.map(([value, label]) => ({
      kind: "item" as const,
      label,
      checked: view[key] === value,
      run: () => setView({ ...view, [key]: value }),
    }));
  });
  function openViewMenu(e: MouseEvent, kind: "filter" | "group" | "sort") {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    viewMenu = { x: r.left, y: r.bottom, kind };
  }

  /** List or tiles. With every bin shut there would be nothing to see of it: those with something in them open. */
  function switchTiles() {
    const full = sections.filter((s) => s.items.length > 0).map((s) => s.id);
    const open = full.length > 0 && full.every((id) => folds.includes(id)) ? [...new Set([...view.open, ...full])] : view.open;
    setView({ ...view, view: view.view === "list" ? "grid" : "list", open });
  }

  async function addPictures() {
    try {
      const p = await libraryPickPictures();
      if (p.length) await addFiles(p);
    } catch (e) {
      fail(e);
    }
  }

  function sectionMenu(e: MouseEvent, bin: string | null) {
    if (!bin) return;
    e.preventDefault();
    e.stopPropagation();
    binMenu = { x: e.clientX, y: e.clientY, id: bin };
  }

  function pathOf(item: LibraryItem): string {
    return active ? itemPath(active.dir, item) : item.file;
  }

  function fail(e: unknown) {
    onError(e);
  }

  /** The bin whose name is under a window point, or null. */
  function binAtPoint(x: number, y: number): string | null {
    const bin = (document.elementFromPoint(x, y)?.closest("[data-bin]") as HTMLElement | null)?.dataset.bin ?? null;
    return bin && bin !== "all" ? bin : null;
  }

  /** Whether a window point is on the library's own picture. */
  function artAt(x: number, y: number): boolean {
    return !!document.elementFromPoint(x, y)?.closest("[data-art]");
  }

  async function setArt(paths: string[]) {
    const file = paths.find((p) => /\.(png|jpe?g)$/i.test(p));
    if (!file) {
      onNotice("The library's picture can be a PNG or JPEG file.");
      return;
    }
    try {
      const r = await store.importLibraryCover(file, runner);
      if (r.skipped.length > 0) onNotice(`Skipped ${r.skipped[0]!.path}: ${r.skipped[0]!.reason}`);
    } catch (e) {
      fail(e);
    }
  }

  let artMenu = $state<{ x: number; y: number } | null>(null);
  function artItems(): ContextItem[] {
    if (!active) return [];
    const { lib, dir } = active;
    const mine = !store.isNetwork(dir);
    const picked = store.selectedItems();
    const one = picked.length === 1 && picked[0]!.kind === "image" ? picked[0]! : null;
    return [
      {
        kind: "item",
        label: "Choose Picture...",
        disabled: !mine,
        run: () => void libraryPickPictures().then((p) => (p.length ? setArt(p) : undefined)).catch(fail),
      },
      { kind: "item", label: "Use Selected Picture", disabled: !mine || !one, run: () => one && void store.setLibraryCover(one.id, runner).catch(fail) },
      { kind: "item", label: "Remove Picture", disabled: !mine || !lib.cover, run: () => void store.setLibraryCover(null, runner).catch(fail) },
      { kind: "sep" },
      { kind: "item", label: "Show Color...", disabled: !mine, run: () => (colorFor = { kind: "show", current: lib.color ?? null }) },
    ];
  }

  async function addFiles(paths: string[], bin: string | null = null) {
    if (!active) {
      onNotice("Create or open a library first.");
      return;
    }
    busy = true;
    try {
      const r = await store.importPaths(paths, runner);
      if (bin && r.items.length > 0) {
        const name = active?.lib.collections.find((c) => c.id === bin)?.name ?? "the bin";
        await store.addToCollection(bin, r.items.map((i) => i.id), runner);
        onNotice(`Added ${r.items.length === 1 ? "1 file" : `${r.items.length} files`} to ${name}.`);
      }
      if (r.skipped.length > 0) {
        onNotice(
          r.skipped.length === 1
            ? `Skipped ${r.skipped[0]!.path}: ${r.skipped[0]!.reason}`
            : `Skipped ${r.skipped.length} files that could not be read.`,
        );
      }
    } catch (e) {
      fail(e);
    } finally {
      busy = false;
    }
  }

  function ask(title: string, label: string, value: string, confirm: string, done: (v: string) => void) {
    prompt = { title, label, value, confirm, done };
  }

  /** Reads the connected Network Library folder and shows it, read only. */
  async function openNetworkLibrary() {
    const dir = settings.current.networkLibraryPath;
    if (!dir) {
      onNotice("No Network Library folder is connected yet. Connect one in Settings > Network Library.");
      return;
    }
    try {
      const scan = await networkLibraryScan(dir);
      store.openNetwork(dir, scan.library);
      if (scan.problems.length > 0) onNotice(`Opened the Network Library. ${scan.problems.length} ${scan.problems.length === 1 ? "file was" : "files were"} skipped: ${scan.problems[0]!.message}`);
    } catch (e) {
      fail(e);
    }
  }

  /** Copies library items into the shared Network Library folder. Additions only, so this is not an undo step. */
  async function addToNetwork(items: LibraryItem[]) {
    const from = active;
    const dir = settings.current.networkLibraryPath;
    if (!from || items.length === 0 || !dir) return;
    busy = true;
    try {
      const r = await networkLibraryAdd(dir, items.map((i): [string, LibraryItem] => [itemPath(from.dir, i), i]));
      if (store.isNetwork(dir)) {
        const scan = await networkLibraryScan(dir);
        store.openNetwork(dir, scan.library);
      }
      const n = r.items.length;
      const skip = r.skipped.length;
      onNotice(
        `${n === 0 ? "Nothing new was added" : n === 1 ? "Added 1 item" : `Added ${n} items`} to the Network Library.${skip > 0 ? ` ${skip} skipped: ${r.skipped[0]!.message}` : ""} Items added to the shared folder cannot be undone here.`,
      );
    } catch (e) {
      fail(e);
    } finally {
      busy = false;
    }
  }

  /** Items copied from the Network Library that have a newer version there, waiting for the person to choose. */
  let updateAsk = $state<NetworkUpdate[] | null>(null);

  /** The Network Library's bins, waiting for the person to choose which to pull into the active library. */
  let pullAsk = $state<PullChoice[] | null>(null);

  /** Reads the Network Library and opens the bin choice dialog. */
  async function openPull() {
    const dir = settings.current.networkLibraryPath;
    const mine = active?.lib;
    if (!dir || !mine) return;
    try {
      const scan = await networkLibraryScan(dir);
      pullAsk = pullChoices(mine, scan.library);
    } catch (e) {
      fail(e);
    }
  }

  /** Looks for newer versions of the active library's network copies and opens the choice dialog. */
  async function checkNetworkUpdates() {
    const dir = settings.current.networkLibraryPath;
    const mine = active?.lib;
    if (!dir || !mine) return;
    try {
      const scan = await networkLibraryScan(dir);
      updateAsk = networkUpdates(mine, scan.library);
    } catch (e) {
      fail(e);
    }
  }

  async function applyNetworkUpdates(chosen: NetworkUpdate[] | null) {
    updateAsk = null;
    const dir = settings.current.networkLibraryPath;
    if (!chosen || chosen.length === 0 || !dir) return;
    busy = true;
    try {
      const r = await store.updateFromNetwork(chosen, dir, runner);
      onNotice(`Updated ${r.items.length === 1 ? "1 item" : `${r.items.length} items`} from the Network Library. Undo puts the old versions back.`);
      if (r.skipped.length > 0) onNotice(`${r.skipped.length} could not be copied: ${r.skipped[0]!.reason}`);
    } catch (e) {
      fail(e);
    } finally {
      busy = false;
    }
  }

  /** Copies network items into a show library, keeping where they came from. */
  async function copyFromNetwork(items: LibraryItem[], targetDir: string) {
    const dir = settings.current.networkLibraryPath;
    if (!dir || items.length === 0) return;
    busy = true;
    try {
      store.show(targetDir);
      const r = await store.importFromNetwork(items, dir, runner);
      onNotice(`Copied ${r.items.length === 1 ? "1 item" : `${r.items.length} items`} into ${store.current.active?.lib.name ?? "the library"}. Your copy is yours: removing it never touches the Network Library.`);
    } catch (e) {
      fail(e);
    } finally {
      busy = false;
    }
  }

  /** Writes the whole Network Library to one `.aaelib` file in a folder the user picks. */
  async function exportNetwork() {
    const dir = settings.current.networkLibraryPath;
    if (!dir) {
      onNotice("No Network Library folder is connected yet. Connect one in Settings > Network Library.");
      return;
    }
    let off: (() => void) | null = null;
    try {
      const to = await libraryPickFolder("Choose where to save the Network Library export");
      if (!to) return;
      const name = (store.current.libs.find((l) => store.isNetwork(l.dir))?.lib.name ?? "Network Library").replace(/[^\p{L}\p{N} ._-]/gu, "").trim() || "Network Library";
      exportPct = 0;
      off = await listen<{ done: number; total: number }>("export-progress", (e) => (exportPct = e.payload.total > 0 ? Math.min(100, Math.round((e.payload.done / e.payload.total) * 100)) : 100));
      const r = await networkLibraryExport(dir, joinPath(to, `${name}.aaelib`));
      onNotice(`Exported the Network Library: ${r.files} files to ${name}.aaelib. Every version of every item is in it.`);
    } catch (e) {
      fail(e);
    } finally {
      off?.();
      exportPct = null;
    }
  }

  /** Opens the shared folder in the system file manager, to share it from a drive's own Share menu. */
  async function showNetworkFolder() {
    const dir = settings.current.networkLibraryPath;
    if (!dir) {
      onNotice("No Network Library folder is connected yet. Connect one in Settings > Network Library.");
      return;
    }
    try {
      await revealMedia(joinPath(dir, "network-library.json"));
    } catch (e) {
      fail(e);
    }
  }

  let downloading = $state(false);
  /** Brings the shared files that are still in the cloud onto this computer. */
  async function downloadNetwork() {
    const dir = settings.current.networkLibraryPath;
    if (!dir || downloading) return;
    downloading = true;
    onNotice("Downloading Network Library files...");
    try {
      onNotice(await networkLibraryDownload(dir));
    } catch (e) {
      fail(e);
    } finally {
      downloading = false;
    }
  }

  /** Why Add to Network Library is unavailable, or null when it works. */
  function networkAddBlock(): string | null {
    if (!settings.current.networkLibraryPath) return "Connect a folder in Settings > Network Library first.";
    if (settings.current.networkLibraryReadOnly) return "Turn off read only in Settings > Network Library first.";
    if (active && store.isNetwork(active.dir)) return "These items are already in the Network Library.";
    return null;
  }

  function newLibrary() {
    ask("New Show Library", "Show name", "", "Create", (name) => void store.create(name, undefined, STARTER_BINS).catch(fail));
  }

  /** Libraries in a folder: the folder itself and the folders directly inside it. */
  async function scanFolder(root: string): Promise<KnownLibrary[]> {
    const dirs = [root];
    for (const e of await browseList(root, false)) if (e.isDir) dirs.push(e.path);
    const has = await pathsExist(dirs.map((d) => joinPath(d, "library.json")));
    const found: KnownLibrary[] = [];
    for (const [i, dir] of dirs.entries()) {
      if (!has[i]) continue;
      try {
        const lib = await libraryOpen(dir);
        found.push({ dir, name: lib.name, color: lib.color ?? null });
      } catch {
        // A damaged library.json is skipped; opening it by hand shows why.
      }
    }
    return found;
  }

  async function openLibrary() {
    let dir: string | null = null;
    try {
      dir = await libraryPickFolder("Open Library");
      if (dir) await store.openDir(dir);
    } catch (e) {
      // The folder may hold libraries rather than be one: look inside it.
      try {
        const found = dir ? await scanFolder(dir) : [];
        if (found.length === 1) await store.openDir(found[0]!.dir);
        else if (found.length > 1) {
          store.addKnown(found);
          onNotice(`Found ${found.length} libraries in that folder and added them to your list. Choose one from the library list.`);
        } else fail(e);
      } catch {
        fail(e);
      }
    }
  }

  /** Looks through a folder for libraries and puts them on the list. */
  async function findLibraries() {
    try {
      const root = await libraryPickFolder("Find Libraries in Folder");
      if (!root) return;
      const found = await scanFolder(root);
      const added = store.addKnown(found);
      onNotice(
        found.length === 0
          ? "No libraries found in that folder or the folders directly inside it."
          : added === 0
            ? "Those libraries are already on your list."
            : `Added ${added} ${added === 1 ? "library" : "libraries"} to your list.`,
      );
    } catch (e) {
      fail(e);
    }
  }

  async function refreshMissing() {
    const closed = closedKnown;
    if (closed.length === 0) {
      missing = new Set();
      return;
    }
    try {
      const has = await pathsExist(closed.map((k) => joinPath(k.dir, "library.json")));
      missing = new Set(closed.filter((_, i) => !has[i]).map((k) => k.dir));
    } catch {
      missing = new Set();
    }
  }

  async function openKnown(k: KnownLibrary) {
    try {
      await store.openDir(k.dir);
    } catch {
      missingFor = k;
    }
  }

  /** Points a library on the list at the folder where it is now. */
  async function locateKnown(k: KnownLibrary) {
    try {
      const dir = await libraryPickFolder(`Locate ${k.name}`);
      if (dir) await store.locate(k.dir, dir);
    } catch (e) {
      fail(e);
    }
  }

  async function exportList() {
    const known = $state.snapshot(snap?.known ?? []) as KnownLibrary[];
    if (known.length === 0) {
      onNotice("There are no libraries to put in a list yet.");
      return;
    }
    try {
      const path = await exportText("My Libraries", null, "Export Library List", "Altered Audio library list", "json", packLibraryList(known));
      if (path) onNotice(`Exported a list of ${known.length} ${known.length === 1 ? "library" : "libraries"}. Copy the library folders to the other computer too.`);
    } catch (e) {
      fail(e);
    }
  }

  async function importList(file: File | undefined) {
    if (!file) return;
    try {
      const r = readLibraryList(await file.text());
      if ("error" in r) {
        onNotice(r.error);
        return;
      }
      const has = await pathsExist(r.map((k) => joinPath(k.dir, "library.json")));
      const absent = has.filter((h) => !h).length;
      const added = store.addKnown(r);
      onNotice(
        added === 0
          ? "Those libraries are already on your list."
          : absent === 0
            ? `Added ${added} ${added === 1 ? "library" : "libraries"} to your list.`
            : `Added ${added} ${added === 1 ? "library" : "libraries"} to your list. ${absent} ${absent === 1 ? "folder is" : "folders are"} not on this computer yet. Copy ${absent === 1 ? "it" : "them"} over, then choose ${absent === 1 ? "it" : "each"} from the library list and point to the folder.`,
      );
    } catch (e) {
      fail(e);
    }
  }

  async function openLibraryMenu(e: MouseEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    await refreshMissing();
    libMenu = { x: r.left, y: r.bottom };
  }

  /** Counts unused copied files first and asks before deleting anything. */
  async function cleanUp() {
    if (!active) return;
    const a = active;
    try {
      const n = await libraryCleanUp(a.dir, a.lib, true);
      if (n === 0) {
        onNotice("Nothing to clean up.");
        return;
      }
      confirmClean = { dir: a.dir, count: n };
    } catch (e) {
      fail(e);
    }
  }

  async function doCleanUp() {
    const c = confirmClean;
    confirmClean = null;
    const lib = snap?.libs.find((l) => l.dir === c?.dir)?.lib;
    if (!c || !lib) return;
    try {
      const n = await libraryCleanUp(c.dir, lib, false);
      onNotice(`Deleted ${n} unused audio ${n === 1 ? "file" : "files"} from the library folder.`);
    } catch (e) {
      fail(e);
    }
  }

  function onRowPointer(e: PointerEvent, item: LibraryItem) {
    if (!snap) return;
    if (e.button === 2 && snap.selected.has(item.id)) return;
    if (e.button !== 0 && e.button !== 2) return;
    if (!(e.button === 0 && snap.selected.has(item.id) && !e.ctrlKey && !e.shiftKey)) {
      const next = clickSelection(snap.selected, anchor, item.id, shownIds, { ctrl: e.ctrlKey || e.metaKey, shift: e.shiftKey });
      anchor = next.anchor;
      store.setSelection(next.selected);
    }
    if (e.button === 0) {
      trackBinDrop(e);
      beginPathDrag(
        e,
        router,
        () => store.selectedItems().map(pathOf),
        (n) => (n === 1 ? "1 item" : `${n} items`),
        root ?? undefined,
      );
    }
    list?.focus();
  }

  /** While items are dragged, a bin under the pointer lights up; dropping there files them. */
  function trackBinDrop(e: PointerEvent) {
    const startX = e.clientX;
    const startY = e.clientY;
    const binAt = (x: number, y: number) =>
      (document.elementFromPoint(x, y)?.closest("[data-bin]") as HTMLElement | null)?.dataset.bin ?? null;
    const move = (ev: PointerEvent) => {
      if (Math.abs(ev.clientX - startX) + Math.abs(ev.clientY - startY) < 4) return;
      hoverBin = binAt(ev.clientX, ev.clientY);
    };
    const up = (ev: PointerEvent) => {
      window.removeEventListener("pointermove", move, true);
      window.removeEventListener("pointerup", up, true);
      const picked = store.selectedItems();
      if (artAt(ev.clientX, ev.clientY) && picked.length === 1 && picked[0]!.kind === "image") {
        hoverBin = null;
        void store.setLibraryCover(picked[0]!.id, runner).catch(fail);
        return;
      }
      const bin = hoverBin ?? binAt(ev.clientX, ev.clientY);
      hoverBin = null;
      if (Math.abs(ev.clientX - startX) + Math.abs(ev.clientY - startY) < 4 || !bin || bin === "all") return;
      const ids = store.selectedItems().map((i) => i.id);
      const name = active?.lib.collections.find((c) => c.id === bin)?.name ?? "bin";
      if (ids.length) void store.addToCollection(bin, ids, runner).then(() => onNotice(`Added ${ids.length === 1 ? "1 item" : `${ids.length} items`} to ${name}.`), fail);
    };
    window.addEventListener("pointermove", move, true);
    window.addEventListener("pointerup", up, true);
  }

  function binItems(id: string | null): ContextItem[] {
    const c = active?.lib.collections.find((x) => x.id === id);
    if (!c || !active) return [];
    const i = active.lib.collections.indexOf(c);
    return [
      { kind: "item", label: "Rename Bin...", run: () => ask("Rename Bin", "Bin name", c.name, "Rename", (n) => void store.renameCollection(c.id, n, runner).catch(fail)) },
      { kind: "item", label: "Bin Color...", run: () => (colorFor = { kind: "bin", id: c.id, current: c.color ?? null }) },
      { kind: "item", label: "Move Left", disabled: i === 0, run: () => void store.moveCollection(c.id, i - 1, runner).catch(fail) },
      { kind: "item", label: "Move Right", disabled: i === active.lib.collections.length - 1, run: () => void store.moveCollection(c.id, i + 1, runner).catch(fail) },
      { kind: "sep" },
      { kind: "item", label: "Delete Bin", run: () => void store.deleteCollection(c.id, runner).catch(fail) },
    ];
  }

  function libraryItems(): ContextItem[] {
    const out: ContextItem[] = (snap?.libs ?? []).map((l) => ({
      kind: "item" as const,
      label: l.dir === active?.dir ? `${l.lib.name}  (shown)` : l.lib.name,
      run: () => store.show(l.dir),
    }));
    if (closedKnown.length > 0) {
      out.push({ kind: "sep" });
      for (const k of closedKnown) {
        out.push({ kind: "item", label: missing.has(k.dir) ? `${k.name}  (folder not found)` : k.name, run: () => void openKnown(k) });
      }
    }
    out.push(
      { kind: "sep" },
      { kind: "item", label: "New Show Library...", run: newLibrary },
      { kind: "item", label: "Open Library...", run: () => void openLibrary() },
      { kind: "item", label: "Open Network Library", run: () => void openNetworkLibrary() },
      { kind: "item", label: "Export Network Library...", disabled: !settings.current.networkLibraryPath || exportPct !== null, reason: settings.current.networkLibraryPath ? null : "Connect a folder in Settings > Network Library first.", run: () => void exportNetwork() },
      { kind: "item", label: "Show Network Library Folder", disabled: !settings.current.networkLibraryPath, reason: settings.current.networkLibraryPath ? null : "Connect a folder in Settings > Network Library first.", run: () => void showNetworkFolder() },
      { kind: "item", label: "Download Network Library Files", disabled: !settings.current.networkLibraryPath || downloading, reason: settings.current.networkLibraryPath ? null : "Connect a folder in Settings > Network Library first.", run: () => void downloadNetwork() },
      { kind: "item", label: "Find Libraries in Folder...", run: () => void findLibraries() },
      { kind: "sep" },
      { kind: "item", label: "Export Library List...", run: () => void exportList() },
      { kind: "item", label: "Import Library List...", run: () => listInput?.click() },
    );
    return out;
  }

  /** Plays one item from its row button; a second press stops it. */
  async function previewItem(item: LibraryItem) {
    if (playingId === item.id) {
      await togglePreview();
      return;
    }
    if (playingId) await togglePreview();
    store.setSelection([item.id]);
    try {
      await previewPlay(pathOf(item));
      playingId = item.id;
      clearInterval(poll);
      poll = setInterval(async () => {
        const st = await previewStatus().catch(() => null);
        if (!st?.playing) {
          playingId = null;
          clearInterval(poll);
        }
      }, 150);
    } catch (e) {
      fail(e);
    }
  }

  /** Draws a small waveform of the whole file into a canvas. */
  function miniWave(canvas: HTMLCanvasElement, path: string) {
    let current = path;
    const draw = () => {
      if (!peaks) return;
      const e = peaks.get(current);
      const g = canvas.getContext("2d");
      if (!g) return;
      const dpr = window.devicePixelRatio || 1;
      const w = canvas.clientWidth || 56;
      const h = canvas.clientHeight || 16;
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
      g.setTransform(dpr, 0, 0, dpr, 0, 0);
      g.clearRect(0, 0, w, h);
      // A failed waveform says why on hover instead of staying blank.
      canvas.title = e.status === "error" ? `No waveform: ${e.error ?? "unknown error"}` : "";
      if (e.status === "error") {
        g.fillStyle = getComputedStyle(canvas).getPropertyValue("--danger") || "#d55";
        g.fillRect(0, h / 2 - 1, w, 2);
        return;
      }
      if (e.status !== "ready" || !e.summary) return;
      const ch = e.summary.channels;
      const total = e.summary.length;
      const level = pickLevel(e.levels, total / w);
      if (!level || total <= 0 || level.data.length === 0) {
        canvas.title = `No waveform data (${e.levels.length} levels, length ${total})`;
        return;
      }
      g.fillStyle = getComputedStyle(canvas).color;
      for (let x = 0; x < w; x++) {
        const s0 = (x * total) / w;
        const [lo, hi] = peakRange(level, ch, 0, s0, s0 + total / w);
        const y0 = h / 2 - hi * (h / 2);
        const y1 = h / 2 - lo * (h / 2);
        g.fillRect(x, y0, 1, Math.max(1, y1 - y0));
      }
    };
    const off = peaks?.subscribe(draw);
    draw();
    return {
      update(p: string) {
        current = p;
        draw();
      },
      destroy() {
        off?.();
      },
    };
  }

  function onListKey(e: KeyboardEvent) {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const id = stepSelection(shownIds, anchor, e.key === "ArrowDown" ? 1 : -1);
      if (id) {
        anchor = id;
        store.setSelection([id]);
        list?.querySelector<HTMLElement>(`[data-id="${CSS.escape(id)}"]`)?.scrollIntoView({ block: "nearest" });
      }
    } else if (e.key === " ") {
      e.preventDefault();
      togglePreview();
    } else if (e.key === "Enter") {
      e.preventDefault();
      addSelectedToSession();
    }
  }

  function addSelectedToSession() {
    const paths = store.selectedItems().map(pathOf);
    if (paths.length) onAddToSession(paths);
  }

  async function togglePreview() {
    if (playingId) {
      clearInterval(poll);
      playingId = null;
      await previewStop().catch(fail);
      return;
    }
    if (!single) return;
    try {
      await previewPlay(pathOf(single));
      playingId = single.id;
      clearInterval(poll);
      poll = setInterval(async () => {
        const s = await previewStatus().catch(() => null);
        if (!s?.playing) {
          playingId = null;
          clearInterval(poll);
        }
      }, 150);
    } catch (e) {
      fail(e);
    }
  }

  function duration(i: LibraryItem): string {
    const secs = i.sample_rate > 0 ? i.length / i.sample_rate : 0;
    const m = Math.floor(secs / 60);
    const s = Math.floor(secs % 60);
    return `${m}:${String(s).padStart(2, "0")}`;
  }

  function commit(field: "name" | "tags" | "notes", raw: string) {
    if (!single) return;
    const item = single;
    if (field === "name") {
      const v = raw.trim();
      if (v && v !== item.name) void store.updateItem(item.id, { name: v }, runner).catch(fail);
    } else if (field === "tags") {
      const tags = raw
        .split(",")
        .map((t) => t.trim())
        .filter(Boolean);
      if (tags.join(",") !== item.tags.join(",")) void store.updateItem(item.id, { tags }, runner).catch(fail);
    } else if (raw !== item.notes) {
      void store.updateItem(item.id, { notes: raw }, runner).catch(fail);
    }
  }

  /** Several items selected: adds or removes the typed tags on all of them. */
  function bulkTags(raw: string, mode: "add" | "remove") {
    const tags = parseTags(raw);
    const ids = selectedItems.map((i) => i.id);
    if (tags.length === 0 || ids.length < 2) return;
    const what = mode === "add" ? "Added" : "Removed";
    void store
      .retagItems(ids, mode === "add" ? tags : [], mode === "remove" ? tags : [], runner)
      .then(() => onNotice(`${what} ${tags.length === 1 ? "1 tag" : `${tags.length} tags`} on ${ids.length} items.`), fail);
  }

  function setColor(color: string | null) {
    if (single && single.color !== color) void store.updateItem(single.id, { color }, runner).catch(fail);
  }

  const menuItems = $derived.by((): ContextItem[] => {
    const sel = selectedItems;
    const ids = sel.map((i) => i.id);
    const out: ContextItem[] = [];
    if (active) {
      out.push(
        { kind: "item", label: playingId ? "Stop Preview" : "Preview", run: () => void togglePreview(), disabled: !playingId && !single, shortcut: "Space" },
        { kind: "item", label: "Add to Session", run: addSelectedToSession, disabled: sel.length === 0, shortcut: "Enter" },
        { kind: "sep" },
      );
      for (const c of active.lib.collections) {
        if (c.id === snap?.collection) continue;
        out.push({
          kind: "item",
          label: `Add to Bin: ${c.name}`,
          run: () => void store.addToCollection(c.id, ids, runner).catch(fail),
          disabled: sel.length === 0,
        });
      }
      out.push({
        kind: "item",
        label: "New Bin from Selection...",
        disabled: sel.length === 0,
        run: () =>
          ask("New Bin", "Bin name", "", "Create", (name) =>
            void store.addCollection(name, runner, ids).catch(fail),
          ),
      });
      if (currentCollection) {
        out.push({
          kind: "item",
          label: `Remove from Bin: ${currentCollection.name}`,
          disabled: sel.length === 0,
          run: () => void store.removeFromCollection(currentCollection.id, ids, runner).catch(fail),
        });
      }
      out.push(
        { kind: "item", label: "Remove from Library", disabled: sel.length === 0, shortcut: shortcutFor("edit.delete"), run: () => void store.removeItems(ids, runner).catch(fail) },
        { kind: "item", label: "Add to Network Library", disabled: sel.length === 0 || networkAddBlock() !== null, reason: networkAddBlock(), run: () => void addToNetwork(sel) },
        ...(active && store.isNetwork(active.dir)
          ? (snap?.libs ?? [])
              .filter((l) => !store.isNetwork(l.dir))
              .map((l) => ({ kind: "item" as const, label: `Copy to ${l.lib.name}`, disabled: sel.length === 0, run: () => void copyFromNetwork(sel, l.dir) }))
          : [
              {
                kind: "item" as const,
                label: "Pull from Network Library...",
                disabled: !settings.current.networkLibraryPath,
                reason: settings.current.networkLibraryPath ? null : "Connect a folder in Settings > Network Library first.",
                run: () => void openPull(),
              },
              {
                kind: "item" as const,
                label: "Update from Network Library...",
                disabled: !settings.current.networkLibraryPath,
                reason: settings.current.networkLibraryPath ? null : "Connect a folder in Settings > Network Library first.",
                run: () => void checkNetworkUpdates(),
              },
            ]),
        { kind: "item", label: revealLabel(), disabled: !single, run: () => single && void revealMedia(pathOf(single)).catch(fail) },
        { kind: "sep" },
        { kind: "item", label: "Add Files to Library...", run: () => void pickMediaFiles().then((p) => (p.length ? addFiles(p) : undefined)).catch(fail) },
        { kind: "item", label: "Add Pictures...", run: () => void addPictures() },
        {
          kind: "item",
          label: "New Bin...",
          run: () => ask("New Bin", "Bin name", "", "Create", (name) => void store.addCollection(name, runner).catch(fail)),
        },
      );
      if (currentCollection) {
        const c = currentCollection;
        out.push(
          { kind: "item", label: "Rename Bin...", run: () => ask("Rename Bin", "Bin name", c.name, "Rename", (n) => void store.renameCollection(c.id, n, runner).catch(fail)) },
          { kind: "item", label: "Delete Bin", run: () => void store.deleteCollection(c.id, runner).catch(fail) },
        );
      }
      out.push({ kind: "sep" });
    }
    out.push(
      { kind: "item", label: "New Show Library...", run: newLibrary },
      { kind: "item", label: "Open Library...", run: () => void openLibrary() },
    );
    if (active) {
      const a = active;
      out.push(
        { kind: "item", label: "Rename Library...", run: () => ask("Rename Library", "Library name", a.lib.name, "Rename", (n) => void store.renameLibrary(n, runner).catch(fail)) },
        { kind: "item", label: "Show Color...", run: () => (colorFor = { kind: "show", current: a.lib.color ?? null }) },
        {
          kind: "item",
          label: "Use Selected Picture as Library Cover",
          disabled: !(single && single.kind === "image"),
          reason: "Select one picture in this library first.",
          run: () => single && void store.setLibraryCover(single.id, runner).catch(fail),
        },
        { kind: "item", label: "Remove Library Cover", disabled: !a.lib.cover, run: () => void store.setLibraryCover(null, runner).catch(fail) },
        {
          kind: "item",
          label: "Add Starter Bins",
          disabled: missingStarterBins(a.lib).length === 0,
          run: () => void store.addBins(missingStarterBins(a.lib), runner).catch(fail),
        },
        { kind: "item", label: "Clean Up Library Folder", run: () => void cleanUp() },
        { kind: "item", label: "Close Library", run: () => store.close(a.dir) },
        { kind: "item", label: "Remove Library from List...", run: () => (confirmForget = { dir: a.dir, name: a.lib.name }) },
      );
    }
    return out;
  });

  function openMenu(e: MouseEvent) {
    e.preventDefault();
    menu = { x: e.clientX, y: e.clientY };
  }

  onDestroy(() => {
    clearInterval(poll);
    if (playingId) void previewStop();
  });
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<section class="panel" class:dropping aria-label="Libraries" data-area="libraries" bind:this={root} oncontextmenu={openMenu}>
  {#if exportPct !== null}
    <div class="net-progress" role="status">Exporting Network Library... {exportPct}%</div>
  {/if}
  {#if !snap || snap.libs.length === 0}
    <div class="start">
      <p>Keep intros, beds, promos and legal reads in a library and reuse them in every episode.</p>
      <button type="button" onclick={newLibrary}>New Library...</button>
      <button type="button" onclick={() => void openLibrary()}>Open Library...</button>
      <button type="button" onclick={() => void findLibraries()}>Find Libraries...</button>
      <button type="button" onclick={() => listInput?.click()}>Import Library List...</button>
      {#each closedKnown as k (k.dir)}
        <button type="button" onclick={() => void openKnown(k)}>Reopen {k.name}</button>
      {/each}
    </div>
  {:else}
    {@const lib = active?.lib}
    {@const badge = lib?.color ?? (lib ? defaultColor(lib.name) : "--clip-2")}
    {@const coverItem = lib?.cover ? (lib.items.find((i) => i.id === lib.cover && i.kind === "image") ?? null) : null}
    <header class="show">
      <button
        type="button"
        class="badge"
        class:has-cover={coverItem !== null}
        style:background="var({badge})"
        data-art
        title="The library's picture and color. A picture can be dropped here"
        aria-label="Library picture and color"
        onclick={(e) => lib && (artMenu = { x: e.clientX, y: e.clientY })}
        >{#if coverItem}{#key pathOf(coverItem)}<span class="cover" use:thumb={pathOf(coverItem)}>{#if thumbs[pathOf(coverItem)]}<img src={thumbs[pathOf(coverItem)]} alt="" draggable="false" />{/if}</span>{/key}{:else}{initials(lib?.name ?? "")}{/if}</button
      >
      <button
        type="button"
        class="title"
        title="Switch library"
        onclick={(e) => void openLibraryMenu(e)}
      >
        <span class="name">{lib?.name ?? "No library"}</span>
        <span class="sub">{lib ? `${lib.items.length} ${lib.items.length === 1 ? "item" : "items"} · ${lib.collections.length} ${lib.collections.length === 1 ? "bin" : "bins"}` : ""}</span>
        <svg class="caret" viewBox="0 0 16 16" aria-hidden="true"><path d="M4 6l4 4 4-4" fill="none" stroke="currentColor" stroke-width="1.5" /></svg>
      </button>
      <button type="button" class="tool" title="Library menu" aria-label="Library menu" onclick={(e) => {
        const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
        menu = { x: r.left, y: r.bottom };
      }}>
        <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="3.5" r="1.3" /><circle cx="8" cy="8" r="1.3" /><circle cx="8" cy="12.5" r="1.3" /></svg>
      </button>
    </header>

    <div class="bar">
      <input type="search" placeholder="Search name, tag, note" aria-label="Search library" bind:value={query} />
      <button type="button" class="tool" class:on={view.filter !== "all"} title="Filter" aria-label="Filter" onclick={(e) => openViewMenu(e, "filter")}>
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M2 3h12l-4.5 5.5V13l-3-1.5V8.5z" /></svg>
      </button>
      <button type="button" class="tool" title="Group by" aria-label="Group by" onclick={(e) => openViewMenu(e, "group")}>
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M2 3h12v2H2zM2 7h12v2H2zM2 11h8v2H2z" /></svg>
      </button>
      <button type="button" class="tool" title="Sort by" aria-label="Sort by" onclick={(e) => openViewMenu(e, "sort")}>
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M4 2v10l-2-2-1 1 4 4 4-4-1-1-2 2V2zM10 3h5v2h-5zM10 7h4v2h-4zM10 11h3v2h-3z" /></svg>
      </button>
      <button
        type="button"
        class="tool"
        title={view.view === "list" ? "Show as tiles" : "Show as list"}
        aria-label={view.view === "list" ? "Show as tiles" : "Show as list"}
        onclick={switchTiles}
      >
        {#if view.view === "list"}
          <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M2 2h5v5H2zM9 2h5v5H9zM2 9h5v5H2zM9 9h5v5H9z" /></svg>
        {:else}
          <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M2 3h12v2H2zM2 7h12v2H2zM2 11h12v2H2z" /></svg>
        {/if}
      </button>
      <button
        type="button"
        class="tool"
        title="New bin"
        aria-label="New bin"
        onclick={() => ask("New Bin", "Bin name", "", "Create", (name) => void store.addCollection(name, runner).catch(fail))}
      >
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M7 2h2v5h5v2H9v5H7V9H2V7h5z" /></svg>
      </button>
    </div>

    <div
      class="rows"
      role="listbox"
      aria-label="Library items"
      aria-multiselectable="true"
      tabindex="0"
      bind:this={list}
      onkeydown={onListKey}
    >
      {#each sections as sec (sec.id)}
        {@const folded = folds.includes(sec.id)}
        <div class="section" class:target={sec.bin !== null && hoverBin === sec.bin}>
          <button
            type="button"
            class="shead"
            data-bin={sec.bin ?? undefined}
            aria-expanded={!folded}
            onclick={() => setView(toggleSection(view, sec.id, folded))}
            oncontextmenu={(e) => sectionMenu(e, sec.bin)}
          >
            <svg class="chev" class:folded viewBox="0 0 16 16" aria-hidden="true"><path d="M4 6l4 4 4-4" fill="none" stroke="currentColor" stroke-width="1.5" /></svg>
            <i style:background={sec.color ? `var(${sec.color})` : "var(--text-faint)"}></i>
            <span class="sname">{sec.name}</span>
            <span class="count">{sec.items.length}</span>
          </button>
          {#if !folded}
            <div class={view.view === "grid" ? "grid" : "stack"}>
              {#each sec.items as it (it.id)}
                {@const inBins = active ? binsOf(active.lib, it.id) : []}
                {@const stripe = it.color ?? inBins.find((b) => b.color)?.color ?? null}
                {@const isImg = it.kind === "image"}
                <div
                  class={view.view === "grid" ? "tile" : "row"}
                  role="option"
                  tabindex="-1"
                  aria-selected={snap.selected.has(it.id)}
                  data-id={it.id}
                  title={menu ? undefined : [it.name, inBins.length ? `Bins: ${inBins.map((b) => b.name).join(", ")}` : "", it.tags.length ? `Tags: ${it.tags.join(", ")}` : "", it.notes].filter(Boolean).join("\n")}
                  onpointerdown={(e) => onRowPointer(e, it)}
                  ondblclick={() => onAddToSession([pathOf(it)])}
                >
                  <span class="stripe" style:background={stripe ? `var(${stripe})` : "transparent"}></span>
                  {#if view.view === "grid"}
                    <span class="art">
                      {#if isImg}
                        {#key pathOf(it)}<span class="pic" use:thumb={pathOf(it)}>{#if thumbs[pathOf(it)]}<img src={thumbs[pathOf(it)]} alt="" draggable="false" />{/if}</span>{/key}
                      {:else}
                        {#if peaks}<canvas class="wave big" use:miniWave={pathOf(it)} aria-hidden="true"></canvas>{/if}
                        <button
                          type="button"
                          class="play"
                          class:on={playingId === it.id}
                          aria-label={playingId === it.id ? "Stop preview" : "Preview"}
                          onpointerdown={(e) => e.stopPropagation()}
                          onclick={(e) => {
                            e.stopPropagation();
                            void previewItem(it);
                          }}
                        >
                          {#if playingId === it.id}
                            <svg viewBox="0 0 16 16" aria-hidden="true"><rect x="4" y="4" width="8" height="8" /></svg>
                          {:else}
                            <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M5 3.5v9l7-4.5z" /></svg>
                          {/if}
                        </button>
                      {/if}
                    </span>
                    <span class="cap" class:playing={playingId === it.id}>{it.name}</span>
                  {:else}
                    {#if isImg}
                      <span class="pic small" use:thumb={pathOf(it)}>{#if thumbs[pathOf(it)]}<img src={thumbs[pathOf(it)]} alt="" draggable="false" />{/if}</span>
                    {:else}
                      <button
                        type="button"
                        class="play"
                        class:on={playingId === it.id}
                        aria-label={playingId === it.id ? "Stop preview" : "Preview"}
                        onpointerdown={(e) => e.stopPropagation()}
                        onclick={(e) => {
                          e.stopPropagation();
                          void previewItem(it);
                        }}
                      >
                        {#if playingId === it.id}
                          <svg viewBox="0 0 16 16" aria-hidden="true"><rect x="4" y="4" width="8" height="8" /></svg>
                        {:else}
                          <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M5 3.5v9l7-4.5z" /></svg>
                        {/if}
                      </button>
                    {/if}
                    <span class="text">
                      <span class="name" class:playing={playingId === it.id}>{it.name}</span>
                      {#if inBins.length > 0 || it.tags.length > 0}
                        <span class="tags">
                          {#each inBins as b (b.id)}<span class="dot" style:background={b.color ? `var(${b.color})` : "var(--text-faint)"} title={b.name}></span>{/each}
                          {#if it.tags.length}<span class="tag">{it.tags.slice(0, 2).join(" · ")}</span>{/if}
                        </span>
                      {/if}
                    </span>
                    {#if isImg}
                      <span class="dur">{it.width} × {it.height}</span>
                    {:else}
                      {#if peaks}<canvas class="wave" use:miniWave={pathOf(it)} aria-hidden="true"></canvas>{/if}
                      <span class="dur">{duration(it)}</span>
                    {/if}
                  {/if}
                </div>
              {/each}
              {#if sec.items.length === 0}
                <p class="hint">{sec.bin ? "Empty. Drag items onto this bin's name." : "Nothing here."}</p>
              {/if}
            </div>
          {/if}
        </div>
      {/each}
      {#if shown.length === 0}
        <p class="empty">
          {#if busy}Adding...{:else if query}Nothing matches.{:else}Drop audio files or pictures here to copy them into this library.{/if}
        </p>
      {/if}
      {#if lib && lib.collections.length === 0}
        <button type="button" class="starter" onclick={() => void store.addBins(missingStarterBins(lib), runner).catch(fail)}>Add starter bins</button>
      {/if}
    </div>

    {#if single || selectedItems.length > 1}
      <button type="button" class="details-toggle" aria-expanded={detailsOpen} onclick={toggleDetails} title={detailsOpen ? "Hide the details under the list" : "Show the details under the list"}>
        <span aria-hidden="true">{detailsOpen ? "\u25BE" : "\u25B8"}</span> Details
      </button>
    {/if}
    {#if selectedItems.length > 1 && detailsOpen}
      <div class="details">
        <div class="meta">{selectedItems.length} items selected</div>
        <input
          class="field"
          type="text"
          aria-label="Add tags to the selected items"
          placeholder="Add tags to all, comma separated"
          onchange={(e) => {
            bulkTags(e.currentTarget.value, "add");
            e.currentTarget.value = "";
          }}
        />
        <input
          class="field"
          type="text"
          aria-label="Remove tags from the selected items"
          placeholder="Remove tags from all, comma separated"
          onchange={(e) => {
            bulkTags(e.currentTarget.value, "remove");
            e.currentTarget.value = "";
          }}
        />
      </div>
    {/if}
    {#if single && detailsOpen}
      {#key single.id}
        <div class="details">
          <input class="field" type="text" aria-label="Item name" value={single.name} onchange={(e) => commit("name", e.currentTarget.value)} />
          <input
            class="field"
            type="text"
            aria-label="Tags"
            placeholder="Tags, comma separated"
            value={single.tags.join(", ")}
            onchange={(e) => commit("tags", e.currentTarget.value)}
          />
          <textarea class="field" rows="2" aria-label="Notes" placeholder="Notes" value={single.notes} onchange={(e) => commit("notes", e.currentTarget.value)}></textarea>
          <div class="colors" role="radiogroup" aria-label="Color">
            <button type="button" class="chip none" role="radio" aria-checked={!single.color} aria-label="No color" onclick={() => setColor(null)}></button>
            {#each COLORS as c (c)}
              <button type="button" class="chip" role="radio" aria-checked={single.color === c} aria-label="Color" style:background="var({c})" onclick={() => setColor(c)}></button>
            {/each}
          </div>
          {#if active && active.lib.collections.length > 0}
            {@const it = single}
            <div class="binset" aria-label="Bins for this item">
              {#each active.lib.collections as c (c.id)}
                {@const inBin = c.items.includes(it.id)}
                <button
                  type="button"
                  class="binchip"
                  class:on={inBin}
                  aria-pressed={inBin}
                  onclick={() =>
                    void (inBin ? store.removeFromCollection(c.id, [it.id], runner) : store.addToCollection(c.id, [it.id], runner)).catch(fail)}
                >
                  <i style:background={c.color ? `var(${c.color})` : "var(--text-faint)"}></i>{c.name}
                </button>
              {/each}
            </div>
          {/if}
          <div class="meta">
            {#if single.kind === "image"}
              {single.width} × {single.height} px{single.copied ? "" : ", linked"}
            {:else}
              {single.sample_rate.toLocaleString("en-US")} Hz, {formatChannels(single.channels)}{single.copied ? "" : ", linked"}
            {/if}
          </div>
        </div>
      {/key}
    {/if}
  {/if}

  {#if dropping}
    <div class="dropzone" aria-hidden="true">{active ? `Add to ${hoverBin ? (active.lib.collections.find((c) => c.id === hoverBin)?.name ?? active.lib.name) : active.lib.name}` : "Create a library first"}</div>
  {/if}
</section>

{#if menu}
  <ContextMenu x={menu.x} y={menu.y} items={menuItems} onClose={() => (menu = null)} />
{/if}

{#if confirmClean}
  <ChoiceDialog
    title="Clean Up Library Folder"
    message={`Delete ${confirmClean.count} audio ${confirmClean.count === 1 ? "file" : "files"} in this library's audio folder that no item uses? This cannot be undone. Other files are never touched.`}
    buttons={[
      { label: "Delete", value: "yes", primary: true },
      { label: "Cancel", value: "no" },
    ]}
    onChoose={(v) => (v === "yes" ? void doCleanUp() : (confirmClean = null))}
  />
{/if}

{#if confirmForget}
  <ChoiceDialog
    title="Remove Library from List"
    message={`Remove "${confirmForget.name}" from your library list? Nothing is deleted. The folder and its files stay at ${confirmForget.dir}. To bring it back, use Open Library or Find Libraries and pick that folder.`}
    buttons={[
      { label: "Remove from List", value: "yes", primary: true },
      { label: "Cancel", value: "no" },
    ]}
    onChoose={(v) => {
      const c = confirmForget;
      confirmForget = null;
      if (v === "yes" && c) store.forget(c.dir);
    }}
  />
{/if}

{#if missingFor}
  <ChoiceDialog
    title="Library Folder Not Found"
    message={`${missingFor.name} is not at ${missingFor.dir} any more. If the folder moved, point to where it is now. Or take it off your list; no files are touched either way.`}
    buttons={[
      { label: "Locate Folder...", value: "locate", primary: true },
      { label: "Remove from List", value: "remove" },
      { label: "Cancel", value: "no" },
    ]}
    onChoose={(v) => {
      const k = missingFor;
      missingFor = null;
      if (!k) return;
      if (v === "locate") void locateKnown(k);
      else if (v === "remove") store.forget(k.dir);
    }}
  />
{/if}

<input type="file" accept=".json" class="hidden" bind:this={listInput} onchange={(e) => { void importList(e.currentTarget.files?.[0]); e.currentTarget.value = ""; }} />

{#if libMenu}
  <ContextMenu x={libMenu.x} y={libMenu.y} items={libraryItems()} onClose={() => (libMenu = null)} />
{/if}

{#if artMenu}
  <ContextMenu x={artMenu.x} y={artMenu.y} items={artItems()} onClose={() => (artMenu = null)} />
{/if}

{#if viewMenu}
  <ContextMenu x={viewMenu.x} y={viewMenu.y} items={viewMenuItems} onClose={() => (viewMenu = null)} />
{/if}

{#if binMenu}
  <ContextMenu x={binMenu.x} y={binMenu.y} items={binItems(binMenu.id)} onClose={() => (binMenu = null)} />
{/if}

{#if colorFor}
  <ClipColorDialog
    title={colorFor.kind === "bin" ? "Bin Color" : "Show Color"}
    noneLabel={colorFor.kind === "bin" ? "No Color" : "Automatic"}
    current={colorFor.current}
    onDone={(c) => {
      const target = colorFor;
      colorFor = null;
      if (!target || c === null) return;
      const value = c === "" ? null : c;
      if (target.kind === "bin") void store.setCollectionColor(target.id, value, runner).catch(fail);
      else void store.setLibraryColor(value, runner).catch(fail);
    }}
  />
{/if}

{#if updateAsk}
  <NetworkUpdateDialog updates={updateAsk} onDone={(c) => void applyNetworkUpdates(c)} />
{/if}

{#if pullAsk && active}
  <NetworkPullDialog
    choices={pullAsk}
    into={active.lib.name}
    onDone={(items) => {
      const into = active?.dir;
      pullAsk = null;
      if (items && into) void copyFromNetwork(items, into);
    }}
  />
{/if}

{#if prompt}
  <PromptDialog
    title={prompt.title}
    label={prompt.label}
    value={prompt.value}
    confirm={prompt.confirm}
    onDone={(v) => {
      const done = prompt?.done;
      prompt = null;
      if (v && done) done(v);
    }}
  />
{/if}

<style>
  .panel {
    position: relative;
    display: flex;
    flex-direction: column;
    height: 100%;
    min-width: 0;
    overflow: hidden;
    background: var(--surface-1);
  }

  .start {
    display: grid;
    gap: 8px;
    padding: 14px 10px;
    color: var(--text-dim);
    text-align: center;
  }

  .start p {
    margin: 0 0 4px;
    font-size: var(--font-size-small);
  }

  .bar {
    display: flex;
    gap: 3px;
    align-items: center;
    padding: 3px 4px;
    border-bottom: 1px solid var(--border);
  }

  input[type="search"],
  .field {
    flex: 1;
    min-width: 0;
    height: 20px;
    padding: 0 5px;
    border: 1px solid var(--border);
    border-radius: 2px;
    background: var(--surface-0);
    color: var(--text);
    font: inherit;
  }

  textarea.field {
    height: auto;
    padding: 3px 5px;
    resize: none;
  }

  input:focus,
  textarea:focus {
    border-color: var(--accent-dim);
    outline: none;
  }

  .tool {
    display: grid;
    flex: none;
    place-items: center;
    width: 22px;
    height: 20px;
    padding: 0;
    border: 1px solid transparent;
    border-radius: 2px;
    background: none;
    color: var(--text-dim);
  }

  .tool svg {
    width: 13px;
    height: 13px;
    fill: currentColor;
  }

  .tool:hover {
    border-color: var(--border-strong);
    color: var(--text);
  }

  .start button {
    height: 22px;
    border: 1px solid var(--border-strong);
    border-radius: 2px;
    background: var(--surface-3);
    color: var(--text);
    font: inherit;
  }

  .start button:hover {
    border-color: var(--accent);
  }

  .rows {
    flex: 1;
    min-height: 64px;
    overflow: auto;
    outline: none;
  }

  .row {
    display: grid;
    grid-template-columns: 3px 18px minmax(0, 1fr) 56px auto;
    gap: 6px;
    align-items: center;
    min-height: 30px;
    padding-right: 8px;
    border-bottom: 1px solid var(--surface-0);
    color: var(--text-dim);
    cursor: default;
    user-select: none;
  }

  .row:hover {
    background: var(--surface-2);
  }

  .row[aria-selected="true"] {
    background: var(--accent-dim);
    color: #e6f2fc;
  }

  .stripe {
    align-self: stretch;
  }

  .play {
    display: grid;
    place-items: center;
    width: 18px;
    height: 18px;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: var(--surface-3);
    color: var(--text-dim);
    opacity: 0;
    cursor: pointer;
  }

  .play svg {
    width: 9px;
    height: 9px;
    fill: currentColor;
  }

  .row:hover .play,
  .row[aria-selected="true"] .play,
  .play.on {
    opacity: 1;
  }

  .play:hover,
  .play.on {
    background: var(--accent);
    color: #fff;
  }

  .text {
    display: grid;
    gap: 1px;
    min-width: 0;
  }

  .name {
    overflow: hidden;
    color: var(--text);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .row[aria-selected="true"] .name {
    color: #fff;
  }

  .name.playing,
  .row[aria-selected="true"] .name.playing {
    color: var(--playhead);
  }

  .tags {
    display: flex;
    gap: 3px;
    align-items: center;
    min-width: 0;
    overflow: hidden;
    font-size: 10px;
    white-space: nowrap;
  }

  .dot {
    flex: none;
    width: 6px;
    height: 6px;
    border-radius: 50%;
  }

  .tag {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .wave {
    width: 56px;
    height: 16px;
    color: var(--clip-2);
    opacity: 0.85;
  }

  .row[aria-selected="true"] .wave {
    color: #cfe6fb;
  }

  .dur {
    font-family: var(--font-mono);
    font-size: var(--font-size-small);
  }

  /* Show header: color badge with initials, name and counts, switcher. */
  .show {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 8px 6px 6px 8px;
  }

  .badge {
    flex: none;
    width: 30px;
    height: 30px;
    padding: 0;
    border: 0;
    border-radius: 6px;
    color: #101012;
    font: inherit;
    font-size: 12px;
    font-weight: 700;
    letter-spacing: 0.03em;
    cursor: pointer;
  }

  .badge.has-cover {
    width: 40px;
    height: 40px;
    overflow: hidden;
  }

  .badge .cover,
  .badge .cover img {
    display: block;
    width: 100%;
    height: 100%;
  }

  .badge .cover img {
    object-fit: cover;
  }

  .title {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    flex: 1;
    min-width: 0;
    padding: 2px 4px;
    border: 0;
    border-radius: 3px;
    background: none;
    color: var(--text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .title:hover {
    background: var(--surface-2);
  }

  .title .name {
    font-weight: 600;
  }

  .title .sub {
    grid-row: 2;
    color: var(--text-faint);
    font-size: 10px;
  }

  .caret {
    grid-row: 1 / 3;
    grid-column: 2;
    align-self: center;
    width: 12px;
    height: 12px;
    color: var(--text-dim);
  }

  /* Sections: one per bin, folded by its header. */
  .section {
    border-bottom: 1px solid var(--border);
  }

  .section.target {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }

  .shead {
    display: flex;
    gap: 6px;
    align-items: center;
    width: 100%;
    height: 22px;
    padding: 0 6px;
    border: 0;
    background: var(--surface-2);
    color: var(--text);
    font: inherit;
    font-weight: 600;
    text-align: left;
  }

  .shead:hover {
    background: var(--surface-3);
  }

  .shead i {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 50%;
  }

  .shead .sname {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .shead .count {
    color: var(--text-dim);
    font-weight: 400;
  }

  .chev {
    flex: none;
    width: 10px;
    height: 10px;
  }

  .chev.folded {
    transform: rotate(-90deg);
  }

  .hint {
    margin: 0;
    padding: 4px 10px;
    color: var(--text-dim);
    font-size: 11px;
  }

  .starter {
    margin: 8px;
    height: 22px;
    border: 1px dashed var(--border-strong);
    border-radius: 2px;
    background: none;
    color: var(--text-dim);
    font: inherit;
  }

  .tool.on {
    color: var(--accent);
  }

  /* Tiles */
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(84px, 1fr));
    gap: 6px;
    padding: 6px;
  }

  .tile {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding: 3px;
    border: 1px solid transparent;
    border-radius: 3px;
    cursor: default;
  }

  .tile:hover {
    background: var(--surface-2);
  }

  .tile[aria-selected="true"] {
    border-color: var(--accent);
    background: var(--surface-3);
  }

  .tile .stripe {
    position: absolute;
    inset: 0 auto 0 0;
    width: 3px;
  }

  .art {
    position: relative;
    display: grid;
    place-items: center;
    aspect-ratio: 1;
    overflow: hidden;
    border-radius: 2px;
    background: var(--surface-1);
    color: var(--text-dim);
  }

  .art .wave.big {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }

  .art .play {
    position: relative;
  }

  .pic {
    display: grid;
    place-items: center;
    width: 100%;
    height: 100%;
    background: repeating-conic-gradient(var(--surface-2) 0% 25%, var(--surface-1) 0% 50%) 0 0 / 10px 10px;
  }

  .pic img {
    max-width: 100%;
    max-height: 100%;
    object-fit: contain;
    pointer-events: none;
  }

  .pic.small {
    flex: none;
    width: 22px;
    height: 22px;
    border-radius: 2px;
  }

  .cap {
    overflow: hidden;
    font-size: 11px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .cap.playing {
    color: var(--accent);
  }

  /* Bin membership toggles in the details area. */
  .binset {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }

  .binchip {
    display: inline-flex;
    gap: 4px;
    align-items: center;
    height: 20px;
    padding: 0 7px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: none;
    color: var(--text-faint);
    font: inherit;
    font-size: 10px;
    cursor: pointer;
  }

  .binchip i {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    opacity: 0.5;
  }

  .binchip.on {
    border-color: var(--border-strong);
    background: var(--surface-3);
    color: var(--text);
  }

  .binchip.on i {
    opacity: 1;
  }

  .net-progress {
    padding: 4px 8px;
    font-size: 12px;
    color: var(--text-dim, #aaa);
  }

  .empty {
    margin: 0;
    padding: 14px 10px;
    color: var(--text-faint);
    font-size: var(--font-size-small);
    text-align: center;
  }

  .details-toggle {
    flex: none;
    padding: 2px 8px;
    border: 0;
    border-top: 1px solid var(--border);
    background: transparent;
    color: var(--text-dim);
    font: inherit;
    font-size: var(--font-size-small);
    text-align: left;
    cursor: pointer;
  }

  .details-toggle:hover {
    color: var(--text);
  }

  .details {
    display: grid;
    flex: 0 1 auto;
    gap: 3px;
    max-height: 45%;
    padding: 4px;
    overflow: auto;
    border-top: 1px solid var(--border);
  }

  .colors {
    display: flex;
    gap: 4px;
    padding: 2px 0;
  }

  .chip {
    width: 14px;
    height: 14px;
    padding: 0;
    border: 1px solid var(--border-strong);
    border-radius: 2px;
  }

  .chip[aria-checked="true"] {
    outline: 1px solid var(--text);
    outline-offset: 1px;
  }

  .chip.none {
    background: linear-gradient(135deg, transparent 45%, var(--danger) 45%, var(--danger) 55%, transparent 55%);
  }

  .meta {
    color: var(--text-faint);
    font-size: var(--font-size-small);
  }

  .dropzone {
    position: absolute;
    inset: 2px;
    display: grid;
    place-items: center;
    padding: 8px;
    border: 2px dashed var(--accent);
    background: rgba(63, 169, 245, 0.12);
    color: var(--text);
    font-weight: 600;
    text-align: center;
    pointer-events: none;
  }
  .hidden {
    display: none;
  }
</style>
