<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) The GeekCast Radio Network, LLC.
  This file is part of Altered Audio Editor.

  Voice Chain: up to 16 effects in order on the selected clip or track.
  Pick a preset or add effects one by one, bypass or reorder them, and
  set each effect's controls below the list. Every change is one
  undoable step, and playback picks it up from where it is: sliders
  apply as they move (a drag is one step), and the meters show the
  track chain's level going in and coming out.

  In the Waveform editor the chain is a preview on the open file: it
  plays but changes nothing until Apply writes it into the selection
  (or the whole file) as one undoable edit.
-->
<script lang="ts">
  import PresetPicker from "./PresetPicker.svelte";
  import type { PickerGroup } from "./preset-picker";
  import Knob from "../../app/Knob.svelte";
  import { isPluginEffect } from "../../app/plugin-sync";
  import ValueField from "./ValueField.svelte";
  import { presetMenu } from "./preset-menu";
  import { exportText, effectsCatalog, learnNoisePrint, pluginOpenWindow, pluginRestart, pluginsRegistry, prerenderState, type EffectInfo, type EffectParamInfo, type LearnSource, type PrerenderSaid } from "../../app/core";
  import { markStopped, pluginsVersion, stoppedPlugins } from "../../stores/plugins";
  import { editor, type EditorState } from "../../stores/editor";
  import { chainTarget } from "../../stores/chain-target";
  import type { CommandRunner } from "../../stores/media-pool";
  import type { Preferences } from "../../stores/preferences";
  import { MASTER_CHAIN, meterFraction, type MeterLevel, type TransportState, type TransportStore } from "../../stores/transport";
  import { keyChoices, MASTER_ID } from "../mixer/routing";
  import type { EffectChainDoc, EffectSlotDoc, EffectTarget, SessionDoc, SessionStore } from "../../stores/session";
  import type { AutoTake } from "../../app/auto-take";
  import {
    addsOne,
    addSlot,
    addSlotAt,
    layoutSlots,
    moveSlotToIndex,
    applyPreset,
    BUILTIN_PRESETS,
    CATEGORY_COLORS,
    chainOf,
    formatParam,
    fromSlider,
    MAX_SLOTS,
    moveSlot,
    replaceSlot,
    newSlot,
    paramValue,
    presetFrom,
    removeSlot,
    sanitizePresets,
    setParam,
    setSlot,
    toSlider,
    pluginMenuGroups,
    type ChainPreset,
    type MenuPlugin,
  } from "./chain";
  import ContextMenu, { type ContextItem } from "../../app/ContextMenu.svelte";
  import ResponseGraph from "./ResponseGraph.svelte";
  import ReverbPanel from "./ReverbPanel.svelte";
  import EqGraph from "./EqGraph.svelte";
  import PhaseCurveGraph from "./PhaseCurveGraph.svelte";
  import DynamicsCurveGraph from "./DynamicsCurveGraph.svelte";
  import { curveGroupShown, DYNAMICS_CURVE } from "./dynamics-curve";
  import EffectControls from "./EffectControls.svelte";
  import NoiseShapeGraph from "./NoiseShapeGraph.svelte";
  import TubePanel from "./TubePanel.svelte";
  import LevelerPanel from "./LevelerPanel.svelte";
  import { settings } from "../../stores/settings";
  import AmpPanel from "./AmpPanel.svelte";
  import VoxStripPanel from "./VoxStripPanel.svelte";
  import { applyEffectPreset, bankWith, builtinPresets, bankWithout, effectPresetFrom, sanitizeBank, type EffectPresetBank } from "./effect-presets";
  import { groupShown, PHASE_CURVE } from "./phase-curve";
  import { GRAPHED } from "./graph";
  import DynamicsPanel from "./DynamicsPanel.svelte";
  import { importAuditionRacks } from "./audition-presets";
  import { mergePack, packPresets, readPack } from "./preset-pack";
  import { favoriteIds, favoritePresetNames, KEY_FAVORITES, KEY_PRESET_FAVORITES, toggleFavorite } from "./favorites";
  import InfoTip from "../../app/InfoTip.svelte";
  import { effectHelp } from "./effect-help";
  import { clampBox, effectWindowRequest, hideEffectWindows, portal, type WindowBox } from "./effect-window";
  import { dropEdit, effectMenu, ownerKey, slotOver, startSlotDrag, type SlotSpot } from "./slot-drag";

  interface Props {
    session: SessionStore;
    runner: CommandRunner;
    prefs: Preferences;
    ask: (title: string, label: string, value: string) => Promise<string | null>;
    /** Playback, for the chain meters. */
    transport?: TransportStore;
    /** The Waveform editor's file and playback, for the preview chain. */
    wave?: SessionStore;
    waveTransport?: TransportStore;
    /** Writes the preview chain into the file (selection or whole file). */
    onApplyWave?: (chain: EffectChainDoc) => Promise<void>;
    onNotice?: (m: string) => void;
    onError?: (e: unknown) => void;
    /** Takes slider moves while a take records automation. */
    autoTake?: AutoTake;
  }

  const { session, runner, prefs, ask, transport, wave, waveTransport, onApplyWave, onNotice = () => {}, onError = console.error, autoTake }: Props = $props();
  const KEY_PRESETS = "voiceChain.presets";
  const KEY_FX_PRESETS = "voiceChain.effectPresets";
  const KEY_TAB = "voiceChain.tab";
  const KEY_IO = "voiceChain.showIO";

  let doc = $state<SessionDoc | null>(null);
  $effect(() =>
    session.subscribe((d) => {
      doc = d;
    }),
  );
  let waveDoc = $state<SessionDoc | null>(null);
  $effect(() =>
    wave?.subscribe((d) => {
      waveDoc = d;
    }),
  );
  let ed = $state<EditorState>(editor.current());
  $effect(() =>
    editor.subscribe((s) => {
      ed = s;
    }),
  );

  let catalog = $state<EffectInfo[]>([]);
  let loadError = $state<string | null>(null);
  // Loads again after a plug-in scan.
  $effect(() =>
    pluginsVersion.subscribe(() => {
      void effectsCatalog()
        .then((c) => (catalog = c))
        .catch((e) => (loadError = String(e)));
      void pluginsRegistry()
        .then((r) => (menuPlugins = r.plugins.filter((p) => !p.instrument)))
        .catch(() => (menuPlugins = []));
    }),
  );
  /** Installed effect plug-ins with their maker and type, for the Add effect menu. */
  let menuPlugins = $state<MenuPlugin[]>([]);

  /**
   * Opens a slot the way its effect is best edited: a plug-in in its own
   * window (when it has one and is running), anything else in the
   * settings window here.
   */
  function openSlot(s: EffectSlotDoc) {
    const info = byId.get(s.effect);
    if (info?.plugin && info.hasWindow && !$stoppedPlugins.has(s.id)) openPluginWindow(s);
    else openWindow(s.id);
  }

  /** Opens a plug-in's own window (it runs in its own process). */
  function openPluginWindow(s: EffectSlotDoc) {
    const name = byId.get(s.effect)?.name ?? "Plug-in";
    void pluginOpenWindow($state.snapshot(s) as EffectSlotDoc, label ? `${name} - ${label}` : name).catch(onError);
  }

  /** Starts a stopped plug-in again; it comes back with the next playback. */
  function restartPlugin(s: EffectSlotDoc) {
    void pluginRestart(s.id)
      .then(() => {
        markStopped(s.id, null);
        onNotice("The plug-in starts again with the next playback.");
      })
      .catch(onError);
  }
  const byId = $derived(new Map(catalog.map((e) => [e.id, e])));
  const known = $derived(new Set(catalog.map((e) => e.id)));
  const categories = $derived([...new Set(catalog.map((e) => e.category))]);
  // Music tools are offered in the Add effect menus only with Music Mode on; a slot that already holds one keeps working.
  let music = $state(settings.current.musicMode || settings.current.ampModelAlways);
  /** How far down the level meters reach (Settings, or right-click the Levels meter). */
  let meterRange = $state(settings.current.meterRangeDb);
  $effect(() =>
    settings.subscribe((v) => {
      music = v.musicMode || v.ampModelAlways;
      meterRange = v.meterRangeDb;
    }),
  );
  const menuCatalog = $derived(music ? catalog : catalog.filter((e) => e.id !== "altaudio.amp_model"));

  let userPresets = $state<ChainPreset[]>([]);
  /** Saved settings for single effects, by effect id: the Presets bar in an effect's window. */
  let fxBank = $state<EffectPresetBank>({});
  let tab = $state<"clip" | "track">("track");
  /** The Input, Output and Mix controls under the list; the second button under it hides them. */
  let showIO = $state(true);
  function toggleIO() {
    showIO = !showIO;
    prefs.set(KEY_IO, showIO);
  }
  // svelte-ignore state_referenced_locally
  void prefs.load().then(() => {
    userPresets = sanitizePresets(prefs.raw(KEY_PRESETS));
    fxBank = sanitizeBank(prefs.raw(KEY_FX_PRESETS));
    if (prefs.raw(KEY_TAB) === "clip") tab = "clip";
    if (prefs.raw(KEY_IO) === false) showIO = false;
  });
  /** What the level meters are showing, for their tooltip. */
  function meterNote(): string {
    if (onMaster || bus) {
      if (!ts?.playing) return "Meters move while playing.";
      if (!chainMeter) return `This chain does nothing yet, or nothing feeds the ${onMaster ? "master" : "bus"}.`;
      return `${onMaster ? "Master" : "Bus"} chain level going in and coming out.`;
    }
    if (!meterTrack) return "Meters show a track's chain while playing.";
    if (tab === "clip" && !inWave) return `Meters show the track chain of ${meterTrack.name}. Clip chains are not metered yet.`;
    if (!ts?.playing) return "Meters move while playing.";
    if (!chainMeter) return "This track's chain does nothing yet, so there is nothing to meter.";
    return "Track chain level going in and coming out.";
  }
  function setTab(t: "clip" | "track") {
    tab = t;
    prefs.set(KEY_TAB, t);
  }

  // What the chain belongs to. While an effect's window is open, the panel
  // stays on that chain, so clicking another track or clip in the editor
  // does not take the window away.
  let hold = $state<{ owner: string | null; clip: string | null } | null>(null);
  const oneClip = $derived(hold ? hold.clip : ed.selectedClips.size === 1 ? [...ed.selectedClips][0]! : null);
  const clipTrack = $derived(oneClip ? doc?.tracks.find((t) => t.clips.some((c) => c.id === oneClip)) : undefined);
  // The track picked in the panel wins; otherwise the selected track,
  // the selected clip's track, or the first track, so the chain is never
  // hidden just because nothing is selected yet.
  let pickedTrack = $state<string | null>(null);
  // Derived values only signal when they change, so this runs on a new
  // selection, not on every editor update.
  const selTrack = $derived(ed.selectedTrack);
  $effect(() => {
    // A new selection in the editor takes over from the panel's pick (not while a window holds it).
    void selTrack;
    void oneClip;
    if (!hold) pickedTrack = null;
  });
  const track = $derived(
    (hold ? doc?.tracks.find((t) => t.id === hold!.owner) : undefined) ??
      doc?.tracks.find((t) => t.id === pickedTrack) ??
      doc?.tracks.find((t) => t.id === ed.selectedTrack) ??
      clipTrack ??
      doc?.tracks[0],
  );
  const clip = $derived(oneClip ? clipTrack?.clips.find((c) => c.id === oneClip) : undefined);
  const inWave = $derived(ed.mode === "waveform");
  const waveTrack = $derived(waveDoc?.tracks[0]);
  // Track Effects also shows a bus's or the master's chain, picked here or in the Mixer.
  const ownerId = $derived(hold ? hold.owner : (pickedTrack ?? ed.selectedTrack));
  const onTrackTab = $derived(!inWave && tab === "track");
  const bus = $derived(onTrackTab ? doc?.buses?.find((b) => b.id === ownerId) : undefined);
  const onMaster = $derived(onTrackTab && !!doc && ownerId === MASTER_ID);
  // Tell the Editor whose chain this is, so it can mark that row.
  $effect(() => {
    chainTarget.set(onTrackTab ? (onMaster ? MASTER_ID : (bus?.id ?? track?.id ?? null)) : null);
  });
  $effect(() => () => chainTarget.set(null));
  const target = $derived.by((): EffectTarget | null => {
    if (inWave) return waveTrack ? { kind: "track", id: waveTrack.id } : null;
    if (tab === "clip") return clip ? { kind: "clip", id: clip.id } : null;
    if (onMaster) return { kind: "master" };
    if (bus) return { kind: "bus", id: bus.id };
    return track ? { kind: "track", id: track.id } : null;
  });
  /** The track the Pre-render button is about. */
  const renderable = $derived(!inWave && !onMaster && !bus ? (tab === "clip" ? clipTrack : track) : undefined);
  const renderOn = $derived(!!renderable?.pre_render);
  const renderId = $derived(renderable?.id);
  let renderSaid = $state<PrerenderSaid | null>(null);
  // Asks how the file is coming along while the switch is on.
  $effect(() => {
    const id = renderId;
    renderSaid = null;
    if (!renderOn || !id) return;
    let live = true;
    const look = () =>
      prerenderState(id)
        .then((s) => {
          if (live) renderSaid = s;
        })
        .catch(() => {});
    void look();
    const timer = setInterval(() => void look(), 700);
    return () => {
      live = false;
      clearInterval(timer);
    };
  });
  const RENDER_OFF =
    "Pre-render Track: play this track's clips and effects from a file, to take load off the processor. Your clips and effects stay as they are, and exports always use them.";
  const renderTitle = $derived(!renderable ? "Only a track can be pre-rendered" : renderOn ? (renderSaid?.words ?? "Pre-render is on") : RENDER_OFF);
  function toggleRender() {
    if (!renderable) return;
    const op = { op: "set_track" as const, id: renderable.id, changes: { pre_render: !renderOn } };
    void session.edit(renderOn ? "Turn Pre-render Off" : "Pre-render Track", op, runner).catch(onError);
  }
  /** Whose chain the sidechain choices are for: a track, bus or the master. */
  const keyOwner = $derived(onMaster ? MASTER_ID : (bus?.id ?? track?.id ?? null));
  const why = $derived(
    inWave
      ? "Open a file in the Waveform editor to try a Voice Chain on it."
      : tab === "clip"
        ? ed.selectedClips.size > 1
          ? "Select one clip to see its effects."
          : "Select a clip to give it effects."
        : "Add a track to the session to give it effects.",
  );
  const label = $derived(
    inWave ? "Preview on the open file" : tab === "clip" ? (clip ? `Clip: ${clip.name}` : "") : onMaster ? "Master" : bus ? `Bus: ${bus.name}` : track ? `Track: ${track.name}` : "",
  );
  const chain = $derived(
    chainOf(inWave ? waveTrack?.effects : tab === "clip" ? clip?.effects : onMaster ? doc?.master?.effects : bus ? bus.effects : track?.effects),
  );

  /** A clip's, the master's and the open file's effects have no fader to come after. */
  const canMove = $derived(!inWave && tab === "track" && !onMaster && (!!bus || !!track));
  const faderTitle = $derived(
    !canMove
      ? "Only a track's or a bus's effects can move to the other side of its fader"
      : chain.after_fader
        ? "Effects after the fader: they hear the sound at the level and pan you set. Click to put them before it."
        : "Effects before the fader, as usual: moving the fader does not change what they hear. Click to put them after it.",
  );
  function toggleFader() {
    const { after_fader: after, ...rest } = chain;
    commit(after ? "Effects Before the Fader" : "Effects After the Fader", after ? rest : { ...rest, after_fader: true });
  }

  let selectedSlot = $state<string | null>(null);
  const slot = $derived(chain.slots.find((s) => s.id === selectedSlot) ?? chain.slots[0] ?? null);
  const slotInfo = $derived(slot ? byId.get(slot.effect) : undefined);

  // Effect settings open in a floating window, one effect at a time.
  let winOpen = $state(false);
  let winBox = $state<WindowBox>({ x: 340, y: 140 });
  let winEl = $state<HTMLElement | null>(null);
  const winSlot = $derived(winOpen ? (chain.slots.find((s) => s.id === selectedSlot) ?? null) : null);
  const winInfo = $derived(winSlot ? byId.get(winSlot.effect) : undefined);
  const winIndex = $derived(winSlot ? chain.slots.indexOf(winSlot) : -1);
  let centeredFor: string | null = null;
  function openWindow(id: string) {
    selectedSlot = id;
    winOpen = true;
    // Each time a window opens it starts in the middle of the screen.
    centeredFor = null;
  }
  $effect(() => {
    const el = winEl;
    if (!winOpen) {
      centeredFor = null;
      return;
    }
    if (!el || centeredFor === (winSlot?.id ?? "")) return;
    centeredFor = winSlot?.id ?? "";
    const r = el.getBoundingClientRect();
    const w = r.width || 380;
    const h = r.height || 300;
    winBox = clampBox({ x: (window.innerWidth - w) / 2, y: (window.innerHeight - h) / 2 }, w, h, window.innerWidth, window.innerHeight);
  });
  // Hold the chain while a window is open; let go when it closes.
  $effect(() => {
    if (winOpen && !hold) hold = { owner: onMaster ? MASTER_ID : (bus?.id ?? track?.id ?? null), clip: tab === "clip" ? (clip?.id ?? null) : null };
    if (!winOpen && hold) hold = null;
  });
  // Effects added from the Effects menu open here too.
  $effect(() => {
    const id = $effectWindowRequest;
    if (!id) return;
    if (!chain.slots.some((x) => x.id === id) && !inWave) {
      if (clip?.effects?.slots.some((x) => x.id === id) && tab !== "clip") setTab("clip");
      else if (track?.effects?.slots.some((x) => x.id === id) && tab !== "track") setTab("track");
      else return;
    }
    effectWindowRequest.set(null);
    openWindow(id);
  });
  // Effects > Hide All Effect Windows closes the settings window.
  let hideSeen = $hideEffectWindows;
  $effect(() => {
    const n = $hideEffectWindows;
    if (n !== hideSeen) {
      hideSeen = n;
      winOpen = false;
    }
  });
  function dragWindow(e: PointerEvent) {
    if ((e.target as HTMLElement).closest("button")) return;
    e.preventDefault();
    const sx = e.clientX - winBox.x;
    const sy = e.clientY - winBox.y;
    const move = (m: PointerEvent) => {
      const r = winEl?.getBoundingClientRect();
      winBox = clampBox({ x: m.clientX - sx, y: m.clientY - sy }, r?.width ?? 360, r?.height ?? 300, window.innerWidth, window.innerHeight);
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  }

  function commit(what: string, next: EffectChainDoc | null) {
    if (!target) return;
    if (!next) {
      onNotice(`A Voice Chain holds ${MAX_SLOTS} effects.`);
      return;
    }
    const op = { op: "set_effects", target, chain: next } as const;
    // The Waveform preview is not an edit: it never enters undo, and Apply is the edit.
    if (inWave) void wave?.apply(op).catch(onError);
    else void session.edit(what, op, runner).catch(onError);
  }

  const waveSel = $derived(waveDoc?.view.selection && waveDoc.view.selection.end > waveDoc.view.selection.start ? waveDoc.view.selection : null);
  let applying = $state(false);
  async function applyWave() {
    if (!onApplyWave || applying) return;
    applying = true;
    try {
      await onApplyWave($state.snapshot(chain) as EffectChainDoc);
    } catch (e) {
      onError(e);
    } finally {
      applying = false;
    }
  }

  function add(id: string) {
    const info = byId.get(id);
    if (!info) return;
    const s = newSlot(info, crypto.randomUUID());
    commit(`Add ${info.name}`, addSlot(chain, s));
    openSlot(s);
  }

  /** Adds an effect into numbered slot `at` (0 first). */
  function addAt(id: string, at: number) {
    const info = byId.get(id);
    if (!info) return;
    const s = newSlot(info, crypto.randomUUID());
    commit(`Add ${info.name}`, addSlotAt(chain, s, at));
    openSlot(s);
  }

  /** An empty slot's Add button: the families as submenus, adding into that slot. */
  function openAddMenu(e: MouseEvent, at: number) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    slotMenu = { x: r.left, y: r.bottom, items: familyItems((id) => addAt(id, at)) };
  }

  /** Where this chain's slot rows say they belong, for dragging effects between chains. */
  const owner = $derived(target && !inWave ? ownerKey(target) : "wave");
  const rows = $derived(layoutSlots(chain));
  /** A dragged effect let go over a slot: moved here, or copied from another chain. */
  function dropSlot(s: EffectSlotDoc, to: SlotSpot) {
    if (to.owner === owner) {
      commit("Move Effect", moveSlotToIndex(chain, s.id, to.index));
      return;
    }
    if (inWave || !target || !doc) return;
    const ed = dropEdit(doc, target, $state.snapshot(s) as EffectSlotDoc, to, () => crypto.randomUUID());
    if (ed) void session.edit(ed.label, ed.op, runner).catch(onError);
    else onNotice(`A Voice Chain holds ${MAX_SLOTS} effects.`);
  }

  // Slot rows: drag to reorder, Alt+Up or Alt+Down on a row, and a right-click menu.
  let slotMenu = $state<{ x: number; y: number; items: ContextItem[] } | null>(null);
  function onRowKey(e: KeyboardEvent, id: string) {
    if (!e.altKey || (e.key !== "ArrowUp" && e.key !== "ArrowDown")) return;
    e.preventDefault();
    commit("Move Effect", moveSlot(chain, id, e.key === "ArrowUp" ? -1 : 1));
  }
  /** The effects of each family as submenus, for adding or replacing a slot. */
  function familyItems(pick: (id: string) => void): ContextItem[] {
    return effectMenu(menuCatalog, menuPlugins, pick, favs) as ContextItem[];
  }
  /** The menu for a slot, empty or not: Edit and Remove first, then the effects to put there. */
  function slotItems(s: EffectSlotDoc | undefined, at: number): ContextItem[] {
    const info = s ? byId.get(s.effect) : undefined;
    const none = "There is no effect in this slot yet.";
    const items: ContextItem[] = s
      ? [
          { kind: "item", label: info?.plugin && info.hasWindow ? "Open Plug-in Window" : "Edit Effect", run: () => openSlot(s) },
          ...(info?.plugin ? [{ kind: "item", label: "Show Controls", run: () => openWindow(s.id) } as ContextItem] : []),
          { kind: "item", label: "Remove Effect", run: () => commit(`Remove ${info?.name ?? "Effect"}`, removeSlot(chain, s.id)) },
        ]
      : [
          { kind: "item", label: "Edit Effect", disabled: true, reason: none, run: () => {} },
          { kind: "item", label: "Remove Effect", disabled: true, reason: none, run: () => {} },
        ];
    items.push({ kind: "sep" });
    items.push(
      ...familyItems((id) => {
        if (!s) {
          addAt(id, at);
          return;
        }
        const ni = byId.get(id);
        if (!ni) return;
        const fresh = newSlot(ni, crypto.randomUUID());
        commit(`Replace with ${ni.name}`, replaceSlot(chain, s.id, fresh));
        openWindow(fresh.id);
      }),
    );
    return items;
  }
  function openSlotMenu(e: MouseEvent, s: EffectSlotDoc | undefined, at: number) {
    e.preventDefault();
    slotMenu = { x: e.clientX, y: e.clientY, items: slotItems(s, at) };
  }
  /** The arrow at the end of a row opens the same menu beside the button. */
  function openSlotArrow(e: MouseEvent, s: EffectSlotDoc | undefined, at: number) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    slotMenu = { x: r.left, y: r.bottom, items: slotItems(s, at) };
  }

  function openDeleteMenu(e: MouseEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    slotMenu = {
      x: r.left,
      y: r.bottom,
      items: userPresets.map((p) => ({ kind: "item", label: `Delete "${p.name}"`, run: () => deletePreset(p.name) }) as ContextItem),
    };
  }

  let favs = $state<string[]>(favoriteIds());
  let presetFavs = $state<string[]>(favoritePresetNames());
  /** The preset picked last; the star beside Presets stars or unstars it. */
  let lastPreset = $state<string | null>(null);
  $effect(() => {
    void prefs.load().then(() => {
      favs = favoriteIds();
      presetFavs = favoritePresetNames();
    });
  });
  function togglePresetFav() {
    if (!lastPreset) return;
    presetFavs = toggleFavorite(presetFavs, lastPreset);
    prefs.set(KEY_PRESET_FAVORITES, $state.snapshot(presetFavs));
  }
  function toggleFav(effect: string) {
    favs = toggleFavorite(favs, effect);
    prefs.set(KEY_FAVORITES, $state.snapshot(favs));
  }

  let auditionInput = $state<HTMLInputElement | null>(null);
  /** Brings in the effect chains from an Audition EffectPresets.xml as Voice Chain presets. */
  async function importAudition(file: File | undefined) {
    if (!file) return;
    try {
      const r = importAuditionRacks(await file.text());
      if (r.chains === 0) {
        onNotice("No effect chains were found in that file. Pick the effect presets .xml file you exported from your other editor.");
        return;
      }
      const names = new Set(r.presets.map((p) => p.name));
      userPresets = [...userPresets.filter((p) => !names.has(p.name)), ...r.presets].sort((a, b) => a.name.localeCompare(b.name));
      prefs.set(KEY_PRESETS, $state.snapshot(userPresets));
      const left = r.missing.length ? ` ${r.missing.length} Audition ${r.missing.length === 1 ? "effect has" : "effects have"} no match here and ${r.missing.length === 1 ? "was" : "were"} left out: ${r.missing.slice(0, 4).map((m) => m.name).join(", ")}${r.missing.length > 4 ? ", and more" : ""}.` : "";
      onNotice(`Imported ${r.chains} ${r.chains === 1 ? "chain" : "chains"} under Yours. They use the same effects in the same order with our starting settings; limiter ceilings carry over.${left}`);
    } catch (e) {
      onError(e);
    }
  }

  let packInput = $state<HTMLInputElement | null>(null);
  /** Saves your Voice Chain and single-effect presets to one file. */
  async function exportPack() {
    const count = userPresets.length + Object.values(fxBank).reduce((n, l) => n + l.length, 0);
    if (count === 0) {
      onNotice("You have no saved presets to export yet.");
      return;
    }
    try {
      const path = await exportText("My Presets", null, "Export My Presets", "Altered Audio presets", "json", packPresets($state.snapshot(userPresets), $state.snapshot(fxBank)));
      if (path) onNotice(`Exported ${count} ${count === 1 ? "preset" : "presets"}.`);
    } catch (e) {
      onError(e);
    }
  }
  /** Adds the presets from a pack. Nothing you have is replaced; a taken name gets a number. */
  async function importPack(file: File | undefined) {
    if (!file) return;
    try {
      const pack = readPack(await file.text());
      if ("error" in pack) {
        onNotice(pack.error);
        return;
      }
      const m = mergePack($state.snapshot(userPresets), $state.snapshot(fxBank), pack, BUILTIN_PRESETS.map((p) => p.name));
      userPresets = m.chains;
      fxBank = m.bank;
      prefs.set(KEY_PRESETS, $state.snapshot(userPresets));
      prefs.set(KEY_FX_PRESETS, $state.snapshot(fxBank));
      const n = m.addedChains + m.addedEffects;
      const extra = [m.renamed ? `${m.renamed} got a new name because theirs was taken` : "", m.full ? `${m.full} did not fit (60 per effect)` : ""].filter(Boolean).join("; ");
      onNotice(n === 0 ? "Everything in that pack is already here." : `Added ${n} ${n === 1 ? "preset" : "presets"}${extra ? `; ${extra}` : ""}.`);
    } catch (e) {
      onError(e);
    }
  }

  function choosePreset(name: string) {
    const p = [...userPresets, ...BUILTIN_PRESETS].find((x) => x.name === name);
    if (!p) return;
    lastPreset = p.name;
    const next = applyPreset(chain, p, known, () => crypto.randomUUID());
    // A preset brings effects, not where they sit.
    if (next && chain.after_fader) next.after_fader = true;
    else if (next) delete next.after_fader;
    selectedSlot = next?.slots[addsOne(p) ? next.slots.length - 1 : 0]?.id ?? null;
    commit(`Preset ${p.name}`, next);
  }

  async function savePreset() {
    const name = (await ask("Save Voice Chain Preset", "Preset name", ""))?.trim();
    if (!name) return;
    if (BUILTIN_PRESETS.some((p) => p.name === name)) {
      onNotice(`"${name}" is a built-in preset. Pick another name.`);
      return;
    }
    userPresets = [...userPresets.filter((p) => p.name !== name), presetFrom(name, chain)].sort((a, b) => a.name.localeCompare(b.name));
    prefs.set(KEY_PRESETS, $state.snapshot(userPresets));
    onNotice(`Saved preset ${name}.`);
  }

  function deletePreset(name: string) {
    userPresets = userPresets.filter((p) => p.name !== name);
    prefs.set(KEY_PRESETS, $state.snapshot(userPresets));
    onNotice(`Deleted preset ${name}.`);
  }

  // Presets for the effect whose window is open.
  function chooseFxPreset(name: string) {
    if (!winSlot || !winInfo) return;
    const p = (fxBank[winSlot.effect] ?? []).find((x) => x.name === name) ?? builtinPresets(winSlot.effect).find((x) => x.name === name);
    if (p) commit(`${winInfo.name} Preset ${p.name}`, applyEffectPreset(chain, winSlot.id, p, winInfo));
  }

  function fxPickerGroups(effect: string): PickerGroup[] {
    const built = builtinPresets(effect).map((p) => p.name);
    const mine = (fxBank[effect] ?? []).map((p) => p.name);
    return built.length ? [{ label: "Built in", names: built }, { label: "Yours", names: mine }] : [{ label: "Yours", names: mine }];
  }

  async function saveFxPreset() {
    if (!winSlot || !winInfo) return;
    const name = (await ask(`Save ${winInfo.name} Preset`, "Preset name", winSlot.preset ?? ""))?.trim();
    if (!name) return;
    const { preset, dataLeftOut } = effectPresetFrom(name, winSlot, winInfo);
    fxBank = bankWith(fxBank, winSlot.effect, preset);
    prefs.set(KEY_FX_PRESETS, $state.snapshot(fxBank));
    commit(`Name Preset ${preset.name}`, setSlot(chain, winSlot.id, { preset: preset.name }));
    onNotice(dataLeftOut ? `Saved preset ${preset.name}. The file this effect has loaded is too large to keep in a preset, so applying it leaves that file as it is.` : `Saved preset ${preset.name}.`);
  }

  function openFxDeleteMenu(e: MouseEvent) {
    if (!winSlot) return;
    const effect = winSlot.effect;
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    slotMenu = {
      x: r.left,
      y: r.bottom,
      items: (fxBank[effect] ?? []).map(
        (p) =>
          ({
            kind: "item",
            label: `Delete "${p.name}"`,
            run: () => {
              fxBank = bankWithout(fxBank, effect, p.name);
              prefs.set(KEY_FX_PRESETS, $state.snapshot(fxBank));
              onNotice(`Deleted preset ${p.name}.`);
            },
          }) as ContextItem,
      ),
    };
  }

  // Sliders show the value while dragging and apply as they move, a
  // few times a second, so playback follows. Consecutive changes to one
  // control merge into one undo step. Controls that change an effect's
  // look-ahead would restart playback each time, so they apply on release.
  let draft = $state<{ key: string; value: number } | null>(null);
  const LIVE_MS = 90;
  let liveTimer: ReturnType<typeof setTimeout> | undefined;
  let liveNext: (() => void) | null = null;
  function live(fn: () => void) {
    liveNext = fn;
    if (liveTimer) return;
    liveTimer = setTimeout(() => {
      liveTimer = undefined;
      const f = liveNext;
      liveNext = null;
      f?.();
    }, LIVE_MS);
  }
  function settle() {
    clearTimeout(liveTimer);
    liveTimer = undefined;
    liveNext = null;
  }
  $effect(() => () => clearTimeout(liveTimer));
  const paramLabel = (s: EffectSlotDoc, p: EffectParamInfo) => `${byId.get(s.effect)?.name ?? "Effect"} ${p.name}`;
  function shown(s: EffectSlotDoc, p: EffectParamInfo): number {
    return draft && draft.key === `${s.id}.${p.key}` ? draft.value : paramValue(s, p);
  }
  /** Offers a built-in effect control's move to a recording take; true when it took it. */
  function rec(s: EffectSlotDoc, p: EffectParamInfo, phase: "grab" | "move" | "release", v: number): boolean {
    if (!autoTake || inWave || !target || (target.kind !== "track" && target.kind !== "bus")) return false;
    if (p.hidden || p.retimes || p.toggle || p.choices) return false;
    return autoTake.control(target.id, { type: "effect_param", slot_id: s.id, param: p.key }, phase, v);
  }
  function drag(s: EffectSlotDoc, p: EffectParamInfo, v: number) {
    if (draft?.key !== `${s.id}.${p.key}`) rec(s, p, "grab", paramValue(s, p));
    draft = { key: `${s.id}.${p.key}`, value: v };
    if (rec(s, p, "move", v)) return;
    if (p.retimes) return;
    const id = s.id;
    live(() => {
      const cur = chain.slots.find((x) => x.id === id);
      if (cur && paramValue(cur, p) !== v) commit(paramLabel(cur, p), setParam(chain, id, p, v));
    });
  }
  function setValue(s: EffectSlotDoc, p: EffectParamInfo, v: number) {
    settle();
    draft = null;
    if (rec(s, p, "move", v)) {
      rec(s, p, "release", v);
      return;
    }
    const cur = chain.slots.find((x) => x.id === s.id) ?? s;
    if (v === paramValue(cur, p)) return;
    commit(paramLabel(cur, p), setParam(chain, s.id, p, v));
  }
  /** A Curve EQ point dragged on the graph: frequency and gain together. */
  function dragPoint(s: EffectSlotDoc, pf: EffectParamInfo, f: number, pg: EffectParamInfo, g: number, done: boolean) {
    const id = s.id;
    const apply = () => {
      const next = setParam(setParam(chain, id, pf, f), id, pg, g);
      commit(`${paramLabel(s, pf).replace(pf.name, "").trim() || "Curve"} Point`, next);
    };
    if (done) {
      settle();
      apply();
    } else live(apply);
  }

  /** Several controls of one effect moved together (the EQ graph's nodes); one undoable step on release. */
  function dragParams(s: EffectSlotDoc, changes: [EffectParamInfo, number][], label: string, done: boolean) {
    const id = s.id;
    const apply = () => commit(label, changes.reduce((c, [p, v]) => setParam(c, id, p, v), chain));
    if (done) {
      settle();
      apply();
    } else live(apply);
  }

  /** Input, output and mix: the same, on the chain itself. */
  function dragChain(key: "input_gain_db" | "output_gain_db" | "mix", label: string, shownValue: number, value: number) {
    draft = { key: `chain.${key}`, value: shownValue };
    live(() => {
      if (chain[key] !== value) commit(label, { ...chain, [key]: value });
    });
  }
  function setChain(key: "input_gain_db" | "output_gain_db" | "mix", label: string, value: number) {
    settle();
    draft = null;
    if (chain[key] !== value) commit(label, { ...chain, [key]: value });
  }

  // Noise Print Reducer: learn the print from the time selection. A bus
  // or the master has no audio of its own to learn from yet.
  const canLearn = $derived(inWave || target?.kind === "track" || target?.kind === "clip");
  /** Effects whose window draws all of its own controls. */
  const OWN_CONTROLS = new Set(["altaudio.convolution_reverb", "altaudio.shaped_noise", "altaudio.opto_leveler", "altaudio.tube_preamp", "altaudio.amp_model", "altaudio.vox_strip", "altaudio.speech_leveler", "altaudio.dynamics"]);
  const LEARNS = new Set(["altaudio.noise_print", "altaudio.sound_eraser", "altaudio.shaped_noise"]);
  const learnSel = $derived.by(() => {
    const v = inWave ? waveDoc?.view.selection : doc?.view.selection;
    return v && v.end > v.start ? v : null;
  });
  let learning = $state(false);
  async function learnPrint(s: EffectSlotDoc) {
    if (!learnSel || !target || learning || !canLearn) return;
    const source: LearnSource =
      target.kind === "master" || target.kind === "bus" || inWave
        ? { kind: "wave", start: learnSel.start, end: learnSel.end }
        : { kind: target.kind, id: target.id, start: learnSel.start, end: learnSel.end };
    learning = true;
    try {
      const r = await learnNoisePrint(source);
      const cur = chain.slots.find((x) => x.id === s.id);
      if (!cur) return;
      commit("Learn Noise Print", { ...chain, slots: chain.slots.map((x) => (x.id === s.id ? { ...x, params: { ...x.params, ...r.params }, preset: null } : x)) });
      onNotice(`Learned ${s.effect === "altaudio.sound_eraser" ? "the sound" : "the noise"} from ${r.seconds.toFixed(2)} s.`);
    } catch (e) {
      onError(e);
    } finally {
      learning = false;
    }
  }

  // Meters: the track chain's level in and out, as playback hears it.
  let ts = $state<TransportState | null>(null);
  const tp = $derived(inWave ? waveTransport : transport);
  $effect(() =>
    tp?.subscribe((x) => {
      ts = x;
    }),
  );
  const meterTrack = $derived(inWave ? waveTrack : tab === "track" ? track : clipTrack);
  const meterKey = $derived(onMaster ? MASTER_CHAIN : bus ? bus.id : meterTrack?.id);
  const chainMeter = $derived(meterKey ? ts?.chains[meterKey] : undefined);
  const louder = (a?: MeterLevel, b?: MeterLevel) => (a && b ? (a.peak >= b.peak ? a : b) : (a ?? b));
  const dbText = (m: MeterLevel | undefined) => (m && m.peak > 0.00001 ? (20 * Math.log10(m.peak)).toFixed(1) : "-inf");

  const GAIN = (key: string, name: string): EffectParamInfo => ({ key, name, unit: "dB", min: -24, max: 24, default: 0, step: 0.1, log: false, toggle: false });
  const mixShown = $derived(draft?.key === "chain.mix" ? draft.value : Math.round(chain.mix * 100));
  const MIX: EffectParamInfo = { key: "mix", name: "Mix", unit: "%", min: 0, max: 100, default: 100, step: 1, log: false, toggle: false };

