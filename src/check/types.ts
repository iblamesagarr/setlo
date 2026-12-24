export type CheckStatus = "pass" | "warn" | "fail";
export type PaperSizeTarget = "any" | "a4" | "letter";

export interface CheckProfile {
  id: string;
  name: string;
  maxPages: number;
  paperSize: PaperSizeTarget;
  minMarginMm: number;
  minImageDpi: number;
  maxOverfullPt: number;
  warnUnusedFigures: boolean;
}

export interface CheckItem {
  id: string;
  label: string;
  status: CheckStatus;
  summary: string;
  details: string[];
  file: string | null;
  line: number | null;
}

export interface CheckReport {
  profileName: string;
  passCount: number;
  warnCount: number;
  failCount: number;
  items: CheckItem[];
}
