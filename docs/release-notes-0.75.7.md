# Altered Audio Editor 0.75.7

## New

- Network Library. A shared folder of bumpers, promos, legal reads and beds that every show can use. It is plain files, so it works on an SSD, an external drive, a network drive, or a folder that Google Drive, Dropbox or OneDrive carries. The editor never signs in or uses the network itself.
  - Settings > Network Library connects a folder, creates a new one, restores one from an export, and holds the read only and update notice switches. Read only is on by default.
  - Libraries panel list: Open Network Library, Export Network Library, Show Network Library Folder.
  - Right-click items in a show library: Add to Network Library. Items are copied in as new items and nothing in the folder is overwritten. The same audio is not added twice. This step cannot be undone, since it only adds.
  - Right-click items in the Network Library: Copy to a show library. Removing your copy never touches the shared folder.
  - Right-click in a show library: Update from Network Library. It lists copies that have a newer version, and replaces only the ones you tick. One Undo puts them back.
  - Export Network Library writes every version of every item to one `.aaelib` file with a checked manifest. Restore from it in Settings.
- Assistant connection (MCP), beta. A small companion program, `altered-audio-mcp`, lets an assistant such as Claude, Gemini or a local model read the open session over a pipe on this computer. Nine read tools: status, session, tracks, clips, markers, selection and playhead, loudness, history and the list of actions. Settings > MCP and Tools has the two off-by-default switches and paste-in setup lines for Claude Desktop, Claude Code, Gemini CLI and LM Studio. Assistants cannot change anything yet.
- Settings has a Loudness Check page entry for the quick scan before export.
- The built-in video decoder says why it cannot play 4:4:4 or 10-bit H.264, instead of showing a blank picture.

## Changed

- Settings is only under Edit again. The separate Settings menu next to Help is gone.
- The Video panel keeps the same picture size for the system player and the frame decoder.

## Notes

- The Network Library has not been tried on a real shared or synced folder yet.
- The assistant companion has not been tried with a real assistant yet. Only the Windows build includes it.

## Known

- The picture can still fall behind with the frame decoder on some files. Reports with the Video panel details line help.
- Old Cool Edit sessions (.ses) open with tracks and clips only. Volume, pan, effects and envelopes are not read.