</script>

<section class="vc" aria-label="Voice Chain">
  <div class="tabs" role="tablist" hidden={inWave}>
    <button type="button" role="tab" aria-selected={tab === "clip"} class:on={tab === "clip"} onclick={() => setTab("clip")}>Clip Effects</button>
    <button type="button" role="tab" aria-selected={tab === "track"} class:on={tab === "track"} onclick={() => setTab("track")}>Track Effects</button>
  </div>

  {#if loadError}
    <p class="empty">Effects could not load: {loadError}</p>
  {:else if !target}
    <p class="empty">{why}</p>
  {:else}
    <div class="top">
      <div class="line presets">
        <span class="plabel">Presets:</span>
        <button
          type="button"
          class="grow presetbtn"
          aria-label="Presets"
          aria-haspopup="menu"
          onclick={(e) => {
            const r = e.currentTarget.getBoundingClientRect();
            slotMenu = { x: r.left, y: r.bottom, items: presetMenu(userPresets, BUILTIN_PRESETS, choosePreset, () => auditionInput?.click(), { save: () => void exportPack(), load: () => packInput?.click() }, presetFavs) };
          }}
        >
          <span>(Choose a preset)</span><span aria-hidden="true">▾</span>
        </button>
        <button type="button" class="ico" title="Save this chain as a preset" aria-label="Save preset" disabled={chain.slots.length === 0} onclick={() => void savePreset()}>
          <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2v7M5 6.5 8 9.5l3-3" fill="none" stroke="currentColor" stroke-width="1.5" /><path d="M2.5 10v3.5h11V10" fill="none" stroke="currentColor" stroke-width="1.5" /></svg>
        </button>
        <button type="button" class="ico" title={userPresets.length ? "Delete a saved preset" : "You have no saved presets to delete"} aria-label="Delete a saved preset" aria-haspopup="menu" disabled={userPresets.length === 0} onclick={openDeleteMenu}>
          <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3 4.5h10M6.5 4.5V3h3v1.5M4.5 4.5l.6 8.5h5.8l.6-8.5" fill="none" stroke="currentColor" stroke-width="1.4" /></svg>
        </button>
        <button
          type="button"
          class="ico star"
          class:on={!!lastPreset && presetFavs.includes(lastPreset)}
          disabled={!lastPreset}
          aria-pressed={!!lastPreset && presetFavs.includes(lastPreset)}
          title={!lastPreset ? "Pick a preset, then star it to keep it under Favorites" : presetFavs.includes(lastPreset) ? `Remove ${lastPreset} from Favorites` : `Add ${lastPreset} to Favorites`}
          aria-label="Favorite preset"
          onclick={togglePresetFav}
        >
          <svg viewBox="0 0 16 16" aria-hidden="true"><path d="m8 2 1.8 3.8 4.2.5-3.1 2.9.8 4.1L8 11.2 4.3 13.3l.8-4.1L2 6.3l4.2-.5Z" fill="none" stroke="currentColor" stroke-width="1.3" /></svg>
        </button>
      </div>
      {#if onTrackTab && doc && (doc.tracks.length > 1 || (doc.buses?.length ?? 0) > 0 || onMaster)}
        {@const count = (c: EffectChainDoc | undefined) => ((c?.slots.length ?? 0) > 0 ? ` (${c!.slots.length})` : "")}
        <label class="line target">
          <span>{onMaster ? "Master" : bus ? "Bus" : "Track"}</span>
          <select class="grow" aria-label="Track, bus or master" value={onMaster ? MASTER_ID : (bus?.id ?? track?.id ?? "")} onchange={(e) => {
            const id = e.currentTarget.value;
            // Select it in the Editor too, so the row marked there is the one shown here.
            editor.selectTrack(id);
            pickedTrack = id;
          }}>
            <optgroup label="Tracks">
              {#each doc.tracks as t (t.id)}<option value={t.id}>{t.name}{count(t.effects)}</option>{/each}
            </optgroup>
            {#if doc.buses?.length}
              <optgroup label="Buses">
                {#each doc.buses as b (b.id)}<option value={b.id}>{b.name}{count(b.effects)}</option>{/each}
              </optgroup>
            {/if}
            <option value={MASTER_ID}>Master{count(doc.master?.effects)}</option>
          </select>
        </label>
      {:else if onTrackTab && track}
        <div class="line target"><span>Track:</span><span class="grow">{track.name}</span></div>
      {:else}
        <div class="target" title={label}>{label}</div>
      {/if}
    </div>

    <ol class="slots" class:off={!chain.enabled}>
      {#each rows as s, i (i)}
        {@const info = s ? byId.get(s.effect) : undefined}
        <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
        <li
          class:sel={!!s && s.id === slot?.id}
          class:bypassed={!!s && !s.enabled}
          class:over={$slotOver?.owner === owner && $slotOver.index === i}
          data-slot-owner={owner}
          data-slot-index={i}
          tabindex={s ? 0 : -1}
          title={s ? "Drag to another slot to move it, or onto another track's effects (Editor, Effects view) to copy it" : undefined}
          onpointerdown={(e) => s && startSlotDrag(e, (to) => dropSlot(s, to))}
          onkeydown={(e) => s && onRowKey(e, s.id)}
          oncontextmenu={(e) => openSlotMenu(e, s ?? undefined, i)}
        >
          <span class="n">{i + 1}</span>
          {#if s}
            <button
              type="button"
              class="pow"
              class:on={s.enabled}
              title={s.enabled ? "On: click to bypass" : "Off: click to turn on"}
              aria-label={s.enabled ? "Bypass effect" : "Turn effect on"}
              aria-pressed={s.enabled}
              onclick={() => commit(s.enabled ? "Bypass Effect" : "Turn On Effect", setSlot(chain, s.id, { enabled: !s.enabled }))}
            >
              <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2v6" stroke="currentColor" stroke-width="1.8" /><path d="M4.6 4.4a5 5 0 1 0 6.8 0" fill="none" stroke="currentColor" stroke-width="1.6" /></svg>
            </button>
            <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
            <span
              class="name"
              class:stopped={$stoppedPlugins.has(s.id)}
              onclick={() => openSlot(s)}
              title={$stoppedPlugins.get(s.id) ?? info?.description ?? (isPluginEffect(s.effect) ? "This plug-in is not installed (or not scanned yet): kept in the file, skipped on playback. See Effects > Plug-in Manager." : "Not a built-in effect: kept in the file, skipped on playback.")}
            >
              {info?.name ?? s.effect}
            </span>
            {#if info?.plugin}
              <button type="button" class="mini" title="Show its controls as a list (and restart it if it stopped)" aria-label="Show its controls" onclick={() => openWindow(s.id)}>☰</button>
            {/if}
            <button type="button" class="mini" title={info?.plugin && info.hasWindow ? "Open the plug-in's window" : "Open its settings"} aria-label={info?.plugin && info.hasWindow ? "Open the plug-in's window" : "Open its settings"} onclick={() => openSlot(s)}>⚙</button>
            <button type="button" class="mini" title="Remove" aria-label="Remove" onclick={() => commit(`Remove ${info?.name ?? "Effect"}`, removeSlot(chain, s.id))}>✕</button>
          {:else}
            <button type="button" class="add" aria-haspopup="menu" title="Add an effect in slot {i + 1}" onclick={(e) => openAddMenu(e, i)}>Add effect…</button>
          {/if}
          <button type="button" class="mini arrow" title="Effect menu" aria-label="Effect menu for slot {i + 1}" aria-haspopup="menu" onclick={(e) => openSlotArrow(e, s ?? undefined, i)}>▸</button>
        </li>
      {/each}
    </ol>

    {#if winSlot}
      <div class="fxwin" use:portal bind:this={winEl} style:left="{winBox.x}px" style:top="{winBox.y}px" role="dialog" aria-label="{winInfo?.name ?? winSlot.effect} settings" tabindex="-1" onkeydown={(e) => e.key === "Escape" && (winOpen = false)}>
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <header onpointerdown={dragWindow}>
          <span class="badge" style:background={winInfo ? (CATEGORY_COLORS[winInfo.category] ?? "#888") : "#666"}></span>
          <span class="wtitle">{winInfo?.name ?? winSlot.effect}{winSlot.preset ? ` · ${winSlot.preset}` : ""}</span>
          {#if winInfo && !winInfo.plugin}
            <button type="button" class="star" class:on={favs.includes(winSlot.effect)} title={favs.includes(winSlot.effect) ? "Remove from Favorites" : "Add to Favorites"} aria-label="Favorites" aria-pressed={favs.includes(winSlot.effect)} onclick={() => toggleFav(winSlot.effect)}>
              <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 1.8l1.9 4 4.3.5-3.2 3 .9 4.3L8 11.4 4.1 13.6 5 9.3 1.8 6.3l4.3-.5z" /></svg>
            </button>
          {/if}
          {#if effectHelp(winSlot.effect, winInfo?.description)}<InfoTip text={effectHelp(winSlot.effect, winInfo?.description)} label="About {winInfo?.name ?? 'this effect'}" />{/if}
          <button type="button" class="pow box" class:on={winSlot.enabled} title={winSlot.enabled ? "On: click to bypass" : "Off: click to turn on"} aria-label={winSlot.enabled ? "Bypass effect" : "Turn effect on"} aria-pressed={winSlot.enabled} onclick={() => commit(winSlot.enabled ? "Bypass Effect" : "Turn On Effect", setSlot(chain, winSlot.id, { enabled: !winSlot.enabled }))}>
            <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2v6" stroke="currentColor" stroke-width="1.8" /><path d="M4.6 4.4a5 5 0 1 0 6.8 0" fill="none" stroke="currentColor" stroke-width="1.6" /></svg>
          </button>
          <button type="button" class="mini" title="Close (Esc)" aria-label="Close" onclick={() => (winOpen = false)}>✕</button>
        </header>
        {#if winInfo && !winInfo.plugin}
          {@const saved = fxBank[winSlot.effect] ?? []}
          <div class="line fxpre">
            <span class="plabel">Presets:</span>
            <PresetPicker
              groups={fxPickerGroups(winSlot.effect)}
              value={winSlot.preset ?? null}
              placeholder={saved.length || builtinPresets(winSlot.effect).length ? "(Choose a preset)" : "(No saved presets yet)"}
              label="{winInfo.name} presets"
              onpick={chooseFxPreset}
            />
            <button type="button" class="ico" title="Save these settings as a preset" aria-label="Save preset" onclick={() => void saveFxPreset()}>
              <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2v7M5 6.5 8 9.5l3-3" fill="none" stroke="currentColor" stroke-width="1.5" /><path d="M2.5 10v3.5h11V10" fill="none" stroke="currentColor" stroke-width="1.5" /></svg>
            </button>
            <button type="button" class="ico" title={saved.length ? "Delete a saved preset" : "You have no saved presets for this effect"} aria-label="Delete a saved preset" aria-haspopup="menu" disabled={saved.length === 0} onclick={openFxDeleteMenu}>
              <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3 4.5h10M6.5 4.5V3h3v1.5M4.5 4.5l.6 8.5h5.8l.6-8.5" fill="none" stroke="currentColor" stroke-width="1.4" /></svg>
            </button>
          </div>
        {/if}
        <div class="editor">
      {#if winSlot && winInfo}
                {#if winSlot.effect === "altaudio.parametric_eq"}
          <EqGraph
            slot={winSlot}
            info={winInfo}
            playing={!!ts?.playing}
            playhead={ts?.playing ? ts.position : ((inWave ? waveDoc : doc)?.view.playhead ?? 0)}
            wave={inWave}
            onParams={(changes, label, done) => dragParams(winSlot, changes, label, done)}
          />
        {:else if winSlot.effect === "altaudio.shaped_noise"}
          <NoiseShapeGraph
            slot={winSlot}
            info={winInfo}
            playing={!!ts?.playing}
            playhead={ts?.playing ? ts.position : ((inWave ? waveDoc : doc)?.view.playhead ?? 0)}
            wave={inWave}
            onParams={(changes, label, done) => dragParams(winSlot, changes, label, done)}
          />
        {:else if winSlot.effect === "altaudio.opto_leveler" || winSlot.effect === "altaudio.tube_preamp"}
          <TubePanel slot={winSlot} info={winInfo} onParams={(changes, label, done) => dragParams(winSlot, changes, label, done)} />
        {:else if winSlot.effect === "altaudio.dynamics"}
          <DynamicsPanel slot={winSlot} info={winInfo} onParams={(changes, label, done) => dragParams(winSlot, changes, label, done)} />
        {:else if winSlot.effect === "altaudio.speech_leveler"}
          <LevelerPanel slot={winSlot} info={winInfo} onParams={(changes, label, done) => dragParams(winSlot, changes, label, done)} />
        {:else if winSlot.effect === "altaudio.vox_strip"}
          <VoxStripPanel slot={winSlot} info={winInfo} tempo={doc?.tempo?.bpm} onParams={(changes, label, done) => dragParams(winSlot, changes, label, done)} />
        {:else if winSlot.effect === "altaudio.amp_model"}
          <AmpPanel
            slot={winSlot}
            info={winInfo}
            rate={(inWave ? waveDoc : doc)?.sample_rate ?? 48000}
            onParams={(changes, label, done) => dragParams(winSlot, changes, label, done)}
            onData={(data, label) => commit(label, setSlot(chain, winSlot.id, { data }))}
            {onError}
          />
        {:else if winSlot.effect === "altaudio.convolution_reverb"}
          <ReverbPanel
            slot={winSlot}
            info={winInfo}
            onParams={(changes, label, done) => dragParams(winSlot, changes, label, done)}
            onData={(data, label) => commit(label, setSlot(chain, winSlot.id, { data }))}
            {onError}
          />
        {:else if winSlot.effect === PHASE_CURVE}
          <PhaseCurveGraph slot={winSlot} info={winInfo} onParams={(changes, label, done) => dragParams(winSlot, changes, label, done)} />
        {:else if winSlot.effect === DYNAMICS_CURVE}
          <DynamicsCurveGraph slot={winSlot} info={winInfo} onParams={(changes, label, done) => dragParams(winSlot, changes, label, done)} />
        {:else if GRAPHED.has(winSlot.effect)}
          <ResponseGraph slot={winSlot} info={winInfo} onPoint={(pf, f, pg, g, done) => dragPoint(winSlot, pf, f, pg, g, done)} />
        {/if}
        {#if winInfo.sidechain && onTrackTab && doc && keyOwner}
          <label class="param" title="Sidechain: let another track's or bus's sound drive this effect, for example to duck music under a voice. It listens before that track's fader.">
            <span class="pname">Listen to</span>
            <select
              value={winSlot.sidechain ?? ""}
              onchange={(e) => commit("Set Sidechain", setSlot(chain, winSlot.id, { sidechain: e.currentTarget.value || null }))}
            >
              <option value="">Its own input</option>
              {#each keyChoices(doc, keyOwner) as k (k.id)}<option value={k.id}>{k.bus ? "Bus: " : ""}{k.name}</option>{/each}
            </select>
          </label>
        {/if}
        {#if winInfo.plugin}
          <div class="learn">
            {#if $stoppedPlugins.has(winSlot.id)}
              <span class="hint stopped">{$stoppedPlugins.get(winSlot.id)}</span>
              <button type="button" onclick={() => restartPlugin(winSlot)}>Restart Plug-in</button>
            {:else}
              <button type="button" disabled={!winInfo.hasWindow} title={winInfo.hasWindow ? "Open the plug-in's own window. What you set there is saved with the session." : "This plug-in has no window of its own; use the controls below."} onclick={() => openPluginWindow(winSlot)}>Open Plug-in Window</button>
              <span class="hint">{winInfo.hasWindow ? "Its own window has every setting. Controls below move it too." : "Controls only."}</span>
            {/if}
          </div>
        {/if}
        {#if LEARNS.has(winSlot.effect)}
          {@const len = winSlot.params.printlen ?? 0}
          {@const what = winSlot.effect === "altaudio.sound_eraser" ? "sound" : "noise"}
          <div class="learn">
            <button type="button" disabled={!learnSel || learning || !canLearn} title={!canLearn ? `Learn on a track or clip, or in the Waveform editor; a bus or the master has no ${what} of its own to learn from` : learnSel ? `Learn the ${what} in the time selection` : `Select a stretch with only the ${what} in it first`} onclick={() => void learnPrint(winSlot)}>
              {learning ? "Learning…" : "Learn from Selection"}
            </button>
            <span class="hint">
              {#if len > 0}{what === "sound" ? "Sound" : "Noise"} learned from {len.toFixed(2)} s.{:else if what === "sound"}Nothing learned yet: select the sound to remove, as clean as you can find it, then Learn. Until then it changes nothing.{:else}Nothing learned yet: select a pause with only the noise, then Learn. Until then it changes nothing.{/if}
            </span>
          </div>
        {/if}
        {#if !OWN_CONTROLS.has(winSlot.effect)}<EffectControls
          info={winInfo}
          value={(p) => shown(winSlot, p)}
          shown={(g) => groupShown(winSlot.effect, winSlot, g) && curveGroupShown(winSlot.effect, winSlot, g)}
          oninput={(p, v) => drag(winSlot, p, v)}
          oncommit={(p, v) => setValue(winSlot, p, v)}
        />{/if}
      {:else}
        <p class="hint">This effect is not built in. It stays in the file and is skipped on playback.</p>
      {/if}
          {#if !winInfo}<p class="hint">This effect is not built in. It stays in the file and is skipped on playback.</p>{/if}
        </div>
        <footer>{label} · Slot {winIndex + 1}</footer>
      </div>
    {/if}

    <input type="file" accept=".json" class="hidden" bind:this={packInput} onchange={(e) => { void importPack(e.currentTarget.files?.[0]); e.currentTarget.value = ""; }} />
    <input type="file" accept=".xml" class="hidden" bind:this={auditionInput} onchange={(e) => { void importAudition(e.currentTarget.files?.[0]); e.currentTarget.value = ""; }} />

    <div class="bottom">
      {#snippet bars(name: string, k: number)}
        <div class="mbars" aria-label="{name} level" title={meterNote()}>
          {#each [k, k + 1] as ch (ch)}
            {@const m = chainMeter?.[ch]}
            <div class="mbar" role="meter" aria-label="{name} {ch % 2 === 0 ? 'left' : 'right'}" aria-valuemin={-meterRange} aria-valuemax={0} aria-valuenow={m && m.peak > 0 ? Math.max(-meterRange, Math.round(20 * Math.log10(m.peak))) : -meterRange}>
              <div class="mcover" style:width="{(1 - meterFraction(m?.level ?? 0, -meterRange)) * 100}%"></div>
              {#if m && m.peak > 0}<div class="mpeak" style:left="{meterFraction(m.peak, -meterRange) * 100}%"></div>{/if}
            </div>
          {/each}
        </div>
      {/snippet}
      {#if showIO}
        {#each [[GAIN("input_gain_db", "Input"), 0], [GAIN("output_gain_db", "Output"), 2]] as const as [p, k] (p.key)}
          {@const key = p.key as "input_gain_db" | "output_gain_db"}
          {@const cur = draft?.key === `chain.${key}` ? draft.value : chain[key]}
          <div class="io">
            <span class="pname">{p.name}:</span>
            <Knob
              label="{p.name} gain"
              value={toSlider(p, cur)}
              home={toSlider(p, 0)}
              text={formatParam(p, cur)}
              title="Drag to turn (Ctrl for fine, Shift for coarse). Double-click for 0 dB."
              oninput={(t) => {
                const v = fromSlider(p, t);
                dragChain(key, `Voice Chain ${p.name} Gain`, v, v);
              }}
              oncommit={(t) => setChain(key, `Voice Chain ${p.name} Gain`, fromSlider(p, t))}
            />
            <span class="val">
              <ValueField
                param={p}
                value={cur}
                oninput={(v) => dragChain(key, `Voice Chain ${p.name} Gain`, v, v)}
                oncommit={(v) => setChain(key, `Voice Chain ${p.name} Gain`, v)}
              />
            </span>
            {@render bars(k === 0 ? "In" : "Out", k)}
          </div>
        {/each}
        <div class="io scale" aria-hidden="true">
          <span></span><span></span><span class="val">dB</span>
          <div class="ticks">
            {#each (meterRange >= 96 ? [-96, -72, -48, -24, 0] : meterRange <= 24 ? [-24, -18, -12, -6, 0] : [-48, -36, -24, -12, 0]).filter((t) => t >= -meterRange) as d (d)}<span style:left="{meterFraction(10 ** (d / 20), -meterRange) * 100}%">{d}</span>{/each}
          </div>
        </div>
        <div class="io mixrow">
          <span class="pname" title="How much of the effected sound you hear">Mix:</span>
          <span class="end">Dry</span>
          <input
            type="range"
            min="0"
            max="100"
            step="1"
            aria-label="Mix"
            value={mixShown}
            oninput={(e) => dragChain("mix", "Voice Chain Mix", Number(e.currentTarget.value), Number(e.currentTarget.value) / 100)}
            onchange={(e) => setChain("mix", "Voice Chain Mix", Number(e.currentTarget.value) / 100)}
            ondblclick={() => setChain("mix", "Voice Chain Mix", 1)}
            title="Double-click for 100 %"
          />
          <span class="end">Wet</span>
          <span class="val">
            <ValueField
              param={MIX}
              value={mixShown}
              oninput={(v) => dragChain("mix", "Voice Chain Mix", v, v / 100)}
              oncommit={(v) => setChain("mix", "Voice Chain Mix", v / 100)}
            />
          </span>
        </div>
      {/if}
      {#if inWave}
        <div class="apply">
          <p class="hint">You hear this chain when you play the file. The file changes only when you apply it, and Undo takes it back.</p>
          <div class="line">
            <button type="button" class="primary" disabled={!onApplyWave || applying || !chain.enabled || chain.slots.length === 0} onclick={() => void applyWave()}>
              {applying ? "Applying…" : waveSel ? "Apply to Selection" : "Apply to Whole File"}
            </button>
            <button type="button" disabled={applying || chain.slots.length === 0} onclick={() => commit("Clear", chainOf(null))}>Clear Preview</button>
          </div>
        </div>
      {/if}
      <div class="tools">
        <button
          type="button"
          class="power"
          class:on={chain.enabled}
          title={chain.enabled ? "Effects on: click to turn every effect off" : "Effects off: click to turn them all on"}
          aria-label="Turn all effects on or off"
          aria-pressed={chain.enabled}
          onclick={() => commit(chain.enabled ? "Bypass Voice Chain" : "Turn On Voice Chain", { ...chain, enabled: !chain.enabled })}
        >
          <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2v6" stroke="currentColor" stroke-width="1.6" /><path d="M4.6 4.4a5 5 0 1 0 6.8 0" fill="none" stroke="currentColor" stroke-width="1.4" /></svg>
        </button>
        <button
          type="button"
          class="power"
          class:on={showIO}
          title={showIO ? "Hide the Input, Output and Mix controls" : "Show the Input, Output and Mix controls"}
          aria-label="Show or hide the Input, Output and Mix controls"
          aria-pressed={showIO}
          onclick={toggleIO}
        >
          <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M2.5 4h2M6.5 4h7M2.5 8h2M6.5 8h7M2.5 12h2M6.5 12h7" fill="none" stroke="currentColor" stroke-width="1.6" /></svg>
        </button>
        <button
          type="button"
          class="power"
          class:on={!!chain.after_fader && canMove}
          disabled={!canMove}
          title={faderTitle}
          aria-label="Effects before or after the fader"
          aria-pressed={!!chain.after_fader}
          onclick={toggleFader}
        >
          <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M1.5 8h7M6 5l3 3-3 3M11.5 3v10" fill="none" stroke="currentColor" stroke-width="1.5" /></svg>
        </button>
        <button
          type="button"
          class="power"
          class:on={renderOn && renderSaid?.ready}
          class:pending={renderOn && !renderSaid?.ready}
          disabled={!renderable}
          title={renderTitle}
          aria-label="Pre-render track"
          aria-pressed={renderOn}
          onclick={toggleRender}
        >
          <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M9 1.5 3.5 9H8l-1 5.5L12.5 7H8Z" fill="currentColor" /></svg>
        </button>
      </div>
    </div>
  {/if}
</section>

{#if slotMenu}
  <ContextMenu x={slotMenu.x} y={slotMenu.y} items={slotMenu.items} onClose={() => (slotMenu = null)} />
{/if}

<style>
  .vc {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    min-width: 0;
    overflow-x: hidden;
    overflow-y: auto;
    background: var(--surface-1);
    font-size: 12px;
  }
  .tabs {
    display: flex;
    justify-content: center;
    padding: 6px 8px 2px;
  }
  .tabs button {
    min-width: 96px;
    padding: 3px 14px;
    background: var(--surface-0);
    border: 1px solid var(--border-strong);
    border-radius: 0;
    color: var(--text-dim);
    font: inherit;
  }
  .tabs button:first-child {
    border-radius: 3px 0 0 3px;
  }
  .tabs button:last-child {
    border-left: 0;
    border-radius: 0 3px 3px 0;
  }
  .tabs button.on {
    background: var(--surface-3);
    color: var(--accent);
  }
  /* Light theme: the picked tab is white, bold, on a darker fill. The dark theme is unchanged. */
  :global(:root[data-theme="light"]) .tabs button.on {
    background: #55555f;
    color: #fff;
    font-weight: 600;
  }
  .top {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 4px;
    padding: 6px 8px;
    border-bottom: 1px solid var(--border);
  }
  .line {
    display: flex;
    min-width: 0;
    gap: 4px;
    align-items: center;
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .target {
    overflow: hidden;
    color: var(--text-dim);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  select,
  button {
    background: var(--surface-0);
    border: 1px solid var(--border-strong);
    border-radius: 2px;
    color: var(--text);
    font: inherit;
    padding: 1px 4px;
  }
  button:disabled {
    opacity: 0.45;
  }
  .power {
    display: grid;
    width: 24px;
    height: 22px;
    padding: 0;
    place-items: center;
    color: var(--text-faint);
  }
  .power.on {
    color: var(--accent);
  }
  .power.pending {
    color: #e0a030;
  }
  .power svg {
    width: 14px;
    height: 14px;
  }
  .slots {
    box-sizing: border-box;
    /* The list takes the room the tab has: all sixteen rows when it is tall,
       fewer (scrolling) when it is short. The controls below stay in view. */
    flex: 1 1 auto;
    min-height: 74px;
    margin: 2px 8px 6px;
    padding: 0;
    overflow-y: auto;
    list-style: none;
    border: 1px solid var(--border-strong);
    background: var(--surface-0);
  }
  .slots.off {
    opacity: 0.55;
  }
  .slots li {
    display: flex;
    gap: 0;
    align-items: center;
    height: 24px;
    padding: 0;
    border-bottom: 1px solid var(--border);
  }
  .slots li:last-child {
    border-bottom: 0;
  }
  .slots li.sel {
    background: var(--surface-3);
  }
  .slots li.sel .n {
    color: var(--text);
  }
  .slots li.bypassed .name {
    color: var(--text-faint);
    text-decoration: line-through;
  }
  .n {
    flex: none;
    width: 22px;
    align-self: stretch;
    display: grid;
    place-items: center;
    background: var(--surface-1);
    border-right: 1px solid var(--border);
    color: var(--text-faint);
    font-variant-numeric: tabular-nums;
  }
  .name {
    display: flex;
    flex: 1;
    padding: 0 6px;
    gap: 6px;
    min-width: 0;
    overflow: hidden;
    align-items: center;
    cursor: pointer;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .pow {
    flex: none;
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    padding: 0;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm, 4px);
    background: var(--surface-3);
    color: var(--text-faint);
    cursor: pointer;
  }
  .pow:hover {
    border-color: var(--text-dim);
  }
  .pow.box {
    width: 24px;
    height: 22px;
  }
  .pow svg {
    width: 14px;
    height: 14px;
  }
  .pow.on {
    color: #5fd38d;
    border-color: color-mix(in srgb, #5fd38d 55%, var(--border-strong));
  }
  .slots li.over {
    box-shadow: inset 0 2px 0 var(--accent);
  }
  .slots li:has(.pow) {
    cursor: grab;
  }
  /* An empty slot is a bare row; its text shows only when the pointer is on it. */
  .add {
    flex: 1;
    align-self: stretch;
    padding: 0 8px;
    border: 0;
    background: none;
    color: var(--text-dim);
    text-align: left;
    opacity: 0;
  }
  li:hover .add,
  .add:focus-visible {
    opacity: 0.7;
  }
  .hidden {
    display: none;
  }
  .mini {
    min-width: 20px;
    padding: 0 3px;
    margin-right: 2px;
    font-size: 10px;
    line-height: 16px;
  }
  /* Settings and remove show on the row you point at, so the rows stay as quiet as the rack. */
  .slots li .mini:not(.arrow) {
    opacity: 0;
  }
  .slots li:hover .mini,
  .slots li.sel .mini,
  .slots li:focus-within .mini {
    opacity: 1;
  }
  .mini.arrow {
    align-self: stretch;
    width: 22px;
    margin: 0;
    border: 0;
    border-left: 1px solid var(--border);
    border-radius: 0;
    background: none;
    color: var(--text-dim);
  }
  .mini.arrow:hover {
    background: var(--surface-2);
    color: var(--text);
  }
  .presetbtn {
    display: flex;
    justify-content: space-between;
    align-items: center;
    height: 22px;
    min-width: 0;
    padding: 0 8px;
    text-align: left;
  }
  .presetbtn span:first-child {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* In a narrow column the picker takes a line of its own, so its text never spills onto the list below. */
  .presets {
    flex-wrap: wrap;
  }
  .presets .presetbtn {
    flex: 1 1 96px;
  }
  .plabel {
    flex: none;
    color: var(--text-dim);
  }
  .ico {
    display: grid;
    flex: none;
    width: 24px;
    height: 22px;
    padding: 0;
    place-items: center;
    border-color: transparent;
    background: none;
    color: var(--text-dim);
  }
  .ico:hover:not(:disabled) {
    border-color: var(--border-strong);
    color: var(--text);
  }
  .ico svg {
    width: 15px;
    height: 15px;
  }
  .tools {
    display: flex;
    gap: 4px;
    padding-top: 4px;
  }
  .fxwin {
    position: fixed;
    z-index: 900;
    width: 380px;
    /* Graph editors (the Parametric EQ) get room to work in. */
    &:has(:global(.eq)),
    &:has(:global(.dyn)),
    &:has(:global(.pc)) {
      width: 560px;
    }
    &:has(:global(.verb)) {
      width: min(600px, 96vw);
    }
    &:has(:global(.ns)) {
      width: 660px;
    }
    &:has(:global(.vox)) {
      width: min(860px, 96vw);
    }
    &:has(:global(.tube)),
    &:has(:global(.amp)) {
      width: 620px;
    }
    max-width: calc(100vw - 16px);
    max-height: calc(100vh - 40px);
    display: flex;
    flex-direction: column;
    background: var(--surface-2);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: 6px;
    box-shadow: 0 8px 28px rgba(0, 0, 0, 0.45);
    font-size: 12px;
  }
  .fxwin header {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 5px 6px 5px 10px;
    border-bottom: 1px solid var(--border-strong);
    /* The same bar as every dialog title (--title-bar in tokens.css). */
    background: var(--title-bar);
    color: var(--title-bar-text);
    cursor: move;
    user-select: none;
  }
  .fxwin header {
    border-radius: 5px 5px 0 0;
  }
  .fxwin header .pow {
    border-color: var(--border-strong);
    background: var(--surface-3);
    color: var(--text-dim);
  }
  .fxwin header .pow:hover {
    background: var(--surface-2);
    color: var(--text);
  }
  .fxwin header .pow.on {
    border-color: #2c9a5c;
    color: #3fcf80;
  }
  .fxwin header .star {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--text-dim);
    cursor: pointer;
  }
  .fxwin header .star svg {
    width: 14px;
    height: 14px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.3;
  }
  .presets .ico.star.on {
    color: #d99a1a;
  }
  .presets .ico.star.on svg path {
    fill: currentColor;
  }
  .fxwin header .star.on {
    color: #d99a1a;
  }
  .fxwin header .star.on svg {
    fill: currentColor;
  }
  .fxwin header :global(.i) {
    border-color: var(--border-strong);
    color: var(--title-bar-text);
  }
  .fxwin header :global(.i:hover),
  .fxwin header :global(.i[aria-expanded="true"]) {
    border-color: var(--accent);
    color: var(--title-bar-text);
  }
  .fxwin header .mini {
    border-color: var(--border-strong);
    background: var(--surface-3);
    color: var(--text);
  }
  .fxwin header .mini:hover {
    background: var(--surface-2);
  }
  .fxwin .wtitle {
    flex: 1;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .fxwin .editor {
    overflow: auto;
  }
  .fxpre {
    padding: 5px 8px;
    border-bottom: 1px solid var(--border);
  }
  .fxwin footer {
    padding: 4px 10px;
    border-top: 1px solid var(--border);
    color: var(--text-dim);
    font-size: 11px;
  }
  .editor,
  .bottom {
    display: grid;
    gap: 3px;
    padding: 6px 8px;
  }
  /* The levels, Mix and the four buttons stay at the bottom of the tab: pushed down when the
     list is short, held in view when the tab is too short for everything. */
  .bottom {
    position: sticky;
    bottom: 0;
    z-index: 1;
    margin-top: auto;
    gap: 2px;
    padding: 4px 8px 6px;
    border-top: 1px solid var(--border);
    background: var(--surface-1);
  }
  .param {
    display: grid;
    grid-template-columns: 88px minmax(0, 1fr) 72px;
    gap: 6px;
    align-items: center;
  }
  .pname {
    overflow: hidden;
    color: var(--text-dim);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .val {
    font-variant-numeric: tabular-nums;
    text-align: right;
  }
  input[type="range"] {
    width: 100%;
  }
  .empty,
  .hint {
    margin: 0;
    color: var(--text-faint);
  }
  .learn {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
  }
  .tabs[hidden] {
    display: none;
  }
  .apply {
    display: grid;
    gap: 4px;
    padding-top: 4px;
    border-top: 1px solid var(--border);
  }
  .apply .primary {
    border-color: var(--accent);
    background: var(--accent);
    color: var(--on-accent, #fff);
  }
  .io {
    display: grid;
    grid-template-columns: 46px 20px 56px minmax(0, 1fr);
    gap: 4px;
    align-items: center;
  }
  .io :global(.knob) {
    width: 20px;
    height: 20px;
  }
  .io .val {
    text-align: left;
    white-space: nowrap;
  }
  .io .pname {
    overflow: visible;
    white-space: nowrap;
  }
  .scale .ticks {
    position: relative;
    height: 12px;
    color: var(--text-faint);
    font-size: 10px;
  }
  .scale .ticks span {
    position: absolute;
    transform: translateX(-100%);
  }
  .mixrow .val {
    text-align: right;
  }
  .io.mixrow {
    grid-template-columns: 46px auto minmax(0, 1fr) auto 52px;
  }
  .end {
    color: var(--text-faint);
  }
  .io input[type="range"] {
    appearance: none;
    height: 4px;
    margin: 0;
    border-radius: 2px;
    background: var(--surface-3);
    outline-offset: 4px;
  }
  .io input[type="range"]::-webkit-slider-thumb {
    appearance: none;
    width: 12px;
    height: 12px;
    border: 1px solid var(--border-strong);
    border-radius: 50%;
    background: var(--text-dim);
  }
  .io input[type="range"]:hover::-webkit-slider-thumb {
    background: var(--accent);
  }
  .mbars {
    display: grid;
    gap: 2px;
  }
  .mbar {
    position: relative;
    height: 6px;
    overflow: hidden;
    background: linear-gradient(to right, #3d8f6a 0 var(--meter-yellow, 80%), #c9b33f var(--meter-yellow, 80%) var(--meter-red, 95%), #e5534b var(--meter-red, 95%) 100%);
  }
  .mcover {
    position: absolute;
    top: 0;
    right: 0;
    height: 100%;
    background: var(--surface-0);
  }
  .mpeak {
    position: absolute;
    top: 0;
    width: 1px;
    height: 100%;
    background: var(--text);
  }
  .empty {
    padding: 12px 8px;
  }
  .name.stopped,
  .hint.stopped {
    color: var(--danger);
  }
</style>
