export type TemplateId = "report" | "paper" | "resume";

export interface TemplateMeta {
  id: TemplateId;
  name: string;
  description: string;
  paper: string;
}

export interface TemplateParams {
  title: string;
  author: string;
  institution: string;
}

export const TEMPLATES: TemplateMeta[] = [
  {
    id: "report",
    name: "Project report",
    description: "A4 single-column report with title page, chapters, booktabs table, and bibliography.",
    paper: "A4",
  },
  {
    id: "paper",
    name: "Two-column paper",
    description: "US Letter conference paper with abstract, sections, equation, table, and references.",
    paper: "Letter",
  },
  {
    id: "resume",
    name: "Resume",
    description: "Clean one-page Tectonic-native resume (no glyphtounicode error).",
    paper: "Letter",
  },
];

function texSafe(raw: string, fallback: string): string {
  const s = raw.trim() || fallback;
  return s.replace(/([&%$#_{}])/g, "\\$1");
}

export function generateTemplateFiles(
  id: TemplateId,
  params: TemplateParams,
): Record<string, string> {
  const title = texSafe(params.title, "Untitled Document");
  const author = texSafe(params.author, "Author Name");
  const institution = texSafe(params.institution, "Institution");

  if (id === "report") {
    return {
      "main.tex": `\\documentclass[11pt,a4paper]{report}
\\usepackage[margin=25mm]{geometry}
\\usepackage{booktabs}
\\usepackage{amsmath}
\\usepackage[hidelinks]{hyperref}

\\title{${title}}
\\author{${author} \\\\ ${institution}}
\\date{\\today}

\\begin{document}
\\maketitle
\\tableofcontents

\\chapter{Introduction}
\\label{ch:intro}
This project report presents the problem statement, design, and evaluation for ${title}.

\\chapter{Methodology}
\\begin{equation}
  f(x) = \\sum_{i=1}^{n} w_i x_i
  \\label{eq:model}
\\end{equation}
As modeled in Equation~\\eqref{eq:model}, prior work~\\cite{example2024} guides our baseline.

\\begin{table}[htbp]
  \\centering
  \\caption{Summary of project milestones}
  \\label{tab:milestones}
  \\begin{tabular}{llr}
    \\toprule
    Phase & Deliverable & Weeks \\\\
    \\midrule
    Design & System specification & 2 \\\\
    Build & Prototype and tests & 5 \\\\
    \\bottomrule
  \\end{tabular}
\\end{table}

\\bibliographystyle{plain}
\\bibliography{refs}
\\end{document}
`,
      "refs.bib": `@article{example2024,
  title = {Foundations of Clear Technical Writing},
  author = {Doe, Alex},
  year = {2024},
  journal = {Journal of Student Engineering}
}
`,
    };
  }

  if (id === "paper") {
    return {
      "main.tex": `\\documentclass[10pt,twocolumn,letterpaper]{article}
\\usepackage[margin=18mm]{geometry}
\\usepackage{booktabs}
\\usepackage{amsmath}
\\usepackage[hidelinks]{hyperref}

\\title{${title}}
\\author{${author} \\\\ ${institution}}
\\date{}

\\begin{document}
\\maketitle

\\begin{abstract}
A concise summary of the research question, approach, and main quantitative result for ${title}.
\\end{abstract}

\\section{Introduction}
\\label{sec:intro}
Introduce the motivation and cite related work~\\cite{baseline2025}.

\\section{Method}
\\begin{equation}
  \\mathcal{L} = \\frac{1}{n} \\sum_{i=1}^{n} (y_i - \\hat{y}_i)^2
  \\label{eq:loss}
\\end{equation}
Section~\\ref{sec:intro} defines the task optimized by Equation~\\eqref{eq:loss}.

\\section{Results}
\\begin{table}[htbp]
  \\centering
  \\caption{Baseline comparison}
  \\label{tab:results}
  \\begin{tabular}{lrr}
    \\toprule
    Model & Score & Latency (ms) \\\\
    \\midrule
    Baseline & 88.4 & 19 \\\\
    Proposed & 93.1 & 12 \\\\
    \\bottomrule
  \\end{tabular}
\\end{table}

\\bibliographystyle{plain}
\\bibliography{refs}
\\end{document}
`,
      "refs.bib": `@inproceedings{baseline2025,
  title = {Reproducible Systems Benchmarks},
  author = {Patel, Jordan},
  year = {2025},
  booktitle = {Proceedings of Open Systems}
}
`,
    };
  }

  return {
    "main.tex": `\\documentclass[10pt,letterpaper]{article}
\\usepackage[margin=14mm]{geometry}
\\usepackage{enumitem}
\\usepackage[hidelinks]{hyperref}
\\pagestyle{empty}
\\setlength{\\parindent}{0pt}

\\begin{document}
{\\LARGE \\textbf{${author}}}\\\\[2pt]
${institution} \\quad|\\quad ${title} \\quad|\\quad name@example.com

\\vspace{8pt}
\\textbf{EDUCATION}\\hrulefill
\\vspace{3pt}

\\textbf{${institution}} \\hfill 2022 -- 2026\\\\
Bachelor of Technology in Computer Science

\\vspace{8pt}
\\textbf{PROJECTS}\\hrulefill
\\vspace{3pt}

\\textbf{${title}} \\hfill 2026
\\begin{itemize}[leftmargin=*, itemsep=2pt, topsep=2pt]
  \\item Built a local-first desktop tool focused on reliability and clean typography.
  \\item Added automated unit tests covering core parsing and file safety paths.
\\end{itemize}

\\vspace{8pt}
\\textbf{SKILLS}\\hrulefill
\\vspace{3pt}

Rust, TypeScript, React, LaTeX, Git
\\end{document}
`,
  };
}
