# Privacy

Altered Audio Editor has no accounts, no sign-in, no telemetry, no analytics, no tracking and no ads. It works fully offline, and nobody has to do anything for you to use every feature.

## What the app does not do

- It never contacts the internet on its own. There is no crash reporter, usage counter or license check. The only exception is the update check below, which you start yourself or turn on yourself.
- It does not collect, send or sell anything about you, your computer, your audio or how you use the app.
- It needs no account and never asks you to sign in.
- It never uses your audio, sessions or settings to train AI, and sends them to nobody who could. The speech models that come with it only run; they do not learn from you.

## What stays on your computer

Everything the app saves stays in folders on your own computer:

- Sessions (`.altaudio`) and libraries wherever you save them.
- Settings, keyboard shortcuts, workspaces, autosaves and the waveform cache in the app's own config, data and cache folders.

## Your microphone

An input is open only while a track that uses it is armed or shows its level, or while you record. Nothing is saved unless you record. If you turn on "Keep the last ... seconds from before Record" (off by default, 30 seconds at most), the app holds that much of an armed track's input in memory and puts it at the front of the take when you press Record. Disarming the track or closing the app clears it.

## The only time the app touches the web

The Help menu has links (The GCRN website, the book, the project's Discord invite and GitHub page, and an optional PayPal page to support the project). They open in your own web browser only when you pick them. The app itself only opens https links on a short allow list, kept in `src-tauri/src/commands/links.rs`.

## Update checks

Help > Check for Updates reads one small file (`latest.json`) from this project's GitHub releases and nothing else. The optional update notice does the same, at every start or at most once a week as you choose, and is off unless you turn it on in Edit > Settings > Privacy. Neither sends anything about you or your audio. GitHub sees a normal web request from your internet address, as with any download. A newer version is only installed when you click Install and Restart, unless you also tick "Install it for me when the program starts" in the same place (off by default), and the installer is checked against the project's signing key first. The portable zip never updates itself, and neither does a copy from the Microsoft Store, which the Store updates.

## Speech models, video and bug reports

The speech models behind the noise and speech tools are built into the app. Nothing is downloaded, and your audio is never sent anywhere to be processed. Clip > Remove Music also runs on your own computer, with a model that is built in. If you want its second model, you download that file yourself from a page the app opens in your browser (only when you click) and pick it. The app makes no network request for it. Video pictures are decoded by your operating system's own decoders, through the web view's video player or the app's frame decoder, and the files you open are only read from disk. The player is allowed to read only the video you picked, through a local address (`asset.localhost`) that never leaves your computer.

Help > Report a Problem opens a new GitHub issue in your web browser with details about the app and your system filled in. Help > Copy Bug Report Details puts a short text on your clipboard instead: the app version, your system, the audio driver and output device, which plug-ins are in use, and the last few errors, with your user name left out of any file paths. You can read and change all of it before you paste it into a report, and nothing is sent unless you submit it on GitHub.

## Plug-ins

VST3 and CLAP plug-ins you load are made by other companies and may behave differently. Check their own policies if that matters to you.

## For contributors

Changes that add network access, telemetry, accounts or tracking of any kind will not be accepted. If a future feature truly needs the network (for example, an optional sync with a podcast host you choose), it must be off by default, clearly labeled, and never required to use the app.

## Assistant bridge (off by default)

Settings > MCP and Tools has two switches, both off. When one is on, the editor opens a pipe on this computer (a named pipe on Windows, a Unix socket in the settings folder on Linux and macOS, readable only by you). It is not a network port, and the editor makes no network request for it. A small companion program, started by an assistant such as Claude, Gemini or a local model app, talks to that pipe with a token that is new each time the pipe opens. What an assistant reads from the session may be sent by that assistant to its own service. That is the assistant's own behavior, and this program cannot stop it, so the switches stay off until you turn them on.
