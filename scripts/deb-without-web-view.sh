#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (c) The GeekCast Radio Network, LLC.
# This file is part of Altered Audio Editor.
#
# The packager writes the web view into the needs of every .deb it makes. The program in `app/` has
# none, so this puts in what that program really needs. Usage: deb-without-web-view.sh file.deb
set -euo pipefail
deb="$1"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
dpkg-deb -R "$deb" "$work/pkg"
sed -i 's/^Depends:.*/Depends: libgtk-3-0 | libgtk-3-0t64, libasound2 | libasound2t64, libxkbcommon-x11-0/' "$work/pkg/DEBIAN/control"
dpkg-deb --root-owner-group -b "$work/pkg" "$work/new.deb" >/dev/null
mv "$work/new.deb" "$deb"
dpkg-deb -f "$deb" Package Version Depends
