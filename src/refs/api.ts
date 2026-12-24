import { invoke } from "@tauri-apps/api/core";
import type { ReferenceAudit } from "./types";

export async function auditReferences(): Promise<ReferenceAudit> {
  return invoke<ReferenceAudit>("audit_references");
}

export async function lookupDoiBibtex(doi: string): Promise<string> {
  return invoke<string>("lookup_doi_bibtex", { doi });
}

export async function lookupArxivBibtex(arxivId: string): Promise<string> {
  return invoke<string>("lookup_arxiv_bibtex", { arxivId });
}

export async function lookupIsbnBibtex(isbn: string): Promise<string> {
  return invoke<string>("lookup_isbn_bibtex", { isbn });
}

export async function formatBibFile(bibFile: string): Promise<string> {
  return invoke<string>("format_bib_file", { bibFile });
}

export async function appendBibEntry(
  bibFile: string,
  entryBibtex: string,
): Promise<string> {
  return invoke<string>("append_bib_entry", { bibFile, entryBibtex });
}
