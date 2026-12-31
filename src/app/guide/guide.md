## Start here

Altered Audio Editor is a free, open-source multitrack audio editor for podcasters and voiceover. It works like other professional audio editors, with extras made for spoken word.

![The Multitrack Editor: 1 the ruler, 2 a track header, 3 a clip and 4 the playhead](editor-overview)

There are two editors.

- The **Multitrack Editor** is where you build an episode: tracks, clips, effects, mixing and export.
- The **Waveform Editor** edits one audio file at a time, down to the sample. Switch with View > Switch Between Editors, or pick one from the View menu.

Your first episode in five steps:

1. Choose File > New Session, pick a name and a sample rate (48000 Hz is a good default), and press OK.
2. Bring in audio with File > Import Files, or drag files from your file manager into the window. Use Multitrack > Insert Files as Tracks to put each file on its own track.
3. Press the space bar to play and stop. Click in the ruler to move the playhead.
4. Fix what you hear: split clips at the playhead (Clip > Split at Playhead), trim edges, and add effects in the Voice Chain.
5. When it sounds right, choose File > Export > Session Mixdown.

Save often with File > Save. While there are unsaved changes the program also keeps a recovery copy, and offers to recover it if it did not close normally.

Opening files: one audio file opens in the Waveform Editor as itself, and two or more build a Multitrack session.

- A video file opens as a picture to cut against (see Video). With more than one session open, click one in the Files panel to switch to it. Settings > Multitrack can also show a tab for each along the top of the Multitrack.
- File > Open Recent keeps sessions and audio files, with a line between the two. Find Recent File at the top searches the whole list (type several words, in any order), Clear Recent Files empties it after asking, and a right-click on an entry offers Remove from Recent Files. Opening an audio file shows it in the Waveform editor. Help > Show Log lists how long each drawing and slow moment took, which helps when reporting stutter. The Discord button by the Workspace switch (and Help > Altered Audio Editor Discord) opens the community chat.
- File > Import > Session (also reachable from File > Open) opens sessions saved by other editors: pick the file type in the dialog (`.sesx`, `.ptx`, `.rpp`, `.aup3`, `.aup4`, `.dawproject`, `.aaf`, `.otio`, `.fcpxml` from Final Cut Pro, `.xml` from Premiere Pro, Resolve or Final Cut Pro 7, or an older `.ses`). Tracks, clips, fades, markers and regions come across; plug-ins, sends and automation are left out, and the notice says what was left behind. A `.ptx` session also keeps its buses, sends, clip gain, and volume and pan automation; its audio is looked for in the Audio Files folder beside it.
- Favorites: right-click any menu item and choose Add to Favorites. Pinned commands show in the Favorites menu, and in a bar in the tool strip when View > Quick Actions Bar is on. The bar is off by default and not drawn at all when off. Commands that only work in the Waveform or Multitrack editor grey out in the other one.
- Save Audio As in the Waveform editor asks for the format, bit depth or bitrate before saving. Edit > Settings > Autosave has an option to ask before Save writes over the original file.

New sessions can start from a template. File > New Session offers Two-Host Show, Solo Voiceover and Audiobook, and File > Save as Session Template makes your own. Templates are ordinary: rename, change or delete them.

If you open a session made by an older version, nothing changes until you save.

- Saving upgrades it and keeps the original in the Backups folder, named with the old version, and a notice says so.
- Older versions of Altered Audio cannot open a session once it is upgraded. If the backup cannot be made, the save is stopped and your file is left as it was.

## Privacy

There is no account, no sign-in, no tracking and no telemetry.

- Your audio and sessions stay on your computer. The program goes online only when you choose Help > Check for Updates or open a link from the Help menu.
- There is also an update notice that is off until you turn it on in Settings > Privacy. Pick every start or once a week. When a newer version exists, a small notice appears in the middle of the window with a button to see what is new. The update window lists each change on the left and shows a picture and the full line for the one you pick on the right. You can also tick "Install it for me when the program starts": the update is then checked against the project's signing key and installed at start-up (installed copies only), after asking about any unsaved work. Otherwise nothing installs until you click Install and Restart, and with the notice off the program never goes online by itself.

## Recording

Add a track with Multitrack > Tracks > Add Track > Mono Track (or Stereo Track), then arm it with the **R** button in its header.

- Pick the input in the track header. Press Record (Multitrack > Playback and Recording > Record) and press Stop when you are done.
- The take lands on the armed track as a new clip at the playhead.

Recording Options (Multitrack > Playback and Recording > Recording Options) holds pre-roll, punch-in and the recording offset.

- With Monitor Input on, you hear yourself through the track's Voice Chain, plug-ins included, and a control you move is heard at once. A plug-in that adds more than 12 ms of delay is left out of what you hear, and a note says so. The recording and the mix are not affected.
- To record a MIDI keyboard, turn on View > Music Mode, add a MIDI track, choose its instrument and press its R button. You hear what you play, and Record keeps the notes. The track's right-click menu has MIDI Input, to pick one keyboard.
- With a time selection, Record starts a pre-roll before it, stops by itself at the end and replaces what was there on the recorded tracks (punch-in).
![Sound from before Record sits hidden behind the left edge of the take](before-record)

- **If the disk fills up during a take**, recording stops and a message says so. Press Stop: what was recorded until then is kept. If the program or the computer goes down, the take's file in the Recordings folder beside the session still opens.
- **Keep what was said before Record.** Settings > Playback and Recording has "Keep the last ... seconds from before Record", from 0 (off, as it starts) to 30. While a track is armed in the Multitrack, that much of its input stays in memory, and a line under its R button fills as it does. When you press Record it is saved at the front of the take, and the clip still starts where you pressed Record. Drag the clip's left edge out to hear it. If the clip is at the very start of the session, move it to the right first. Nothing is saved unless you record, and disarming the track clears it.
- The offset trims a few milliseconds from the start of each take so takes line up with what they were played against.

To record a call, each output device is also offered as an input named "System audio" followed by the device. It records what the computer plays, while microphones record on their own tracks.

**Marking while you record.** Three quick marks drop a numbered marker at the playhead: Add Retake Marker (F6), Add Cut This Marker (Shift+F6) and Add Great Bit Marker (Ctrl+F6). They work in the Multitrack and in the Waveform Editor, and every key can be changed in Keyboard Shortcuts. Window > Review lists your Cut this, Retake and Great bit marks in time order, with Previous and Next to step through them and a filter to show one kind.

