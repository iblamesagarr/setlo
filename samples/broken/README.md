# Broken Sample Files (Phase 4 Error Coach)

Open this folder inside Setlo and compile each file (select it in the entry dropdown, then press `Ctrl+S`) to verify Error Coach cards and one-click safe fixes:

- `missing_pkg.tex` — uppercase typo `\usepackage{titleseC}` → **Change to titlesec**
- `mismatch_env.tex` — `\begin{itemize}` closed by `\end{enumerate}` → **Change to \end{itemize}**
- `missing_dollar.tex` — math subscript `x_1` outside `$...$` → plain-language card
- `pdftex_resume.tex` — pdfTeX-only `\input{glyphtounicode}` → **Guard for Tectonic**
