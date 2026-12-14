// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { asioInputName, inputChannelLabel, rememberAsioInputs } from "./asio-names";

describe("ASIO input names", () => {
  it("shows the driver's name with the number, and falls back to the number", () => {
    rememberAsioInputs("Test Driver", ["Host Mic", "Guest Mic"]);
    expect(asioInputName("Test Driver", 2)).toBe("Guest Mic");
    expect(inputChannelLabel("Test Driver", 1)).toBe("Host Mic (1)");
    expect(inputChannelLabel("Test Driver", 3)).toBe("Channel 3");
    expect(inputChannelLabel("Other", 1)).toBe("Channel 1");
  });
});