**Convert Sample Type.** File > Convert Sample Type (Shift+T) writes a converted copy of the open audio file next to it, named with "(converted)", and opens that copy in the Waveform editor. The original file is never changed, and it stays open in the background with any edits you had. The copy is made from the file on disk, so save first if you want unsaved edits included.

**Themes and colors.** Dark is the default and Light is the bright-room version. Both are on the icons at the right of the tool strip and in View > Theme. Settings > Appearance also has Sync with System and Classic, a darker look from earlier versions that is chosen in Settings only. Under the theme list you can pick your own colors for the waveform, playhead, accent, selected lane, spectrogram and Phase Wheel. Export Theme saves them to a small `.altheme` file you can share, and Import Theme loads one.

**Interface size.** Settings > Appearance has Interface size, from 90% to 200%. It makes all text, numbers and controls larger or smaller together, so Time Info grows with the rest. 100% is the standard size.

**Moving along the timeline.** When you are zoomed in, drag the top few pixels of the ruler (the pointer turns into a hand), or drag with the middle mouse button on the ruler or the waveform, to slide the view. The overview strip above the ruler scrolls when you drag its window. In the Waveform editor the bar under the waveform scrolls too, and a click beside its thumb jumps there.

**Scrubbing.** Settings > Playback and Recording has Play audio while scrubbing. With it on, dragging the playhead along the ruler plays what is under it. It is approximate: playback restarts at the pointer every moment. It is off by default.

**Playback speed.** Settings > Playback and Recording has Playback speed (experimental). With it on, Multitrack > Playback and Recording > Playback Speed plays the mix from 0.5x to 2x with the pitch kept, which is handy for reviewing speech. It is for listening only: recording, exports and saved files are not affected. At 0.5x and 2x the sound is smeared, the metronome is silent whenever the speed is not Normal, and it does not apply to 3D Space sessions heard on speakers. Recording puts it back to Normal, and so does starting the program again.

## Tracks, clips and editing

A **track** holds clips. A **clip** is a piece of an audio file placed on the timeline. Cutting a clip never changes the file on disk.

- Split at the playhead with Clip > Split at Playhead, or all clips at once with Split All Clips at Playhead.
- Drag a clip to move it. Lock Position keeps a clip where it is.
- Drag the small square handles in a clip's title bar to set its fade in and fade out. New fades start as an S curve, which sounds smooth on speech.
- Ripple editing (Edit > Ripple Delete) closes the gap when you delete, so the rest of the episode slides left.
- Snapping (Edit > Snapping) pulls edges to clips, the playhead, markers or ruler ticks.
- Undo and Redo cover every edit. A fader drag or a recorded automation take is one step.

**Closing gaps.** Double-click the empty space between two clips and it lights up. (One click only picks the track.) Press Delete (or use Edit > Ripple Delete > Gap Between Clips) and the clips after it slide left to close it. Undo puts everything back.

![Double-click the gap between clips and press Delete: everything after it slides left](ripple-gap)

**Ripple Delete a time selection.** Drag across a stretch of time, then choose one of the Ripple Delete commands. Time Selection in Selected Clips (Alt+Backspace) cuts that stretch out of only the clips you selected and slides the later clips on their tracks left. Time Selection in Selected Track and in All Tracks cut whole tracks.

**Sync Lock** keeps tracks in step. The chain-link button in a track's header turns it on or off. When you ripple on a track with Sync Lock on, every other track with Sync Lock on closes the same stretch, so music and voices do not drift apart. A track with it off is left alone. New sessions start with Sync Lock on for the first tracks; tracks you add later start with it off.

![With Sync Lock on, a ripple delete on Voice closes the same time on Music; with it off, Music is left behind](sync-lock)

If a Sync Lock track has audio in the space you are closing, the program stops and says so, because closing it would cut or misalign that track. Turn Sync Lock off for that track to close the gap on one track only.

Press **I** to set the start of the time selection at the playhead and **O** to set the end. Shift+I and Shift+O clear them. With no end set the selection runs to the end of the content. They work in both editors.

Markers (Edit > Markers) can mark cues, chapters, ad slots and social clips. Chapters and ad slots can be exported from File > Export > Markers and Chapters.

In the Markers panel, click a marker to pick it and jump to it.

- Right-click a marker flag on the ruler, or a row in the panel, for Go to Marker, Rename, Convert to Range or Point, Change Marker Type and Delete.
- The panel has End and Description columns, a search box and resizable columns. Ctrl+click adds or removes one, and Shift+click picks a run.
- Edit > Markers > Rename Selected Marker, Delete Selected Markers and Delete All Markers work on the pick, and Undo brings them back.

**Track Visibility.** Multitrack > Tracks > Track Visibility hides tracks from the Editor and Mixer lists without stopping them from playing. Save Visibility Preset remembers which tracks are hidden under a name, and Load Visibility Preset brings it back. Presets match tracks by name, so a preset made for one episode works in the next one. The newest eight are kept.

**Groups.** Group Clips (Clip > Group) ties clips together so clicking one picks them all and they move as one. Suspend Groups (Ctrl+Shift+G) turns that off for a while so you can pick a single clip without breaking the group. Remove Focus Clip from Group takes just the clip you clicked last out of its group, and Ungroup Selected Clips takes out every clip you have picked.

**Meter Input Signal** (Multitrack > Playback and Recording > Meter Input Signal, Alt+I) shows the input level on every track, not only the armed ones, so you can check a mic before you arm it.

**Host profiles and Guest Track.** Multitrack > Host Profile gives a voice track a starting Voice Chain set for how that person sounds: Close Mic, Standard Mic or Remote Guest.

- It replaces the track's chain in one undo step, and Clear Profile takes it away. Remote Guest uses stronger noise and room cleanup, a gentler gate and a low-pass that keeps call fizz out above 7 kHz, and marks the track as a guest track.
- Multitrack > Tracks > Add Track > Guest Track adds a mono track named Guest with that profile already on, ready for a guest's recording.

**Overlapping clips.** Clips on one track can lie on top of each other. The one later in the stack covers the ones below it and is the one you hear and click; Clip > Bring Clip to Front and Send Clip to Back change the order. A thin line along the lane marks where clips overlap. An overlap that both clips fade through is a crossfade, made on purpose, and is not marked.

