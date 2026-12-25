// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * The menu bar as data: File, Edit, Multitrack, Clip, Effects, Favorites, View,
 * Window, Help. Item contents and grouping are our own. Every item names
 * an action id; items with no registered action show disabled with the
 * reason in `pending`. Shortcuts come from the keymap, not from here.
 */

import { PANELS } from "../docking/registry";
import { MAX_FAVORITES } from "../favorites";

export type MenuItem =
  | {
      kind: "item";
      id: string;
      label: string;
      pending?: string;
      placeholder?: boolean;
    }
  | { kind: "submenu"; label: string; items: MenuItem[] }
  /** A list the app builds when it opens (scanned plug-ins), nested as deep as it needs. */
  | { kind: "popup"; id: string; label: string }
  /** A divider. With an id it shows only while that action is visible (the break inside Open Recent). */
  | { kind: "sep"; id?: string };

export interface Menu {
  label: string;
  /** Letter that opens the menu with Alt. Must appear in the label. */
  mnemonic: string;
  items: MenuItem[];
}

const item = (
  id: string,
  label: string,
  opts: { pending?: string; placeholder?: boolean } = {},
): MenuItem => ({
  kind: "item",
  id,
  label,
  ...opts,
});
/** A submenu listed in alphabetical order (the effect families, so they read like the Audio FX Add list). */
const sortedSub = (label: string, items: MenuItem[]): MenuItem =>
  sub(
    label,
    [...items].sort((a, b) => (a.kind === "sep" || b.kind === "sep" ? 0 : a.label.localeCompare(b.label, undefined, { numeric: true, sensitivity: "base" }))),
  );

const sub = (label: string, items: MenuItem[]): MenuItem => ({
  kind: "submenu",
  label,
  items,
});
const sep: MenuItem = { kind: "sep" };
const popup = (id: string, label: string): MenuItem => ({ kind: "popup", id, label });

const P2 = "Arrives with playback (P2).";
const P3 = "Arrives with editing (P3).";

/** Window menu panels in groups that follow the default layout: left column, center, right column, then the rest by name. */
function panelGroups(): MenuItem[] {
  const groups = [
    ["files", "voice-chain", "batch-convert", "quickpass"],
    ["editor", "mixer", "levels"],
    ["audio-fx", "sound-types", "libraries"],
  ];
  const named = new Set(groups.flat());
  const rest = PANELS.filter((p) => !named.has(p.id))
    .map((p) => p.id)
    .sort((a, b) => PANELS.find((p) => p.id === a)!.title.localeCompare(PANELS.find((p) => p.id === b)!.title));
  const out: MenuItem[] = [];
  for (const ids of [...groups, rest]) {
    if (out.length) out.push(sep);
    for (const id of ids) {
      const p = PANELS.find((x) => x.id === id);
      if (p) out.push(item(`window.panel.${p.id}`, p.title));
    }
  }
  return out;
}

/** Open Recent slots. Unused slots are hidden. */
export const RECENT_SLOTS = 20;
/** Menu slots for workspaces: the built-in ones plus the user's own. */
export const WORKSPACE_SLOTS = 20;

/** The Settings pages, in the dialog's order. A test checks this matches the dialog. */
export const SETTINGS_PAGES: readonly string[] = [
  "General",
  "Appearance",
  "Time Display",
  "Audio Devices",
  "Channel Routing",
  "Playback and Recording",
  "Video",
  "Multitrack",
  "Effects",
  "Loudness",
  "Music Remover",
  "Network Library",
  "Autosave",
  "Session Media",
  "Cache and Files",
  "Backup and Restore",
  "Privacy",
  "MCP and Tools",
];

/** `Audio Devices` becomes `audio-devices`, for menu item ids. */
export const settingsSlug = (page: string): string => page.toLowerCase().replace(/[^a-z0-9]+/g, "-");

