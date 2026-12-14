# Hand test: per-chapter picture

1. Add a chapter marker. In the Markers panel, a second box under the link says "Picture web address".
2. Type `https://example.com/a.jpg` and press Enter. Undo removes it, redo puts it back. Typing `a.jpg` shows a message and keeps the old value.
3. Export chapters as Podcasting 2.0 JSON. The chapter has `"img"`. A chapter without a picture has none.
4. Publish Package: `chapters.json` and each chapter in `episode.json` carry `img` only where set.
