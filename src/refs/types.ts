export interface BibEntry {
  key: string;
  entryType: string;
  title: string;
  author: string;
  year: string;
  doi: string;
  file: string;
  raw: string;
}

export interface DuplicateGroup {
  reason: string;
  keys: string[];
}

export interface ReferenceAudit {
  bibFiles: string[];
  entries: BibEntry[];
  duplicates: DuplicateGroup[];
  unusedKeys: string[];
  missingKeys: string[];
}
