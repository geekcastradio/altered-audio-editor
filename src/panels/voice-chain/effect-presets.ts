// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * Presets for one effect: its settings saved under a name, kept per effect type, so a Vox Strip
 * preset is offered only in the Vox Strip window. The Voice Chain presets (whole chains) are
 * separate and live in chain.ts. These are saved in the app's preferences and never leave the
 * computer.
 */

import type { EffectInfo } from "../../app/core";
import type { EffectChainDoc, EffectSlotDoc } from "../../stores/session";
import { clampParam, paramValue, setSlot } from "./chain";
import { DYNAMICS_CURVE_PRESETS } from "./curve-presets";

/** One saved preset: every setting of the effect, and its own data when it is small. */
export interface EffectPreset {
  name: string;
  params: Record<string, number>;
  /** An effect's own data (the Convolution Reverb's impulse response file), kept when small. */
  data?: string;
}

/** Saved presets by effect id. */
export type EffectPresetBank = Record<string, EffectPreset[]>;

/** Larger own data (an Amp Model capture) stays out of a preset: preferences are not the place for it. */
export const MAX_PRESET_DATA = 16 * 1024;
/** Presets kept per effect. */
export const MAX_PRESETS_PER_EFFECT = 60;

const byName = (a: EffectPreset, b: EffectPreset) => a.name.localeCompare(b.name, undefined, { numeric: true, sensitivity: "base" });

/** A preset from a slot: all of the effect's settings as they are now. `dataLeftOut` is true when its data was too big to keep. */
export function effectPresetFrom(name: string, slot: EffectSlotDoc, info: EffectInfo): { preset: EffectPreset; dataLeftOut: boolean } {
  const params: Record<string, number> = {};
  for (const p of info.params) params[p.key] = paramValue(slot, p);
  const preset: EffectPreset = { name: name.trim().slice(0, 60), params };
  let dataLeftOut = false;
  if (slot.data) {
    if (slot.data.length <= MAX_PRESET_DATA) preset.data = slot.data;
    else dataLeftOut = true;
  }
  return { preset, dataLeftOut };
}

/** The bank with `preset` saved for `effect`, replacing one of the same name. */
export function bankWith(bank: EffectPresetBank, effect: string, preset: EffectPreset): EffectPresetBank {
  const list = [...(bank[effect] ?? []).filter((p) => p.name.toLowerCase() !== preset.name.toLowerCase()), preset].sort(byName).slice(0, MAX_PRESETS_PER_EFFECT);
  return { ...bank, [effect]: list };
}

/** The bank without the named preset. */
export function bankWithout(bank: EffectPresetBank, effect: string, name: string): EffectPresetBank {
  const list = (bank[effect] ?? []).filter((p) => p.name !== name);
  const { [effect]: _gone, ...rest } = bank;
  return list.length ? { ...rest, [effect]: list } : rest;
}

/**
 * The chain with the preset applied to one slot: each setting the effect has, snapped to its
 * range, and the preset's data when it kept some. Other slots, the slot's on/off state and its
 * sidechain are left as they are. Settings the preset lacks keep their value.
 */
export function applyEffectPreset(chain: EffectChainDoc, slotId: string, preset: EffectPreset, info: EffectInfo): EffectChainDoc {
  const slot = chain.slots.find((s) => s.id === slotId);
  if (!slot) return chain;
  const params = { ...slot.params };
  for (const p of info.params) {
    const v = preset.params[p.key];
    if (typeof v === "number" && Number.isFinite(v)) params[p.key] = clampParam(p, v);
  }
  return setSlot(chain, slotId, { params, preset: preset.name, ...(preset.data !== undefined ? { data: preset.data } : {}) });
}

