/**
 * Lightweight local spellchecker for LaTeX prose.
 * Skips comments, commands, math blocks, URLs, citations, labels, and acronyms.
 */

const CORE_WORDS = new Set([
  // High-frequency English & academic prose words
  "a", "able", "about", "above", "abstract", "accept", "access", "according", "account", "accuracy",
  "accurate", "achieve", "across", "act", "action", "active", "actual", "add", "added", "addition",
  "additional", "address", "adjust", "advanced", "advantage", "affect", "after", "again", "against",
  "age", "agent", "agree", "algorithm", "all", "allow", "almost", "alone", "along", "already", "also",
  "alter", "alternative", "although", "always", "among", "amount", "an", "analysis", "analyze", "and",
  "angle", "annual", "another", "answer", "any", "appear", "appendix", "application", "apply",
  "approach", "appropriate", "approximate", "architecture", "area", "argue", "arise", "around",
  "array", "article", "as", "ask", "aspect", "assess", "assign", "assist", "associate", "assume",
  "assumption", "at", "attach", "attempt", "attention", "attribute", "author", "automatic",
  "available", "average", "avoid", "away", "back", "background", "balance", "base", "based", "basic",
  "basis", "be", "because", "become", "been", "before", "begin", "behavior", "behind", "being",
  "believe", "below", "benchmark", "benefit", "best", "better", "between", "beyond", "big", "binary",
  "block", "body", "book", "both", "bottom", "bound", "box", "branch", "brief", "bring", "broad",
  "browser", "build", "built", "but", "by", "cache", "calculate", "call", "can", "cannot", "capacity",
  "capture", "card", "care", "case", "cause", "center", "central", "certain", "chain", "challenge",
  "chance", "change", "chapter", "character", "chart", "check", "choose", "citation", "cite", "city",
  "claim", "class", "clean", "clear", "click", "client", "close", "cloud", "code", "collect",
  "college", "color", "column", "combine", "come", "command", "comment", "common", "compare",
  "comparison", "compile", "compiler", "complete", "complex", "complexity", "component", "compose",
  "compress", "compute", "computer", "concept", "concern", "conclude", "conclusion", "condition",
  "conduct", "conference", "confirm", "connect", "consider", "consistent", "constant", "construct",
  "contain", "content", "context", "continue", "contrast", "contribute", "contribution", "control",
  "convert", "copy", "core", "correct", "cost", "could", "count", "course", "cover", "create",
  "criteria", "critical", "cross", "current", "curve", "custom", "cycle", "daily", "data", "dataset",
  "date", "day", "deal", "debug", "decide", "decision", "decrease", "deep", "default", "define",
  "definition", "degree", "delay", "delete", "deliver", "demand", "demo", "demonstrate", "depend",
  "dependent", "depth", "derive", "describe", "description", "design", "desktop", "detail", "detect",
  "determine", "develop", "developer", "development", "device", "diagram", "difference", "different",
  "difficult", "direct", "direction", "directory", "discover", "discuss", "discussion", "disk",
  "display", "distance", "distinct", "distribute", "distribution", "divide", "do", "document",
  "does", "domain", "done", "double", "down", "download", "draft", "draw", "drive", "drop", "due",
  "during", "dynamic", "each", "early", "easy", "edge", "edit", "editor", "effect", "effective",
  "efficient", "effort", "either", "element", "else", "embed", "empty", "enable", "end", "engine",
  "engineer", "engineering", "enhance", "enough", "ensure", "enter", "entire", "entry",
  "environment", "equal", "equation", "error", "essential", "establish", "estimate", "evaluate",
  "evaluation", "even", "event", "every", "evidence", "exact", "examine", "example", "exceed",
  "except", "exchange", "exclude", "execute", "exist", "expect", "experience", "experiment",
  "experimental", "explain", "explicit", "explore", "export", "express", "extend", "extension",
  "external", "extra", "extract", "face", "fact", "factor", "fail", "failure", "fall", "false",
  "familiar", "far", "fast", "faster", "feature", "feedback", "few", "field", "figure", "file",
  "fill", "filter", "final", "find", "fine", "finish", "first", "fit", "fix", "fixed", "flag",
  "flow", "focus", "fold", "folder", "follow", "font", "for", "force", "form", "format", "formula",
  "found", "four", "frame", "framework", "free", "frequency", "from", "front", "full", "function",
  "further", "future", "gain", "general", "generate", "get", "give", "given", "global", "go",
  "goal", "good", "grade", "graph", "great", "grid", "ground", "group", "grow", "growth", "guide",
  "had", "half", "hand", "handle", "happen", "hard", "hardware", "has", "have", "he", "head",
  "header", "heading", "height", "help", "her", "here", "hidden", "high", "higher", "highlight",
  "history", "hold", "home", "host", "hour", "how", "however", "huge", "human", "idea", "identify",
  "if", "ignore", "image", "impact", "implement", "implementation", "important", "import", "improve",
  "improvement", "in", "include", "increase", "independent", "index", "indicate", "individual",
  "industry", "infer", "info", "information", "initial", "inline", "input", "insert", "inside",
  "inspect", "install", "instance", "instead", "institution", "instruction", "integrate", "intent",
  "interactive", "interface", "internal", "into", "introduce", "introduction", "invalid", "investigate",
  "invoke", "is", "issue", "it", "item", "its", "itself", "job", "join", "journal", "jump", "just",
  "keep", "key", "keyboard", "kind", "know", "knowledge", "known", "label", "lack", "language",
  "large", "larger", "last", "late", "latency", "later", "launch", "layer", "layout", "lead",
  "learn", "learning", "least", "leave", "left", "length", "less", "let", "letter", "level",
  "library", "license", "life", "light", "like", "likely", "limit", "line", "linear", "link",
  "list", "live", "load", "local", "locate", "lock", "log", "logic", "long", "longer", "look",
  "loop", "loss", "low", "lower", "machine", "made", "main", "maintain", "major", "make", "manage",
  "manual", "many", "map", "margin", "mark", "match", "material", "math", "matrix", "matter", "may",
  "mean", "measure", "mechanism", "media", "meet", "member", "memory", "mention", "menu", "merge",
  "message", "metadata", "method", "methodology", "metric", "middle", "might", "mind", "minimal",
  "minimum", "minor", "minute", "missing", "mode", "model", "modern", "modify", "module", "moment",
  "monitor", "month", "more", "most", "move", "much", "multi", "multiple", "must", "my", "name",
  "native", "natural", "near", "necessary", "need", "negative", "neither", "network", "never",
  "new", "next", "no", "node", "noise", "none", "normal", "not", "note", "nothing", "notice", "now",
  "null", "number", "numeric", "object", "observe", "obtain", "occur", "of", "off", "offer",
  "offline", "often", "old", "on", "once", "one", "only", "open", "operate", "operation", "operator",
  "option", "or", "order", "original", "other", "our", "out", "outcome", "outline", "output", "over",
  "overall", "overflow", "overlap", "overview", "own", "package", "page", "pair", "panel", "paper",
  "paragraph", "parallel", "parameter", "parent", "parse", "parser", "part", "partial", "particular",
  "pass", "past", "path", "pattern", "pay", "per", "percent", "perfect", "perform", "performance",
  "period", "permission", "persist", "phase", "pick", "piece", "place", "plain", "plan", "platform",
  "play", "please", "plot", "plus", "point", "policy", "pool", "popular", "position", "positive",
  "possible", "post", "potential", "power", "practice", "precision", "predict", "prefer", "prepare",
  "present", "preserve", "press", "prevent", "preview", "previous", "price", "primary", "print",
  "prior", "private", "probability", "probably", "problem", "procedure", "process", "produce",
  "product", "profile", "program", "progress", "project", "prompt", "proof", "proper", "property",
  "propose", "protect", "protocol", "prove", "provide", "public", "publish", "pull", "pure",
  "purpose", "push", "put", "quality", "query", "question", "quick", "quickly", "quiet", "quite",
  "random", "range", "rank", "rapid", "rate", "rather", "ratio", "raw", "reach", "read", "ready",
  "real", "reason", "recall", "receive", "recent", "record", "reduce", "reference", "reflect",
  "region", "regular", "reject", "related", "relation", "relative", "release", "relevant", "reliable",
  "remain", "remember", "remote", "remove", "rename", "render", "repeat", "replace", "report",
  "represent", "request", "require", "research", "reset", "resize", "resolve", "resource",
  "response", "rest", "restore", "result", "resume", "return", "reveal", "review", "rich", "right",
  "risk", "role", "root", "rotate", "round", "row", "rule", "run", "running", "runtime", "safe",
  "safety", "same", "sample", "save", "scale", "scan", "scenario", "scheme", "school", "science",
  "scope", "score", "screen", "script", "scroll", "search", "second", "section", "secure", "security",
  "see", "seek", "seem", "segment", "select", "selection", "send", "sense", "separate", "sequence",
  "series", "serious", "serve", "server", "service", "session", "set", "setting", "setup", "several",
  "shape", "share", "sheet", "shell", "shift", "short", "shortcut", "should", "show", "shown", "side",
  "sign", "signal", "significant", "similar", "simple", "simply", "since", "single", "site", "size",
  "skip", "slow", "small", "smart", "smooth", "snapshot", "so", "software", "solid", "solution",
  "solve", "some", "someone", "something", "sort", "sound", "source", "space", "span", "special",
  "specific", "speed", "spell", "split", "spread", "square", "stable", "stack", "stage", "standard",
  "start", "state", "statement", "static", "status", "stay", "step", "still", "stop", "storage",
  "store", "story", "strategy", "stream", "strength", "strict", "string", "strong", "structure",
  "student", "study", "style", "subject", "submit", "submission", "subset", "success", "such",
  "suggest", "summary", "sum", "support", "sure", "surface", "survey", "switch", "symbol", "sync",
  "syntax", "system", "tab", "table", "tag", "take", "target", "task", "team", "technical",
  "technique", "technology", "template", "temporary", "term", "test", "text", "than", "that", "the",
  "their", "them", "theme", "then", "theory", "there", "therefore", "these", "thesis", "they",
  "thing", "think", "third", "this", "those", "though", "thought", "three", "through", "thus",
  "time", "title", "to", "today", "together", "token", "tool", "top", "topic", "total", "toward",
  "trace", "track", "trade", "train", "training", "transfer", "transform", "tree", "trend", "trial",
  "trigger", "true", "trust", "try", "turn", "two", "type", "typeset", "typical", "under",
  "understand", "undo", "unit", "university", "unless", "unlike", "until", "up", "update", "upload",
  "upon", "upper", "url", "usage", "use", "useful", "user", "using", "usual", "valid", "validate",
  "value", "variable", "variance", "various", "vector", "verify", "version", "vertical", "very",
  "via", "view", "virtual", "visible", "visual", "volume", "wait", "walk", "want", "warn", "warning",
  "was", "watch", "way", "we", "weak", "web", "weight", "welcome", "well", "were", "what", "when",
  "where", "whether", "which", "while", "white", "who", "whole", "why", "wide", "width", "will",
  "win", "window", "with", "within", "without", "word", "work", "workflow", "workspace", "world",
  "worth", "would", "wrap", "write", "writer", "writing", "wrong", "year", "yes", "yet", "you",
  "your", "zero", "zip", "zoom",
  // Common LaTeX / computing terms so authors don't get noisy squiggles
  "latex", "tex", "bibtex", "pdf", "png", "jpg", "jpeg", "svg", "dpi", "tectonic", "overleaf",
  "synctex", "github", "windows", "linux", "macos", "http", "https", "api", "json", "sqlite",
  "unicode", "ascii", "utf", "lorem", "ipsum", "dolor", "sit", "amet", "consectetur",
]);

