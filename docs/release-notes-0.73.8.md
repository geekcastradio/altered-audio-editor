# Altered Audio Editor 0.73.8

Follow Smooth at a deep zoom. No new keyboard shortcuts.

## Fixed

- **Stop-and-go playhead and flicker when zoomed in (#426).** The more you zoomed in during playback, the worse it got, because the waveform is drawn from the file's exact samples there, and two things happened many times a second. The samples were read again every half view of scrolling, and every read made the whole waveform picture draw again. Now the samples are read in a much wider stretch, mostly ahead of the playhead, and a read that lands does not redraw anything unless the picture was waiting for it.
- **Fewer redraws of the waveform picture.** The picture the view slides over is now three views wide (it was two) and is placed mostly ahead of the way the view is moving, so it is drawn again about four times less often while following.
- **Cheaper drawing of exact samples.** The line through the samples is drawn without building a pair of numbers for every sample, and a piece with no volume envelope or fades uses one fixed level.

- **Insert several files the way you choose (#434).** In the Files panel, right-click > Insert into Multitrack now has three plain choices: One After Another on the Selected Track, Each on Its Own Track From the Playhead, and As New Tracks. The first two no longer depend on the dropped-files setting in Settings > General, which still decides what a drag and drop does.
- **Stopping a recording no longer freezes the window.** Stop used to run on the window's own thread while the take's files were finished, so a long take froze everything until it was done. It now runs off that thread.

## Known limitations

- Built without a way to look at it on a real screen, as 0.73.7 was. Please say whether the flicker and the stop-and-go are better at a deep zoom, and how long the file is.
- A redraw still happens, and takes a moment, when the view leaves the picture. It is now rarer and does not coincide with a read.
- The Spectrum strip is still fetched in steps as the view moves. If the playhead still stalls with the Spectrum shown but not with it hidden, that is the next place to look.
- The Stop change was built without a microphone. Please record a few minutes, press Stop, and say whether the window stays alive (the meters and menus still respond) while it finishes.
