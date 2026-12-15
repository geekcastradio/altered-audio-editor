# Hand test: 0.75.7

Check once, in this order:
1. Settings > Network Library. Create a new library in an empty folder. The page shows its name and 0 items.
2. In a show library, right-click an item: Add to Network Library is greyed out and says to turn off read only. Turn read only off in Settings, then add it. The notice says it was added.
3. Add the same item again. It is skipped and named.
4. Libraries panel list: Open Network Library. The item shows. Right-click it: Copy to your show library. The copy appears in your library. Remove the copy. The shared folder still has the item.
5. Add a new version: in the shared folder, nothing to do by hand yet. Skip.
6. Libraries panel list: Export Network Library. Pick a folder. A `.aaelib` file appears and the percent shows while it writes. Rename a copy to .zip and open it: the items, `item.json` files and `export-manifest.json` are inside.
7. Settings > Network Library: Restore from an export. Pick the file and an empty folder. The folder connects and the item is there.
8. Show Network Library Folder opens the shared folder in Explorer.
9. If you can, put the shared folder in Drive, Dropbox or OneDrive on two computers and add an item on each. Both items show after sync, with no "conflicted copy" notice.
10. Settings > MCP and Tools: the page shows the companion path and setup lines. Optional: turn on Let an assistant read this session, add the line for Claude Desktop, and ask it for the tracks.
11. Video panel: the picture is the same size with the system player and with the frame decoder.
12. Edit > Settings lists the pages. There is no Settings menu next to Help.
