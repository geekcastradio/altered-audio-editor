# The Microsoft Store

A Store copy is signed by Microsoft, so there is no warning at all, and the Store keeps it up to date. It costs nothing: a company account has been free since May 2026.

## What the project lead does, once

1. Open a developer account in Partner Center as a company, The GeekCast Radio Network, LLC.
2. Apps and games > New product > MSIX or PWA app. Reserve the name **Altered Audio Editor**.
3. Open Product identity and copy three values into GitHub, repository Settings > Secrets and variables > Actions > Variables:
   - `STORE_IDENTITY_NAME`: Package/Identity/Name
   - `STORE_PUBLISHER`: Package/Identity/Publisher (starts with `CN=`)
   - `STORE_PUBLISHER_NAME`: Package/Properties/PublisherDisplayName

From then on each Release run also makes the Store package. It is not on the release page, because nobody can install it until the Store has signed it. It is in the run's files, under `microsoft-store`.

## At each release

Partner Center > the app > Update > Packages: put in the new `.msix`, take out the old one, submit. Reviews take from hours to a few days.

## What to write there

- **Category:** Music > or Multimedia design. **Price:** free. **Ages:** the questionnaire has no yes in it.
- **Privacy policy:** the address of `PRIVACY.md` in the repository.
- **Why it needs full trust** (`runFullTrust`): "A desktop audio editor. It records from and plays to audio interfaces, including through ASIO drivers, loads the user's own VST3 and CLAP plug-ins in a separate process, and reads and writes audio files wherever the user keeps them."
- **Short text:** Free multitrack audio editor for podcasters and voiceover. No account, no tracking, works offline.

## What is different in a Store copy

- It never looks for updates itself. A file in the package (`store-copy.txt`) tells it so.
- Windows keeps its settings apart from those of the normal copy. It starts with the settings that are there, and changes stay its own. Taking the Store copy off removes them.
- Someone who has both has two copies. Sessions and audio files work in either.

## Made and checked

`scripts/make-msix.ps1` makes it from the portable copy, `packaging/msix` holds the description and the pictures. The workflow "Without the web view" makes one, signs it with a throwaway certificate, installs it, starts it and takes it off again.
