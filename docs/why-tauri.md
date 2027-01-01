# Why the interface is Rust too

The first versions used Tauri 2: a Rust core with a web page (Svelte and TypeScript) for the interface. This page used to say why, and what would make us change our mind. Those things happened, so the interface was rewritten in Rust with egui, drawn on the graphics card.

- **Video and dense waveforms.** Pictures and peaks had to cross a bridge into the web page. Drawn by the program itself, they do not.
- **The web part differs by computer.** Each system brings its own, with its own faults (issue 493 is one). Now the same code draws everywhere.
- **One language.** The rules of the editor were written twice, once on each side of the bridge, and kept equal by tests. Now there is one copy.

What it cost: text input, screen reader support, menus and docking had to be built. They were, before the web page went.

What is left of Tauri is its packager (`npx tauri bundle`), a tool that makes the installers from the finished program. It is not part of the program. The updater is our own (`src-tauri/updater`).
