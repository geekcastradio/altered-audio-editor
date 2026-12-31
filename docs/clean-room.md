# Clean-room policy

Altered Audio Editor is built for podcasters and voiceover artists. Anyone who has edited audio before should find their way around it, because it follows practices that audio editors have in common. It is written without using the code, assets or text of any other commercial editor. This page says how the project keeps that line.

## The rules

1. **Behavior, not code.** Features are written from how an editor behaves when you use it, from public documentation, and from open standards and published research. No source code, decompiled code or leaked material of a commercial editor is used or looked at. The open-source projects we may study are listed with their licenses in `CLAUDE.md`, and what came from one is credited in `ATTRIBUTION.md`.
2. **No copied assets.** Icons, artwork, sounds, fonts, screenshots, sample files and wording in the program and in the User Guide are our own, or are under a license recorded in `THIRD-PARTY` files. Nothing is taken from another product.
3. **Our own words.** Menu names, command names and shortcuts follow common editing vocabulary and the shortcuts people already know, because names and key chords are facts about how to use a tool. Help text, error messages and the guide are written for this program.
4. **Files a person already has.** The shortcut import reads a shortcut file that a person exports from their own copy of another program. Session and project import (`.sesx`, `.ses`, `.ptx`, `.rpp`, `.aup3`, `.aup4`, `.dawproject`, `.aaf`, `.otio` and timelines) reads files that a person already has. Neither includes or ships a file of another product, and neither needs another program to run.
5. **Nothing proprietary in the repository.** Installers, program files, plug-ins, presets, screenshots and documentation of commercial products are not added to the repository, issues or pull requests. If a bug report needs a file, the reporter's own recording or session is fine.
6. **Third-party code stays labeled.** Every library we ship has its license recorded and checked before it is added, and the privacy gate keeps network libraries out.

## For contributors

- Describe what the program should do and how it should behave. Do not paste code, text or screenshots from another product.
- If you have seen another program's source code for a feature, tell a maintainer before working on that feature, so we can decide who should write it.
- Report anything in the repository that looks copied. We will check it and remove it if it is.

## Trademarks

The names of other products belong to their owners. Where the project uses one, it is only to say what a file or a feature is compatible with. This project is not made by, endorsed by or connected to any of those owners.

## Questions

Open an issue or write to the maintainers at The GCRN.