export const MENUS: readonly Menu[] = [
  {
    label: "File",
    mnemonic: "F",
    items: [
      item("file.new-session", "New Session..."),
      item("file.new-audio", "New Audio File..."),
      item("file.open", "Open..."),
      item("file.convert-sample-type", "Convert Sample Type..."),
      sub("Open Recent", [
        popup("file.recent.find", "Find Recent File..."),
        item("file.recent.clear", "Clear Recent Files..."),
        { kind: "sep", id: "file.recent.find.break" } as MenuItem,
        // Sessions first, then a divider, then the audio files opened on their own.
        ...Array.from({ length: RECENT_SLOTS }, (_, i) => [
          item(`file.recent.${i + 1}`, `Recent ${i + 1}`, {
            placeholder: true,
          }),
          { kind: "sep", id: `file.recent.break.${i + 1}` } as MenuItem,
        ]).flat(),
        item("file.recent.none", "No recent files", {
          pending: "Sessions and audio files you open or save appear here.",
          placeholder: true,
        }),
      ]),
      sep,
      sub("Import", [
        item("file.import-files", "Files..."),
        item("file.import-folder", "Folder..."),
        item("file.import-session", "Session..."),
        item("file.import-midi", "MIDI File..."),
      ]),
      item("file.edit-tags", "Edit File Tags..."),
      sep,
      item("file.save", "Save"),
      item("file.save-as", "Save As..."),
      item("file.save-selection-as", "Save Selection As..."),
      item("file.save-template", "Save as Session Template..."),
      item("file.save-all", "Save All"),
      item("file.restore-backup", "Restore From Backup..."),
      sep,
      item("file.close", "Close"),
      item("files.next-open", "Next Session or File"),
      item("files.prev-open", "Previous Session or File"),
      item("file.close-all", "Close All"),
      item("file.close-session-media", "Close Session and its Media"),
      item("file.close-unused", "Close Unused Media"),
      item("file.collect-media", "Collect Session Media"),
      sep,
      sub("Export", [
        item("file.export.mixdown", "Session Mixdown..."),
        item("file.export.video-mix", "Mixdown Into Video..."),
        item("file.export.selection", "Time Selection..."),
        item("file.export.clips", "Selected Clips..."),
        item("file.export.stems", "Track Stems..."),
        sep,
        item("file.export.markers", "Markers and Chapters..."),
        item("file.export.interchange", "Edit Lists (EDL, OTIO, Premiere XML)..."),
        item("file.export.sesx", "Multitrack Session (.sesx)..."),
        item("file.export.midi", "MIDI File..."),
      ]),
      item("file.check-loudness", "Check Loudness..."),
      item("file.publish-package", "Publish Package..."),
      sep,
      item("file.reveal", "Show in File Manager"),
      sep,
      item("file.exit", "Exit"),
    ],
  },
  {
    label: "Edit",
    mnemonic: "E",
    items: [
      item("edit.undo", "Undo"),
      item("edit.redo", "Redo"),
      item("edit.repeat-last", "Repeat Last Command"),
      item("edit.repeat-last-dialog", "Repeat Last Command Dialog"),
      sep,
      sub("Tool", [
        item("tool.move", "Move"),
        item("tool.razor", "Razor"),
        item("tool.slip", "Slip"),
        item("tool.time", "Time Selection"),
        sep,
        item("tool.box", "Box Select (Spectrum)"),
        item("tool.lasso", "Lasso Select (Spectrum)"),
        item("tool.brush", "Brush Select (Spectrum)"),
        item("tool.spot", "Spot Repair (Spectrum)"),
      ]),
      sep,
      item("edit.cut", "Cut"),
      item("edit.copy", "Copy"),
      item("edit.paste", "Paste"),
      item("edit.paste-new", "Paste to New File"),
      item("edit.mix-paste", "Mix Paste..."),
      item("edit.paste-crossfade", "Paste with Crossfade..."),
      sub("Set Current Clipboard", [1, 2, 3, 4, 5].map((n) => item(`edit.clipboard.${n}`, `Clipboard ${n}`))),
      sep,
      item("edit.delete", "Delete"),
      sub("Ripple Delete", [
        item("edit.ripple.clips", "Selected Clips"),
        item("edit.ripple.time-clips", "Time Selection in Selected Clips"),
        item("edit.ripple.time-track", "Time Selection in Selected Track"),
        item("edit.ripple.time-all", "Time Selection in All Tracks"),
        item("edit.ripple.gap", "Gap Between Clips"),
      ]),
      item("edit.silence-time-clips", "Silence Time Selection in Selected Clips"),
      item("edit.crop", "Crop"),
      sep,
      sub("Select", [
        item("edit.select-all", "Select All"),
        item("edit.deselect", "Deselect All"),
        item("edit.select-track-clips", "All Clips in Track"),
        item("edit.select-next-clip", "Next Clip in Selected Track"),
        item("edit.select-clips-track-end", "Clips to End of Track"),
        item("edit.select-clips-session-start", "Clips to Start of Session"),
        item("edit.select-clips-session-end", "Clips to End of Session"),
        sub("Clips of Audio Type", [
          item("edit.select-type.dialogue", "Dialogue"),
          item("edit.select-type.music", "Music"),
          item("edit.select-type.sfx", "Sound Effects"),
          item("edit.select-type.ambience", "Ambience"),
        ]),
        sep,
        item("edit.select-view-time", "Select Current View Time"),
        item("edit.select-all-time", "Select All Time"),
        item(
          "edit.select-time-around-clips",
          "Select Time Around Selected Clips",
        ),
        item("edit.clear-time-selection", "Clear Time Selection"),
        sub("Adjust Selection", [
          item("edit.sel.start-left", "Move Start Left"),
          item("edit.sel.start-right", "Move Start Right"),
          item("edit.sel.end-left", "Move End Left"),
          item("edit.sel.end-right", "Move End Right"),
        ]),
        item("edit.set-in", "Set In Point"),
        item("edit.set-out", "Set Out Point"),
        item("edit.clear-in", "Clear In Point"),
        item("edit.clear-out", "Clear Out Point"),
        item("edit.select-to-end", "Playhead to End"),
      ]),
      sub("Markers", [
        item("edit.marker.cue", "Add Cue Marker"),
        item("edit.marker.retake", "Add Retake Marker"),
        item("edit.marker.cut-this", "Add Cut This Marker"),
        item("edit.marker.great-bit", "Add Great Bit Marker"),
        item("edit.marker.subclip", "Add Subclip Marker"),
        item("edit.marker.cd-track", "Add CD Track Marker"),
        item("edit.marker.cart", "Add Cart Timer Marker"),
        item("edit.marker.range", "Add Range Marker"),
        item("edit.marker.chapter", "Add Chapter Marker"),
        item("edit.marker.ad-slot", "Add Ad Slot..."),
        item("edit.marker.social", "Add Social Clip"),
        sep,
        item("edit.marker.rename", "Rename Selected Marker..."),
        item("edit.marker.delete", "Delete Selected Markers"),
        item("edit.marker.delete-all", "Delete All Markers"),
      ]),
      sub("Zero Crossings", [
        item("edit.snap-zero", "Snap Selection to Zero Crossings"),
        item("edit.snap-zero-mode", "Snap Selections to Zero Crossings (Always)"),
      ]),
      sub("Snapping", [
        item("edit.snap.on", "Snap On"),
        sep,
        item("edit.snap.clips", "To Clips"),
        item("edit.snap.playhead", "To Playhead"),
        item("edit.snap.markers", "To Markers"),
        item("edit.snap.ruler", "To Ruler Ticks"),
        sep,
        item("edit.snap.strength.light", "Strength: Light (4 px)"),
        item("edit.snap.strength.normal", "Strength: Normal (8 px)"),
        item("edit.snap.strength.strong", "Strength: Strong (16 px)"),
        item("edit.snap.strength.very-strong", "Strength: Very Strong (28 px)"),
      ]),
      item("edit.find", "Find..."),
      sep,
      item("edit.keyboard-shortcuts", "Keyboard Shortcuts..."),
      item("edit.controllers", "Controllers..."),
      item("edit.clear-cache", "Clear Cache"),
      sub("Settings", [
        item("edit.settings", "Settings..."),
        sep,
        ...SETTINGS_PAGES.map((p) => item(`edit.settings.page.${settingsSlug(p)}`, p)),
      ]),
    ],
  },
  {
    label: "Multitrack",
    mnemonic: "M",
    items: [
      sub("Tracks", [
        sub("Add Track", [
          item("multitrack.add.mono", "Mono Track"),
          item("multitrack.add.stereo", "Stereo Track"),
          item("multitrack.add.midi", "MIDI Track"),
          item("multitrack.add-tracks", "Add Tracks..."),
          item("multitrack.add.guest", "Guest Track"),
          item("multitrack.add.bus", "Bus Track"),
          item("multitrack.add.bus-mono", "Mono Bus Track"),
        ]),
        item("multitrack.duplicate-track", "Duplicate Track"),
        item("multitrack.delete-track", "Delete Track"),
        item("multitrack.delete-empty", "Delete Empty Tracks"),
        sep,
        item("multitrack.swap-stereo", "Swap Stereo Channels"),
        item("multitrack.stereo-to-mono", "Split Stereo to Center Mono"),
        sep,
        sub("Track Visibility", [
          item("multitrack.vis.hide-selected", "Hide Selected Track"),
          item("multitrack.vis.show-all", "Show All Tracks"),
          sep,
          item("multitrack.vis.only-audio", "Show Only Audio Tracks"),
          item("multitrack.vis.only-bus", "Show Only Bus Tracks"),
          item("multitrack.vis.only-clips", "Show Only Tracks with Clips"),
          item(
            "multitrack.vis.only-selection",
            "Show Only Tracks with Clips within Time Selection",
          ),
          item(
            "multitrack.vis.only-playhead",
            "Show Only Tracks with Clips at Playhead",
          ),
          sep,
          item("multitrack.vis.load", "Load Visibility Preset..."),
          item("multitrack.vis.save", "Save Visibility Preset..."),
        ]),
      ]),
      sep,
      item("multitrack.insert-files", "Insert Files at Playhead..."),
      item("multitrack.insert-tracks", "Insert Files as Tracks..."),
      item("multitrack.insert-selected-tracks", "Insert Selected Files as Tracks"),
      item("multitrack.insert-silence", "Insert Silence at Playhead..."),
      item("multitrack.insert-session", "Insert Session as Clip..."),
      sep,
      sub("Playback and Recording", [
        item("multitrack.play-pause", "Play / Stop"),
        item("multitrack.stop", "Stop"),
        item("transport.play", "Play"),
        item("transport.toggle-loop", "Loop Playback"),
        sub("Go To", [
          item("transport.go-start", "Start"),
          item("transport.go-end", "End"),
          item("transport.prev-edge", "Previous Marker, Clip or Selection Edge"),
          item("transport.next-edge", "Next Marker, Clip or Selection Edge"),
          item("transport.prev-marker", "Previous Marker"),
          item("transport.next-marker", "Next Marker"),
          sep,
          item("transport.step-left", "Step Left"),
          item("transport.step-right", "Step Right"),
          item("transport.page-left", "Page Left"),
          item("transport.page-right", "Page Right"),
          item("transport.to-in", "Selection Start (In Point)"),
          item("transport.to-out", "Selection End (Out Point)"),
          item("transport.jump-to", "Time..."),
        ]),
        item("multitrack.return-on-stop", "Return to Start on Stop"),
        item("multitrack.stop-at-selection", "Stop at End of Selection"),
        sub("Playback Speed", [
          item("transport.speed-50", "0.5x (sounds smeared)"),
          item("transport.speed-75", "0.75x"),
          item("transport.speed-100", "Normal (1x)"),
          item("transport.speed-125", "1.25x"),
          item("transport.speed-150", "1.5x"),
          item("transport.speed-200", "2x (sounds smeared)"),
        ]),
        sep,
        item("multitrack.meter-input", "Meter Input Signal"),
        item("multitrack.record", "Record"),
        item("multitrack.record-options", "Recording Options..."),
      ]),
      sep,
      item("multitrack.speaker-balance", "Speaker Balance"),
      item("multitrack.duck-music", "Duck Music Under Voice..."),
      item("multitrack.mic-mix", "Auto Mic Mix and Talk Time..."),
      item("multitrack.close-dead-space", "Close Dead Space..."),
      item("multitrack.run-chain", "Run Process Chain..."),
      item("multitrack.isolated-clips", "Find Isolated Short Clips..."),
      item("multitrack.sync-tracks", "Sync Tracks..."),
      item("multitrack.reduce-bleed", "Reduce Bleed..."),
      sep,
      sub("Host Profile", [
        item("multitrack.profile.close-mic", "Close Mic"),
        item("multitrack.profile.standard-mic", "Standard Mic"),
        item("multitrack.profile.remote-guest", "Remote Guest (Guest Track)"),
        sep,
        item("multitrack.profile.clear", "Clear Profile"),
      ]),
      sub("Soundboard", [
        ...Array.from({ length: 9 }, (_, i) => item(`soundboard.pad-${i + 1}`, `Pad ${i + 1}`)),
      ]),
      item("multitrack.space", "3D Space..."),
      sep,
      sub("Mix Down to New File", [
        item("multitrack.mixdown.all", "Entire Session"),
        item("multitrack.mixdown.selection", "Time Selection"),
        item("multitrack.mixdown.clips", "Selected Clips"),
      ]),
      sub("Bounce to New Track", [
        item("multitrack.bounce.track", "Selected Track"),
        item("multitrack.bounce.selection", "Time Selection"),
        item("multitrack.bounce.clips-in-selection", "Selected Clips in Time Selection"),
        item("multitrack.bounce.clips", "Selected Clips"),
      ]),
      sep,
      item("multitrack.properties", "Session Properties..."),
    ],
  },
  {
    label: "Clip",
    mnemonic: "C",
    items: [
      item("clip.edit-source", "Open in Waveform Editor"),
      item("clip.edit-part", "Edit Clip Part in Waveform Editor"),
      sep,
      item("clip.split", "Split at Playhead"),
      item("clip.split-all", "Split All Clips at Playhead"),
      item("clip.merge", "Merge Clips"),
      item("clip.unique", "Make Unique Copy"),
      sep,
      item("clip.split-channels", "Split Channels to Tracks"),
      item("clip.split-bands", "Split into Frequency Bands..."),
      item("clip.phase-align", "Phase Align"),
      item("clip.remove-music", "Remove Music..."),
      sep,
      item("clip.make-takes", "Make Takes from Selected Clips"),
      item("clip.flatten-takes", "Flatten Takes"),
      sep,
      item("clip.gain", "Clip Gain..."),
      item("clip.color", "Clip Color..."),
      item("clip.lock", "Lock Position"),
      item("clip.mute", "Mute Clip"),
      item("clip.loop", "Loop Clip"),
      item("clip.mask", "Mask to Frequency Range..."),
      item("clip.mask-clear", "Remove Mask"),
      sub("Audio Type", [
        item("clip.type.dialogue", "Dialogue"),
        item("clip.type.music", "Music"),
        item("clip.type.sfx", "Sound Effects"),
        item("clip.type.ambience", "Ambience"),
        sep,
        item("clip.type.none", "None"),
      ]),
      sep,
      sub("Stretch", [
        item("clip.stretch", "Time Stretch..."),
        item("clip.properties", "Stretch and Pitch..."),
        item("clip.music-fit", "Fit Music to Length..."),
        sep,
        item("clip.stretch-reset", "Remove Stretch"),
      ]),
      sub("Fades", [
        item("clip.fade-in", "Fade In"),
        item("clip.fade-out", "Fade Out"),
        sep,
        item("clip.auto-crossfade", "Automatic Crossfades"),
        sep,
        item("clip.shape.cosine", "Shape: S Curve"),
        item("clip.shape.linear", "Shape: Linear"),
        item("clip.shape.logarithmic", "Shape: Logarithmic"),
        item("clip.shape.exponential", "Shape: Exponential"),
        item("clip.shape.equal_power", "Shape: Equal Power"),
      ]),
      sub("Trim", [
        item("clip.trim.selection", "To Time Selection"),
        item("clip.trim.start", "Start to Playhead"),
        item("clip.trim.end", "End to Playhead"),
      ]),
      sub("Group", [
        item("clip.group", "Group Clips"),
        item("clip.group-suspend", "Suspend Groups"),
        item("clip.group-remove-focus", "Remove Focus Clip from Group"),
        item("clip.ungroup", "Ungroup Selected Clips"),
      ]),
      sub("Nudge", [
        item("clip.nudge-left", "Nudge Left"),
        item("clip.nudge-right", "Nudge Right"),
        item("clip.nudge-left-5", "Nudge Left 5 Steps"),
        item("clip.nudge-right-5", "Nudge Right 5 Steps"),
      ]),
      sep,
      item("clip.to-track-above", "Move to Track Above"),
      item("clip.to-track-below", "Move to Track Below"),
      item("clip.bring-front", "Bring Clip to Front"),
      item("clip.send-back", "Send Clip to Back"),
      sep,
      item("clip.reveal", "Show in Files Panel"),
    ],
  },
  {
    label: "Effects",
    mnemonic: "T",
    items: [
      item("window.panel.voice-chain", "Voice Chain"),
      item("window.panel.audio-fx", "Audio FX"),
      item("window.panel.sound-types", "Sound Types"),
      item("fx.hide-windows", "Hide All Effect Windows"),
      item("fx.capture-noise-print", "Capture Noise Print"),
      sep,
      item("fx.invert", "Invert"),
      item("fx.reverse", "Reverse"),
      item("fx.silence", "Silence"),
      item("fx.room-tone", "Fill with Room Tone"),
      item("fx.fill-click", "Fill Single Click"),
      sub("Spectrum", [
        item("fx.spectrum.reduce-12", "Reduce Selected Area 12 dB"),
        item("fx.spectrum.reduce-24", "Reduce Selected Area 24 dB"),
        item("fx.spectrum.remove", "Remove Selected Area"),
        item("fx.spectrum.repair", "Auto Heal Selection"),
        item("fx.spectrum.play", "Play Selected Area"),
        item("fx.spectrum.preview-context", "Preview Voice Chain on Selected Area"),
        item("fx.spectrum.apply-chain", "Apply Voice Chain to Selected Area"),
      ]),
      sub("Amplitude", [
        item("fx.add.gain", "Gain (in the Voice Chain)"),
        item("fx.add.channel-mixer", "Channel Mixer"),
        item("fx.amplify", "Amplify..."),
        item("fx.normalize", "Normalize..."),
        item("fx.fade-in", "Fade In"),
        item("fx.fade-out", "Fade Out"),
        item("fx.fade-in-linear", "Fade In (Linear)"),
        item("fx.fade-out-linear", "Fade Out (Linear)"),
      ]),
      sub("Generate", [
        item("fx.gen.tone", "Tone..."),
        item("fx.gen.noise", "Noise..."),
        item("fx.gen.silence", "Silence..."),
      ]),
      item("fx.loudness-match", "Loudness Match..."),
      item("fx.match-eq", "Match EQ..."),
      sep,
      item("fx.add.vox_strip", "Vox Strip (vocal chain)"),
      sortedSub("Delay and Reverb", [
        item("fx.add.echo", "Delay and Echo"),
        item("fx.add.convolution_reverb", "Convolution Reverb"),
        item("fx.add.room-reverb", "Room Reverb"),
        item("fx.add.tape-delay", "Tape Delay"),
      ]),
      sortedSub("Modulation", [
        item("fx.add.chorus", "Chorus"),
        item("fx.add.flanger", "Flanger"),
        item("fx.add.phaser", "Phaser"),
      ]),
      sortedSub("Special", [item("fx.add.distortion", "Distortion")]),
      sortedSub("Dynamics", [
        item("fx.add.dynamics", "Dynamics"),
        item("fx.add.dynamics_curve", "Dynamics Curve"),
        item("fx.add.dynamics_suite", "Dynamics (Gate, Compressor, Expander, Limiter)"),
        item("fx.add.limiter", "Limiter"),
        item("fx.add.breath_gate", "Breath Gate"),
        item("fx.add.deesser", "De-Esser"),
        item("fx.add.plosive", "Plosive Tamer"),
        item("fx.add.speech_leveler", "Speech Leveler"),
        item("fx.add.multiband", "Multiband Compressor"),
        item("fx.add.expander", "Expander / Gate"),
      ]),
      sortedSub("EQ and Filters", [
        item("fx.add.parametric_eq", "Parametric EQ"),
        item("fx.add.band_eq_10", "Band EQ (10 bands)"),
        item("fx.add.band_eq_20", "Band EQ (20 bands)"),
        item("fx.add.band_eq_30", "Band EQ (30 bands)"),
        item("fx.add.curve_eq", "Curve EQ"),
        item("fx.add.precision_filter", "Precision Filter"),
        item("fx.add.notch", "Notch Filter"),
        item("fx.add.hum_cut", "Hum Cut"),
      ]),
      sortedSub("Noise and Repair", [
        item("fx.add.noise_reducer", "Noise Reducer"),
        item("fx.add.noise_print", "Noise Print Reducer"),
        item("fx.add.hiss_reducer", "Hiss Reducer"),
        item("fx.add.room_reducer", "Room Reducer"),
        item("fx.add.click_repair", "Click Repair"),
        item("fx.add.clip_repair", "Clip Repair"),
        item("fx.add.dc_offset", "DC Offset Fix"),
        item("fx.add.sound_eraser", "Sound Eraser"),
      ]),
      sortedSub("Pitch and Time", [
        item("fx.add.pitch_shift", "Pitch Shift"),
        item("clip.stretch", "Time Stretch..."),
        item("clip.music-fit", "Fit Music to Length..."),
        item("fx.pitch-tune", "Pitch Tune (automatic correction)..."),
        item("fx.pitch-curve", "Pitch Curve (bend over time)..."),
      ]),
      item("fx.quickpass", "QuickPass (find and fix silence, noise, clicks)"),
      item("fx.mark-breaths", "Mark Breaths (experimental)"),
      sortedSub("Stereo and Channels", [
        item("fx.add.center_remover", "Center Remover (remove vocals)"),
        item("fx.add.center_extract", "Center Channel Extractor (keep or remove the middle)"),
        item("fx.add.phase_rotate", "Phase Rotate"),
        item("fx.add.stereo-expander", "Stereo Expander"),
      ]),
      sep,
      item("fx.vst", "VST", {
        pending: "Not supported: Steinberg no longer licenses VST2. Most plug-ins also come as VST3.",
      }),
      popup("fx.vst3", "VST3"),
      item("fx.plugin-manager", "Plug-in Manager..."),
    ],
  },
  {
    label: "Analysis",
    mnemonic: "A",
    items: [
      item("analysis.frequency", "Frequency Analysis..."),
      item("analysis.statistics", "Amplitude Statistics..."),
      item("analysis.histogram", "Histogram..."),
      item("analysis.problems", "Find Problems (Clicks, Clipping, Hum)..."),
    ],
  },
  {
    // Starts empty. Right-click any menu command and pick Add to Favorites; the Quick Actions bar shows the same list.
    label: "Favorites",
    mnemonic: "O",
    items: [
      ...Array.from({ length: MAX_FAVORITES }, (_, i) =>
        item(`favorites.slot.${i + 1}`, `Favorite ${i + 1}`, { placeholder: true }),
      ),
      item("favorites.none", "No favorites yet", {
        pending: "Right-click any menu command and pick Add to Favorites.",
        placeholder: true,
      }),
      sep,
      item("favorites.clear", "Remove All Favorites"),
    ],
  },
  {
    label: "View",
    mnemonic: "V",
    items: [
      item("view.quick-actions", "Quick Actions Bar"),
      sep,
      item("view.editor.toggle", "Switch Between Editors"),
      item("view.editor.multitrack", "Multitrack Editor"),
      item("view.editor.waveform", "Waveform Editor"),
      item("view.spectrum", "Show Spectrum"),
      item("view.pitch", "Show Pitch"),
      item("view.spectrum-stacked", "Stack Left and Right Spectrum"),
      sep,
      sub("Zoom", [
        item("view.zoom-in", "Zoom In"),
        item("view.zoom-out", "Zoom Out"),
        item("view.zoom-session", "Zoom to Session"),
        item("view.zoom-selection", "Zoom to Selection"),
        item("view.zoom-out-full", "Zoom Out Full"),
        item("view.zoom-all-axes", "Zoom Reset (All Axes)"),
        sep,
        item("view.zoom-in-vertical", "Zoom In Vertically"),
        item("view.zoom-out-vertical", "Zoom Out Vertically"),
      ]),
      item("view.hud", "Show HUD"),
      item("view.rms", "Show Average Level (RMS)"),
      item("view.chain-wave", "Show Voice Chain in Waveform"),
      item("view.follow-playhead", "Follow Playhead"),
      sub("Waveform Channels", [
        item("wave.channel-left", "Activate Left Channel"),
        item("wave.channel-right", "Activate Right Channel"),
      ]),
      sub("Time Format", [
        item("view.time.decimal", "Minutes and Seconds"),
        item("view.time.seconds", "Seconds"),
        item("view.time.bars", "Bars and Beats"),
        item("view.time.samples", "Samples"),
        item("view.time.timecode", "Timecode"),
        sub("Timecode Rate", [
          item("view.timecode-rate.24", "24 frames a second"),
          item("view.timecode-rate.25", "25 frames a second"),
          item("view.timecode-rate.30", "30 frames a second"),
          item("view.timecode-rate.50", "50 frames a second"),
          item("view.timecode-rate.60", "60 frames a second"),
        ]),
      ]),
      sub("Envelopes", [
        item("view.env.volume", "Clip Volume"),
        item("view.env.pan", "Clip Pan"),
        item("view.env.fx", "Clip Effect Settings"),
      ]),
      sep,
      item("view.mode.music", "Music Mode"),
      item("view.mode.podcast", "Podcast Mode"),
      item("view.mode.voiceover", "Voiceover Mode"),
      sep,
      sub("Theme", [
        item("view.theme.light", "Light Mode"),
        item("view.theme.system", "Sync with System"),
        item("view.theme.dark", "Dark Mode"),
      ]),
    ],
  },
  {
    label: "Window",
    mnemonic: "W",
    items: [
      sub("Workspace", [
        ...Array.from({ length: WORKSPACE_SLOTS }, (_, i) =>
          item(`window.workspace.${i + 1}`, `Workspace ${i + 1}`, {
            placeholder: true,
          }),
        ),
        sep,
        item("window.workspace.reset", "Reset Workspace"),
        item("window.workspace.save-changes", "Save Changes to Workspace"),
        item("window.workspace.save-as", "Save as New Workspace..."),
        item("window.workspace.delete", "Delete Workspace"),
      ]),
      sep,
      ...panelGroups(),
      sep,
      item("window.reset-layout", "Reset to Default Layout"),
      item("window.minimize", "Minimize"),
    ],
  },
  {
    label: "Help",
    mnemonic: "H",
    items: [
      item("help.guide", "User Guide"),
      item("help.shortcuts", "Keyboard Shortcuts"),
      sep,
      item("help.website", "The GCRN Website"),
      item("help.plugins", "GCRN Plugins"),
      item("help.discord", "GCRN Community on Discord"),
      item("help.discord-forum", "Altered Audio Editor Forum on Discord"),
      sep,
      item("help.book", "Altered Audio: Podcasting Demystified Book"),
      item("help.support", "Support Altered Audio Editor..."),
      sep,
      item("help.update", "Check for Updates..."),
      item("help.github", "Altered Audio Editor Github"),
      item("help.discussions", "Ask a Question or Share an Idea..."),
      item("help.discord-aae", "Altered Audio Editor Discord"),
      item("help.report", "Report a Problem..."),
      item("help.bug-info", "Copy Bug Report Details"),
      item("help.log", "Show Log..."),
      sep,
      item("help.about", "About Altered Audio Editor"),
    ],
  },
];