**Mask a clip to a frequency range.** A clip's Voice Chain can act on part of the sound only. Select one clip, put an effect in its Voice Chain, then choose Clip > Mask to Frequency Range. Type where the box starts and ends in seconds from the clip's start, and its low and high edge in Hz. For example, a Parametric EQ cut with a box from 0 to 180 Hz over one stretch removes a hum there and leaves the rest of the clip alone.

- The clip plays from a copy kept in the cache folder, so playback costs nothing extra. Changing the box or the chain makes a new copy, which can take a moment on a long clip. Your original file is never changed.
- It works on mono and stereo files. A reversed, looped or stretched clip cannot take a mask, and the menu item says why.
- Clip > Remove Mask puts the clip back to running its chain over the whole clip. Both are one undo step.

**The position clock.** Click the time at the left of the transport bar, type a time and press Enter to move the playhead there. Escape cancels. It accepts plain seconds (`90`), minutes and seconds (`1:30`), hours (`1:02:03.5`) and, in timecode, frames (`0:01:30:15`). A mistyped time, such as `1:75`, is refused and the field turns red. Right-click the clock to choose how time is shown.

**L, R and M.** The three keys by the speaker icon only change what you hear. L plays the left side only and R plays the right side only, on both speakers (click the lit one again to hear both), and M folds the sound to mono. The file and anything you export are never changed. They grey out when there is nothing to play, and for a one-channel file. The group is outlined while any of them is on, so you do not forget one.

## Takes and comping

![Three takes of one line, then a time selection comped from Take 2](takes-comping)

When you record a line more than once, put the takes on one track over the same stretch, select those clips and choose Clip > Make Takes from Selected Clips. They become a set of takes: only one plays, and the others stay on the track, drawn dim. The **Takes** panel (Window > Takes) lists each set.

To comp, make a time selection over the part you like and press **Use over selection** beside that take.

- The editor cuts the takes at the edges of the selection and switches which one plays, as one undo step.
- With no selection, **Use** plays that take over the whole stretch. A take is cut back to the audio it actually has, so nothing goes silent by accident.
- Each piece is an ordinary clip, so you can still move, trim, fade or split it.

**Flatten** removes the takes that are not playing and turns the rest into ordinary clips.

- **Delete** removes one take. Settings > Multitrack turns the take commands off if you never use them; sessions that already have takes still play the chosen ones.
- Mixdowns and .sesx exports leave out takes that are not playing. A session that has takes plays every take at once in older versions of the program.

## Multi-mic shows

![Two mics hear both people; Reduce Bleed and Auto Mic Mix tidy it up](multi-mic)

These tools are for a conversation recorded with one mic per person, or a call recorded twice (a double-ender). Each works on the whole session and is one undo step.

- **Reduce Bleed** (Multitrack > Reduce Bleed) cleans one mic's track against another's, taking out the other voice that leaked in while keeping the voice on this mic, even when both talk at once. Each clip is cleaned into a copy in a Bleed Reduced folder beside your session. Your originals are not changed. Run it before Auto Mic Mix, and use Sync Tracks first if the tracks are not in step.
- **Auto Mic Mix and Talk Time** (Multitrack > Auto Mic Mix and Talk Time) finds who is talking and writes a volume lane on each mic that turns it down while someone else speaks. When nobody talks every mic stays open, so the room sound stays even. The same measurement reports how long each voice spoke. The lanes are ordinary automation you can edit.
- **Sync Tracks** (Multitrack > Sync Tracks) lines up two recordings of the same conversation, such as a call recording against a local mic. It reports how far the second track trails the first and how fast their clocks drift apart, then moves the second track into line. It needs at least two minutes of shared audio. It measures drift but does not correct it yet.
- **Close Dead Space** (Multitrack > Close Dead Space) shortens every stretch where no track has audio to a pause you pick. Everything after moves left together, so tracks stay in step.
- **Find Music** (Multitrack > Find Music, in the Rust interface) lists where your tracks have music, also behind talk. Play each stretch, then mark it, mute it, or send it to Remove Music. It can be wrong both ways, so listen before you use it.
- **Find Isolated Short Clips** (Multitrack > Find Isolated Short Clips) lists stray bumps, coughs and breaths left behind as tiny clips. You tick the ones to remove.

![Find Music lists the stretches it found, to play, mark, mute or send to Remove Music](find-music)

## Recording a remote guest

![A double-ender: each person records locally, then the files are synced and cleaned](remote-guest)

There is no built-in call feature, and nothing in the program sends audio over the network. For a remote guest the most reliable method is a double-ender: you and your guest talk over any call tool you like, and each of you also records your own microphone locally.

1. Each person records their own voice on their own computer, at the same sample rate, ideally as WAV. Record in this program or any recorder you trust.
2. Start both recordings before the call begins, and clap once at the start so the two files share an obvious sound.
3. After the call your guest sends you their file. Import it on a second track under your own.
4. Run Multitrack > Sync Tracks to line the guest up with your track. It needs at least two minutes of shared audio. Check the reported drift: if the two computers' clocks disagree, a long episode can slip by a few milliseconds, which Sync Tracks reports but does not correct yet.
5. If the call recording or a room mic picked up the other voice, run Reduce Bleed, then Auto Mic Mix and Talk Time. Close Dead Space tidies the pauses.

Your guest's local file is clean, so it sounds better than the call itself.

- Keep the call recording as a backup, and as the guide track if the guest forgets to record.
- To capture the call on your side, use the "System audio" input described under Recording.


## Process chains

![A process chain lists steps that run in order on the session as one undo step](process-chain)

A process chain is a small text file that lists steps to run on a session in order.

- Multitrack > Run Process Chain runs one as a single undo step. A chain is checked before anything changes: a step that is unknown, out of range or names a preset or track that does not exist stops it with a message saying which.
- A step that fails takes back what already ran, unless the chain marks it to be skipped.

The steps are Auto Mic Mix, Close Dead Space, Loudness Target (sets the Master so the mix reaches a target, and stops short rather than push peaks past its limit), Voice Chain Preset (gives a track or every track a preset by name) and QuickPass (runs a preset that removes or turns down what it finds). Example chains are in the docs/chains folder that comes with the program.

## Music, stretching and fitting

Select a clip and open the **Properties** panel.