function isKnownWord(raw: string, customIgnore: Set<string>): boolean {
  const w = raw.toLowerCase();
  if (w.length <= 2) return true;
  if (CORE_WORDS.has(w) || customIgnore.has(w)) return true;
  // Simple English inflection stripping
  for (const suffix of ["s", "es", "ed", "ing", "ly", "er", "est", "tion", "ment", "ness", "able", "ity"]) {
    if (w.endsWith(suffix) && w.length - suffix.length >= 3) {
      const stem = w.slice(0, -suffix.length);
      if (CORE_WORDS.has(stem) || CORE_WORDS.has(`${stem}e`) || CORE_WORDS.has(`${stem}y`)) {
        return true;
      }
      if (suffix === "ing" || suffix === "ed") {
        // Double consonant e.g. running -> run, stopped -> stop
        if (stem.length >= 3 && stem[stem.length - 1] === stem[stem.length - 2]) {
          if (CORE_WORDS.has(stem.slice(0, -1))) return true;
        }
      }
    }
  }
  if (w.endsWith("ies") && w.length > 4) {
    if (CORE_WORDS.has(`${w.slice(0, -3)}y`)) return true;
  }
  return false;
}

export interface SpellIssue {
  from: number;
  to: number;
  word: string;
}

const SKIP_CMD_ARG = new Set([
  "begin", "end", "usepackage", "documentclass", "input", "include", "subfile",
  "includegraphics", "label", "ref", "eqref", "pageref", "autoref", "cref", "Cref",
  "cite", "citep", "citet", "autocite", "textcite", "parencite", "bibliography",
  "bibliographystyle", "url", "href", "texttt", "path", "newcommand", "renewcommand",
  "definecolor", "color", "textcolor", "geometry", "setlength", "pagestyle",
]);

