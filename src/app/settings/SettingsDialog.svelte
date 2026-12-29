<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) The GeekCast Radio Network, LLC.
  This file is part of Altered Audio Editor.

  Edit > Settings: every app setting on one dialog, page by page. The
  whole dialog is one draft: OK applies it, Cancel or Escape drops it.
  Only settings the app acts on are listed. A setting is added with the
  feature that uses it, never shown greyed out ahead of time.
-->
<script lang="ts">
  import { cacheInfo, cacheClearPeaks, cacheClearUnused, cacheSetFolder, libraryPickFolder, openSoundSettings, type CacheInfo } from "../core";
  import { asioInputName, rememberAsioInputs } from "../asio-names";
  import { asioControlPanel, asioDetails, asioSetRate, audioDriver, audioInputs, audioOutputs, outputChannels, videoBuiltInAvailable, type AsioDetails, type AudioDriver, type AudioInput } from "../core";
  import { keepLast } from "./device-cache";
  import { themeFromText, themeToText } from "./theme-file";
  import { themeOpen, themeSave, revealMedia, videoLogPath, videoSetLog } from "../core";
  import { tick } from "svelte";
  import { assistantCompanion, assistantStatus, networkLibraryCreate, networkLibraryImport, networkLibraryPickExport, networkLibraryScan, type AssistantStatus, type NetworkLibraryScan } from "../core";
  import { setupLines } from "../assistant/setup-lines";
  import BackupPage from "./BackupPage.svelte";
  import MusicRemoverPage from "./MusicRemoverPage.svelte";
  import { SETTINGS_INDEX } from "./search-index";
  import { clearMatches, markMatches, searchSettings, words } from "./search";
  import InfoTip from "../InfoTip.svelte";
  import { BROADCAST_REGIONS, targetsFor } from "../loudness";
  import { DEFAULT_SETTINGS, METER_RANGES, NO_COLORS, TEXT_SIZES, TIMECODE_RATES, type AppColors } from "../../stores/settings";
  import { cleanDraft, LATER_PAGES, PAGES, sizeText, type Page, type SettingsDraft } from "./pages";
  import { prefs } from "../../stores/prefs";
  import { NATIVE_UI_KEY, nativeUiOn, RUST_RULES_KEY, rustRulesChoice } from "../experimental";
  import { openNativeUi } from "../core";

  // The experimental switch saves the moment it is changed (it is read when the program starts),
  // not with OK.
  // svelte-ignore state_referenced_locally
  let nativeUi = $state(nativeUiOn(prefs));
  // svelte-ignore state_referenced_locally
  let rustRules = $state(rustRulesChoice(prefs));

  interface Props {
    initial: SettingsDraft;
    page?: Page;
    onApply: (d: SettingsDraft) => void;
    onNotice?: (m: string) => void;
    /** Saved sessions the app remembers, so their files are never cleared. */
    recentSessions?: () => string[];
    onClose: () => void;
  }

  const { initial, page: startPage = "General", onApply, onNotice = () => {}, recentSessions = () => [], onClose }: Props = $props();

  // svelte-ignore state_referenced_locally
  let d = $state<SettingsDraft>($state.snapshot(initial) as SettingsDraft);
  // svelte-ignore state_referenced_locally
  let page = $state<Page>(startPage);

  // Search: the pages that have the words, each with a stretch of its text; the words are painted on the page.
  let query = $state("");
  const hits = $derived(searchSettings(SETTINGS_INDEX, query));
  let pageEl = $state<HTMLElement | null>(null);
  $effect(() => {
    void page;
    const ws = words(query);
    let stale = false;
    void tick().then(() => {
      if (!stale) markMatches(pageEl, ws);
    });
    return () => {
      stale = true;
      clearMatches();
    };
  });

  let outputs = $state<{ name: string; isDefault: boolean }[] | null>(null);
  let inputs = $state<AudioInput[] | null>(null);
  let driver = $state<AudioDriver | null>(null);
  // The driver's own details (real channel names, rates, buffer range, latency), read on request.
  let asioPick = $state("");
  let asioInfo = $state<(AsioDetails & { driver: string }) | null>(null);
  let asioBusy = $state(false);
  let asioNote = $state("");
  const asioDriverName = () => (driver?.drivers.includes(asioPick) ? asioPick : driver?.drivers.includes(d.app.output ?? "") ? (d.app.output as string) : (driver?.drivers[0] ?? ""));
  async function asioRun(job: (name: string) => Promise<string | void>) {
    const name = asioDriverName();
    if (!name || asioBusy) return;
    asioBusy = true;
    asioNote = "";
    try {
      const note = await job(name);
      if (note) asioNote = note;
    } catch (e) {
      asioNote = String(e);
    } finally {
      asioBusy = false;
    }
  }
  const readAsio = () =>
    asioRun(async (name) => {
      asioInfo = { ...(await asioDetails(name)), driver: name };
      rememberAsioInputs(name, asioInfo.inputs);
    });
  const setAsioRate = (rate: number) =>
    asioRun(async (name) => {
      const got = await asioSetRate(name, rate);
      asioInfo = { ...(await asioDetails(name)), driver: name };
      return got === rate ? `The driver now runs at ${rate.toLocaleString("en-US")} Hz. It applies from the next playback or recording.` : `The driver reports ${got.toLocaleString("en-US")} Hz.`;
    });
  const openAsioPanel = () => asioRun(async (name) => { await asioControlPanel(name); return "The driver's own window should be open. If it is not, it may be behind this one."; });
  /** A channel's own name from the driver, when it was read; otherwise its number. */
  const asioChannel = (dev: string, c: number) => asioInputName(dev, c);
  const asioMs = (frames: number, rate: number | null) => `${Math.round((frames / (rate ?? 48000)) * 1000 * 10) / 10} ms`;
  const systemDriverName = () => (navigator.userAgent.includes("Windows") ? "WASAPI" : navigator.userAgent.includes("Mac") ? "Core Audio" : "ALSA");
  let cache = $state<CacheInfo | null>(null);
  // Channel Routing: the device's outputs, and every speaker name a 3D Space layout uses.
  let outCount = $state<number | null>(null);
  // Whether this build has the built-in video decoder; null until asked.
  let videoBuiltIn = $state<boolean | null>(null);
  /** Both sides of the stereo mix go to one output. */
  const monoOut = $derived(d.app.outputPair[0] === d.app.outputPair[1]);
  const outs = $derived(Array.from({ length: Math.max(outCount ?? 0, 2, d.app.outputPair[0] + 1, d.app.outputPair[1] + 1, ...Object.values(d.app.speakerOutputs).map((v) => v + 1)) }, (_, i) => i));
  const SPEAKER_NAMES = ["L", "R", "C", "LFE", "Ls", "Rs", "Lrs", "Rrs", "Lss", "Rss", "Ltm", "Rtm", "Ltf", "Rtf", "Ltr", "Rtr"];
  let busy = $state(false);
  // Device lookups run one after another, never together: a driver that
  // misbehaves under parallel calls can no longer take the app down.
  let devicesLoading = false;
  let devicesStale = $state(false);
  // ASIO found its drivers but opened none: ask again a couple of times by
  // itself, since the driver may only be letting go of an earlier run.
  let autoTries = 0;
  async function loadDevices() {
    if (devicesLoading) return;
    devicesLoading = true;
    try {
      const asio = d.app.driver === "asio";
      driver = await audioDriver().catch(() => ({ asioBuilt: false, asio: false, drivers: [] }));
      const o = keepLast(`out:${asio}`, await audioOutputs(asio).catch(() => []));
      const i = keepLast(`in:${asio}`, await audioInputs(asio).catch(() => []));
      outputs = o.list;
      inputs = i.list;
      devicesStale = o.stale || i.stale;
    } finally {
      devicesLoading = false;
    }
    if (d.app.driver === "asio" && (driver?.drivers.length ?? 0) > 0 && ((outputs?.length ?? 0) === 0 || (inputs?.length ?? 0) === 0) && autoTries < 2) {
      autoTries += 1;
      setTimeout(() => {
        if (page === "Audio Devices") void loadDevices();
      }, 2000);
    }
  }
  function refreshDevices() {
    autoTries = 0;
    outputs = null;
    inputs = null;
  }
  $effect(() => {
    if (page === "Audio Devices" && (outputs === null || inputs === null || driver === null)) void loadDevices();
    if (page === "Cache and Files" && cache === null) void refreshCache();
    if (page === "Video" && videoBuiltIn === null) void videoBuiltInAvailable().then((v) => (videoBuiltIn = v), () => (videoBuiltIn = false));
    if (page === "Channel Routing" && outCount === null) void outputChannels().then((n) => (outCount = n), () => (outCount = 0));
  });
  async function refreshCache() {
    cache = await cacheInfo().catch(() => null);
  }
  async function chooseCacheFolder(reset: boolean) {
    busy = true;
    try {
      const dir = reset ? null : await libraryPickFolder("Choose a folder for working files");
      if (!reset && !dir) return;
      await cacheSetFolder(dir);
      await refreshCache();
      onNotice("Working files will go to the new folder from now on. Waveform drawings are rebuilt as files are shown.");
    } catch (e) {
      onNotice(String(e));
    } finally {
      busy = false;
    }
  }
  async function clearPeaks() {
    busy = true;
    try {
      const freed = await cacheClearPeaks();
      onNotice(`Cleared ${sizeText(freed)} of waveform drawings. They are rebuilt as files are shown.`);
      await refreshCache();
    } finally {
      busy = false;
    }
  }

  let confirmUnused = $state(false);
  let confirmAll = $state(false);
  async function clearUnused() {
    if (!confirmUnused) {
      confirmUnused = true;
      return;
    }
    confirmUnused = false;
    busy = true;
    try {
      const freed = await cacheClearUnused(recentSessions());
      onNotice(freed > 0 ? `Cleared ${sizeText(freed)} of unused edit results.` : "No unused edit results were found.");
      await refreshCache();
    } catch (e) {
      onNotice(String(e));
    } finally {
      busy = false;
    }
  }

  async function clearEverything() {
    if (!confirmAll) {
      confirmAll = true;
      return;
    }
    confirmAll = false;
    busy = true;
    try {
      const freed = await cacheClearUnused(recentSessions(), "everything");
      onNotice(freed > 0 ? `Cleared ${sizeText(freed)} from the cache.` : "Nothing in the cache was free to clear.");
      await refreshCache();
    } catch (e) {
      onNotice(String(e));
    } finally {
      busy = false;
    }
  }

  async function exportTheme() {
    const base = d.app.theme === "light" || d.app.theme === "classic" ? d.app.theme : "dark";
    try {
      const at = await themeSave(themeToText(base, $state.snapshot(d.app.colors) as AppColors));
      if (at) onNotice("Theme saved.");
    } catch (e) {
      onNotice(String(e));
    }
  }
  async function importTheme() {
    try {
      const text = await themeOpen();
      if (text === null) return;
      const t = themeFromText(text);
      if (!t) return onNotice("That file is not an Altered Audio theme.");
      d.app.colors = t.colors;
      d.app.theme = t.base;
      onNotice("Theme loaded. Press OK to keep it.");
    } catch (e) {
      onNotice(String(e));
    }
  }

  const COLOR_ROWS: { key: keyof AppColors; label: string; theme: string }[] = [
    { key: "wave", label: "Waveform (Waveform editor)", theme: "#53c28b" },
    { key: "playhead", label: "Playhead", theme: "#f2c14e" },
    { key: "accent", label: "Accent (focus and selection)", theme: "#3fa9f5" },
    { key: "laneSelected", label: "Selected track lane", theme: "#34343b" },
    { key: "editorBg", label: "Waveform editor background", theme: "#17171a" },
    { key: "selectionBg", label: "Selected area background", theme: "#2a2a30" },
    { key: "selectionWave", label: "Waveform in selected area", theme: "#53c28b" },
    { key: "spectrumLow", label: "Spectrogram, quiet", theme: "#4a1470" },
    { key: "spectrumHigh", label: "Spectrogram, loud", theme: "#ffd23f" },
    { key: "phaseLow", label: "Phase Wheel, low notes", theme: "#ff2a2a" },
    { key: "phaseHigh", label: "Phase Wheel, high notes", theme: "#e02aff" },
  ];
  const CACHE_NOTES: Record<string, string> = {
    peaks: "Waveform drawings",
    spectral: "Spectrum edit results",
    "wave-fx": "Voice Chain apply results",
    "pre-render": "Pre-rendered tracks",
    streams: "Audio streams copied out of videos",
    untitled: "Untitled Waveform files",
    recordings: "Recordings not yet saved with a session",
  };

  function ok() {
    onApply(cleanDraft($state.snapshot(d) as SettingsDraft));
  }
  function resetPage() {
    const def = DEFAULT_SETTINGS;
    if (page === "General") Object.assign(d.app, { zoomStep: def.zoomStep, wheelAnchor: def.wheelAnchor, wheelZooms: def.wheelZooms, fadeShape: def.fadeShape, dropMany: def.dropMany, nativeWaveformTest: def.nativeWaveformTest, showSettingsMenu: def.showSettingsMenu });
    else if (page === "Appearance") Object.assign(d.app, { colors: { ...NO_COLORS }, theme: def.theme, textSize: def.textSize, language: def.language });
    else if (page === "Autosave") Object.assign(d.app, { autosave: def.autosave, autosaveMinutes: def.autosaveMinutes, backups: def.backups, backupCount: def.backupCount, recentCount: def.recentCount });
    else if (page === "Session Media") Object.assign(d.app, { copyMedia: def.copyMedia, mediaFolder: def.mediaFolder, collectOnSave: def.collectOnSave, leaveLibraryFiles: def.leaveLibraryFiles });
    else if (page === "Playback and Recording") Object.assign(d.app, { meterYellowDb: def.meterYellowDb, meterRedDb: def.meterRedDb, meterSpeed: def.meterSpeed, meterRangeDb: def.meterRangeDb, autoThinPercent: def.autoThinPercent, playbackSpeed: def.playbackSpeed, stopAtSelectionEnd: def.stopAtSelectionEnd });
    else if (page === "Network Library") Object.assign(d.app, { networkLibraryReadOnly: def.networkLibraryReadOnly, networkLibraryCheckOnOpen: def.networkLibraryCheckOnOpen });
    else if (page === "MCP and Tools") Object.assign(d.app, { assistantRead: def.assistantRead, assistantChange: def.assistantChange });
    else if (page === "Video") Object.assign(d.app, { videoBuiltIn: def.videoBuiltIn, videoPicture: def.videoPicture, videoResolution: def.videoResolution, videoPlayer: def.videoPlayer, videoLog: def.videoLog, videoFastRoute: def.videoFastRoute });
  }
  async function showVideoLog() {
    try {
      await revealMedia(await videoLogPath());
    } catch {
      onNotice("The log file is made when a video first plays with the log on. Play a video, then try again.");
    }
  }
  async function restartVideoLog() {
    try {
      await videoSetLog(true);
      onNotice("Started a new playback log. The old one is gone.");
    } catch (e) {
      onNotice(`The log could not be restarted: ${String(e)}`);
    }
  }
  const resettable = $derived(["General", "Appearance", "Autosave", "Session Media", "Playback and Recording", "Video", "Network Library", "MCP and Tools"].includes(page));

  /** What the shared Network Library folder holds, read when its page opens or the folder changes. */
  let net = $state<{ scan: NetworkLibraryScan | null; error: string | null; busy: boolean }>({ scan: null, error: null, busy: false });
  let netName = $state("Network Library");
  async function netRefresh() {
    const dir = d.app.networkLibraryPath;
    if (!dir) {
      net = { scan: null, error: null, busy: false };
      return;
    }
    net = { scan: null, error: null, busy: true };
    try {
      net = { scan: await networkLibraryScan(dir), error: null, busy: false };
    } catch (e) {
      net = { scan: null, error: typeof e === "string" ? e : e instanceof Error ? e.message : "The folder could not be read.", busy: false };
    }
  }
  $effect(() => {
    if (page !== "Network Library") return;
    void d.app.networkLibraryPath;
    void netRefresh();
  });
  async function netConnect() {
    const dir = await libraryPickFolder("Choose the Network Library folder");
    if (dir) d.app.networkLibraryPath = dir;
  }
  async function netCreate() {
    const dir = await libraryPickFolder("Choose an empty folder for a new Network Library");
    if (!dir) return;
    try {
      await networkLibraryCreate(dir, netName.trim() || "Network Library");
      d.app.networkLibraryPath = dir;
    } catch (e) {
      net = { scan: null, error: typeof e === "string" ? e : e instanceof Error ? e.message : "The folder could not be used.", busy: false };
    }
  }

  let netRestoreNote = $state<string | null>(null);
  /** Restores an export file into a folder the person picks, then connects that folder. Nothing existing is overwritten. */
  async function netRestore() {
    netRestoreNote = null;
    try {
      const file = await networkLibraryPickExport();
      if (!file) return;
      const dir = await libraryPickFolder("Choose an empty folder to restore the Network Library into");
      if (!dir) return;
      netRestoreNote = "Restoring...";
      const r = await networkLibraryImport(file, dir);
      d.app.networkLibraryPath = dir;
      netRestoreNote = `Restored ${r.written} ${r.written === 1 ? "file" : "files"}${r.kept > 0 ? `, ${r.kept} already there were kept` : ""}. The folder is connected.`;
    } catch (e) {
      netRestoreNote = typeof e === "string" ? e : e instanceof Error ? e.message : "The export could not be restored.";
    }
  }

  /** What the assistant bridge is doing, read every two seconds while its page is open. */
  let bridge = $state<AssistantStatus | null>(null);
  $effect(() => {
    if (page !== "MCP and Tools") return;
    let on = true;
    const poll = () =>
      assistantStatus()
        .then((st) => {
          if (on) bridge = st;
        })
        .catch(() => {});
    poll();
    const t = setInterval(poll, 2000);
    return () => {
      on = false;
      clearInterval(t);
    };
  });
  /** Where the companion program is, once this page has been opened. Undefined while asking, null when this build has none. */
  let companion = $state<string | null | undefined>(undefined);
  $effect(() => {
    if (page !== "MCP and Tools" || companion !== undefined) return;
    void assistantCompanion().then((p) => (companion = p), () => (companion = null));
  });
  const lines = $derived(companion ? setupLines(companion) : []);
  const bridgeText = $derived(
    !bridge || !bridge.running
      ? "Nothing is connected: the pipe is closed."
      : bridge.connections === 0
        ? "The pipe is open. No program is connected."
        : `${bridge.connections} ${bridge.connections === 1 ? "program is" : "programs are"} connected.`,
  );
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === "Escape") onClose();
  }}