- Stretch changes a clip's speed and pitch, with a mode of Off, Real-time or Rendered (HQ), and can fit a clip to the time selection.
- Remix is for music: set a target length and it finds up to three ways to cut or repeat the music where it lines up, shows the length you would get, and puts the one you pick on the track with short crossfades as one undo.
- Source Channels sets how much of each channel of the file goes left and right. Clip > Stretch > Time Stretch and Clip > Stretch > Fit Music to Length open these sections.
- Remix applies once: change the length later and you find joins again.

## Removing music

Clip > Remove Music splits recordings into the voice and the music, and keeps the part you pick. Use it to take music from under speech in an old episode. It runs on your computer's graphics card and nothing is sent anywhere.

1. Open Clip > Remove Music. The MDX-Net model is built in, so there is nothing to download.
2. At the top, choose what to split: the clips you have selected in the open session, or recordings from disk. Choose to keep the voice or the music, then click Remove Music.
3. The progress card shows how far it is. The first run is slower while the graphics card prepares. Cancel stops it and changes nothing.
4. For clips, each one plays a new copy, kept in a Music Removed folder beside your session. Your original files are not changed, and one undo puts every clip back.

**A second model.** Edit > Settings > Music Remover also takes a model from Meta's Demucs project. It is about 84 MB and not included: click Open Download Page, save `htdemucs.safetensors`, then click Choose Model File. The editor keeps a copy, so you do this once. The licence of that trained model is not clear: its author says it is provided for scientific purposes and is not covered by the MIT licence its code has, so check that your use of it is allowed before you rely on it.

Tips: try a 30 to 60 second clip first. Listen all the way through, since some voice can end up in the music part or the other way round, and singing counts as voice. Locked, looped and stretched clips are left alone. A very long clip uses a lot of memory.

To clean a pile of old episodes without opening a session, pick Recordings from disk in the same window. Click Choose Recordings, pick as many audio files as you like, choose the file type, click Remove Music and pick a folder. The files are split one after another, and each result is a new file named after the original with "Voice Only" or "Music Only" added. Your originals are not changed. A file that cannot be read is listed with the reason and the rest carry on. Cancel on the progress card stops the whole list.

## If the picture flickers or glitches on Linux

The Linux build draws its window with your system's WebKitGTK, so drawing glitches (a flicker while the waveform scrolls, a blank window, stripes) usually depend on the graphics driver and the desktop session, not the editor. If you see one, try these from a terminal, one at a time, and tell us which helps:

- `WEBKIT_DISABLE_DMABUF_RENDERER=1 altered-audio-editor` (an AppImage: put the same words before the file name).
- `WEBKIT_DISABLE_COMPOSITING_MODE=1 altered-audio-editor`.
- Log in to an X11 session instead of Wayland, or the other way round, from the login screen's session menu.

When you report it, give your distribution and version, X11 or Wayland, the WebKitGTK version and your graphics card. The Report a Problem form has a place for each.

## Soundboard

The Soundboard panel (Window > Soundboard) has nine pads, each holding one sound such as a jingle, a stinger or an ad read. Press an empty pad to choose a file for it. Press a pad that has a sound and it goes on the session at the playhead, on the selected track (or the first track), as one undo step. Change and Clear sit under each pad.

While the session plays or records, a pad plays live.

- You hear it at once, over everything else. After you stop, the sounds you played are on a Soundboard track where you played them, as one undo step. Sounds that overlap get another Soundboard track. A pad pressed again while it sounds starts over.
- To play the pads from a pad controller or keyboard, open Edit > Controllers and give a button the action Soundboard Pad 1 to 9.
- Each pad is also an action under Multitrack > Soundboard, so you can give it a key in Edit > Keyboard Shortcuts.
- The pads are saved with the program, not with a session. If a pad's file has moved, pressing it says the file could not be read.

## Voice Chain and effects

The **Voice Chain** panel (Window > Voice Chain) is a row of effects that every track, bus and the master can have.

- Add effects from the Effects menu. Reorder effects by dragging, and switch one off to compare.
- The chain also has input gain, output gain and a Mix control.

Presets are in the Voice Chain's Presets menu. Presets you save appear under Yours.

The built-in effects cover the usual spoken-word jobs: noise reduction and noise print, de-essing, hum cut, compression, limiting, EQ, click and clip repair, and speech leveling.

The **Speech Denoiser** (under Restoration) takes steady background noise out of a voice, such as fans, hiss and air conditioning.

- It has one control, Amount, from 0 to 100 percent, starting at 80. Use it on speech only: on music it thins the sound.
- **Speech Denoiser (High Quality)** is a larger network for harder noise, such as keyboards, traffic and a faraway second voice. It uses more of the processor and adds about 40 ms of delay, which the session makes up for, and its Amount starts at 100.
- The **Limiter** has a True peak switch that holds the peaks between samples under the ceiling, which matters for MP3 and AAC encoders and phone speakers.
- **Match EQ** can match another track or a neutral voice target, which builds a gentle EQ that moves no band more than 6 dB. For more, plug-ins are described below.

**QuickPass** (Effects > QuickPass) scans your clips for silences, short noises such as coughs and bumps, clicks and clipping, and lists what it found before changing anything.

- Its Remove Silence scan is the quick way to tighten an episode: pick a preset, set how quiet is silent and how long it must last, and choose what to do with each one.
- Remove cuts it out and can close the gap on that track or on every track, Split cuts the clip in two at each end, Turn Down only lowers it, and Mark adds a range marker.
- Remove keeps a short pad at each end so words do not run together, and Undo puts everything back in one step.

A plain effect only changes what you hear in the session. To make an effect permanent on part of a file, open the file in the Waveform Editor and use Apply to Selection or Apply to Whole File.

## The Mixer, buses and routing

Open the Mixer from the Window menu if it is not showing. Every track and bus has a fader, a pan control, Mute, Solo and a level meter. The master strip is on the right.

![Host and Guest feed a Voices bus, a send adds a shared reverb bus, and everything reaches the master](bus-routing)

A **bus** is a track that other tracks feed. Add one with Multitrack > Tracks > Add Track > Bus Track. A typical use is a Voices bus: send all voice tracks to it and put the compressor and limiter on the bus once.

In a track's header (taller headers show more) you can choose where its sound goes after its fader:

- **Master**: the normal mix.
- **A bus**: the track joins that bus.
- **None**: the track plays to nothing. It still shows its meter and its sends still work, but it is left out of the mix and out of exports. Use it for a track that only feeds a bus through a send.

