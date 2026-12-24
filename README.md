# Setlo

Setlo is a local-first desktop LaTeX editor built with **Tauri 2**, **React**, **TypeScript**, **CodeMirror 6**, **PDF.js**, and a bundled **Tectonic** sidecar compiler.

Writing and compiling are the basics - Setlo focuses on catching what gets a thesis, report, or paper rejected and helping you fix it before you submit.

## Highlights

- **Project & file workflow:** Open a folder or import an Overleaf `.zip` directly (zip-slip checked), create/rename/delete files and folders, preview raster images with DPI estimates, drag-and-drop images into `figures/`, and find & replace across the entire project.
- **Smart LaTeX editing:** Syntax highlighting, bracket matching, code folding (`\begin...\end` and sections), snippets, `\ref`/`\cite` completion and hover previews, optional local LaTeX-aware spellcheck, inline Error Coach squiggles and gutter dots, formatting bar (`Ctrl+B` / `Ctrl+I` / `Ctrl+U`), and grouped special symbols (`Ω`).
- **Fast local compiling & proofing:** Bundled Tectonic `0.17.0` with SyncTeX forward/backward jump, draft single-pass mode (`-r 0`), offline cache-only mode (`-C`), auto-compile, live progress ticker, PDF search/zoom/rotate, and optional system `latexmk`. Safe inline editing maps PDF selections back to source.
- **Error Coach:** Turns raw TeX logs into plain-language cards using 34 rules with one-click safe fixes and a raw log drawer.
- **Submission Check & Bundle Export:** Pre-flight check covering undefined references/citations, overfull boxes, missing/unused figures, image DPI, unembedded fonts, page limit, margins, and paper size - with editable profiles and one-click clean `.zip` bundle export.
- **Reference Desk:** Paste a DOI to fetch and review a BibTeX entry before saving, detect duplicates, and flag unused/missing citations.
- **Builders & Templates:** Spreadsheet-to-`booktabs` Table Builder, Equation Builder, and 3 original zero-edit-compiling templates (report, two-column paper, resume).
- **Build Timeline:** Auto-saves snapshots on every successful compile, compares source line diffs + page count delta, supports one-click snapshot restore, and shows a page-by-page **Visual PDF Diff**.
- **Liquid Glass UI:** Clear Glass (light) and Obsidian Glass (dark) themes with animated blue contours and live Windows DWM accent color matching.

## Prerequisites (Windows)

- Node.js 24+ (`npm.cmd` if PowerShell blocks `npm.ps1`)
- Rust stable (`x86_64-pc-windows-msvc`)
- Visual Studio 2022 C++ Build Tools (Desktop development with C++)
- Microsoft Edge WebView2 Runtime (pre-installed on Windows 11)

## Run locally

```powershell
cd C:\Projects\setlo
npm.cmd install
.\scripts\fetch-tectonic.ps1
npm.cmd run tauri dev
```

## Build the Windows installer

```powershell
cd C:\Projects\setlo
.\scripts\fetch-tectonic.ps1
npm.cmd run tauri build
```

Tauri outputs NSIS (`.exe`) and MSI (`.msi`) installers under `src-tauri\target\release\bundle\`.

## Run tests

```powershell
cd C:\Projects\setlo
npm.cmd test
npm.cmd run build
npm.cmd run test:e2e

cd C:\Projects\setlo\src-tauri
cargo test
```

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+S` | Save & compile |
| `Ctrl+P` | Quick-open file switcher |
| `Ctrl+Shift+P` | Command Palette |
| `Ctrl+Shift+Z` | Toggle Zen focus mode |
| `Ctrl+J` | SyncTeX jump from cursor to PDF |
| `Ctrl+B` / `Ctrl+I` / `Ctrl+U` | Bold / Italic / Underline |
| `Alt+Z` | Toggle word wrap |
| `Ctrl+=` / `Ctrl+-` / `Ctrl+0` | Zoom PDF in / out / fit width |
| `F11` | Toggle PDF reader mode |

## Architecture

- `src-tauri/src/` - typed Tauri commands isolated by feature (`project`, `compile`, `synctex`, `logparse`, `check`, `refs`, `history`, `settings`, `compat`, `ai_fix`, and OS adapter `platform`).
- `src/` — React + strict TypeScript organized by matching feature folders plus focused hooks (`src/hooks/`) and modular CSS (`src/styles.css`, `src/styles/enhancements.css`).
- Security: The front end never accesses the file system or spawns processes directly. Compiles run in a temp folder with `--untrusted`, `TECTONIC_UNTRUSTED_MODE=1`, `-no-shell-escape`, and canonical root path containment.

## Demo project

Open `C:\Projects\setlo\demo-project` inside Setlo and press `Ctrl+S` to explore chapters, citations, tables, Submission Check, Error Coach, and Build Timeline right away.
