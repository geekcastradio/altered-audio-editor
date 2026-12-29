#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (c) The GeekCast Radio Network, LLC.
# This file is part of Altered Audio Editor.
#
# Checks a packaged Mac app: the plug-in host is in it and may load code by other makers, and the
# editor itself may not.
#
# Usage: scripts/check-mac-plugin-host.sh "path/to/Altered Audio Editor.app"
set -euo pipefail
app="$1"
key="com.apple.security.cs.disable-library-validation"
main="$app/Contents/MacOS/$(plutil -extract CFBundleExecutable raw "$app/Contents/Info.plist")"
host="$app/Contents/MacOS/altered-plughost"
test -x "$host"
codesign --verify --verbose=2 "$host"
codesign --verify --verbose=2 "$app"
codesign -d --entitlements - "$host" 2>/dev/null | grep -q "$key" || { echo "::error::The plug-in host is not allowed to load plug-ins."; exit 1; }
if codesign -d --entitlements - "$main" 2>/dev/null | grep -q "$key"; then
  echo "::error::The editor itself was given the plug-in host's permission."
  exit 1
fi
echo "The plug-in host has its own permission, and the editor does not have it."
