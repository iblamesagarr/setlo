import { StreamLanguage } from "@codemirror/language";

export interface LatexState {
  mathMode: "none" | "inline" | "display" | "paren" | "bracket";
  expectEnvName: boolean;
}

export function createInitialLatexState(): LatexState {
  return { mathMode: "none", expectEnvName: false };
}

export type LatexToken =
  | "comment"
  | "keyword"
  | "meta"
  | "atom"
  | "string"
  | "number"
  | "brace"
  | "squareBracket"
  | "bracket"
  | "escape"
  | null;

const ENV_COMMANDS = new Set(["\\begin", "\\end"]);
const STRUCTURE_COMMANDS = new Set([
  "\\documentclass",
  "\\usepackage",
  "\\input",
  "\\include",
  "\\part",
  "\\chapter",
  "\\section",
  "\\subsection",
  "\\subsubsection",
  "\\paragraph",
  "\\bibliography",
  "\\bibliographystyle",
  "\\addbibresource",
]);

export interface TokenCursor {
  peek: () => string | void;
  next: () => string | void;
  eat: (match: string | RegExp | ((ch: string) => boolean)) => string | void;
  eatWhile: (match: string | RegExp | ((ch: string) => boolean)) => boolean;
  eatSpace: () => boolean;
  skipToEnd: () => void;
  match: (
    pattern: string | RegExp,
    consume?: boolean,
  ) => boolean | RegExpMatchArray | null;
  current: () => string;
}

export function scanLatexToken(
  stream: TokenCursor,
  state: LatexState,
): LatexToken {
  if (stream.eatSpace()) {
    return null;
  }

  const ch = stream.peek();

  if (ch === "%") {
    stream.skipToEnd();
    return "comment";
  }

  if (ch === "\\") {
    stream.next();
    const next = stream.peek();

    if (next === "(" && state.mathMode === "none") {
      stream.next();
      state.mathMode = "paren";
      return "string";
    }
    if (next === ")" && state.mathMode === "paren") {
      stream.next();
      state.mathMode = "none";
      return "string";
    }
    if (next === "[" && state.mathMode === "none") {
      stream.next();
      state.mathMode = "bracket";
      return "string";
    }
    if (next === "]" && state.mathMode === "bracket") {
      stream.next();
      state.mathMode = "none";
      return "string";
    }

    if (next && /[a-zA-Z@]/.test(next)) {
      stream.eatWhile(/[a-zA-Z@]/);
      stream.eat("*");
      const cmd = stream.current();
      if (ENV_COMMANDS.has(cmd)) {
        state.expectEnvName = true;
        return "meta";
      }
      if (STRUCTURE_COMMANDS.has(cmd)) {
        return "meta";
      }
      return state.mathMode !== "none" ? "string" : "keyword";
    }

    if (next) {
      stream.next();
      return "escape";
    }
    return "escape";
  }

  if (ch === "$") {
    if (stream.match("$$")) {
      state.mathMode = state.mathMode === "display" ? "none" : "display";
      return "string";
    }
    stream.next();
    state.mathMode = state.mathMode === "inline" ? "none" : "inline";
    return "string";
  }

  if (ch === "{" || ch === "}") {
    stream.next();
    if (ch === "}" && state.expectEnvName) {
      state.expectEnvName = false;
    }
    return "brace";
  }

  if (ch === "[" || ch === "]") {
    stream.next();
    return "squareBracket";
  }

  if (ch === "(" || ch === ")") {
    stream.next();
    return "bracket";
  }

  if (state.expectEnvName && /[a-zA-Z0-9*_-]/.test(ch ?? "")) {
    stream.eatWhile(/[a-zA-Z0-9*_-]/);
    return "atom";
  }

  if (ch && /[0-9]/.test(ch)) {
    stream.eatWhile(/[0-9.]/);
    return state.mathMode !== "none" ? "string" : "number";
  }

  if (state.mathMode !== "none") {
    stream.eatWhile(/[^\\${}[\]()%\s0-9]/);
    if (stream.current().length === 0) {
      stream.next();
    }
    return "string";
  }

  stream.eatWhile(/[^\\${}[\]()%\s0-9]/);
  if (stream.current().length === 0) {
    stream.next();
  }
  return null;
}

export const latexLanguage = StreamLanguage.define<LatexState>({
  name: "setlo-latex",
  startState: createInitialLatexState,
  copyState: (state) => ({ ...state }),
  token: scanLatexToken,
  languageData: {
    commentTokens: { line: "%" },
    closeBrackets: { brackets: ["{", "[", "("] },
  },
});

export interface SimpleTokenSpan {
  text: string;
  token: LatexToken;
}

type CharMatcher = string | RegExp | ((ch: string) => boolean);

/** Pure line tokenizer helper for unit testing outside CodeMirror views. */
export function tokenizeLatexLine(
  line: string,
  state: LatexState = createInitialLatexState(),
): SimpleTokenSpan[] {
  let pos = 0;
  let start = 0;
  const spans: SimpleTokenSpan[] = [];

  const testChar = (c: string, match: CharMatcher): boolean =>
    typeof match === "string"
      ? c === match
      : match instanceof RegExp
        ? match.test(c)
        : match(c);

  const stream = {
    peek: (): string | undefined => (pos < line.length ? line[pos] : undefined),
    next: (): string | undefined => (pos < line.length ? line[pos++] : undefined),
    eatWhile: (match: CharMatcher): boolean => {
      const before = pos;
      while (pos < line.length && testChar(line[pos], match)) {
        pos += 1;
      }
      return pos > before;
    },
    eat: (match: CharMatcher): string | undefined => {
      const c = line[pos];
      if (!c || !testChar(c, match)) return undefined;
      pos += 1;
      return c;
    },
    eatSpace: (): boolean => {
      const before = pos;
      while (pos < line.length && /\s/.test(line[pos])) {
        pos += 1;
      }
      return pos > before;
    },
    skipToEnd: (): void => {
      pos = line.length;
    },
    match: (pattern: string | RegExp, consume = true): boolean | RegExpMatchArray | null => {
      if (typeof pattern === "string") {
        if (line.startsWith(pattern, pos)) {
          if (consume) pos += pattern.length;
          return true;
        }
        return false;
      }
      const res = pattern.exec(line.slice(pos));
      if (!res || res.index !== 0) return null;
      if (consume) pos += res[0].length;
      return res;
    },
    current: (): string => line.slice(start, pos),
  };

  while (pos < line.length) {
    start = pos;
    const token = scanLatexToken(stream, state);
    if (pos === start) {
      pos += 1;
    }
    spans.push({ text: line.slice(start, pos), token });
  }

  return spans;
}
