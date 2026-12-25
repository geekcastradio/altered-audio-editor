# ptx-format 0.7.0, reading half

Upstream: https://github.com/knobmob/ptx-session-kit, commit 294c59a (MIT, Copyright (c) 2026
John Forward (jbl>>FF) / knobmob prod.). `LICENSE` is the upstream text.

A clean-room reader of `.ptx` session files, written from the files' own layout. Only the reading
half is here. The writer (`encode`), the converter for another program and the command line tools
were left out, and so were the tests that need the writer.

`fixtures` holds two sessions the upstream project made from scratch, under the same licence. Their
audio files are not here.

The code is as upstream apart from `cargo fmt`.
