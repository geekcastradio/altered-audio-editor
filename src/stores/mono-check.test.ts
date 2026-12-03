// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { soloSide } from "./mono-check";

describe("soloSide", () => {
  it("is null while both sides are heard", () => {
    expect(soloSide({ left: false, right: false })).toBeNull();
    expect(soloSide({ left: true, right: true })).toBeNull();
  });
  it("names the side that is the only one heard", () => {
    expect(soloSide({ left: false, right: true })).toBe("left");
    expect(soloSide({ left: true, right: false })).toBe("right");
  });
});