**Sends** copy a little of a track to a bus at their own level, for example to a shared reverb. A send can be before or after the fader.

**Mix Role** is a label on a track: right-click a track header and choose Mix Role.

- Foreground is for voices, Ducked is for music that should drop while a Foreground track talks, and Background is a label for sound that sits low under everything (nothing reads it yet).
- Multitrack > Duck Music Under Voice uses the labels: with nothing selected, or a Ducked track selected, it ducks every Ducked track under the Foreground tracks.
- If a track that is not marked Ducked is selected, it ducks just that one. With no roles set it works on the selected track and listens to the voice tracks, as before.

When tracks go through buses or the master has effects, the program mixes a short moment ahead. A fader move can then take about half a second to be heard. In a session with no routing, faders act at once.

## Automation

![Moving a control while playing records automation you can edit](automation)

Automation moves a setting over time with points on a lane under the track. Show the lanes with the track's lanes button. A lane can move Volume, Pan, or any control of a built-in effect on that track or bus.

The mode box in the track header decides what happens:

- **Off** plays no lanes. Everything holds still.
- **Read** plays the lanes.
- **Write** records your moves from the moment you press Play to the moment you stop.
- **Latch** starts recording at your first touch of a control and keeps going until you stop.
- **Touch** records only while you hold a control. When you let go, the lane takes over again.

To record, set the mode, press Play, and move a fader, a pan control, or a slider in the Voice Chain. When you stop, the moves become points on the lane, and the controls go back to where they were. The whole take is one undo step named Record Automation.

Recorded moves are thinned so lanes are not flooded with points. Settings > Playback and Recording has a slider for how much. Zero keeps every point.

Buses have the same mode box. Plug-in controls and the master strip cannot be recorded yet.

## Hardware controllers

![A MIDI control surface runs faders, mute, solo and transport](controllers)

A MIDI fader box or control surface can run the faders, pans, mute, solo, arm and transport. Connect it, then open Edit > Controllers.

1. Tick your device in the list. Press Refresh if it is not there. The line "Last message" shows what the program hears, so you can check the device is working.
2. For a Behringer BCF2000 or any Mackie Control, set the device to its Mackie Control mode and press Use Mackie Control Layout. Eight faders run tracks 1 to 8, the ninth runs the master, the knobs set pan, and the buttons arm, solo and mute. The bank buttons move to the next eight tracks, and the transport buttons play, stop and record.
3. For anything else, pick what you want to run (for example Track 3 Volume), press Learn and move the control. Check Endless knob for a knob that sends how far it turned.

Faders recorded in Write, Latch or Touch mode work with a real fader. A Mackie fader with a touch sensor grabs the moment you touch it. Other faders count as let go a moment after they stop moving.

Motorized faders can follow the screen.

- Tick **Send feedback to the devices** for a control surface in its Mackie layout and the faders move when you move one with the mouse, undo, or change banks.
- Mute, solo and arm lights follow the tracks and the pan rings show each pan. A fader you are touching is left alone.
- This is experimental: it was built from the Mackie Control message layout and has not been tried on every surface, so reports are welcome.
- Nothing is sent to a device unless the option is on and the device is ticked. Faders do not follow automation while a session plays.

## Plug-ins

The program loads VST3 and CLAP plug-ins on Windows, Linux and macOS (Linux and macOS are new and little tried). Settings > Effects > Use VST3 and CLAP plug-ins switches them all off. Open Effects > Plug-in Manager to see what was found and to add folders to scan. Plug-ins appear in the effect menus next to the built-in ones.

A plug-in's own window opens from its slot in the Voice Chain. What you change there is saved with the session. Heavy plug-ins can be slow to start. If one stops responding, the program switches it off and tells you instead of freezing the sound.

## Waveform Editor

![Fill Single Click before and after: the click is rebuilt from the sound on both sides](fill-click)

Open a file with File > Open, or send a clip over with Clip > Open in Waveform Editor.

- Select a stretch of audio and use the Effects menu to Amplify, Normalize, Fade In, Fade Out, Invert, Reverse or Silence it.
- Playing a selection stops at its end when playback starts inside it. Edit > Settings > Playback and Recording > "When playback starts within a selection, stop at the end of the selection" turns that off.
- To fix a selection you made a little off, hold Shift and click to change its borders, or use Edit > Select > Adjust Selection: Move Start Left, Move Start Right, Move End Left and Move End Right. They move one pixel at the current zoom. Keys: Shift+H and Shift+J move the left side, Shift+K and Shift+L move the right side (Shift+Left and Shift+Right move the start, Ctrl+Shift+Left and Ctrl+Shift+Right move the end), and you can change them in Edit > Keyboard Shortcuts. They work in the multitrack view too. Multitrack > Playback and Recording > Stop at End of Selection (Shift+V) turns the stop-at-selection behavior on and off.
- The Spectrum view (View > Show Spectrum) shows frequency over time, with selection tools to reduce, remove or repair a marked area.
- A box you draw can be moved by dragging inside it and resized by its edges and corners. Its start, end, low and high values show above it and can be typed in. Dragging on the Hz scale beside the picture selects a frequency band across the whole file, or across the time selection if there is one. The lowest frequency a selection can reach is 30 Hz.
- The L, R and M buttons at the right end of the transport buttons play the left side only, play the right side only, or fold the mix to mono while you listen. They change only what you hear, never the file or an export. With M on and one side picked, that side plays in both ears. Files panel previews do not follow them.
- The Repair button has a strength slider beside it, from 5% to 100%. At 100% Repair fills the selection completely from the audio around it; less keeps some of the original sound. It applies to the next Repair and goes back to 100% when the program starts.
- The Spectrum view follows the L and R channel switches beside the waveform: with one channel off, the spectrum shows only the channel that is on. Remove, Repair, -12 dB, -24 dB and Play Selected Area reach only the channels that are on, so a fix in the left channel leaves the right untouched.
- For a stereo file, View > Stack Left and Right Spectrum (or right-click the spectrum) shows two views, the left channel on top and the right below, each marked L or R. A selection belongs to the view you drew it in: Remove, Repair, -12 dB, -24 dB and Play Selected Area reach only that channel, whatever the channel switches say. Drawing in the other view starts a new selection. Undo labels name the channel.
- Play Selected Area plays only the sound inside the selection, so you can hear what you are about to remove, without changing the file. Use the Play button on the bar that appears over the selection, right-click the spectrum, or choose Effects > Spectrum > Play Selected Area. A line moves over the spectrum while it plays. Space plays the selected area when the spectrum is shown and something is selected, and stops it again. The selection can be up to five minutes long.

