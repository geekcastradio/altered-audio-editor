# The Microsoft Store

A Store copy is signed by Microsoft, so there is no warning at all, and the Store keeps it up to date. It costs nothing: a company account has been free since May 2026.

## What the project lead does, once

**Have ready** (Microsoft's pages, read 31 December 2026):

- The company's legal name and address, exactly as on the state's record: The GeekCast Radio Network, LLC.
- A D-U-N-S number if there is one. It is the faster way. Without it they check by hand, from official papers.
- Papers: the state registration, and the IRS letter with the EIN. They must be issued in the last 12 months or carry an end date. A fresh certificate of good standing from the state fills that.
- An email of a person at the company's own domain, such as a name at thegcrn.com. No Gmail, and no info@ or admin@.
- A phone number, and the website.

**Then:**

1. Go to **storedeveloper.microsoft.com** and choose **Company**. Other ways in may still show the old fee. An individual account cannot be changed to a company later.
2. When it is verified: Apps and games > New product > MSIX or PWA app. Reserve the name **Altered Audio Editor**.
3. Open Product identity and copy three values into GitHub, repository Settings > Secrets and variables > Actions > Variables:
   - `STORE_IDENTITY_NAME`: Package/Identity/Name
   - `STORE_PUBLISHER`: Package/Identity/Publisher (starts with `CN=`)
   - `STORE_PUBLISHER_NAME`: Package/Properties/PublisherDisplayName

From then on each Release run also makes the Store package. It is not on the release page, because nobody can install it until the Store has signed it. It is in the run's files, under `microsoft-store`.

## At each release

Partner Center > the app > Update > Packages: put in the new `.msix`, take out the old one, submit. Reviews take from hours to a few days.

## What to write there

**Product setup**

- **Category:** Music. If they want another, Multimedia design.
- **Price:** free, in every market. **Ages:** the questionnaire has no yes in it.
- **Privacy policy:** https://github.com/geekcastradio/altered-audio-editor/blob/main/PRIVACY.md
- **Website:** https://thegcrn.com/altered-editor/
- **Support:** https://github.com/geekcastradio/altered-audio-editor/issues
- **Purchases outside the Store:** the Help menu has a link to a PayPal page for voluntary support. It opens in the browser and gives nothing in return. Tick the box for a secure third-party purchase API, since policy 10.8.2 covers donations too.

**Short description** (shown first, under 270 characters)

> Free, open-source multitrack audio editor and recorder for podcasts and voiceover. Record hosts on separate tracks, clean up voices, check the loudness and export an MP3 with chapters. Works offline. No account, no ads, no tracking.

**Description**

> Altered Audio Editor is a free audio editor and recorder made by a podcast network for its own shows.
>
> Record every host on a separate track. Cut and arrange the episode, clean up the voices, check the loudness, and export an MP3 with chapters, all in one program.
>
> TWO EDITORS
> The multitrack editor is for whole episodes. The waveform editor is for single files, with a spectrum view to find and repair one unwanted sound. Edits on the tracks never change your recordings.
>
> CLEANER VOICES
> Put up to 16 effects on any clip or track and hear them as you work: EQ, dynamics, limiter, de-esser, breath gate, noise reduction and more. Your own VST3 and CLAP plug-ins work too. Remove Music takes the music out from behind a voice, on your own computer.
>
> MADE FOR PODCASTS
> Chapters, ad markers, show libraries for intros and promos, session templates, and a loudness check with podcast targets. A video can play beside the tracks while you cut its sound.
>
> BRING YOUR WORK WITH YOU
> Opens WAV, AIFF, FLAC, MP3, M4A, AAC, Ogg and Opus, and multitrack sessions in .sesx, .ptx, .rpp, .aup3, .aup4, .dawproject and .aaf.
>
> PRIVATE
> It works offline. There is no account, no tracking and no ads, and your audio never leaves your computer.
>
> This is an early release from before version 1.0, and it is updated often. Please keep backups of your recordings. The program is open source under the GPL-3.0 license.

**Product features** (one per line, no bullets)

1. Multitrack and waveform editors in one program
2. Record several microphones to separate tracks
3. Voice Chain with up to 16 effects on any clip or track
4. Noise, hum, click and room echo reduction
5. Remove Music from behind a voice, on your own computer
6. Loudness check with podcast and broadcast targets
7. MP3, M4A, FLAC and WAV export with chapters
8. VST3 and CLAP plug-ins
9. Libraries for intros, promos and ads
10. Opens sessions from other editors
11. Batch Convert for whole folders
12. Works offline, with no account and no ads

**Search terms** (seven at most, no names of other products)

podcast editor, audio editor, multitrack, audio recorder, voiceover, noise reduction, podcast chapters

**System requirements:** Windows 10 version 1809 or later, 64-bit; 8 GB of memory recommended; a microphone to record.

**Pictures:** `docs/store/`: four screenshots, all larger than the 1366 x 768 they ask for, with captions in `captions.txt`, and `tile-300.png` for the app tile icon.

**Why it needs full trust** (`runFullTrust`)

> A desktop audio editor. It records from and plays to audio interfaces, loads the user's own VST3 and CLAP plug-ins in a separate process, and reads and writes audio files wherever the user keeps them.

**Notes for certification**

> No account or sign-in is needed. To test: open the app, choose Multitrack > Insert Files as Tracks, pick any audio file, and press Space to play. File > Export > Session Mixdown writes an MP3.
> The app needs no driver of its own. It can use an ASIO driver if the user already has one. It installs none.
> The microphone is used only when the user records, or arms a track to see its level.
> The Help menu has a link to a PayPal page for voluntary support. It opens in the browser, and nothing is unlocked by it.
> The app never goes online by itself. Updates come from the Store.

## What is different in a Store copy

- It never looks for updates itself. A file in the package (`store-copy.txt`) tells it so.
- Windows keeps its settings apart from those of the normal copy. It starts with the settings that are there, and changes stay its own. Taking the Store copy off removes them.
- Someone who has both has two copies. Sessions and audio files work in either.

## Made and checked

`scripts/make-msix.ps1` makes it from the portable copy, `packaging/msix` holds the description and the pictures. The workflow "Without the web view" makes one, signs it with a throwaway certificate, installs it, starts it and takes it off again.