/** Saved presets read back from preferences, keeping only what is well formed. */
export function sanitizeBank(raw: unknown): EffectPresetBank {
  const out: EffectPresetBank = {};
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) return out;
  for (const [effect, list] of Object.entries(raw as Record<string, unknown>)) {
    if (!Array.isArray(list)) continue;
    const kept: EffectPreset[] = [];
    for (const r of list) {
      if (!r || typeof r !== "object") continue;
      const v = r as Record<string, unknown>;
      if (typeof v.name !== "string" || !v.name.trim() || !v.params || typeof v.params !== "object") continue;
      const params: Record<string, number> = {};
      for (const [k, n] of Object.entries(v.params as Record<string, unknown>)) if (typeof n === "number" && Number.isFinite(n)) params[k] = n;
      const preset: EffectPreset = { name: v.name.trim().slice(0, 60), params };
      if (typeof v.data === "string" && v.data.length <= MAX_PRESET_DATA) preset.data = v.data;
      if (!kept.some((p) => p.name.toLowerCase() === preset.name.toLowerCase())) kept.push(preset);
    }
    if (kept.length) out[effect] = kept.sort(byName).slice(0, MAX_PRESETS_PER_EFFECT);
  }
  return out;
}

/**
 * Presets that ship with an effect, listed apart from the user's own and never edited or
 * deleted. Named for the job, not for any other product's presets.
 */
/** A compressor preset: threshold and ratio carry the idea, attack and release follow speech-friendly defaults. */
const comp = (name: string, threshold: number, ratio: number, makeup = 0, knee = 6, attack = 5, release = 150): EffectPreset => ({
  name,
  params: { threshold, ratio, attack, release, knee, makeup },
});

/** A limiter preset. Input boost tops out at 24 dB here, so the extreme ones sit at the top of the range. */
const lim = (name: string, ceiling: number, input_boost: number, lookahead: number, release: number): EffectPreset => ({
  name,
  params: { ceiling, input_boost, lookahead, release, linked: 1 },
});

/** A gate preset (Breath Gate): threshold, attack, hold and release; the closed level keeps its value. */
const gate = (name: string, threshold: number, attack: number, hold: number, release: number): EffectPreset => ({
  name,
  params: { threshold, attack, hold, release },
});

/** A Speech Leveler preset: the five settings that matter, the rest keep their values. */
const lev = (name: string, target: number, amount: number, range: number, comp: number | null, gate: number | null): EffectPreset => ({
  name,
  params: {
    target,
    amount,
    range,
    boost_low: 0,
    comp_on: comp === null ? 0 : 1,
    comp_thr: comp ?? -6,
    gate_on: gate === null ? 0 : 1,
    gate_off: gate ?? 15,
  },
});

/** A Parametric EQ preset. Every setting is listed, so applying one fully replaces what was there; bands left out are flat and the filters off. */
const eq = (name: string, p: Record<string, number>): EffectPreset => ({
  name,
  params: {
    hp_on: 0, hp_freq: 80, hp_slope: 1,
    ls_freq: 120, ls_gain: 0,
    b1_freq: 250, b1_gain: 0, b1_q: 1,
    b2_freq: 1000, b2_gain: 0, b2_q: 1,
    b3_freq: 4000, b3_gain: 0, b3_q: 1,
    hs_freq: 8000, hs_gain: 0,
    lp_on: 0, lp_freq: 18000, lp_slope: 1,
    ...p,
  },
});

/** A Hum Cut preset: which mains, how many overtones, how narrow each notch is. */
const hum = (name: string, mains: number, harmonics: number, q: number): EffectPreset => ({ name, params: { mains, harmonics, q } });

/** A Notch Filter preset from up to six [frequency, depth] pairs. Notches not listed are switched off. */
const notches = (name: string, list: readonly (readonly [number, number])[], width: number): EffectPreset => {
  const params: Record<string, number> = { width };
  for (let k = 1; k <= 6; k++) {
    const n = list[k - 1];
    params[`n${k}_on`] = n ? 1 : 0;
    if (n) {
      params[`n${k}_freq`] = n[0];
      params[`n${k}_depth`] = n[1];
    }
  }
  return { name, params };
};

