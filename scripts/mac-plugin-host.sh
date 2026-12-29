#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (c) The GeekCast Radio Network, LLC.
# This file is part of Altered Audio Editor.
#
# Builds the small program that runs VST3 and CLAP plug-ins on a Mac, signs it so that it may load
# code by other makers, and adds it to the app (Contents/MacOS/altered-plughost). The editor itself
# is not given that permission: it uses the microphone, so it keeps the system's check on what is
# loaded into it. Run it before the app is packaged.
#
# Usage: scripts/mac-plugin-host.sh [target]
set -euo pipefail
cd "$(dirname "$0")/.."

target="${1:-}"
args=(build --release --manifest-path src-tauri/plughost/Cargo.toml --bin altered-plughost --target-dir src-tauri/target/plugin-host)
[ -n "$target" ] && args+=(--target "$target")
cargo "${args[@]}"

mkdir -p src-tauri/binaries
cp "src-tauri/target/plugin-host/${target:+$target/}release/altered-plughost" src-tauri/binaries/altered-plughost
codesign --force --options runtime --sign "${APPLE_SIGNING_IDENTITY:--}" \
  --entitlements src-tauri/PluginHost.entitlements src-tauri/binaries/altered-plughost

node -e '
const fs = require("fs");
const p = "src-tauri/tauri.conf.json";
const c = JSON.parse(fs.readFileSync(p, "utf8"));
c.bundle.macOS.files = { ...c.bundle.macOS.files, "MacOS/altered-plughost": "binaries/altered-plughost" };
fs.writeFileSync(p, `${JSON.stringify(c, null, 2)}\n`);
'
echo "The plug-in host goes into the app."
