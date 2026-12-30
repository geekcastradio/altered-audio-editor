# Windows setup

One-time setup to build and run Altered Audio Editor on Windows 10 or 11. Takes about 20 to 30 minutes, mostly downloads.

Open **PowerShell** (Start menu, type "PowerShell"). Run each block, wait for it to finish, then move on.

## 1. Microsoft C++ build tools

Rust on Windows uses Microsoft's compiler and linker.

```powershell
winget install --id Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

A Visual Studio installer window opens and closes on its own. This is the largest download.

## 2. Rust

```powershell
winget install --id Rustlang.Rustup
```

**Close PowerShell and open a new one** so it picks up the new commands. Then:

```powershell
rustup default stable-msvc
rustc --version
```

You should see a version number like `rustc 1.9x.x`.

## 3. Node.js

Only the small check and packing scripts need it. The program does not.

```powershell
winget install --id OpenJS.NodeJS.LTS
```

Close and reopen PowerShell again, then check:

```powershell
node --version
```

Any version 22 or newer is fine.

## 4. Git

Skip if `git --version` already works.

```powershell
winget install --id Git.Git
```

## 5. First run

```powershell
cd $HOME\GCRN\altered-audio-editor
cd app
cargo run --release --features pure-he-aac
```

The first build compiles every Rust dependency. Expect several minutes. Later ones are much shorter. The program's window opens when it is done.

## 6. Run the checks

Same checks CI runs:

```powershell
npm run check
cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cd ../native-ui
cargo test --release --features media,video
cd ..
```

Every line should end without errors.

## 7. Put it under Git

```powershell
git init -b main
git add .
git commit -m "chore: P1 scaffold and data model"
```

To push to GitHub, create an empty repo named `altered-audio-editor` on github.com (no README, no license, both are already here), then:

```powershell
git remote add origin https://github.com/<your-account>/altered-audio-editor.git
git push -u origin main
```

CI runs on every push after that. Check the Actions tab.

## Editor (optional)

VS Code with the rust-analyzer extension (it offers it when you open the folder). It shows Rust errors as you type.

## Troubleshooting

- **`link.exe not found`**: step 1 did not finish. Run it again, or open "Visual Studio Installer" and add "Desktop development with C++".
- **`cargo` or `node` not recognized**: close and reopen PowerShell.
- **Schema test fails after changing the model**: that is expected. Run `$env:UPDATE_SCHEMAS=1; cargo test --test schemas` from `src-tauri`, then `Remove-Item Env:UPDATE_SCHEMAS`, and commit the changed files in `/schemas`.
