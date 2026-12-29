// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { MENUS, SETTINGS_PAGES, settingsSlug, commandList, menuActionIds, type MenuItem } from "./model";

function allItems(items: readonly MenuItem[]): MenuItem[] {
  return items.flatMap((it) =>
    it.kind === "submenu" ? [it, ...allItems(it.items)] : [it],
  );
}

describe("menu model", () => {
  it("has a mnemonic letter in every menu label, all different", () => {
    const letters = MENUS.map((m) => m.mnemonic.toLowerCase());
    expect(new Set(letters).size).toBe(letters.length);
    for (const m of MENUS)
      expect(m.label.toLowerCase()).toContain(m.mnemonic.toLowerCase());
  });

  it("never starts, ends or doubles a separator", () => {
    const check = (items: readonly MenuItem[]) => {
      items.forEach((it, i) => {
        if (it.kind === "sep") {
          expect(i).toBeGreaterThan(0);
          expect(i).toBeLessThan(items.length - 1);
          expect(items[i + 1]?.kind).not.toBe("sep");
        }
        if (it.kind === "submenu") check(it.items);
      });
    };
    for (const m of MENUS) check(m.items);
  });

  // The list of names to keep out lives in private/banned-terms.txt (one
  // regular expression per line), which is never committed. Without it,
  // for example in CI, the check is skipped.
  const found = import.meta.glob<string>("../../../private/banned-terms.txt", {
    query: "?raw",
    import: "default",
    eager: true,
  });
  const bannedText = Object.values(found)[0];
  it.skipIf(bannedText === undefined)(
    "does not use other products' feature names",
    () => {
      const terms = (bannedText ?? "")
        .split(/\r?\n/)
        .map((l) => l.trim())
        .filter(Boolean);
      const banned = new RegExp(terms.join("|"), "i");
      for (const m of MENUS) {
        for (const it of allItems(m.items)) {
          if (it.kind !== "sep") expect(it.label).not.toMatch(banned);
        }
      }
    },
  );

  it("gives every unbuilt item a reason", () => {
    const built = new Set([
      "edit.undo",
      "file.import-midi",
      "file.export.midi",
      "edit.redo",
      "file.exit",
      "window.reset-layout",
      "window.minimize",
      "edit.keyboard-shortcuts",
      "edit.settings",
      ...SETTINGS_PAGES.map((p) => `edit.settings.page.${settingsSlug(p)}`),
      "edit.clear-cache",
      "multitrack.speaker-balance",
      "multitrack.duck-music",
      "multitrack.mic-mix",
      "multitrack.run-chain",
      "multitrack.reduce-bleed",
      "multitrack.insert-session",
      "soundboard.pad-1",
      "soundboard.pad-2",
      "soundboard.pad-3",
      "soundboard.pad-4",
      "soundboard.pad-5",
      "soundboard.pad-6",
      "soundboard.pad-7",
      "soundboard.pad-8",
      "soundboard.pad-9",
      "multitrack.close-dead-space",
      "multitrack.isolated-clips",
      "multitrack.find-music",
      "multitrack.sync-tracks",
      "multitrack.space",
      "multitrack.profile.close-mic",
      "multitrack.profile.standard-mic",
      "multitrack.profile.remote-guest",
      "multitrack.profile.clear",
      "help.shortcuts",
      "help.website",
      "help.plugins",
      "help.support",
      "fx.pitch-tune",
      "fx.pitch-curve",
      "fx.invert",
      "fx.reverse",
      "help.discord",
      "help.discord-forum",
      "help.update",
      "help.github",
      "help.discussions",
      "help.discord-aae",
      "help.report",
      "help.bug-info",
      "help.about",
      "file.import-files",
      "file.import-folder",
      "file.edit-tags",
      "file.reveal",
      "edit.delete",
      "edit.select-all",
      "edit.deselect",
      "edit.find",
      "multitrack.add.mono",
      "multitrack.add.stereo",
      "multitrack.add.midi",
      "multitrack.add.bus",
      "multitrack.add.bus-mono",
      "fx.plugin-manager",
      "multitrack.duplicate-track",
      "multitrack.swap-stereo",
      "multitrack.stereo-to-mono",
      "multitrack.delete-track",
      "multitrack.delete-empty",
      "edit.marker.subclip",
      "edit.marker.cd-track",
      "edit.marker.cart",
      "multitrack.vis.hide-selected",
      "multitrack.vis.show-all",
      "multitrack.vis.only-audio",
      "multitrack.vis.only-bus",
      "multitrack.return-on-stop",
      "multitrack.stop-at-selection",
      "transport.speed-50",
      "transport.speed-75",
      "transport.speed-100",
      "transport.speed-125",
      "transport.speed-150",
      "transport.speed-200",
      "multitrack.vis.only-clips",
      "multitrack.vis.only-selection",
      "multitrack.vis.only-playhead",
      "multitrack.insert-files",
      "multitrack.insert-tracks",
      "multitrack.insert-selected-tracks",
      "view.editor.multitrack",
      "view.zoom-in",
      "view.zoom-out",
      "view.zoom-session",
      "view.time.decimal",
      "view.time.samples",
      "clip.reveal",
      "file.close-unused",
      "file.collect-media",
      "view.time.seconds",
      "view.time.bars",
      "wave.channel-left",
      "wave.channel-right",
      "edit.select-track-clips",
      "file.new-session",
      "file.open",
      "file.save",
      "file.save-as",
      "file.save-all",
      "file.restore-backup",
      "file.close",
      "files.next-open",
      "files.prev-open",
      "file.close-all",
      "file.close-session-media",
      "edit.repeat-last",
      "edit.repeat-last-dialog",
      "file.import-session",
      "favorites.clear",
      "view.quick-actions",
      "file.save-selection-as",
      "multitrack.play-pause",
      "multitrack.stop",
      "transport.go-start",
      "transport.go-end",
      "transport.prev-edge",
      "transport.next-edge",
      "transport.prev-marker",
      "transport.next-marker",
      "view.editor.toggle",
      "view.mode.music",
      "view.theme.light",
      "view.theme.system",
      "view.theme.dark",
      "view.mode.podcast",
      "view.mode.voiceover",
      "multitrack.add.guest",
      "multitrack.vis.load",
      "multitrack.vis.save",
      "multitrack.meter-input",
      "clip.group-suspend",
      "clip.group-remove-focus",
      "multitrack.properties",
      "clip.split",
      "clip.split-all",
      "clip.gain",
      "clip.lock",
      "clip.mute",
      "clip.fade-in",
      "clip.fade-out",
      "clip.trim.start",
      "clip.trim.end",
      "view.time.timecode",
      "clip.mask",
      "clip.mask-clear",
      "view.timecode-rate.24",
      "view.timecode-rate.25",
      "view.timecode-rate.30",
      "view.timecode-rate.50",
      "view.timecode-rate.60",
      "file.export.stems",
      "clip.group",
      "help.book",
      "help.support",
      "clip.merge",
      "clip.unique",
      "clip.loop",
      "view.editor.waveform",
      "clip.edit-source",
      "clip.edit-part",
      "fx.silence",
      "fx.room-tone",
      "fx.fill-click",
      "file.convert-sample-type",
      "edit.clipboard.1",
      "edit.clipboard.2",
      "edit.clipboard.3",
      "edit.clipboard.4",
      "edit.clipboard.5",
      "clip.bring-front",
      "clip.send-back",
      "edit.silence-time-clips",
      "fx.amplify",
      "fx.normalize",
      "fx.spectrum.reduce-12",
      "fx.spectrum.reduce-24",
      "fx.spectrum.remove",
      "fx.spectrum.repair",
      "view.spectrum",
      "view.pitch",
      "view.spectrum-stacked",
      "multitrack.record",
      "tool.box",
      "tool.lasso",
      "tool.brush",
      "tool.spot",
      "fx.fade-in",
      "fx.fade-out",
      "fx.fade-in-linear",
      "fx.fade-out-linear",
      "edit.crop",
      "edit.paste-new",
      "file.new-audio",
      "file.save-template",
      "edit.mix-paste",
      "edit.paste-crossfade",
      "edit.snap-zero",
      "edit.snap-zero-mode",
      "clip.shape.cosine",
      "clip.shape.linear",
      "clip.shape.logarithmic",
      "clip.shape.exponential",
      "clip.shape.equal_power",
      "tool.move",
      "tool.razor",
      "tool.slip",
      "tool.time",
      "file.check-loudness",
      "file.publish-package",
      "fx.loudness-match",
      "fx.match-eq",
      "fx.add.vox_strip",
      "fx.add.dynamics",
      "fx.add.dynamics_curve",
      "fx.add.dynamics_suite",
      "fx.add.limiter",
      "fx.add.breath_gate",
      "fx.add.deesser",
      "fx.add.plosive",
      "fx.add.multiband",
      "fx.add.expander",
      "fx.add.room-reverb",
      "fx.add.tape-delay",
      "fx.add.chorus",
      "fx.add.flanger",
      "fx.add.phaser",
      "fx.add.distortion",
      "fx.add.channel-mixer",
      "fx.add.stereo-expander",
      "analysis.frequency",
      "analysis.statistics",
      "analysis.histogram",
      "analysis.problems",
      "fx.add.speech_leveler",
      "fx.add.parametric_eq",
      "fx.add.hum_cut",
      "fx.add.gain",
      "clip.music-fit",
      "clip.phase-align",
      "clip.remove-music",
      "fx.add.noise_reducer",
      "fx.add.noise_print",
      "fx.add.sound_eraser",
      "fx.add.hiss_reducer",
      "fx.add.room_reducer",
      "fx.add.click_repair",
      "fx.add.clip_repair",
      "fx.add.dc_offset",
      "fx.add.band_eq_10",
      "fx.add.band_eq_20",
      "fx.add.band_eq_30",
      "fx.add.curve_eq",
      "fx.add.precision_filter",
      "fx.add.notch",
      "fx.add.pitch_shift",
      "fx.add.center_remover",
      "fx.add.center_extract",
      "fx.add.phase_rotate",
      "fx.add.convolution_reverb",
      "file.export.sesx",
      "file.export.video-mix",
      "clip.to-track-above",
      "clip.to-track-below",
      "file.export.markers",
      "file.export.interchange",
      "edit.marker.chapter",
      "clip.stretch",
      "clip.properties",
      "fx.gen.tone",
      "fx.gen.noise",
      "fx.gen.silence",
      "multitrack.insert-silence",
      "multitrack.record-options",
      "edit.marker.ad-slot",
      "edit.marker.social",
      "multitrack.add-tracks",
      "edit.select-type.dialogue",
      "edit.select-type.music",
      "edit.select-type.sfx",
      "edit.select-type.ambience",
      "clip.type.dialogue",
      "clip.type.music",
      "clip.type.sfx",
      "clip.type.ambience",
      "clip.type.none",
      "clip.stretch-reset",
      "view.env.volume",
      "view.env.pan",
      "view.env.fx",
      "clip.ungroup",
      "edit.marker.cue",
      "edit.marker.retake",
      "edit.marker.cut-this",
      "edit.marker.great-bit",
      "view.hud",
      "view.rms", "view.chain-wave", "help.log",
      "edit.marker.range",
      "edit.marker.rename",
      "edit.marker.delete",
      "edit.marker.delete-all",
      "edit.snap.markers",
      "edit.snap.ruler",
      "edit.snap.strength.light",
      "edit.snap.strength.normal",
      "edit.snap.strength.strong",
      "edit.snap.strength.very-strong",
      "clip.auto-crossfade",
      "clip.color",
      "file.export.mixdown",
      "file.export.selection",
      "file.export.clips",
      "multitrack.mixdown.all",
      "multitrack.mixdown.selection",
      "multitrack.mixdown.clips",
      "multitrack.bounce.selection",
      "multitrack.bounce.clips",
      "multitrack.bounce.track",
      "multitrack.bounce.clips-in-selection",
      "edit.cut",
      "edit.copy",
      "edit.paste",
      "edit.ripple.clips",
      "edit.ripple.time-clips",
      "edit.ripple.time-track",
      "edit.ripple.time-all",
      "edit.ripple.gap",
      "edit.select-to-end",
      "edit.select-next-clip",
      "edit.select-clips-track-end",
      "edit.select-clips-session-start",
      "edit.select-clips-session-end",
      "edit.select-view-time",
      "edit.select-all-time",
      "edit.select-time-around-clips",
      "edit.clear-time-selection",
      "edit.sel.start-left",
      "edit.sel.start-right",
      "edit.sel.end-left",
      "edit.sel.end-right",
      "edit.set-in",
      "edit.set-out",
      "edit.clear-in",
      "edit.clear-out",
      "edit.snap.on",
      "edit.snap.clips",
      "edit.snap.playhead",
      "clip.trim.selection",
      "view.zoom-selection",
      "view.zoom-out-full",
      "view.zoom-all-axes",
      "view.zoom-in-vertical",
      "view.zoom-out-vertical",
      "clip.nudge-left",
      "clip.nudge-right",
      "clip.nudge-left-5",
      "clip.nudge-right-5",
      "view.follow-playhead",
      "clip.split-channels",
      "clip.split-bands",
      "clip.make-takes",
      "clip.flatten-takes",
      "fx.spectrum.play",
      "fx.spectrum.preview-context",
      "fx.spectrum.apply-chain",
      "fx.capture-noise-print",
      "fx.add.echo",
      "fx.quickpass",
      "fx.mark-breaths",
      "fx.hide-windows",
      "help.guide",
      "edit.controllers",
      "transport.step-left",
      "transport.step-right",
      "transport.page-left",
      "transport.page-right",
      "transport.to-in",
      "transport.to-out",
      "transport.jump-to",
      "transport.play",
      "transport.toggle-loop",
    ]);
    for (const m of MENUS) {
      for (const it of allItems(m.items)) {
        if (
          it.kind !== "item" ||
          built.has(it.id) ||
          it.id.startsWith("window.panel.") ||
          it.id.startsWith("file.recent.") ||
          it.id.startsWith("favorites.slot.") ||
          it.id.startsWith("window.workspace.")
        )
          continue;
        expect(it.pending, it.id).toBeTruthy();
      }
    }
  });

  it("keeps the Window menu with every panel", () => {
    const win = MENUS.find((m) => m.label === "Window");
    expect(win).toBeDefined();
    const ids = win!.items.flatMap((it) => (it.kind === "item" ? [it.id] : []));
    expect(ids).toContain("window.panel.history");
    expect(ids).toContain("window.reset-layout");
  });

  it("lists bindable commands once each, without placeholders", () => {
    const list = commandList();
    const ids = list.map((c) => c.id);
    expect(new Set(ids).size).toBe(ids.length);
    expect(ids).not.toContain("fx.dynamics");
    expect(list.find((c) => c.id === "edit.select-all")?.path).toBe(
      "Edit > Select > Select All",
    );
  });

  it("lists action ids", () => {
    const ids = menuActionIds();
    expect(ids).toContain("edit.undo");
    expect(ids).toContain("window.panel.libraries");
  });
});

describe("Settings in the Edit menu", () => {
  it("has one entry per Settings page, in the dialog's order, and no menu of its own", async () => {
    const { PAGES } = await import("../settings/pages");
    expect([...SETTINGS_PAGES]).toEqual([...PAGES]);
    expect(MENUS.find((m) => m.label === "Settings")).toBeUndefined();
    const edit = MENUS.find((m) => m.label === "Edit");
    const sub = (edit?.items ?? []).find((i) => i.kind === "submenu" && (i as { label: string }).label === "Settings") as
      | { items: MenuItem[] }
      | undefined;
    const labels = (sub?.items ?? []).filter((i) => i.kind === "item").map((i) => (i as { label: string }).label);
    expect(labels).toEqual(["Settings...", ...PAGES]);
  });
});
