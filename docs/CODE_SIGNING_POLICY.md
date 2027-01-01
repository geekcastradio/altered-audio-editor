# Code signing policy

**Status: applied for on 31 December 2026, not accepted yet.** Today's Windows files are not signed. This page says how they are signed from the first signed release on.

Once it starts: free code signing provided by [SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org).

## Who does what

| Role | Who |
| --- | --- |
| Committers and reviewers | [Steve Phillips](https://github.com/geekcastradio), The GCRN (The GeekCast Radio Network, LLC) |
| Approvers | [Steve Phillips](https://github.com/geekcastradio) |

Changes from anyone else come in as pull requests and are reviewed before they are merged. Every signing request is approved by hand, one release at a time. Accounts with access to the source or to the signing use two-step sign-in.

## What is signed

- Only files built from this repository, on GitHub's own machines, by the Release workflow (`.github/workflows/release.yml`).
- The programs we make: the editor, its Music Remover helper and its assistant companion. Then the installer and the MSI that hold them.
- Files made by others are never signed in our name.
- The signed files carry the product name "Altered Audio Editor" and the version of the release.

macOS and Linux files are not signed this way. `SHA256SUMS.txt` in each release covers every file.

## Privacy

This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it. The one request it can make is the update check, which you start yourself or turn on yourself. See [PRIVACY.md](../PRIVACY.md).

## Removing it

Windows Settings > Apps > Altered Audio Editor > Uninstall. The portable copy is a folder you delete.

## Something wrong?

If a file signed in our name looks wrong or does something it should not, tell us through [SECURITY.md](../SECURITY.md).