/** Every action id the menus refer to. */
export function menuActionIds(menus: readonly Menu[] = MENUS): string[] {
  const ids: string[] = [];
  const walk = (items: readonly MenuItem[]) => {
    for (const it of items) {
      if (it.kind === "item") ids.push(it.id);
      else if (it.kind === "submenu") walk(it.items);
    }
  };
  for (const m of menus) walk(m.items);
  return ids;
}

/** A command that can take a shortcut, with where it lives in the menus. */
export interface CommandEntry {
  id: string;
  /** Menu path, for example "Edit > Select > Select All". */
  path: string;
}

/** Every real command in the menus, once each, in menu order. */
export function commandList(menus: readonly Menu[] = MENUS): CommandEntry[] {
  const out: CommandEntry[] = [];
  const seen = new Set<string>();
  const walk = (items: readonly MenuItem[], trail: string[]) => {
    for (const it of items) {
      if (it.kind === "submenu") walk(it.items, [...trail, it.label]);
      else if (it.kind === "item" && !it.placeholder && !seen.has(it.id)) {
        seen.add(it.id);
        out.push({
          id: it.id,
          path: [...trail, it.label.replace(/\.\.\.$/, "")].join(" > "),
        });
      }
    }
  };
  for (const m of menus) walk(m.items, [m.label]);
  return out;
}

/** Settings as a menu of its own, next to Help. Shown only when Settings > General asks for it. */
export const SETTINGS_BAR_MENU: Menu = {
  label: "Settings",
  mnemonic: "S",
  items: [
    item("settingsbar.open", "Settings..."),
    sep,
    ...SETTINGS_PAGES.map((p) => item(`settingsbar.page.${settingsSlug(p)}`, p)),
  ],
};

/** The menus with Settings placed before Help. */
export const MENUS_WITH_SETTINGS: readonly Menu[] = MENUS.flatMap((m) => (m.label === "Help" ? [SETTINGS_BAR_MENU, m] : [m]));
