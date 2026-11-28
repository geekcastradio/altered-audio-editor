// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { allOn, BOTH, canStack, channelLabel, editTake, oneChannel, paneChannels, paneShows, pasteTake, soloChannel, someOff, spectralReach, toggleChannel } from "./wave-channels";

describe("editing some channels", () => {
  it("never switches every channel off", () => {
    const left = toggleChannel(BOTH, 1);
    expect(left).toEqual([true, false]);
    expect(toggleChannel(left, 0)).toEqual([false, true]);
    expect(toggleChannel(left, 1)).toEqual(BOTH);
    expect(soloChannel(BOTH, 1)).toEqual([false, true]);
    expect(soloChannel([false, true], 1)).toEqual(BOTH);
    expect(oneChannel(BOTH)).toBeNull();
    // Six channels: switching off the last one on brings the rest back.
    expect(toggleChannel(soloChannel(allOn(6), 2), 2)).toEqual([true, true, false, true, true, true]);
  });

  it("edits only the channels that are on", () => {
    expect(editTake(BOTH)).toBeNull();
    expect(editTake([true, false])).toEqual([
      { after: true, channel: 0 },
      { after: false, channel: 1 },
    ]);
    const surround = [false, false, true, true, false, false];
    expect(someOff(surround)).toBe(true);
    expect(oneChannel(surround)).toBeNull();
    expect(editTake(surround)!.map((t) => t.after)).toEqual(surround);
    expect(channelLabel(surround)).toBe(" (C, LFE)");
    expect(channelLabel([true, false])).toBe(" (Left Channel)");
  });

  it("pastes the left channel onto the right", () => {
    // Copied with only the left on, pasted with only the right on.
    expect(pasteTake([false, true], 0)).toEqual([
      { after: false, channel: 0 },
      { after: true, channel: 0 },
    ]);
    // A one-channel copy pasted with both on fills both.
    expect(pasteTake(BOTH, 0)).toEqual([
      { after: true, channel: 0 },
      { after: true, channel: 0 },
    ]);
    expect(pasteTake(BOTH, undefined)).toBeNull();
  });
});

describe("stacked Spectrum views", () => {
  it("a pane stands for one channel", () => {
    expect(paneChannels(0, 2)).toEqual([true, false]);
    expect(paneChannels(1, 2)).toEqual([false, true]);
  });

  it("an edit reaches the pane's channel, whatever the switches say", () => {
    expect(spectralReach(1, BOTH)).toEqual([false, true]);
    expect(spectralReach(0, [false, true])).toEqual([true, false]);
  });

  it("with no owner the edit follows the switches", () => {
    expect(spectralReach(null, [true, false])).toEqual([true, false]);
    expect(spectralReach(null, BOTH)).toEqual(BOTH);
  });

  it("an owner outside the file's channels is ignored", () => {
    expect(spectralReach(3, BOTH)).toEqual(BOTH);
    expect(spectralReach(-1, BOTH)).toEqual(BOTH);
  });

  it("shows a selection only in the pane it was drawn in", () => {
    expect(paneShows(0, 0)).toBe(true);
    expect(paneShows(0, 1)).toBe(false);
    expect(paneShows(1, 0)).toBe(false);
    expect(paneShows(null, 1)).toBe(true);
    expect(paneShows(0, null)).toBe(true);
    expect(paneShows(1, null)).toBe(true);
  });

  it("stacks only a two-channel file", () => {
    expect(canStack(2)).toBe(true);
    expect(canStack(1)).toBe(false);
    expect(canStack(6)).toBe(false);
  });
});