/>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="backdrop" onclick={onClose}>
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="st-title" tabindex="-1" onclick={(e) => e.stopPropagation()}>
    <header><h1 id="st-title">Settings</h1><button type="button" class="dlg-x" aria-label="Close" title="Close" onclick={onClose}>×</button></header>
    <div class="body">
      <nav aria-label="Settings pages">
        <input
          type="search"
          class="find"
          placeholder="Search settings"
          aria-label="Search settings"
          bind:value={query}
          onkeydown={(e) => {
            // Escape clears the search first; a second Escape closes the dialog.
            if (e.key === "Escape" && query !== "") {
              e.stopPropagation();
              query = "";
            }
          }}
        />
        {#if words(query).length > 0}
          {#each hits as h (h.page)}
            <button type="button" class="hit" class:on={page === h.page} aria-current={page === h.page ? "page" : undefined} onclick={() => (page = h.page)}>
              <span>{h.page}</span>
              {#if h.snippet}<span class="snip">{h.snippet}</span>{/if}
            </button>
          {:else}
            <p class="none">No setting has all of those words.</p>
          {/each}
        {:else}
          {#each PAGES as p (p)}
            <button type="button" class:on={page === p} class:later={LATER_PAGES[p] !== undefined} aria-current={page === p ? "page" : undefined} onclick={() => (page = p)}>{p}</button>
          {/each}
        {/if}
      </nav>

      <section class="page" aria-label={page} bind:this={pageEl}>
        <h2>{page}</h2>

        {#if LATER_PAGES[page]}
          <p class="later-note">{LATER_PAGES[page]}</p>
        {/if}

        {#if page === "General"}
          <label>
            <input type="checkbox" bind:checked={d.app.showSettingsMenu} />
            Show Settings as its own menu next to Help
            <span class="why">Settings is always under Edit. This adds a second way in, one click from the menu bar. Off by default.</span>
          </label>
          <label class="row" title="Off: the wheel scrolls the tracks or the file, and Ctrl+wheel zooms. Over the track headers the wheel always makes the tracks taller or shorter.">
            <input type="checkbox" bind:checked={d.app.wheelZooms} /> The mouse wheel over the waveform zooms in time (Waveform editor; in the Multitrack the wheel zooms over the ruler and scrolls over the tracks)
          </label>
          <label class="row">Each wheel step zooms by <input type="number" min="5" max="100" step="5" bind:value={d.app.zoomStep} /> % a step</label>
          <fieldset>
            <legend>Wheel zoom centers on</legend>
            <label><input type="radio" bind:group={d.app.wheelAnchor} value="mouse" /> The mouse pointer</label>
            <label><input type="radio" bind:group={d.app.wheelAnchor} value="between" /> Between the pointer and the middle of the view (drifts less)</label>
            <label><input type="radio" bind:group={d.app.wheelAnchor} value="playhead" /> The playhead</label>
          </fieldset>
          <fieldset>
            <legend>Several files dropped on the Editor go</legend>
            <label><input type="radio" bind:group={d.app.dropMany} value="sequence" /> One after another on one track</label>
            <label><input type="radio" bind:group={d.app.dropMany} value="tracks" /> Side by side, each on its own track from the same time</label>
          </fieldset>
          <fieldset>
            <legend>New fades start as</legend>
            <label><input type="radio" bind:group={d.app.fadeShape} value="cosine" /> S curve (smooth at both ends)</label>
            <label><input type="radio" bind:group={d.app.fadeShape} value="linear" /> Straight line</label>
            <label><input type="radio" bind:group={d.app.fadeShape} value="logarithmic" /> Logarithmic (fast start)</label>
            <label><input type="radio" bind:group={d.app.fadeShape} value="exponential" /> Exponential (slow start)</label>
            <label><input type="radio" bind:group={d.app.fadeShape} value="equal_power" /> Equal power (for crossfades)</label>
          </fieldset>
          <p class="note">The Space bar plays, and stops when playing or recording.</p>
          <fieldset>
            <legend>Experimental</legend>
            <label>
              <input type="checkbox" bind:checked={nativeUi} onchange={() => prefs.set(NATIVE_UI_KEY, nativeUi)} />
              Start the native interface instead of this one
              <span class="why">For testing. It is part of this program. If it cannot open, this interface starts as usual. Much of the editor is not built there yet. Takes effect the next time the program starts, and saves at once, not with OK. Files, sessions and settings are the same in both. Start the program with --ui=web to get this interface back whatever is set here. Off by default.</span>
            </label>
            <p>
              <button type="button" onclick={() => openNativeUi().catch((e) => onNotice(`The native window did not open: ${e}`))}>Open the Native Window Now</button>
              <span class="why">Opens it beside this one to compare the two. Work on a copy of a session, and do not save the same one from both: it saves a copy beside the session, never over it.</span>
            </p>
            <label>
              <select bind:value={rustRules} onchange={() => prefs.set(RUST_RULES_KEY, rustRules)}>
                <option value="off">Off</option>
                <option value="shadow">Compare</option>
                <option value="swap">Use Rust</option>
              </select>
              Rust rule checks
              <span class="why">For testing. Compare works out each covered rule both ways, keeps the usual answer and logs differences to twin-parity.log. Use Rust also takes the Rust answer where that is wired. Only a few rules are covered. Saves at once; applies the next time the program starts.</span>
            </label>
            <label>
              <input type="checkbox" bind:checked={d.app.nativeWaveformTest} />
              Draw the Waveform editor natively
              <span class="why">For testing, Windows only. It has drawn a broken or blank waveform on some computers; turn it off if you see that. Off by default.</span>
            </label>
          </fieldset>
        {:else if page === "Appearance"}
          <p class="note">Colors set to Theme use the built-in one.</p>
          <div class="colors">
            {#each COLOR_ROWS as r (r.key)}
              <span>{r.label}</span>
              <input type="color" value={d.app.colors[r.key] || r.theme} oninput={(e) => (d.app.colors[r.key] = e.currentTarget.value)} aria-label={r.label} />
              <button type="button" disabled={!d.app.colors[r.key]} onclick={() => (d.app.colors[r.key] = "")}>Theme</button>
            {/each}
          </div>
          <div class="row">
            <button type="button" onclick={exportTheme}>Export Theme…</button>
            <button type="button" onclick={importTheme}>Import Theme…</button>
          </div>
          <label><select bind:value={d.app.theme}><option value="dark">Dark</option><option value="light">Light</option><option value="system">Sync with System</option><option value="classic">Classic</option></select> Theme <span class="why">Dark is the default. Classic is a darker, older look and is chosen here only.</span></label>
          <label><select bind:value={d.app.textSize}>{#each TEXT_SIZES as t}<option value={t}>{t}%</option>{/each}</select> Interface size <span class="why">Scales all text and controls. Applies when you press OK.</span></label>
          <label><select bind:value={d.app.language}><option value="en">English</option><option value="es">Español (beta)</option>{#if d.app.language !== "en" && d.app.language !== "es"}<option value={d.app.language}>{d.app.language}</option>{/if}</select> Language <span class="why">For the Rust interface. This one is in English.</span></label>
        {:else if page === "Audio Devices"}
          <label class="row">
            Play through
            <select class="grow" value={d.app.output ?? ""} onchange={(e) => (d.app.output = e.currentTarget.value || null)}>
              <option value="">System default{outputs?.find((o) => o.isDefault) ? ` (${outputs.find((o) => o.isDefault)?.name})` : ""}</option>
              {#each outputs ?? [] as o (o.name)}<option value={o.name}>{o.name}</option>{/each}
              {#if d.app.output && outputs && !outputs.some((o) => o.name === d.app.output)}<option value={d.app.output}>{d.app.output} (not connected)</option>{/if}
            </select>
          </label>
          <p class="note">Used for playback, file previews and input monitoring from the next time they start. If it is unplugged, the system default plays instead.</p>
          <label class="row">
            Waveform editor records from
            <select class="grow" value={d.app.waveInput ?? ""} onchange={(e) => (d.app.waveInput = e.currentTarget.value || null)}>
              <option value="">System default input</option>
              {#each inputs ?? [] as dev, n (`${n}:${dev.name}`)}
                <optgroup label={dev.name}>
                  {#each Array.from({ length: dev.channels }, (_, i) => i + 1) as c (c)}<option value={`Mono: ${dev.name} ${c}`}>Mono, {asioChannel(dev.name, c) || `channel ${c}`}</option>{/each}
                  {#each Array.from({ length: Math.floor(dev.channels / 2) }, (_, i) => i * 2 + 1) as c (c)}<option value={`Stereo: ${dev.name} ${c}-${c + 1}`}>Stereo, channels {c}-{c + 1}</option>{/each}
                </optgroup>
              {/each}
              {#if d.app.waveInput && inputs && !inputs.some((dev) => d.app.waveInput?.includes(dev.name))}<option value={d.app.waveInput}>{d.app.waveInput} (not connected)</option>{/if}
            </select>
          </label>
          <p class="note">In the multitrack view, each track picks its own input in its track header.</p>
          <label class="row" class:off={!driver?.asioBuilt}>
            Driver
            <select
              class="grow"
              value={d.app.driver}
              disabled={!driver?.asioBuilt}
              onchange={(e) => {
                d.app.driver = e.currentTarget.value === "asio" ? "asio" : "system";
                // Device names differ between drivers, so the output goes back to the default.
                d.app.output = null;
                d.app.waveInput = null;
                autoTries = 0;
                outputs = null;
                inputs = null;
              }}
            >
              <option value="system">System ({systemDriverName()})</option>
              <option value="asio">ASIO</option>
            </select>
          </label>
          {#if devicesStale}<p class="note">The driver is busy (for example while it records), so the last known device lists are shown.</p>{/if}
          {#if !driver?.asioBuilt}
            <p class="note">ASIO is in the Windows release builds. This build uses the system driver.</p>
          {:else if d.app.driver === "asio"}
            <p class="note">
              {driver.drivers.length ? `ASIO drivers found: ${driver.drivers.join(", ")}.` : "No ASIO drivers found. Install your interface's ASIO driver."}
              The sample rate can be set below after reading the driver's details, or in the driver's own control panel; the buffer size can be requested below. Takes effect from the next playback or recording. If the ASIO driver can't open, the system driver plays instead.
            </p>
          {/if}
          {#if d.app.driver === "asio" && driver && driver.drivers.length > 0}
            <div class="row">
              {#if driver.drivers.length > 1}
                <select aria-label="ASIO driver" value={asioDriverName()} onchange={(e) => { asioPick = e.currentTarget.value; asioInfo = null; asioNote = ""; }}>
                  {#each driver.drivers as n (n)}<option value={n}>{n}</option>{/each}
                </select>
              {/if}
              <button type="button" disabled={asioBusy} onclick={() => void readAsio()} title="Asks the driver for its channel names, sample rates, buffer sizes and latency. Nothing is played or recorded. Stop playback and recording first.">{asioBusy ? "Asking the driver…" : "Read Driver Details"}</button>
              <button type="button" disabled={asioBusy} onclick={() => void openAsioPanel()} title="Opens the driver's own settings window, where you set its clock, sync and routing.">Driver Control Panel…</button>
            </div>
            {#if asioInfo}
              <p class="note">
                {asioInfo.name || asioInfo.driver}: {asioInfo.inputs.length} in, {asioInfo.outputs.length} out.
                {#if asioInfo.buffer}Buffer {asioInfo.buffer[0]} to {asioInfo.buffer[1]} frames (the driver prefers {asioInfo.buffer[2]}).{/if}
                {#if asioInfo.latency}Reported delay {asioMs(asioInfo.latency[0], asioInfo.rate)} in, {asioMs(asioInfo.latency[1], asioInfo.rate)} out at {(asioInfo.rate ?? 48000).toLocaleString("en-US")} Hz. Drivers often report this fully only once a stream is open.{/if}
              </p>
              {#if asioInfo.inputs.length}<p class="note">Inputs: {asioInfo.inputs.join(", ")}.</p>{/if}
              {#if asioInfo.outputs.length}<p class="note">Outputs: {asioInfo.outputs.join(", ")}.</p>{/if}
              {#if asioInfo.rates.length}
                <div class="row">
                  <span>Sample rate</span>
                  {#each asioInfo.rates as r (r)}
                    <button type="button" class:on={asioInfo.rate === r} disabled={asioBusy || asioInfo.rate === r} onclick={() => void setAsioRate(r)}>{(r / 1000).toLocaleString("en-US")} kHz</button>
                  {/each}
                </div>
              {/if}
            {/if}
            {#if asioNote}<p class="note">{asioNote}</p>{/if}
          {/if}
          <label class="row" title="Experimental. A request to the audio driver; it may keep its own size.">
            Buffer size (experimental)
            <select bind:value={d.app.bufferFrames}>
              <option value={0}>Driver default</option>
              {#each [64, 128, 256, 512, 1024, 2048] as n (n)}
                <option value={n}>{n} frames ({Math.round((n / 48000) * 1000 * 10) / 10} ms at 48 kHz)</option>
              {/each}
            </select>
          </label>
          <p class="note">Smaller buffers lower the delay when recording and monitoring but can crackle. Larger ones are steadier. This is a request: many drivers keep their own size, and ASIO drivers may use the size from their own control panel. It takes effect from the next playback or recording. If sound stops working, set it back to Driver default. Experimental: tested on few devices.</p>
          <label class="row off" title="Not built yet. Planned as an opt-in test: our own ASIO stream code, with the audio library's path as the fallback if it fails.">
            <input type="checkbox" disabled checked={false} /> Native ASIO streams (experimental, not built yet)
          </label>
          <p class="note">Planned as an off-by-default test. If it fails it falls back to the current driver path, and it can be turned off at any time.</p>
          <p class="note">ASIO is a trademark of Steinberg Media Technologies GmbH.</p>
          {#if d.app.driver === "asio" && driver && driver.drivers.length > 0 && ((outputs?.length ?? 0) === 0 || (inputs?.length ?? 0) === 0)}
            <p class="note">The ASIO driver is installed but did not open. Another program may be using it, or the last plug-in that failed may have left it busy. Choose Refresh Devices; if it stays empty, restart the app.</p>
          {/if}
          <div>
            <button type="button" onclick={() => void openSoundSettings()}>Open System Sound Settings</button>
            <button type="button" onclick={refreshDevices}>Refresh Devices</button>
          </div>
        {:else if page === "Channel Routing"}
          <p class="note">Which outputs of {d.app.output ?? "the playback device"} the mix plays on.{outCount ? ` It has ${outCount} outputs.` : ""} Takes effect from the next playback. For a single speaker or a mono rig, tick Mono: left and right play together on one output. A playback device with only one output always plays that way.</p>
          <div class="outmap">
            <span class="head">Stereo mix</span>
            {#each ["Left", "Right"] as side, k (side)}
              <span>{side}</span>
              <select aria-label="{side} output" value={d.app.outputPair[k]} disabled={k === 1 && monoOut} onchange={(e) => { const v = Number(e.currentTarget.value); d.app.outputPair = k === 0 ? [v, monoOut ? v : d.app.outputPair[1]] : [d.app.outputPair[0], v]; }}>
                {#each outs as o (o)}<option value={o}>Output {o + 1}</option>{/each}
              </select>
            {/each}
            <span>Mono</span>
            <label>
              <input
                type="checkbox"
                aria-label="Play the whole mix on the left output"
                checked={monoOut}
                onchange={(e) => (d.app.outputPair = e.currentTarget.checked ? [d.app.outputPair[0], d.app.outputPair[0]] : [d.app.outputPair[0], Math.min(63, d.app.outputPair[0] + 1)])}
              />
              Both sides together on the Left output
            </label>
            <span class="head">3D Space speakers</span>
            {#each SPEAKER_NAMES as name (name)}
              <span>{name}</span>
              <select
                aria-label="{name} output"
                value={d.app.speakerOutputs[name] ?? ""}
                onchange={(e) => {
                  const v = e.currentTarget.value;
                  const next = { ...d.app.speakerOutputs };
                  if (v === "") delete next[name];
                  else next[name] = Number(v);
                  d.app.speakerOutputs = next;
                }}
              >
                <option value="">Its place in the layout</option>
                {#each outs as o (o)}<option value={o}>Output {o + 1}</option>{/each}
              </select>
            {/each}
          </div>
          <p class="note">
            Speakers are used by 3D Space sessions whose Listen is set to Speakers: each speaker plays on its own output, with no fold-down. A speaker left at its place plays on the output with
            its number in the layout's order (L on 1, R on 2, C on 3, LFE on 4, then the surrounds and heights). The metronome plays on the stereo pair.
          </p>
          <div>
            <button type="button" onclick={() => { d.app.outputPair = [0, 1]; d.app.speakerOutputs = {}; }}>Reset</button>
          </div>
        {:else if page === "Autosave"}
          <label><input type="checkbox" bind:checked={d.app.autosave} /> Save a recovery copy of the session</label>
          <label class="row" class:dim={!d.app.autosave}>Every <input type="number" min="1" max="60" step="1" bind:value={d.app.autosaveMinutes} disabled={!d.app.autosave} /> minutes</label>
          <p class="note">Offered back if the app closes without saving. It never replaces your session file.</p>
          <fieldset>
            <legend>Backups of the session file</legend>
            <label><input type="checkbox" bind:checked={d.app.backups} /> Keep older copies when saving</label>
            <label class="row" class:dim={!d.app.backups}>Keep the newest <input type="number" min="1" max="50" step="1" bind:value={d.app.backupCount} disabled={!d.app.backups} /> copies</label>
            <p class="note">Each save first copies the old file into a Backups folder beside the session.</p>
          </fieldset>
          <label><input type="checkbox" bind:checked={d.app.askBeforeSave} /> Ask before Save writes over the original audio file</label>
          <label><input type="checkbox" bind:checked={d.app.askBeforeReencode} /> Ask before Save encodes an MP3 again (each time loses a little quality)</label>
          <label class="row">Open Recent remembers the last <input type="number" min="1" max="20" step="1" bind:value={d.app.recentCount} /> files and sessions</label>
        {:else if page === "Session Media"}
          <p class="note">A session can keep every audio file it uses in its own folder, so the folder can be moved, backed up or handed to someone else whole. Your original files are never moved or changed.</p>
          <fieldset>
            <legend>When I add audio files to a saved session</legend>
            <label><input type="radio" name="copy-media" value="never" bind:group={d.app.copyMedia} /> Leave them where they are (the default)</label>
            <label><input type="radio" name="copy-media" value="ask" bind:group={d.app.copyMedia} /> Ask me each time, so I can decide for each session</label>
            <label><input type="radio" name="copy-media" value="always" bind:group={d.app.copyMedia} /> Copy them into the session folder</label>
          </fieldset>
          <p class="note">"Ask me" shows a small window each time audio is added, with Copy and Leave Where They Are. The other two choices never ask.</p>
          <label class="row">Copies go into <input type="text" maxlength="60" bind:value={d.app.mediaFolder} /> in the session folder</label>
          <label class:dim={d.app.copyMedia === "never"}><input type="checkbox" bind:checked={d.app.collectOnSave} disabled={d.app.copyMedia === "never"} /> When saving, copy in audio still outside the session folder</label>
          <p class="note">This catches files imported before the session was first saved, and working files such as untitled mixdowns. Recordings already go into the session folder.</p>
          <label><input type="checkbox" bind:checked={d.app.leaveLibraryFiles} /> Leave library files where they are</label>
          <p class="note">Libraries keep their own copies. Untick this to copy library audio in too, so the session folder works without the library. File &gt; Collect Session Media copies everything in at any time.</p>
        {:else if page === "Effects"}
          <label><input type="checkbox" bind:checked={d.app.openChainOnAdd} /> Show the Voice Chain when adding an effect from the Effects menu</label>
          <fieldset>
            <legend>Fill Single Click texture <InfoTip text="How the middle of a filled click sounds. Natural adds back a little noise matched to the sound around it, so a longer fill blends into room tone. Smooth adds none: the cleanest curve, best on very quiet or very clean recordings, but a longer fill can sound like a short dip." label="About Fill Single Click texture" /></legend>
            <label><input type="radio" bind:group={d.app.fillClickTexture} value="natural" /> Natural (matches the room around the click)</label>
            <label><input type="radio" bind:group={d.app.fillClickTexture} value="smooth" /> Smooth (no added noise)</label>
          </fieldset>
          <label><input type="checkbox" bind:checked={d.app.ampModelAlways} /> Offer the Amp Model in the Add effect menus without Music Mode</label>
          <label><input type="checkbox" bind:checked={d.app.revealAfterExport} /> Show a box when an export finishes, with a button to show the file</label>
          <label><input type="checkbox" bind:checked={d.app.usePlugins} /> Use VST3 and CLAP plug-ins</label>
          <p class="why">Off, no plug-in is started and none is scanned. Sessions keep the ones they have, skipped.</p>
          <label><input type="checkbox" bind:checked={d.app.realtimePlugins} /> Mix down sessions that use VST3 or CLAP plug-ins in real time</label>
          <p class="note">For plug-ins that only work at normal speed, such as pitch correction. Mixdowns and stems of sessions with plug-ins then run at playback speed, so an hour takes an hour. Built-in effects never need it.</p>
        {:else if page === "Cache and Files"}
          {#if cache}
            <p class="note">Working files live in <code>{cache.path}</code></p>
            <table>
              <tbody>
                {#each cache.folders as f (f.name)}
                  <tr><td>{CACHE_NOTES[f.name] ?? f.name}</td><td class="num">{sizeText(f.bytes)}</td></tr>
                {/each}
              </tbody>
            </table>
            <div class="row">
              <button type="button" disabled={busy} onclick={() => void clearPeaks()}>Clear Waveform Drawings</button>
              <span class="why">Edit results, untitled files and unsaved recordings stay: an open file or session may use them.</span>
            </div>
            <div class="row">
              <label>
                Limit the cache to
                <select bind:value={d.app.cacheLimitMb}>
                  <option value={0}>No limit</option>
                  <option value={500}>500 MB</option>
                  <option value={1024}>1 GB</option>
                  <option value={2048}>2 GB</option>
                  <option value={5120}>5 GB</option>
                  <option value={10240}>10 GB</option>
                  <option value={20480}>20 GB</option>
                </select>
              </label>
              <span class="why">When the working files grow past this, the program first clears the ones it can rebuild. If that is not enough it asks you, and never deletes recordings or untitled files on its own.</span>
            </div>
            <div class="row">
              <label><input type="checkbox" bind:checked={d.app.cleanCacheOnClose} /> When the app closes, remove edit results and stream copies</label>
              <span class="why">Everything that can be rebuilt goes, except what a recent saved session uses. Recordings and untitled files stay. Reopening a video's audio stream copies it again.</span>
            </div>
            <div class="row">
              <label><input type="checkbox" bind:checked={d.app.autoCleanCache} /> When the app starts, remove old edit results and stream copies nothing uses</label>
              <span class="why">Only files over a day old that no open file or recent session uses. They are rebuilt when needed.</span>
            </div>
            <div class="row">
              <button type="button" disabled={busy} onclick={() => void clearEverything()} onblur={() => (confirmAll = false)}>{confirmAll ? "Click again to delete" : "Clear Everything Not In Use"}</button>
              <span class="why">Deletes every cache file that no open session or Waveform file uses, including recordings and untitled files. Anything not saved into a session or exported is lost, and older saved sessions that point into the cache will show missing media. Files from the last minute stay.</span>
            </div>
            <div class="row">
              <label><input type="checkbox" bind:checked={d.app.compressCache} /> When saving, store recordings and untitled files as FLAC</label>
              <span class="why">Each file is written as 24-bit FLAC (16-bit stays 16-bit), compared with the original sample by sample, and used only if it matches. Audio that goes over full scale, or files with markers, stay WAV. The WAV is removed by Clear Unused Edit Results a day later.</span>
            </div>
            <div class="row">
              <button type="button" disabled={busy} onclick={() => void clearUnused()} onblur={() => (confirmUnused = false)}>{confirmUnused ? "Click again to clear" : "Clear Unused Edit Results"}</button>
              <span class="why">Deletes Spectrum and Voice Chain results, and WAVs already saved as FLAC, over a day old that no open file or recent session uses. A session saved somewhere you have not opened lately may still need its results, so keep those sessions' files if in doubt. Untitled files and recordings that exist only as WAV are never touched.</span>
            </div>
          {:else}
            <p class="note">Reading the cache folder…</p>
          {/if}
          <div class="row">
            <button type="button" disabled={busy} onclick={() => void chooseCacheFolder(false)}>Change Folder...</button>
            <button type="button" disabled={busy} onclick={() => void chooseCacheFolder(true)}>Use Default</button>
            <span class="why">The default is Documents\Altered Audio\Cache. If Documents syncs to a cloud service, pick a local folder instead.</span>
          </div>
        {:else if page === "Backup and Restore"}
          <BackupPage />
        {:else if page === "Multitrack"}
          <fieldset>
            <legend>Solo</legend>
            <label><input type="radio" bind:group={d.app.soloExclusive} value={false} /> Several tracks can be soloed at once</label>
            <label><input type="radio" bind:group={d.app.soloExclusive} value={true} /> Soloing a track unsolos the others</label>
          </fieldset>
          <label><input type="checkbox" bind:checked={d.app.takeLanes} /> Take lanes and comping <span class="why">Shows the Takes panel and the Make Takes and Flatten Takes commands. Off hides them; sessions with takes still play the chosen ones.</span></label>
          <label><input type="checkbox" bind:checked={d.editor.autoCrossfade} /> Crossfade clips that overlap on a track</label>
          <label><input type="checkbox" bind:checked={d.app.clipEditPart} /> Editing a clip in the Waveform editor opens only its part <span class="why">Off opens the whole file. On opens a copy of the part the clip plays, with a second either side, in a Clip Parts folder beside the session. One undo puts it back. Clip &gt; Edit Clip Part in Waveform Editor does this once whatever this says.</span></label>
          <label><input type="checkbox" bind:checked={d.app.attachMarkersToClips} /> Attach new markers to the clip under them <span class="why">A marker added over a clip moves with that clip. Off keeps new markers fixed on the timeline; you can still attach one from its right-click menu.</span></label>
          <label class="row">Name for new markers <input type="text" maxlength="40" bind:value={d.app.markerName} /> (numbered after it)</label>
          <label><input type="checkbox" bind:checked={d.app.sessionTabs} /> Show a tab for each open session <span class="why">The tabs are over the Multitrack editor. Off, click a session in the Files panel to switch to it.</span></label>
        {:else if page === "Playback and Recording"}
          <fieldset>
            <legend>Playback</legend>
            <label><input type="checkbox" bind:checked={d.editor.followPlayhead} /> Scroll to follow the playhead</label>
            <label><input type="checkbox" bind:checked={d.app.stopAtSelectionEnd} /> When playback starts within a selection, stop at the end of the selection <span class="why">On: select a stretch, press Space, and it stops at the end. Off: it plays on past the selection. Loop Playback and Skip Selection are not affected.</span></label>
            <label><input type="checkbox" bind:checked={d.app.playbackSpeed} /> Playback speed (experimental): adds Transport > Playback Speed, 0.5x to 2x with the pitch kept <span class="why">For listening and reviewing only; recording, exports and saved files are not affected. 0.5x and 2x sound smeared, the metronome is silent while it is not 1x, and it does not apply to 3D Space sessions heard on speakers. Back to 1x each time the program starts.</span></label>
            <label><input type="checkbox" bind:checked={d.app.scrubAudio} /> Play audio while scrubbing <span class="why">Drag the playhead along the ruler to hear it. Approximate: playback restarts at the pointer every moment.</span></label>
          </fieldset>
          <fieldset>
            <legend>Meters turn yellow and red at</legend>
            <label class="row">Yellow from <input type="number" min="-40" max="-1" step="1" bind:value={d.app.meterYellowDb} /> dBFS</label>
            <label class="row">Red from <input type="number" min="-39" max="0" step="1" bind:value={d.app.meterRedDb} /> dBFS</label>
          </fieldset>
          <label class="row" title="How far down the level meters reach. Choose a deeper scale to see where a quiet noise floor sits. You can also right-click the Levels meter.">
            Meter range
            <select bind:value={d.app.meterRangeDb}>
              {#each METER_RANGES as r (r)}
                <option value={r}>0 to -{r} dB{r === 60 ? " (default)" : ""}</option>
              {/each}
            </select>
          </label>
          <label class="row">
            Meter response
            <select bind:value={d.app.meterSpeed}>
              <option value="fast">Fast (every peak)</option>
              <option value="medium">Medium</option>
              <option value="slow">Slow (steady, easier to read)</option>
            </select>
          </label>
          <label class="row" title="When a track or bus records automation (Write, Latch or Touch), points that sit on the line between their neighbors are dropped, so a long pass does not leave hundreds of points. Higher keeps fewer points; 0 keeps every one.">
            Recorded automation: thin points
            <input type="range" min="0" max="2" step="0.05" bind:value={d.app.autoThinPercent} />
            <span>{d.app.autoThinPercent === 0 ? "Keep every point" : `${d.app.autoThinPercent.toFixed(2)}% of the range`}</span>
          </label>
          <fieldset>
            <legend>Recording</legend>
            <label class="row">Trim from each take <input type="number" min="0" max="1000" step="1" bind:value={d.record.offsetMs} /> ms (latency offset)</label>
            <label class="row">Play before a punch-in <input type="number" min="0" max="10" step="0.5" bind:value={d.record.prerollSec} /> seconds</label>
            <label><input type="checkbox" bind:checked={d.record.punch} /> With a time selection, record only into the selection</label>
            <label><input type="checkbox" bind:checked={d.app.waveMonitor} /> Hear the input while recording in the Waveform editor, through the file's Voice Chain (use headphones, or the microphone will pick up the speakers)</label>
            <label class="row">
              Count down before recording
              <select value={String(d.app.countdownSec)} onchange={(e) => (d.app.countdownSec = Number(e.currentTarget.value))}>
                <option value="0">Off</option>
                <option value="3">3 seconds</option>
                <option value="5">5 seconds</option>
              </select>
            </label>
          </fieldset>
        {:else if page === "Video"}
          <fieldset>
            <legend>Video</legend>
            <label>
              <input type="checkbox" bind:checked={d.app.videoPicture} />
              Show the video picture
              <span class="why">Turn this off to play a video's sound without decoding its picture, for a slow computer or a very large video. The Video panel stays empty and nothing else changes. On by default.</span>
            </label>
            <label>
              Video player
              <select bind:value={d.app.videoPlayer}>
                <option value="system">System video player (smooth)</option>
                <option value="frames">Frame decoder (one picture at a time)</option>
              </select>
              <span class="why">The system video player plays the picture smoothly at any panel size. Files it cannot open, such as some MKV files, use the frame decoder anyway. The frame decoder is the older way; pick it if the system player shows a problem. The sharpness, hardware and built-in decoder choices only apply to the frame decoder.</span>
            </label>
            <label>
              Picture sharpness while playing
              <select bind:value={d.app.videoResolution}>
                <option value="auto">Automatic (shrinks when the computer cannot keep up)</option>
                <option value="full">Full size always</option>
                <option value="half">Half size</option>
                <option value="quarter">Quarter size</option>
              </select>
              <span class="why">A smaller picture is easier to keep up with. The picture returns to full size when you stop or pause. Full size always never softens the picture, but may play with stops on a slow computer. Automatic is the default.</span>
            </label>
            <label>
              <input type="checkbox" bind:checked={d.app.videoBuiltIn} disabled={videoBuiltIn === false} />
              Use the built-in video decoder first
              <span class="why">
                {#if videoBuiltIn === false}
                  This build does not include it.
                {:else}
                  Decodes H.264, H.265, VP9 and AV1 pictures inside the app, so the picture does not depend on what your system has installed. Any file it cannot read opens with the system decoder instead. Off by default; the open picture reloads when you press OK.
                {/if}
              </span>
            </label>
            <label>
              <input type="checkbox" bind:checked={d.app.videoFastRoute} />
              Fetch pictures straight from the program (Frame Decoder)
              <span class="why">The panel asks for each picture over a shorter path than the usual one. It stays inside the program. On by default; if pictures fail it switches itself back. Turn it off to compare.</span>
            </label>
            <label>
              <input type="checkbox" bind:checked={d.app.videoLog} />
              Write a playback log
              <span class="why">For finding out why a video plays badly. Notes how long each picture took and whether the decoder had to jump. It stays in a file on this computer. It starts fresh each time it is turned on or the program starts, and loading another video does not clear it, so use Start a new log before each test. Leave it off otherwise, because it adds a little work.</span>
            </label>
            {#if d.app.videoLog}
              <div class="row">
                <button type="button" onclick={() => void showVideoLog()}>Show the log file</button>
                <button type="button" onclick={() => void restartVideoLog()}>Start a new log</button>
              </div>
            {/if}
          </fieldset>

        {:else if page === "Time Display"}
          <label class="row">
            Show times as
            <select bind:value={d.editor.timeFormat}>
              <option value="time">Minutes and seconds (1:05.250)</option>
              <option value="timecode">Timecode (hh:mm:ss:ff)</option>
              <option value="samples">Samples</option>
            </select>
          </label>
          <label class="row">
            Timecode frame rate
            <select value={String(d.app.timecodeFps)} onchange={(e) => (d.app.timecodeFps = Number(e.currentTarget.value))}>
              {#each TIMECODE_RATES as r (r)}<option value={String(r)}>{r} frames a second</option>{/each}
            </select>
          </label>
        {:else if page === "Loudness"}
          <label class="row">
            Broadcast region
            <select bind:value={d.loudness.region}>
              {#each BROADCAST_REGIONS as r (r.id)}<option value={r.id}>{r.name} ({r.standard})</option>{/each}
            </select>
          </label>
          <label class="row">
            Target in Check Loudness
            <select bind:value={d.loudness.target}>
              {#each targetsFor(d.loudness.region, { lufs: d.app.customLufs, peak: d.app.customPeak }) as t (t.id)}<option value={t.id}>{t.name}</option>{/each}
            </select>
          </label>
          <fieldset>
            <legend>Custom target (pick Custom above, or in Check Loudness and Loudness Match)</legend>
            <label class="row">Loudness <input type="number" min="-40" max="-5" step="0.5" bind:value={d.app.customLufs} /> LUFS</label>
            <label class="row">True peak at or below <input type="number" min="-10" max="0" step="0.1" bind:value={d.app.customPeak} /> dBTP</label>
          </fieldset>
          <fieldset>
            <legend>Loudness check in the export windows</legend>
            <label><input type="radio" name="exportScan" value="ask" bind:group={d.app.exportScan} /> Only when I press Scan loudness</label>
            <label><input type="radio" name="exportScan" value="quick" bind:group={d.app.exportScan} /> Quick scan on its own <span class="why">Reads eight short slices of a long mix, so it is fast. It is an estimate and can miss a peak between the slices. A mix under six minutes is read whole.</span></label>
            <label><input type="radio" name="exportScan" value="always" bind:group={d.app.exportScan} /> Full scan on its own <span class="why">Reads the whole mix each time the window opens or the choices change. Exact, and slower on a long episode.</span></label>
            <label><input type="radio" name="exportScan" value="never" bind:group={d.app.exportScan} /> Never show it</label>
          </fieldset>
          <p class="note">The check never stops an export. When it finds a problem it says so, and you decide.</p>
          <p class="note">Podcast targets follow published podcast guidance (stereo -16 LUFS, mono -19 LUFS, true peak at or below -1 dBTP). Broadcast targets follow the region.</p>
        {:else if page === "Music Remover"}
          <MusicRemoverPage app={d.app} />
        {:else if page === "Privacy"}
          <p class="note">Altered Audio Editor never goes online by itself. No account, no sign-in, no tracking, no usage data, no crash reports. Everything stays on this computer.</p>
          <p class="note">The only web pages it opens are the ones you pick in the Help menu, in your own browser.</p>
          <label><input type="checkbox" bind:checked={d.app.updateCheck} /> Tell me when a new version is out</label>
          <fieldset disabled={!d.app.updateCheck}>
            <legend>How often to look</legend>
            <label><input type="radio" name="updateEvery" value="launch" bind:group={d.app.updateEvery} /> Every time the program starts</label>
            <label><input type="radio" name="updateEvery" value="week" bind:group={d.app.updateEvery} /> At most once a week</label>
            <label><input type="checkbox" bind:checked={d.app.updateAutoInstall} /> Install it for me when the program starts <span class="why">Off: you are asked first (the corner notice, then the update dialog). On: a newer version is downloaded, checked against the project's signing key and installed at start-up, then the program restarts. It asks first about unsaved work, and installed copies only; the portable zip and the Linux package still get the notice.</span></label>
          </fieldset>
          <p class="note">Off unless you turn it on, so the program stays fully offline by default. When on, it reads one small file from this project's GitHub releases at the times above and shows a small notice in the corner when a newer version exists. It sends nothing about you or your audio and never installs anything without your click. Help > Check for Updates works either way.</p>
        {:else if page === "Network Library"}
          <p class="note">A folder of bumpers, promos, legal reads and beds shared by every show. It can be on an external drive, a network drive, or a folder that OneDrive, Dropbox or Google Drive keeps in step. This program only reads and writes the folder. It never goes online itself.</p>
          <p class="note">The folder you choose is saved on this computer only, because the same drive can have a different path on another one.</p>
          <div class="row">
            <button type="button" onclick={() => void netConnect()}>Connect to a folder...</button>
            <button type="button" disabled={!d.app.networkLibraryPath} onclick={() => (d.app.networkLibraryPath = "")}>Disconnect</button>
          </div>
          <div class="row">
            <label>New library name <input type="text" bind:value={netName} maxlength="80" /></label>
            <button type="button" onclick={() => void netCreate()}>Create a new one in a folder...</button>
          </div>
          <div class="row">
            <button type="button" onclick={() => void netRestore()}>Restore from an export (.aaelib)...</button>
          </div>
          {#if netRestoreNote}<p class="note">{netRestoreNote}</p>{/if}
          {#if d.app.networkLibraryPath}
            <p class="note"><code>{d.app.networkLibraryPath}</code></p>
            {#if net.busy}<p class="note">Reading the folder...</p>
            {:else if net.error}<p class="note err">Not connected: {net.error}</p>
            {:else if net.scan}
              <p class="note">{net.scan.library.name}: {net.scan.library.items.length} {net.scan.library.items.length === 1 ? "item" : "items"}, {net.scan.library.collections.length} {net.scan.library.collections.length === 1 ? "collection" : "collections"}.</p>
              {#each net.scan.problems.slice(0, 5) as p (p.path)}<p class="note err">{p.message}</p>{/each}
              {#if net.scan.problems.length > 5}<p class="note err">And {net.scan.problems.length - 5} more things that could not be used.</p>{/if}
            {/if}
          {:else}
            <p class="note">Not connected.</p>
          {/if}
          <label><input type="checkbox" bind:checked={d.app.networkLibraryReadOnly} /> Open it read-only on this computer <span class="why">Nothing in the shared folder is added, changed or removed from here. Items can still be copied into your sessions. This is a guard against slips. Only the folder's own permissions stop another program from changing it.</span></label>
          <label><input type="checkbox" bind:checked={d.app.networkLibraryCheckOnOpen} /> When the editor starts, tell me if library items copied from the Network Library have newer versions <span class="why">Off: nothing changes or nags until you choose Update from Network Library. On: you get one notice at start. It never replaces anything without asking.</span></label>
          <p class="note">To let other people use the library, share this folder from your drive's own Share menu (Google Drive, Dropbox, OneDrive or a network drive). The editor never signs in or shares anything itself. Libraries panel menu: Open Network Library, Export Network Library, Show Network Library Folder.</p>
        {:else if page === "MCP and Tools"}
          <p class="note">An assistant such as Claude, Gemini or a local model can connect to this editor through a small companion program. The connection is a pipe on this computer, never a network port. The editor does not hold a key and never contacts an assistant itself.</p>
          <label><input type="checkbox" bind:checked={d.app.assistantRead} /> Let an assistant read this session <span class="why">Names, tracks, clips, markers, the playhead and loudness numbers. An assistant may send what it reads to its own service. That is up to the assistant you connect, and this program cannot stop it.</span></label>
          <label><input type="checkbox" bind:checked={d.app.assistantChange} /> Let an assistant make changes <span class="why">Each change is one step in History labelled Assistant, so Undo takes it back. Changes are refused while recording.</span></label>
          <p class="note">Both are off until you turn them on. Turning both off closes the pipe.</p>
          <p class="note">{bridgeText} Changes made here apply when you press OK.</p>
          {#if companion === null}
            <p class="note">The companion program is not part of this build, so there is nothing to connect yet.</p>
          {:else if companion}
            <p class="note">The companion program is at <code>{companion}</code>. Point your assistant at it with the lines below. These lines have not been tried with each program yet, so tell the project if one does not work.</p>
            {#each lines as l (l.client)}
              <details>
                <summary>{l.client}</summary>
                <p class="note">{l.where}</p>
                <pre>{l.text}</pre>
                <button type="button" onclick={() => void navigator.clipboard?.writeText(l.text)}>Copy</button>
              </details>
            {/each}
          {/if}
        {/if}
      </section>
    </div>
    <footer>
      {#if resettable}<button type="button" class="left" onclick={resetPage}>Reset This Page</button>{/if}
      <button type="button" onclick={onClose}>Cancel</button>
      <button type="button" class="primary" onclick={ok}>OK</button>
    </footer>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 5000;
    display: grid;
    place-items: center;
    background: rgba(0, 0, 0, 0.5);
  }
  .dialog {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr) auto;
    width: min(860px, 96vw);
    height: min(680px, 94vh);
    border: 1px solid var(--border-strong);
    background: var(--surface-2);
    box-shadow: 0 16px 40px rgba(0, 0, 0, 0.6);
    font-size: 12px;
  }
  h1 {
    margin: 0;
    font-size: 14px;
    font-weight: 600;
  }
  .body {
    display: grid;
    grid-template-columns: 170px minmax(0, 1fr);
    min-height: 0;
    gap: 0;
    border-top: 1px solid var(--border);
    border-bottom: 1px solid var(--border);
  }
  nav {
    display: flex;
    flex-direction: column;
    overflow: auto;
    padding: 6px 0;
    background: var(--surface-1);
    border-right: 1px solid var(--border);
  }
  nav button {
    /* Never squeezed: with many results the list scrolls, and the rows must keep their height. */
    flex: none;
    height: auto;
    padding: 4px 12px;
    border: 0;
    border-left: 2px solid transparent;
    background: transparent;
    color: var(--text-dim);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .find {
    margin: 0 8px 6px;
    padding: 3px 6px;
    border: 1px solid var(--border-strong);
    background: var(--surface-2);
    color: var(--text);
    font: inherit;
  }
  nav button.hit {
    height: auto;
    display: grid;
    gap: 2px;
  }
  .snip {
    color: var(--text-faint);
    font-size: 10px;
    line-height: 1.3;
    overflow-wrap: anywhere;
  }
  .none {
    margin: 4px 12px;
    color: var(--text-faint);
  }
  :global(::highlight(settings-find)) {
    background: rgba(255, 200, 0, 0.45);
    color: inherit;
  }
  nav button:hover {
    color: var(--text);
  }
  nav button.on {
    border-left-color: var(--accent);
    background: var(--surface-3);
    color: var(--text);
  }
  nav button.later {
    color: var(--text-faint);
  }
  .page {
    display: flex;
    flex-direction: column;
    gap: 8px;
    overflow: auto;
    padding: 10px 16px 14px;
  }
  h2 {
    margin: 0 0 2px;
    padding-bottom: 4px;
    border-bottom: 1px solid var(--border);
    font-size: 13px;
    font-weight: 600;
  }
  fieldset {
    display: grid;
    gap: 4px;
    margin: 0;
    padding: 4px 10px 8px;
    border: 1px solid var(--border);
    border-radius: 3px;
  }
  legend {
    padding: 0 4px;
    color: var(--text-dim);
  }
  label {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
  }
  .row {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .dim {
    color: var(--text-faint);
  }
  .why {
    color: var(--text-faint);
    font-style: italic;
  }
  .note {
    margin: 0;
    color: var(--text-dim);
  }
  .later-note {
    margin: 0;
    padding: 6px 8px;
    border-left: 2px solid var(--accent-dim);
    background: var(--surface-1);
    color: var(--text-dim);
  }
  .colors {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 48px auto;
    gap: 6px 10px;
    align-items: center;
    max-width: 420px;
  }
  input[type="color"] {
    width: 44px;
    height: 20px;
    padding: 0;
    border: 1px solid var(--border-strong);
    background: transparent;
  }
  input[type="number"],
  input[type="text"],
  select,
  button {
    height: 22px;
    padding: 0 6px;
    border: 1px solid var(--border-strong);
    border-radius: 2px;
    background: var(--surface-1);
    color: var(--text);
    font: inherit;
  }
  input[type="number"] {
    width: 64px;
  }
  button {
    flex-shrink: 0;
    white-space: nowrap;
  }
  button:disabled,
  select:disabled,
  input:disabled {
    opacity: 0.5;
  }
  table {
    border-collapse: collapse;
    max-width: 420px;
  }
  td {
    padding: 2px 8px 2px 0;
    color: var(--text-dim);
  }
  td.num {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  pre {
    margin: 4px 0;
    padding: 6px 8px;
    overflow-x: auto;
    border: 1px solid var(--border);
    background: var(--surface-1);
    font-size: 11px;
  }
  details {
    margin: 4px 0;
  }
  code {
    font-family: var(--font-mono);
    word-break: break-all;
  }
  footer {
    display: flex;
    gap: 8px;
    justify-content: flex-end;
    padding: 10px 14px;
  }
  footer .left {
    margin-right: auto;
  }
  footer button {
    min-width: 72px;
  }
  .primary {
    border-color: var(--accent);
    background: var(--accent);
    color: var(--on-accent, #fff);
  }
  .outmap {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 4px 10px;
    align-items: center;
    max-width: 360px;
  }
  .outmap .head {
    grid-column: 1 / -1;
    margin-top: 6px;
    color: var(--text);
    font-weight: 600;
  }

  /* One tidy rhythm across every page: checkboxes and radios hang to the left of their text,
     the short "why" line sits under its label, notes are small and easy to skim. */
  .page {
    gap: 12px;
    padding: 12px 20px 18px;
  }
  h2 {
    margin: 0 0 4px;
    padding-bottom: 6px;
    font-size: 14px;
  }
  fieldset {
    gap: 8px;
    padding: 8px 12px 12px;
    background: var(--surface-1);
  }
  legend {
    font-weight: 600;
  }
  label:has(> input[type="checkbox"]),
  label:has(> input[type="radio"]) {
    display: block;
    padding-left: 24px;
    line-height: 1.4;
  }
  label > input[type="checkbox"],
  label > input[type="radio"] {
    float: left;
    margin: 2px 0 0 -24px;
  }
  label .why {
    display: block;
    margin-top: 2px;
    font-style: normal;
    font-size: 11px;
  }
  .note {
    max-width: 64ch;
    font-size: 11px;
    line-height: 1.45;
    color: var(--text-faint);
  }
  label.row,
  .row {
    flex-wrap: wrap;
  }
  input[type="number"] {
    width: 64px;
  }
</style>