Drag the level knob in the corner of the view to turn the selection, or the whole file, up or down.

- The waveform redraws at the new height while you drag, so you can judge the level by eye, and the change applies when you let go.
- Effects > Fill Single Click repairs one selected click, pop or burst, up to 100 ms, so two clicks close together can go in one selection.
- It listens to the sound on each side, builds the missing stretch from it and adds a little noise at the level of the room so the repair does not sound like a gap.
- Edit > Settings > Effects > Fill Single Click texture picks how the repair sounds. Natural (the default) adds that room noise. Smooth adds none, which suits very clean or very quiet recordings, though a longer repair can sound like a short dip.
- Select the next click and press Shift+R to repeat it, or use Ctrl+Alt+U.

Edits here change the file when you save it. Changes to a file used by a session show up in the session once saved.

New audio files you make (File > New Audio File, Paste to New File, Mix Down to New File) appear at the top of the Files panel until you save them.

## Video

File > Open takes video files (MP4, M4V, MOV, WMV, AVI, and MKV where the system can show them). MOV and M4V also open as audio sources. On Windows, AVI, WMV and ASF files open for their sound through the system decoder: the sound is copied once into the cache folder (in streams), and the picture shows when the system can play it. A file with the wrong or no extension opens when its first bytes show it is audio or video the program can read.

The video settings are on their own page, **Edit > Settings > Video**: whether to show the picture, the video player (System video player, the default, or the older Frame decoder), the picture sharpness and the built-in decoder. If a video's sound and picture drift apart after you jump the playhead during playback, try the other video player. With the Frame decoder, the details line under the file name shows how far the picture is behind the playhead while it plays. MKV files with far-apart key frames are the likeliest to drift; an MP4 copy of the same video is the usual workaround.

- The video becomes the session's reference: the **Video** panel (Window > Video) shows the picture at the playhead with a timecode, and a Video Reference bar under the ruler follows the zoom.
- Own Window, under the picture, gives a window you can size or move to another screen. Full Screen, or a double click on the picture, fills the screen. In that window Space plays and stops, F or a double click fills the screen, and Escape goes back.
- The file's name, its size and the decoder choices are under Details in the Video panel. Window > Workspace > Video Edit puts the video over the timeline.
- Click or drag on the bar to move the playhead, as on the ruler. Drag the small grip at the bar's left end to change when the picture starts, or type it in the Video panel's Starts at box. The picture is a reference to cut against, not a frame-accurate player.
- A session shows one video at a time. To see another, right-click the Video Reference bar and pick Change Video, right-click a clip and pick Show This Clip's Video, or right-click the file in the Files panel and pick Use as the Session's Video. It lines up with its own sound.
- The picture and its sound go together. Remove Video, on the bar's right-click menu or in the Video panel, takes the sound's clips out too, and deleting the last clip of the sound takes the picture out. Undo brings both back. To cut against the picture without its sound, mute the clip.
- The session remembers which video it uses and where it starts. If the video has sound, it goes on the first track with nothing on it, or on a new one, where the video starts.

![The video in a window of its own, beside the editor](video-window)

A video can hold more than one audio track, such as two languages or a game and a microphone track.

- In the Files panel, a video lists each of its audio tracks under its name. Double-click one to open that track in the Waveform editor. Its sound is copied out once, named after the track's title (or its language), and the copy is reused the next time you open the same track. The video's picture stays with it.
- A clip that uses the second track keeps using it when you edit it, make a unique copy, reverse it or mask it.
- The copies live in the cache folder, in a folder called streams. See Clearing the cache below.

**Fixing the sound of a clip from a video editor.** The editor can open a single audio file from the command line, and Save in the Waveform editor replaces the file safely (it writes a temporary file, then swaps it in). Video editors that re-read changed files, such as FilmCraft, pick the fixed sound up on their own. A way that works today:

1. In the video editor, export the clip's sound as a WAV, with a little extra at both ends.
2. Open that file here (File > Open, drag it in, or "Open with" in Explorer). It opens in the Waveform editor.
3. Fix it, for example with the Spectrum view and Remove, Repair or Spot Repair.
4. Save. The file is replaced in place. Switch back to the video editor and it shows the new sound.

This is a manual loop, not a link between the two programs. A "send this clip to my audio editor and bring it back" command would need support in the video editor too. If the video editor still shows the old sound, close and reopen it, and tell us which one and what happened. If Save says the file is in use, the video editor is holding it: close the clip there first.

On Linux the built-in decoder shows the picture, because there is no system one to ask. A video whose picture cannot be shown still opens for its sound. The video file itself is not changed or mixed in.

If the picture stutters or lags, open Details in the Video panel and look at the line under the file name. It shows the codec, the size and rate, how long each picture takes, and how many took longer than one frame. A heavy file (4K, a high bitrate, HEVC) can be more than the processor can keep up with. The checkbox **Try hardware decoding for smoother playback** asks the system to use the graphics hardware for the picture instead. If that fails, the video opens the usual way. If a picture goes wrong with it on, turn it off. When Windows has no decoder for a file's codec, the message says so and names what to install (for HEVC and AV1, the video extensions from the Microsoft Store).

**Mixdown Into Video** (File > Export > Mixdown Into Video) mixes your session from the video's first picture on and writes a copy of the video with that mix as its sound. The picture is copied without re-encoding, so it is fast and loses nothing. It works for H.264 files in MP4, M4V and MOV.

## Supported formats

**Audio you can open:** WAV (also W64, RF64, BWF), AIFF, MP3, FLAC, Ogg Vorbis, Opus, AAC and M4A (with HE-AAC version 1), CAF, and the sound of MP4, M4V, MOV, MKV, MKA and WebM files. AVI, WMV and ASF sound opens on Windows through the system decoder.

**Video you can open:** MP4, M4V, MOV, MKV, WMV, AVI and ASF.

