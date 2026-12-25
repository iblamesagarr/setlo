# Setlo Progress

## Completed
- **Native Rust Rewrite (`v0.2.0`)**
  - Built the desktop shell, LaTeX editor, PDF viewer, compiler runner, log parser, and ATS checker in Rust (`eframe`/`egui 0.38.1`, `hayro 0.8.0`, `rfd 0.18.0`, `dirs 7.0.0`, `image 0.25.10`, `flate2 1.1.11`, `zip 8.4.0`, `serde`).
  - Kept the earlier Tauri `v0.1.0` build on the `tauri-v0.1` branch and release tag.
- **Core Editor & Compiler**
  - Folder and Overleaf `.zip` import, drag-and-drop import (folders, `.zip`, images), file/folder CRUD, image previews, project-wide search & replace, and atomic UTF-8 saves.
  - Custom LaTeX highlighter, line gutter, inline error underlines, `\ref`/`\cite` completion, Find & Replace (`Ctrl+F`), Go to Line (`Ctrl+G`), `Tab`/`Shift+Tab`, Quick Open (`Ctrl+P`), Command Palette (`Ctrl+Shift+P`), scrollable tab strip, and Zen mode.
  - Bundled Tectonic `0.17.0` with pdfTeX compatibility shims, optional `latexmk` fallback, SyncTeX forward/backward jumps, draft/offline modes, and pass timing.
  - Error Coach with 36 rules (`src/core/logparse_rules.json`), safe one-click fixes, and raw log toggle.
- **Focused Scope & Built-in ATS Score Checker**
  - Added `src/core/ats.rs` and `src/ui/ats_panel.rs` with automatic background scoring after every successful compile, compressed PDF 1.5 inspection (`hayro` + `flate2`), Summary vs. Skills cross-checks, and a scrollable Job Description matcher with non-wrapping keyword badges.
  - Removed extra non-core modules (and unused `ureq`, `keyring-core`, `windows-native-keyring-store` crates) to keep the codebase focused and smaller (`~23.8 MiB` release binary).
- **UI & Windows Polish**
  - Edge-to-edge layout using Space Grotesk (SIL OFL 1.1), Windows accent color integration, full-canvas start screen, and balanced panel padding.
  - Fixed floating PDF navigation bar spacing, JD input scrolling, keyword badge wrapping, and pixelated HiDPI PDF zoom (renders up to `4.5x` within GPU texture limits).
  - Embedded custom multi-resolution app icon (`assets/icons/`, `build.rs` via Windows SDK `rc.exe`) in the executable, window/taskbar, top bar, and start screen.
  - Fixed the `eframe`/`winit` Windows startup quirk where the window opened stuck at full-screen bounds by adding a one-shot windowed startup guard in `src/main.rs`.

## Verification
- `cargo test`: 46 library tests + 3 binary tests passing, 0 failed.
- `cargo build --release`: clean build, 0 warnings.

## Next
- Add automated UI smoke tests on Windows and an optional installer script (NSIS/WiX) alongside the portable `.zip`.
- Support user-editable ATS weight profiles.
