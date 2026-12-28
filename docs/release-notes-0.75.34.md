# Altered Audio Editor 0.75.34

In both interfaces.

**New**

- **Ogg Vorbis and Opus export**, in Session Mixdown, Batch Convert and Save Audio As. Chapters, tags and cover art go in too. Most podcast hosts still want MP3.
- **AAF and DAWproject export**, in File > Export > Edit Lists. AAF is for film and television editors and mixing programs. DAWproject is one file with the audio inside, for other music and audio programs. These are new and have not been tried in every program, so open one in yours before you count on it.
- **Remove Music** is in a clip's right-click menu.
- **Download Network Library Files**, in the menu of the Libraries list, fetches shared audio your sync program has listed but not brought to this computer yet.

**Fixed**

- **Reversed clips in the Rust interface** played and exported forwards, from the wrong place. The normal view was right. If you exported something with a reversed clip from the Rust interface, export it again.
- **The Rust interface** backs up your settings at launch, as the normal view does, and clears half-written exports left by a crash.
- **Opus files** start exactly with their sound. They played 6.5 thousandths of a second late, with a little silence at the end. The new decoder also gets some quiet passages right that came out slightly wrong. In an older session, clips from Opus files sound that much earlier than they did.
