# Signing the Windows files with SignPath

The build does it on its own once the settings below are filled in. Until then nothing changes and the files stay unsigned.

SignPath Foundation signs open source programs for free. The certificate is in their name, and Windows shows "SignPath Foundation" as the publisher. The warning for new files (SmartScreen) can still show at first: a signature lets the trust build up from release to release instead of starting over each time.

## What the project lead does, once

1. Turn on two-step sign-in for the GitHub account.
2. Apply at signpath.org (Apply). The answers are below.
3. When accepted, sign in at SignPath and check that the project's short name is `altered-audio-editor`. Add two artifact configurations from this repository: `packaging/signpath/program.xml` as `program`, and `packaging/signpath/installer.xml` as `installer`. The signing policy is `release-signing`, with you as approver.
4. In GitHub, repository Settings > Secrets and variables > Actions:
   - Secret `SIGNPATH_API_TOKEN`: a token of a SignPath user that may submit.
   - Variable `SIGNPATH_ORGANIZATION_ID`: the organization's ID from SignPath.
5. Set the status in `docs/CODE_SIGNING_POLICY.md` to signed, and change the "not code signed yet" part of the README.

## At each release

The Release run stops twice and waits, up to four hours in all: first for the programs, then for the installers made from them. SignPath sends a mail. Open each request and approve it. If one is refused or runs out of time there is no draft; use Re-run failed jobs.

The update signature (our own key) is made last, since it has to cover the signed file.

## Answers for the application

- **Project:** Altered Audio Editor, a free multitrack audio editor for podcasters and voiceover artists.
- **Repository:** github.com/geekcastradio/altered-audio-editor
- **Licence:** GPL-3.0-or-later.
- **Download page:** the repository's Releases page.
- **Code signing policy:** `docs/CODE_SIGNING_POLICY.md`, linked from the README.
- **Built by:** GitHub Actions, GitHub's own machines, from the public repository.
- **What it does on the network:** nothing, except an update check the user starts or turns on.
- **Maintained by:** The GeekCast Radio Network, LLC (The GCRN), an independent podcast network since 2009.

**Say this plainly, before they ask:** the installer carries one data file that is not ours, the MDX-Net voice model for Remove Music. Its makers published it for anyone to use but wrote no licence for it. SignPath asks that every part has an open licence. If they object, the model can stay out of the installer: Remove Music then asks for the file the first time, as it already does when the file is missing. Leaving it out means taking the "Fetch the MDX-Net model" step out of the Windows job.

ASIO support is built from Steinberg's SDK under its GPLv3 option.

## How it was checked

The workflow "Without the web view" goes through the same steps with a throwaway certificate: sign the program, make the installer, install it, and check that the installed program is still signed. That found one trap. The packager writes a word into the program as it makes an installer, which breaks a signature made before. `scripts/before-signing.mjs` writes it first.
