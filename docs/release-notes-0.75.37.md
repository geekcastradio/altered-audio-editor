# Altered Audio Editor 0.75.37

One fix for the Rust interface, worth having before you record in it.

- **Recordings in a new session** went to the system's temporary folder once the session was saved, and Windows empties that folder now and then. They now go to a Recordings folder beside the session, as in the normal view. Files that Reduce Mic Bleed makes go beside the session too.
- **Sessions already saved that way:** open the session in the Rust interface, change something and save. Audio that is still in the temporary folder is copied into a folder beside the session, and the saved session uses that copy. Do this soon, before the folder is emptied.
- Export and Publish Package offer the session's own folder for a session that was new.

Sessions made or recorded in the normal view were never affected.
