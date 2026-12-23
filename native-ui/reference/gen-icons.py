# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (c) The GeekCast Radio Network, LLC.
# This file is part of Altered Audio Editor.
#
# Copies the 16 x 16 icon markup out of the web interface's Svelte files into
# `src/icon_data.rs`, so the native interface draws the same shapes. Run from the repo root:
#   python3 native-ui/reference/gen-icons.py
import re

SOURCES = [
    ("tool", "src/app/ToolStrip.svelte"),
    ("tp", "src/panels/editor/TransportBar.svelte"),
    ("ep", "src/panels/editor/EditorPanel.svelte"),
    ("files", "src/panels/files/FilesPanel.svelte"),
    ("vc", "src/panels/voice-chain/VoiceChainPanel.svelte"),
]
out = [
    "// SPDX-License-Identifier: GPL-3.0-or-later",
    "// Copyright (c) The GeekCast Radio Network, LLC.",
    "// This file is part of Altered Audio Editor.",
    "",
    "//! Icon markup copied from the web interface by `reference/gen-icons.py`. Do not edit by hand.",
    "",
    "pub const ICONS: &[(&str, f32, &str)] = &[",
]
for prefix, path in SOURCES:
    s = open(path, encoding="utf-8").read()
    n = 0
    for m in re.finditer(r'<svg[^>]*viewBox="0 0 (16|10) \1"[^>]*>(.*?)</svg>', s, re.S):
        if "{" in m.group(2):
            n += 1
            continue
        inner = m.group(2).strip().replace("\\", "\\\\").replace('"', '\\"').replace("\n", " ")
        out.append(f'    ("{prefix}{n}", {m.group(1)}.0, "{inner}"),')
        n += 1
out.append("];")
open("native-ui/src/icon_data.rs", "w", encoding="utf-8").write("\n".join(out) + "\n")
