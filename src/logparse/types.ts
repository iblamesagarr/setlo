export type DiagnosticSeverity = "error" | "warning" | "info";

export interface FixAction {
  kind: string;
  label: string;
  target: string | null;
  replacement: string | null;
}

export interface LogCard {
  ruleId: string;
  severity: DiagnosticSeverity;
  title: string;
  detail: string;
  explanation: string;
  suggestion: string;
  file: string | null;
  line: number | null;
  fix: FixAction | null;
}
