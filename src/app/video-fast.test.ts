// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({
  convertFileSrc: (path: string, protocol: string) => `${protocol}://localhost/${path}`,
}));

import { frameUrl } from "./video-fast";

describe("frameUrl", () => {
  it("carries the id, the time and the width", () => {
    expect(frameUrl(3, 12.5, 640)).toBe("altvideo://localhost/frame?id=3&t=12.5&w=640");
  });
  it("keeps whole numbers whole", () => {
    expect(frameUrl(1.9, 0, 320.7)).toBe("altvideo://localhost/frame?id=1&t=0&w=320");
  });
});
