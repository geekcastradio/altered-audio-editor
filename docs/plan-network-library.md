# Plan: the network library

Written 2026-12-15 after the project lead's answer: the shared library is a folder that works like a cloud library. It can sit on an external drive, a NAS, or a folder kept in step by OneDrive, Dropbox or Google Drive, so every machine, on the network or away from it, sees the same items.

Status: step 1 started (the folder reader, `src-tauri/src/library/network.rs`). The panel, Settings row and commands are next. The data model already has `scope: Show | Network` on `Library`, and nothing else uses it.

## What it is

A shared set of bumpers, promos, legal reads and beds that every show can use. One place to keep them, one place to fix them.

The app never touches the network. It reads and writes a folder. If that folder is synced by another program, that program does the syncing. This keeps the privacy rule (no network, no account) exactly as it is.

## Layout on disk

```
<chosen folder>/
  network-library.json          small: name, schema version, library id
  items/
    <item id>/
      item.json                 name, tags, notes, kind, version number, content hash
      v1.wav                    the audio, one file per version
      v2.wav
  collections/
    <collection id>.json        name and the item ids in it
```

Why one small file per item and not one big `library.json`: cloud sync tools make a "conflicted copy" when two machines change one file at once. With one file per item and versions that are never overwritten, two machines can add things at the same time and nothing collides. The index the Libraries panel shows is rebuilt by scanning the folders and kept as a local cache, never shared.

## How a machine connects

Edit > Settings > Libraries gets a Network library row: Connect to a folder, Create a new one here, Disconnect. The path is saved on that machine only, because the same drive has a different path on each computer. The Libraries panel shows the network library as its own section above the show libraries.

## Using an item

Pros and cons of the two ways, because this is the real decision.

**Linked: the session points at the item and loads it from the shared folder each time.**
- Pro: fix a bumper once and every episode that links it gets the fix.
- Con: a published episode can change by itself. An old session cannot open if the drive is away. A cloud folder may hold only a placeholder until the file is fetched.

**Copied in: the audio is copied into the session's own media folder, as libraries already do by default.**
- Pro: the session is complete and opens anywhere. A finished episode never changes under you.
- Con: a fixed bumper does not reach old sessions.

Recommendation: copy in by default, and remember where it came from. Each clip made from a network item carries the library id, the item id, the version and the hash. Multitrack > Update from Network Library checks those, lists clips whose item has a newer version, and replaces the ones you pick in one undoable step. You get the fix when you ask for it, and nothing changes in an old episode unless you choose. A "keep linked" option can come later if it is wanted.

This differs from the older note in CLAUDE.md that says linked items propagate updates. If the project lead wants automatic propagation, it is the second step, not the first, and it should still ask before changing a session that was already exported.

## Cloud folder catches

- OneDrive Files On-Demand, Dropbox Smart Sync and Google Drive streaming can show a file that is not on the disk yet. The app checks for the placeholder (size on disk, or the offline attribute on Windows) and says "this file has not been downloaded yet" instead of failing or reading silence. A Download now button asks the OS to fetch it where that is possible.
- A drive that is not there: the section shows "Not connected" with the saved path. Sessions still open because items were copied in.
- Read-only folder (a shared drive the machine cannot write to): the library opens read-only and Add to Network Library says why it is off.
- Writes go to a temporary name and are renamed when done, so a sync tool never uploads half a file. The app already does this for exports.
- Case: Linux paths are case sensitive. Item folders use ids, not names, so this cannot bite.

## Build order, each a small PR with tests

1. Connect, create and read. A Rust module that opens the folder, scans items and collections, reports problems, and keeps the cache. Libraries panel section, Settings row. Drag to a track copies in. Tests use temporary folders, including a conflicted-copy file and a half-written item.
2. Add to Network Library from a clip or a file: creates the item folder and `v1`, with tags and notes. Undo does not apply (it is outside the session); a confirmation says so.
3. Origin tags on clips, saved in the session. Update from Network Library, as one undoable step.
4. Placeholder and offline handling, read-only handling, Download now.
5. Show libraries can pull items from the network library by collection (a show's standard bumpers).

## Decisions (2026-12-15)

- Who writes: the team can. There is no lock. Every add creates a new item folder or a new version file, and nothing is overwritten, so two machines adding at once cannot collide. Deleting is the weak point: a folder cannot stop one person removing an item, only the folder's own permissions can. A read-only connection is supported for machines that should not write.
- Old versions are kept. They make Update safe and reversible. A cleanup command to remove old versions can come later.
- The name in the UI is Network Library. It matches the data model and the docs.

## What would change this plan

A shared folder cannot tell two people apart or stop one from deleting an item. If that matters, a server is needed, and that is after 1.0 and outside the privacy rule.