- The **built-in decoder** (Edit > Settings > Video) reads H.264, H.265 (HEVC), VP9 and AV1 in MP4, MOV, MKV and WebM. H.264 is 8-bit 4:2:0 only. It needs nothing from the system. HDR pictures are shown for a normal screen, so their colors are a guide, not a match.
- When Windows has no decoder for a video, such as H.265 without Microsoft's extension, the built-in decoder takes over by itself.
- The **system player** shows whatever Windows can. H.265 (HEVC), VP9 and AV1 need Microsoft's codec extensions from the Microsoft Store there, and without them its picture stays blank while the sound still plays.
- A video with an unsupported picture still opens for its sound, so you can edit audio from any of them.

**Export:** WAV, FLAC, MP3, AAC, AIFF, CAF, Ogg Vorbis and Opus, with chapters in MP3, AAC, M4A, FLAC, WAV, Ogg and Opus. For other editors: EDL, OpenTimelineIO, Final Cut Pro 7 XML (Premiere Pro, Resolve), Final Cut Pro (.fcpxml), AAF and DAWproject.

**Sessions you can import:** `.sesx`, `.ptx`, `.rpp`, `.aup3`, `.aup4`, `.dawproject`, `.aaf`, `.otio`, `.xml` (Final Cut Pro 7 XML) and `.fcpxml`, and older `.ses` files as an experiment.

## Exporting

File > Export has these choices:

- **Session Mixdown** renders the whole session to one file (WAV, MP3, FLAC and more, depending on your options).
- **Time Selection** exports just the selected stretch.
- **Track Stems** writes one file per track.
- **Markers and Chapters** writes your chapters and cues.
- **Edit Lists** writes your cut for other editors: EDLs (one file per track), a marker list, an OpenTimelineIO file, Final Cut Pro (.fcpxml), or Final Cut Pro 7 XML (the file Premiere Pro and Resolve import, with stereo files on a left and a right track). **AAF** and **DAWproject** carry a whole project: AAF points at the audio files and carries clip gain, fades and markers, with stereo clips on a left and a right track; DAWproject is one file with the audio inside and also carries track levels, pan and the tempo. Clips that are stretched, reversed or looped are written to new audio files so they sound the same. Neither has been tried in every program, so open one in yours before you count on it. Clip gain and fades go along as volume; pan, effects and speed changes do not. Choose the frame rate and starting timecode. Fades, automation and effects stay behind, and the dialog lists what could not be carried. The OpenTimelineIO file opens in FilmCraft with the same tracks, clips, positions and markers (checked 2026-12-14 by reading it with FilmCraft's own importer; not yet opened in its window). Its media links point at the files on this computer, so use it on the same computer or keep the folders together.
- **Multitrack Session (.sesx)** writes a .sesx session file, a format some other editors read. Routing and some effects may be left out, and the export tells you what.
- **MIDI File** writes the notes of your MIDI tracks and the session tempo as a standard `.mid` file (one track per MIDI track, one channel each). Muted clips and notes past a clip's end are left out. File > Import > MIDI File does the reverse: each track of a `.mid` file becomes a new MIDI track with one clip.

Very long recordings are fine: WAV exports and multichannel exports switch to RF64 by themselves past 4 GB, and RF64, BW64 and Wave64 files open.

Check Loudness (File > Check Loudness) measures your episode against a target.

- Loudness Match (Effects > Loudness Match, or right-click a clip and choose Loudness Match) sets clip gain so each selected clip, or each track when none are selected, reaches a goal.
- If a match would push a track over its peak limit, it can add a True Peak limiter at that limit instead of leaving the row unticked.
- Match by Loudness (LUFS), Peak, True Peak or Total RMS. The Tolerance box leaves alone anything already within that many dB of the goal, so a clip that is close enough is not touched.
- Rows that would peak over full scale start unticked, and applying is one undo step.

Each session can have its own loudness target.

- Set it in Multitrack > Session Properties under Loudness target, and Check Loudness uses it for that session instead of the choice in Settings.
- It is saved with the session, so a session template made from it (File > Save as Session Template) starts every new episode with the same target.
- Leave it on "Use my Settings choice" to keep one target for everything.

**Batch Convert.** The Batch Convert panel runs each file in its list through a chain of steps and converts it to the format you choose. The steps are a Voice Chain preset, trim, loudness and peak limit, and fades. The Loudness step takes each file to a LUFS target with a peak ceiling. Pick a starter chain, or save your own.

## Panels and workspaces

![Panel keys and where the main panels sit](panel-keys)

Every panel is in the Window menu.

- A **workspace** is a saved arrangement of panels. Window > Workspace lists Default, Focused Edit, Mixing, Voiceover, Music, Review and Export, Clean Up (Analysis, the Phase Wheel and Spectrum Controls over the editor), Video Edit and a few more, plus any you save, with commands to save changes, save the arrangement under a new name, reset the current one and delete it.
- Built-in workspaces cannot be deleted. Drag a panel's tab to move it, and Reset puts the current workspace back the way it was.

![The Clean Up workspace: Analysis, the Phase Wheel and Spectrum Controls over the editor](clean-up)

View > Podcast Mode switches to the Default workspace and turns Music Mode off.

- View > Voiceover Mode switches to the Voiceover workspace, with takes and markers on the left, and also turns Music Mode off.
- Music Mode (View) shows the MIDI and bars tools, and the Music workspace turns it on.

**Levels** shows the output level, left and right, on a scale from -60 to 0 dB. It follows whatever is playing: the session, the Waveform Editor's file, or a preview from Files, Drive Manager or Libraries. Click a red over light to clear it.

**Time Info** shows where the playhead is, the time selection (or the span of the selected clips), the visible range, and the session's length, format and mixdown size. The playhead, selection and view times can be dragged or typed. In the Waveform Editor it shows the open file instead.

**History** lists every edit since the session opened. Click a row to return to that point. Rows after it dim until a new edit replaces them.

**Metadata** edits the tags inside WAV, FLAC, MP3 and M4A files. Add files, search the list, edit one file's fields, set cover art, and keep named tag sets (a show's artist, album and genre) to put on many files at once. Only filled-in fields are written, so chapters and the audio stay as they are. A file open in the Waveform Editor is refused.

**Drive Manager** browses drives and folders and previews audio. Bring files into the session by double-click, with Import, or by dragging rows onto the Files panel.

**Playlist** keeps range markers in an order you choose. Play runs them back to back so you can hear an arrangement, such as a highlight reel or a set of promos, without moving any clips. Export writes each one as its own file.