export function findLatexSpellingIssues(
  source: string,
  customIgnoreList: string[] = [],
): SpellIssue[] {
  const custom = new Set(customIgnoreList.map((w) => w.toLowerCase()));
  const issues: SpellIssue[] = [];
  let inDisplayMath = false;
  let inInlineMath = false;
  let skipBraceArg = false;
  let braceDepth = 0;

  let i = 0;
  while (i < source.length) {
    const ch = source[i];
    // Comments run until end of line
    if (ch === "%" && (i === 0 || source[i - 1] !== "\\")) {
      while (i < source.length && source[i] !== "\n") i += 1;
      continue;
    }
    // Display math \[ ... \] or $$ ... $$
    if (ch === "\\" && (source[i + 1] === "[" || source[i + 1] === "(")) {
      inDisplayMath = true;
      i += 2;
      continue;
    }
    if (ch === "\\" && (source[i + 1] === "]" || source[i + 1] === ")")) {
      inDisplayMath = false;
      i += 2;
      continue;
    }
    if (ch === "$" && source[i + 1] === "$") {
      inDisplayMath = !inDisplayMath;
      i += 2;
      continue;
    }
    if (ch === "$" && (i === 0 || source[i - 1] !== "\\")) {
      inInlineMath = !inInlineMath;
      i += 1;
      continue;
    }
    if (inDisplayMath || inInlineMath) {
      i += 1;
      continue;
    }
    // Handle LaTeX commands
    if (ch === "\\") {
      let end = i + 1;
      while (end < source.length && /[A-Za-z*]/.test(source[end])) end += 1;
      const cmd = source.slice(i + 1, end).replace(/\*$/, "");
      if (SKIP_CMD_ARG.has(cmd)) {
        skipBraceArg = true;
        braceDepth = 0;
      }
      i = Math.max(end, i + 1);
      continue;
    }
    if (skipBraceArg) {
      if (ch === "[") {
        // Skip optional [...]
        while (i < source.length && source[i] !== "]") i += 1;
        i += 1;
        continue;
      }
      if (ch === "{") {
        braceDepth += 1;
        i += 1;
        continue;
      }
      if (ch === "}") {
        braceDepth -= 1;
        if (braceDepth <= 0) skipBraceArg = false;
        i += 1;
        continue;
      }
      if (braceDepth === 0 && !/\s/.test(ch)) {
        skipBraceArg = false;
      } else {
        i += 1;
        continue;
      }
    }
    // Match ASCII words
    if (/[A-Za-z]/.test(ch)) {
      let end = i + 1;
      while (end < source.length && /[A-Za-z]/.test(source[end])) end += 1;
      const word = source.slice(i, end);
      // Skip ALL-CAPS acronyms (e.g., IEEE, PDF, CPU) or CamelCase identifiers
      const isAcronym = word === word.toUpperCase() && word.length <= 6;
      const hasInnerUpper = /[a-z][A-Z]/.test(word);
      if (!isAcronym && !hasInnerUpper && !isKnownWord(word, custom)) {
        issues.push({ from: i, to: end, word });
      }
      i = end;
      continue;
    }
    i += 1;
  }

  return issues.slice(0, 200);
}