/** Band centres, as the core lays them out, for the 10 and 20 band Band EQs. */
const OCTAVE_BANDS = [31.5, 63, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
const HALF_OCTAVE_BANDS = Array.from({ length: 20 }, (_, k) => 31.5 * 2 ** (k / 2));
/** The 30 third-octave bands start at 25 Hz, so the ten octave centres sit on every third band from the second. */
const THIRD_OCTAVE_COUNT = 30;
const THIRD_OCTAVE_OF_OCTAVE = (i: number) => 1 + i * 3;

/**
 * A Band EQ preset from gains (dB) at the octave centres. On the 20 band EQ the same gains land on the
 * matching octave bands and the half-octave bands between stay flat. On the 30 band EQ the gains are
 * joined by straight lines across the third-octave bands, because each third-octave band is narrow and a
 * lone boost every third band would leave a comb; below the first and above the last octave it holds the end gain.
 */
const bands = (name: string, bands: 10 | 20 | 30, gains: readonly number[], output = 0): EffectPreset => {
  const count = bands === 10 ? OCTAVE_BANDS.length : bands === 20 ? HALF_OCTAVE_BANDS.length : THIRD_OCTAVE_COUNT;
  const params: Record<string, number> = { output };
  const key = (slot: number) => `g${String(slot + 1).padStart(2, "0")}`;
  for (let i = 0; i < count; i++) params[key(i)] = 0;
  if (bands === 30) {
    const first = THIRD_OCTAVE_OF_OCTAVE(0);
    const last = THIRD_OCTAVE_OF_OCTAVE(gains.length - 1);
    for (let slot = 0; slot < count; slot++) {
      let g: number;
      if (slot <= first) g = gains[0]!;
      else if (slot >= last) g = gains[gains.length - 1]!;
      else {
        const i = Math.floor((slot - first) / 3);
        const t = ((slot - first) % 3) / 3;
        g = gains[i]! + (gains[i + 1]! - gains[i]!) * t;
      }
      params[key(slot)] = Math.round(g * 10) / 10;
    }
  } else {
    gains.forEach((g, i) => {
      params[key(bands === 10 ? i : i * 2)] = g;
    });
  }
  return { name, params };
};

/** A Curve EQ preset from up to eight [frequency, gain] points. Unused points sit flat at the top of the range, so they change nothing. */
const curveEq = (name: string, pts: readonly (readonly [number, number])[]): EffectPreset => {
  const params: Record<string, number> = {};
  const last = pts[pts.length - 1]!;
  for (let k = 1; k <= 8; k++) {
    const pt = pts[k - 1];
    params[`p${k}_freq`] = pt ? pt[0] : Math.min(20000, last[0] + k);
    params[`p${k}_gain`] = pt ? pt[1] : last[1];
  }
  return { name, params };
};

/** The Band EQ presets, written for the 10 octave bands (31.5 Hz to 16 kHz) and laid onto any of the three sizes. */
function bandSet(n: 10 | 20 | 30): EffectPreset[] {
  return [
    bands("Flat", n, [0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
    bands("Voice, Warm", n, [-12, -6, 2, 3, 0, 0, 0, 0, -1, -2]),
    bands("Voice, Present", n, [-12, -9, -2, -2, 0, 1, 3, 3, 1, 0]),
    bands("Cut Mud", n, [0, 0, -2, -5, -3, 0, 0, 0, 0, 0]),
    bands("Cut Rumble", n, [-15, -10, -3, 0, 0, 0, 0, 0, 0, 0]),
    bands("Smile Curve", n, [5, 4, 1, -2, -3, -2, 0, 3, 5, 5]),
    bands("Bass Lift", n, [4, 5, 4, 2, 0, 0, 0, 0, 0, 0]),
    bands("Treble Lift", n, [0, 0, 0, 0, 0, 0, 1, 3, 5, 6]),
    bands("Telephone", n, [-15, -15, -15, -6, 0, 3, 3, -8, -15, -15]),
  ];
}

const multiband = (
  name: string,
  low: [number, number, number],
  mid: [number, number, number],
  high: [number, number, number],
  split: [number, number] = [200, 3500],
  time: [number, number] = [15, 200],
): EffectPreset => ({
  name,
  params: {
    low_freq: split[0], high_freq: split[1],
    low_threshold: low[0], low_ratio: low[1], low_makeup: low[2],
    mid_threshold: mid[0], mid_ratio: mid[1], mid_makeup: mid[2],
    high_threshold: high[0], high_ratio: high[1], high_makeup: high[2],
    attack: time[0], release: time[1], output: 0,
  },
});

export const BUILTIN_EFFECT_PRESETS: Readonly<Record<string, readonly EffectPreset[]>> = {
  "altaudio.dynamics": [
    { name: "Voice, Gentle", params: { threshold: -18, ratio: 2, attack: 12, release: 180, knee: 8, makeup: 2 } },
    { name: "Voice, Firm", params: { threshold: -24, ratio: 4, attack: 8, release: 160, knee: 6, makeup: 5 } },
    { name: "Broadcast Squash", params: { threshold: -28, ratio: 6, attack: 4, release: 120, knee: 4, makeup: 8 } },
    { name: "Peak Catcher", params: { threshold: -10, ratio: 12, attack: 1, release: 80, knee: 2, makeup: 0 } },
    { name: "Music Glue", params: { threshold: -16, ratio: 2, attack: 30, release: 250, knee: 10, makeup: 1.5 } },
    { name: "Drum Punch", params: { threshold: -20, ratio: 4, attack: 25, release: 100, knee: 3, makeup: 3 } },
    comp("Sibilance, Light", -24, 1.5, 0, 6, 1, 120),
    comp("Sibilance, Medium", -30, 2, 0, 6, 1, 120),
    comp("Sibilance, Hard", -35, 4, 0, 4, 1, 120),
    comp("Vocal, Even", -20, 2),
    comp("Vocal, Driven", -24, 3.5, 2),
    comp("Vocal, Peak Guard", -8, 6, 0, 2, 1),
    comp("Narration, Even", -15, 2.5),
    comp("Ceiling, -12 dB", -12, 20, 0, 0, 0.5, 100),
    comp("Ceiling, -24 dB", -24, 20, 0, 0, 0.5, 100),
    comp("Bass, Dense", -30, 6, 12, 6, 10, 200),
    comp("Mix Bus, Gentle", -10, 2, 2, 8, 20, 250),
    comp("Leveling, Strong", -48.7, 3, 19.1, 6, 0.7, 50),
    comp("Leveling, Medium", -48.2, 2.2, 11.7, 6, 1, 50),
    comp("Leveling, Soft", -12.3, 1.9, 3.3, 6, 1, 50),
  ],
  "altaudio.dynamics_curve": DYNAMICS_CURVE_PRESETS,
  "altaudio.breath_gate": [
    gate("Gate, Quiet Room", -20, 2, 50, 200),
    gate("Gate, Spoken Word", -14, 2, 50, 200),
    gate("Gate, Room Noise Only", -23.1, 4.3, 1, 87),
    gate("Gate, Hard Close", -11.2, 1, 1, 87),
  ],
  "altaudio.expander": [
    { name: "Quiet Parts Down, Gentle", params: { threshold: -20, ratio: 2.5 } },
    { name: "Quiet Parts Down, Firm", params: { threshold: -20, ratio: 5 } },
  ],
  "altaudio.plosive": [
    { name: "Close Mic, Firm", params: { freq: 140, trigger: 4, reduction: 24, release: 120 } },
    { name: "Standard Mic", params: { freq: 120, trigger: 6, reduction: 18, release: 100 } },
    { name: "Light Touch", params: { freq: 100, trigger: 9, reduction: 10, release: 80 } },
  ],
  "altaudio.noise_reducer": [
    // Reduction follows the strengths in the readouts (20, 40 and 80 percent) at 0.3 dB per percent. Check by ear.
    { name: "Noise, Light", params: { reduction: 6 } },
    { name: "Noise, Medium", params: { reduction: 12 } },
    { name: "Noise, Heavy", params: { reduction: 24 } },
  ],
  "altaudio.precision_filter": [
    // design 0 is Butterworth; mode 0 low-pass, 1 high-pass, 2 band-pass, 3 band-stop; order 0 to 3 is 12 to 48 dB per octave.
    { name: "Notch Out 60 Hz Hum", params: { design: 0, mode: 3, order: 1, freq: 58, freq2: 62 } },
    { name: "Low Cut, 100 Hz Steep", params: { design: 0, mode: 1, order: 3, freq: 100 } },
    { name: "Low Cut, 250 Hz", params: { design: 0, mode: 1, order: 1, freq: 250 } },
    { name: "Low Cut, Subsonic", params: { design: 0, mode: 1, order: 1, freq: 25 } },
    // Measured on two real plosive files: the plop band fell 20 dB with the voice bands within 0.1 dB. It thins deep male voices, whose body sits at 90 to 150 Hz, so use Low Cut, 100 Hz Steep for those.
    { name: "Plop Cut, 130 Hz Steep", params: { design: 0, mode: 1, order: 3, freq: 130 } },
    { name: "High Cut, 10 kHz", params: { design: 0, mode: 0, order: 1, freq: 10000 } },
    { name: "Bass Only, 10 to 400 Hz", params: { design: 0, mode: 2, order: 1, freq: 10, freq2: 400 } },
    { name: "Narrow Band, Around 1 kHz", params: { design: 0, mode: 2, order: 1, freq: 900, freq2: 1100 } },
  ],
  "altaudio.click_repair": [
    // Smallest click: -40 dB is the long-standing floor; the Vinyl Crackle strengths reach lower so faint pops count.
    // Estimated from another editor's three strengths, so check them by ear.
    { name: "Clicks, Light", params: { sensitivity: 25, width: 0.6, crackle: 0, floor: -40 } },
    { name: "Clicks, Medium", params: { sensitivity: 50, width: 1.2, crackle: 0, floor: -40 } },
    { name: "Clicks, Heavy", params: { sensitivity: 85, width: 2.5, crackle: 0, floor: -40 } },
    { name: "Vinyl Crackle, Light", params: { sensitivity: 50, width: 0.8, crackle: 40, floor: -43 } },
    { name: "Vinyl Crackle, Medium", params: { sensitivity: 60, width: 1, crackle: 70, floor: -47 } },
    { name: "Vinyl Crackle, Heavy", params: { sensitivity: 75, width: 1.5, crackle: 100, floor: -54 } },
  ],
  "altaudio.limiter": [
    lim("Stop at -0.1 dB", -0.1, 0, 7, 100),
    lim("Lift, Stop at -0.1 dB", -0.1, 6, 7, 100),
    lim("Lift, Stop at -3 dB", -3, 6, 7, 100),
    lim("Lift, Stop at -6 dB", -6, 3, 7, 100),
    lim("Squeeze, Light", -3, 3, 7, 100),
    lim("Squeeze, Medium", -2, 6, 7, 100),
    lim("Squeeze, Heavy", -1, 15, 7, 100),
    lim("Squeeze, Crushed", -1, 24, 5, 40),
    lim("Wall of Loud", -1, 24, 10, 40),
    lim("Streaming Ceiling, -1 dB", -1, 0, 12, 200),
    lim("Limit, Soft Touch", -11.6, 0, 5, 74),
    lim("Limit, Tight Ceiling", -24, 0, 5, 173),
  ],
  "altaudio.speech_leveler": [
    lev("Even Out, Full", -12, 100, 45, null, null),
    lev("Even Out, Light Touch", -18, 50, 60, -1, null),
    lev("Even Out, Balanced", -18, 80, 45, -3, 15),
    lev("Even Out, Soft", -18, 50, 45, -1, 15),
    lev("Even Out, Tight", -18, 100, 45, -9, 15),
  ],
  "altaudio.parametric_eq": [
    eq("Flat", {}),
    eq("Voice, Clean and Present", { hp_on: 1, hp_freq: 80, ls_freq: 110, ls_gain: 3, b1_freq: 290, b1_gain: -3, b1_q: 1.5, b2_freq: 3200, b2_gain: 2, b2_q: 2, hs_freq: 12000, hs_gain: 3 }),
    eq("Voice, Forward", { hp_on: 1, hp_freq: 80, ls_freq: 110, ls_gain: 4, b1_freq: 290, b1_gain: -3, b1_q: 1.5, b2_freq: 1440, b2_gain: 5, b2_q: 2, hs_freq: 12000, hs_gain: 4 }),
    eq("Voice, Mud Cut", { hp_on: 1, hp_freq: 70, hp_slope: 0, b1_freq: 280, b1_gain: -4, b1_q: 1.2 }),
    eq("Cut Rumble", { hp_on: 1, hp_freq: 80, hp_slope: 1 }),
    eq("Cut Hiss", { lp_on: 1, lp_freq: 9000, lp_slope: 1 }),
    eq("Telephone Band", { hp_on: 1, hp_freq: 300, lp_on: 1, lp_freq: 3400 }),
    eq("Vintage Broadcast", { hp_on: 1, hp_freq: 300, hp_slope: 2, b1_freq: 700, b1_gain: 9, b1_q: 2, b2_freq: 2000, b2_gain: -8, b2_q: 2, lp_on: 1, lp_freq: 4000 }),
    eq("Loudness Lift", { ls_freq: 120, ls_gain: 3, hs_freq: 6000, hs_gain: 6 }),
    eq("Acoustic Guitar, Open", { ls_freq: 60, ls_gain: -6, b1_freq: 200, b1_gain: -3, b2_freq: 2000, b2_gain: -2, b3_freq: 5000, b3_gain: 2, hs_freq: 15000, hs_gain: 2 }),
    eq("Guitar, Tight and Heavy", { ls_freq: 40, ls_gain: -12, b1_freq: 120, b1_gain: -3, b2_freq: 450, b2_gain: 4, b2_q: 4, b3_freq: 2900, b3_gain: -3, hs_freq: 18000, hs_gain: -12 }),
    eq("Kick, Thump and Click", { b1_freq: 80, b1_gain: 3, b1_q: 2, b2_freq: 300, b2_gain: -3, b2_q: 3, b3_freq: 2500, b3_gain: 4, b3_q: 2, hs_freq: 18000, hs_gain: -12 }),
    eq("Snare, Fat Body", { ls_freq: 30, ls_gain: -12, b2_freq: 270, b2_gain: 6, b2_q: 3, b3_freq: 5700, b3_gain: -6, hs_freq: 16000, hs_gain: -6 }),
  ],
  "altaudio.deesser": [
    { name: "Male Voice, Light", params: { freq: 5500, threshold: -28, reduction: 6 } },
    { name: "Female Voice, Light", params: { freq: 7000, threshold: -28, reduction: 6 } },
    { name: "Male Voice, Firm", params: { freq: 5500, threshold: -34, reduction: 12 } },
    { name: "Female Voice, Firm", params: { freq: 7500, threshold: -34, reduction: 12 } },
    { name: "Harsh Mic, Strong", params: { freq: 6500, threshold: -40, reduction: 18 } },
  ],
  "altaudio.hiss_reducer": [
    { name: "Light Hiss", params: { reduction: 6, strength: 1.4, freq: 4000 } },
    { name: "Medium Hiss", params: { reduction: 12, strength: 1.8, freq: 3000 } },
    { name: "Heavy Hiss", params: { reduction: 20, strength: 2.4, freq: 2500 } },
    { name: "Tape Hiss", params: { reduction: 16, strength: 2, freq: 5000, learn: 4 } },
  ],
  "altaudio.room_reducer": [
    { name: "Light Room", params: { amount: 30, decay: 0.4, reduction: 8 } },
    { name: "Medium Room", params: { amount: 50, decay: 0.6, reduction: 12 } },
    { name: "Large Room", params: { amount: 70, decay: 1.2, reduction: 18 } },
    { name: "Hard Walls, Strong", params: { amount: 85, decay: 0.9, reduction: 24 } },
  ],
  "altaudio.sound_eraser": [
    { name: "Gentle", params: { reduction: 10, strength: 1, smoothing: 60 } },
    { name: "Medium", params: { reduction: 18, strength: 1.5, smoothing: 50 } },
    { name: "Strong", params: { reduction: 28, strength: 2.5, smoothing: 40 } },
    { name: "Maximum", params: { reduction: 40, strength: 4, smoothing: 30 } },
  ],
  "altaudio.hum_cut": [
    hum("60 Hz, Light", 0, 2, 25),
    hum("60 Hz, Full", 0, 6, 25),
    hum("60 Hz, Narrow", 0, 4, 50),
    hum("50 Hz, Light", 1, 2, 25),
    hum("50 Hz, Full", 1, 6, 25),
    hum("50 Hz, Narrow", 1, 4, 50),
  ],
  "altaudio.notch": [
    notches("60 Hz Hum and Two Overtones", [[60, -30], [120, -30], [180, -30]], 25),
    notches("50 Hz Hum and Two Overtones", [[50, -30], [100, -30], [150, -30]], 25),
    notches("Feedback Ring, 1 kHz", [[1000, -40]], 40),
    notches("Feedback Ring, 3 kHz", [[3000, -40]], 40),
    notches("Old Screen Whine, 15.7 kHz", [[15734, -30]], 40),
    notches("Mains Buzz, Wide", [[60, -24], [120, -24], [180, -24], [240, -24], [300, -24], [360, -24]], 8),
  ],
  "altaudio.band_eq_10": bandSet(10),
  "altaudio.band_eq_20": bandSet(20),
  "altaudio.band_eq_30": bandSet(30),
  "altaudio.curve_eq": [
    curveEq("Voice, Low Cut and Air", [[40, -30], [100, -8], [250, -1], [600, 0], [1500, 0], [3500, 2], [8000, 1], [16000, 3]]),
    curveEq("Voice, Mud Cut", [[40, -30], [100, -6], [200, -2], [320, -5], [600, 0], [1500, 0], [3500, 1], [8000, 0]]),
    curveEq("Telephone Band", [[200, -40], [300, 0], [1000, 0], [3000, 0], [3400, -3], [4000, -40]]),
    curveEq("Steep Low Cut, 80 Hz", [[30, -40], [70, -30], [80, -6], [100, 0], [250, 0], [1500, 0], [8000, 0], [16000, 0]]),
    curveEq("Steep High Cut, 12 kHz", [[40, 0], [250, 0], [1500, 0], [6000, 0], [11000, 0], [12000, -6], [14000, -30], [18000, -40]]),
    curveEq("Warm and Smooth", [[40, 0], [100, 2], [250, 1], [600, 0], [1500, 0], [3500, -1], [8000, -3], [16000, -5]]),
  ],
  "altaudio.gain": [
    { name: "Down 6 dB", params: { gain: -6 } },
    { name: "Down 3 dB", params: { gain: -3 } },
    { name: "Up 3 dB", params: { gain: 3 } },
    { name: "Up 6 dB", params: { gain: 6 } },
    { name: "Up 12 dB", params: { gain: 12 } },
  ],
  "altaudio.pitch_shift": [
    { name: "Up a Semitone", params: { semitones: 1 } },
    { name: "Down a Semitone", params: { semitones: -1 } },
    { name: "Up a Fifth", params: { semitones: 7 } },
    { name: "Down an Octave", params: { semitones: -12 } },
    { name: "Up an Octave", params: { semitones: 12 } },
  ],
  "altaudio.echo": [
    { name: "Slapback", params: { time: 90, feedback: 12, tone: 5000, wet: 25, pingpong: 0 } },
    { name: "Small Room Echo", params: { time: 180, feedback: 25, tone: 4500, wet: 18, pingpong: 0 } },
    { name: "Ping-Pong", params: { time: 320, feedback: 40, tone: 6000, wet: 30, pingpong: 1 } },
    { name: "Long Dark Echo", params: { time: 650, feedback: 50, tone: 3000, wet: 28, pingpong: 0 } },
    { name: "Hint of Space", params: { time: 120, feedback: 8, tone: 6500, wet: 10, pingpong: 0 } },
  ],
  "altaudio.chorus": [
    { name: "Light Thickening", params: { voices: 2, delay: 18, depth: 25, rate: 0.5, spread: 50, mix: 30 } },
    { name: "Vocal Doubler", params: { voices: 2, delay: 30, depth: 20, rate: 0.3, spread: 70, mix: 35 } },
    { name: "Wide Ensemble", params: { voices: 4, delay: 25, depth: 50, rate: 0.6, spread: 90, mix: 45 } },
    { name: "Lush Choir", params: { voices: 6, delay: 28, depth: 60, rate: 0.4, spread: 100, mix: 55 } },
  ],
  "altaudio.flanger": [
    { name: "Gentle Sweep", params: { delay: 1.5, depth: 40, rate: 0.2, feedback: 30, phase: 90, mix: 40 } },
    { name: "Jet Plane", params: { delay: 2, depth: 80, rate: 0.15, feedback: 70, phase: 120, mix: 50 } },
    { name: "Slow Swoosh", params: { delay: 3, depth: 60, rate: 0.1, feedback: 50, phase: 90, mix: 50 } },
    { name: "Metallic Ring", params: { delay: 0.8, depth: 50, rate: 0.5, feedback: -60, phase: 60, mix: 50 } },
  ],
  "altaudio.phaser": [
    { name: "Gentle Swirl", params: { stages: 4, center: 800, depth: 50, rate: 0.3, feedback: 20, phase: 90, mix: 40 } },
    { name: "Classic", params: { stages: 6, center: 800, depth: 70, rate: 0.4, feedback: 40, phase: 90, mix: 50 } },
    { name: "Deep Swirl", params: { stages: 10, center: 500, depth: 90, rate: 0.2, feedback: 70, phase: 120, mix: 60 } },
    { name: "Fast Wobble", params: { stages: 4, center: 1200, depth: 80, rate: 2, feedback: 30, phase: 60, mix: 50 } },
  ],
  "altaudio.distortion": [
    { name: "Warm Soft Clip", params: { shape: 0, drive: 8, tone: 9000, output: -4, mix: 60 } },
    { name: "Tube Warmth", params: { shape: 2, drive: 10, tone: 10000, output: -5, mix: 70 } },
    { name: "Gritty Hard Clip", params: { shape: 1, drive: 18, tone: 8000, output: -8, mix: 50 } },
    { name: "Radio Crunch", params: { shape: 1, drive: 22, tone: 3500, output: -9, mix: 100 } },
    { name: "Wild Fold", params: { shape: 3, drive: 24, tone: 6000, output: -10, mix: 40 } },
  ],
  "altaudio.multiband": [
    multiband("Voice Smoothing", [-24, 2, 0], [-22, 2.5, 0], [-26, 2, 0]),
    multiband("Tame Boom", [-30, 3.5, 0], [-22, 1.5, 0], [-26, 1.5, 0], [180, 3500]),
    multiband("De-Harsh", [-24, 1.5, 0], [-22, 2, 0], [-32, 3.5, 0], [200, 4500], [8, 120]),
    multiband("Gentle Glue", [-26, 1.8, 0], [-26, 1.8, 0], [-26, 1.8, 0], [200, 3500], [20, 250]),
    multiband("Broadcast Punch", [-26, 3, 1], [-24, 3, 1], [-28, 2.5, 1.5], [150, 3000], [10, 150]),
  ],
};

export const builtinPresets = (effect: string): readonly EffectPreset[] => BUILTIN_EFFECT_PRESETS[effect] ?? [];