**Phase Wheel** shows how two signals of what is playing line up, frequency by frequency. Each dot is a band of frequencies. A dot straight up means the two move together, straight down means they are opposite and would cancel in mono. The bar under the wheel is the overall correlation: +1 the same, 0 unrelated, -1 opposite.

**3D Space** shows the room from above with the layout's speakers and a dot for each track and bus. Drag a dot to move it, and use the wheel over a dot to raise or lower it. The bar on top picks the speaker layout and whether you hear it on speakers or headphones.

## Everyday tools

**Generate** (Effects > Generate) has Tone, Noise and Silence. Tone and Noise make a new audio file and place it as a clip at the playhead on the selected track. Silence makes room at the playhead: everything after it moves later, on every track or only the selected one, and a clip under the playhead is split.

**Fill with Room Tone** (Effects, Waveform Editor) replaces the selected stretch with room tone built from the quietest second elsewhere in the file. It needs a quiet stretch to copy, quieter than -40 dBFS, and Undo takes it back.

**Speaker Balance** (Multitrack > Speaker Balance) brings every voice track to the same loudness in one click, before the Voice Chain, so gates and compressors see each speaker at a like level. The quietest voice is the reference and the others come down to it, so nobody is pushed into clipping. It is applied as clip gain in one undo step, and music, sound effect and ambience tracks are left alone.

**Audiobook delivery check.** Check Loudness has an Audiobook (ACX) choice. It checks the three numbers narration is judged on: average level between -23 and -18 dBFS RMS, peaks no higher than -3 dBFS, and a noise floor no louder than -60 dBFS RMS. Confirm the figures against the retailer's own page before you submit. A pass here is a good sign, not a guarantee.

## Files, folders and settings

Open Settings with Edit > Settings.

- **Search boxes** across the program (Open Recent, Drive Manager, Libraries, Markers, Plug-in Manager, Keyboard Shortcuts and the Voice Chain effect search) match every word you type, in any order, so "depeche silence" finds "Depeche Mode - Enjoy The Silence".
- **Search settings.** Type in the box at the top of the page list. Only the pages that have all of your words are listed, each with a line of its text, and the words are marked on the page you open. Escape clears the box; Escape again closes Settings.

- Pages cover audio hardware, playback and recording, appearance, colors and where files go.
- Every setting you see does something. Channel Routing has a Mono option that plays both sides together on one output, for a single speaker.
- The cache, recordings and other working files each have a place you can change.

**Clearing the cache.** The cache holds waveform drawings, effect results, copies of a video's audio tracks and recordings that are not saved to a file yet. It is safe to clear, and it stays small by itself.

- Edit > Clear Cache removes what nothing is using, in one click, and says how much it freed. Files in an open session or open in the Waveform editor are never touched.
- Settings > Cache and Files has **Clear Everything Not In Use** (click twice to confirm, and it only runs when you press it), a tick box to clean when the app closes, and a tick box for a quick tidy 30 seconds after the app starts. Both tick boxes are on by default.
- When you save a session, recordings and untitled files are stored as FLAC. This often halves their size and loses nothing: each file is checked sample by sample before it is used. Audio over full scale and files with markers stay WAV. Turn it off in Settings > Cache and Files.

The **Libraries** panel (Window > Libraries) holds a show's reusable sounds, such as intros, ads, promos, beds and legal reads, sorted into colored bins.

- Drop files on it to copy them in, drag items onto a bin to file them, or drag them out onto tracks.
- You can tag items, several at once. Click the show's picture at the top to choose another, take it away or set the show's color. You can also drop a PNG or JPEG file on it.
- Closing a library only hides it, and Remove Library from List never deletes files. Find Libraries in Folder adds every library it finds, and Export and Import Library List moves your list to another computer (the audio is copied separately).

The Files panel lists the media in your session.

- Multitrack > Insert Session as Clip mixes another saved session down and places it at the playhead as one clip on a new track, handy for a theme or a reused segment.
- The clip is a copy as the session was saved: later changes to that session do not reach it.

Collect Session Media (File > Collect Session Media) copies everything a session uses into one folder, which is the safe way to move a session to another computer.

Keyboard shortcuts are listed in Help > Keyboard Shortcuts, and you can change them in Edit > Keyboard Shortcuts.

- They follow the common editor shortcuts wherever the same command exists, including the panel keys (Alt+1 Editor, Alt+2 Mixer, Alt+3 Properties, Alt+5 Loudness Match, Alt+6 Time Info, Alt+7 Levels, Alt+8 Markers, Alt+9 Files, Ctrl+P Metadata) and the function keys (F1 Help, F2 and F3 repeat the last command, F4 Settings, F9 spectral view, F10 meter input, F11 Convert Sample Type, F12 swap editors).
- The playhead moves with Left and Right (one pixel at the current zoom), Page Up and Page Down (one screen), Q and W (the start and end of the time selection) and Ctrl+J (type a time to jump to); the same moves are under Multitrack > Playback and Recording > Go To.
- K stops and L plays, as in most editors. Ctrl+Shift+Space plays and pauses like Space. Ctrl+L turns Loop Playback on and off in the Waveform Editor. Play backward (J) is not built.
- Panels of our own take their own keys: Voice Chain Alt+0, Sound Types Alt+4, Audio FX Ctrl+Alt+1, Libraries Ctrl+Alt+2 and History Ctrl+Alt+3.
- Edit > Keyboard Shortcuts can bring in a shortcut file exported from another editor.

## When something goes wrong

- **Help > Report a Problem** opens the issue page on GitHub.
- **Help > Copy Bug Report Details** copies the version, your system, which editor is showing, the plug-ins in use and the last errors. Paste it into your report. Your user name is hidden, and nothing is sent anywhere by the program itself.
- If a plug-in misbehaves, remove it from the chain, or save, restart and try again without it.
- If the program closed unexpectedly, it offers to recover your unsaved work the next time it starts.

Help > Altered Audio Editor Github has the source code. Help > Support Altered Audio Editor shows ways to support the project.

**Built-in video decoder.** Edit > Settings > Video has "Use the built-in video decoder first". It is off by default. When it is on, H.264, H.265, VP9 and AV1 pictures are decoded inside the app, so they do not depend on what your system has installed. A file it cannot read opens with the system decoder instead. The open picture reloads when you press OK.
