# Setlo

Setlo is a local-first desktop LaTeX editor written in Rust for Windows. It lets you edit `.tex` projects, compile them offline with a bundled Tectonic engine, preview the PDF inside the app, and check resumes against common Applicant Tracking System (ATS) rules before you apply.

The UI, editor, PDF renderer, log parser, and ATS checker all run natively in Rust using `egui`/`eframe` and `hayro` (no Electron, WebView, or JavaScript runtime).

## Features

- **Project & file management:** Open any folder or import an Overleaf `.zip` archive directly (with path-traversal checks). Create, rename, and delete files or folders, drag-and-drop folders, `.zip` files, or images into `figures/`, preview image assets, and search/replace across the project.
- **LaTeX editor:** Syntax highlighting with a line-number gutter, inline Error Coach underlines, `\ref`/`\cite` completion, in-file Find & Replace (`Ctrl+F`), Go to Line (`Ctrl+G`), `Tab`/`Shift+Tab` indent/unindent, word count, autosave, Quick Open (`Ctrl+P`), Command Palette (`Ctrl+Shift+P`), scrollable tabs with reopen (`Ctrl+Shift+T`), and Zen mode (`Ctrl+Shift+Z`).
- **Offline compiling & PDF preview:** Bundles Tectonic `0.17.0` with optional system `latexmk` fallback, compatibility shims for common pdfTeX resume templates (such as `glyphtounicode`), SyncTeX forward/backward jumps, draft mode, offline cache-only mode, and per-pass timing. Pages render via `hayro` with continuous, single-page, and two-page spread layouts, HiDPI zoom (up to 4.5x on shorter docs), fit-to-width, fullscreen reader (`F11`), and PDF export.
- **Error Coach:** Parses raw TeX logs into readable cards backed by 36 rules (`src/core/logparse_rules.json`), highlighting the file and line with one-click safe fixes and a toggle to inspect the raw log.
- **ATS Score Checker:** Runs locally right after every successful compile (and on demand) in under a millisecond for typical resumes. Inspects both the LaTeX source (including `\input`/`\include` files and custom resume macros like `\resumeItem`) and the compiled PDF's compressed streams (`hayro` + `flate2`) to score:
  - Contact details (email, phone, LinkedIn, location, duplicate emails)
  - Standard section headings and date ranges
  - Formatting and PDF text/Unicode safety (paper size, 2 MB upload limit, tables, text boxes, images)
  - Impact phrasing (action verbs, metrics, first-person pronouns, repeated openers, Summary vs. Skills cross-check)
  - Optional job description keyword matching with missing/matched badges and jump-to-line fixes
- **Templates:** Built-in starter templates for an ATS resume, project report, and two-column paper.
- **Themes & desktop polish:** Light and dark themes using the Space Grotesk font (SIL OFL 1.1) and the Windows accent color, plus a custom app icon embedded in the executable and window chrome.

## Build & Run (Windows)

Requirements: stable Rust (`x86_64-pc-windows-msvc`) and Visual Studio C++ Build Tools (including the Windows SDK for `rc.exe`).

```powershell
cargo test
cargo build --release
.\target\release\setlo.exe
```

If you build from source, place `tectonic-x86_64-pc-windows-msvc.exe` in `binaries/` (or `tectonic.exe` next to `setlo.exe`). Release zips on GitHub already include `tectonic.exe`.

## Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+S` | Save and compile |
| `Ctrl+O` | Open project folder |
| `Ctrl+N` | New file |
| `Ctrl+F` | Find and replace in current file |
| `Ctrl+G` | Go to line |
| `Ctrl+W` | Close tab |
| `Ctrl+Shift+T` | Reopen closed tab |
| `Ctrl+P` | Quick open file |
| `Ctrl+Shift+P` | Command palette |
| `Ctrl+Shift+Z` | Toggle Zen mode |
| `Ctrl+J` | Forward SyncTeX jump to PDF |
| `Ctrl+B` / `I` / `U` | Bold / Italic / Underline |
| `Ctrl+Wheel` / `+=` / `-` / `0` | Zoom PDF / reset fit width |
| `F11` | Toggle PDF reader mode |
| `Alt+Z` | Toggle word wrap |
| `Tab` / `Shift+Tab` | Indent / unindent |
| `Esc` | Cancel inline edit or close modal |

## Project Layout

```text
src/
  main.rs            Window setup, icon loading, startup geometry guard
  core/
    ats.rs           Offline ATS scorer (source + compressed PDF checks)
    compat.rs        XeTeX / pdfTeX compatibility shims
    compile.rs       Tectonic & latexmk runner (temp build dir, timeout, no shell-escape)
    latex_helpers.rs Outline, labels, citation keys, and LaTeX text helpers
    logparse.rs      TeX log parser backed by logparse_rules.json (36 rules)
    platform.rs      Windows accent color adapter
    project.rs       File tree, atomic saves, search/replace, safe zip import
    settings.rs      Recent projects and session preferences
    synctex.rs       SyncTeX forward and backward jump parser
  ui/
    app.rs           Main workspace shell, rail, tabs, shortcuts, background tasks
    ats_panel.rs     ATS score ring, breakdown bars, JD matcher, fix cards
    builders.rs      New-from-template dialog
    coach_panel.rs   Error Coach cards and raw log view
    editor.rs        LaTeX syntax highlighter, gutter, Find & Replace, completion
    file_tree.rs     File tree and project-wide search/replace
    icons.rs         Vector icons
    modals.rs        Quick Open, Command Palette, Go to Line, Preferences
    pdf_view.rs      Background hayro PDF renderer and floating navigation bar
    theme.rs         Colors, Space Grotesk fonts, shared widgets
assets/
  fonts/             Space Grotesk Regular/Medium/Bold + OFL.txt
  icons/             App icon (.png, .ico, .rc) linked by build.rs
demo-project/        Sample multi-file LaTeX project
samples/broken/      Sample broken .tex files for testing Error Coach
```

## Security & Privacy

- No user account or telemetry. Network access happens only when Tectonic downloads missing TeX packages.
- Compiling runs inside a temporary build folder with shell escape disabled, a timeout, and path checks keeping reads/writes inside the project directory.

## Credits

- **Space Grotesk** (`assets/fonts/`) is licensed under the SIL Open Font License 1.1 (`assets/fonts/OFL.txt`).
- PDF rendering uses [`hayro`](https://github.com/LaurenzV/hayro) and typesetting uses [Tectonic](https://tectonic-typesetting.github.io/).
