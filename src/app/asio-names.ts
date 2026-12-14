// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Real input channel names read from an ASIO driver (Settings > Audio Devices > Read Driver
// Details), kept for this run so pickers can show "Mic 1" in place of "Channel 1".

const names = new Map<string, string[]>();

/** Remembers a driver's input channel names. */
export function rememberAsioInputs(driver: string, inputs: readonly string[]): void {
  names.set(driver, [...inputs]);
}

/** The driver's own name for input channel `c` (counted from 1), or "" when unknown. */
export function asioInputName(driver: string, c: number): string {
  return names.get(driver)?.[c - 1] ?? "";
}

/** A picker label: the driver's name for the channel, else `Channel 3`. */
export function inputChannelLabel(driver: string, c: number): string {
  const n = asioInputName(driver, c);
  return n ? `${n} (${c})` : `Channel ${c}`;
}
