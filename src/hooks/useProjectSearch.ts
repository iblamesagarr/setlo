import { useCallback, useState } from "react";
import { replaceInProject, searchProject } from "../project/api";
import type { SearchMatch } from "../project/types";

export function useProjectSearch(
  hasProject: boolean,
  saveAllDirtyTabs: () => Promise<boolean>,
  reloadOpenTabs: () => Promise<void>,
  setNotice: (msg: string | null) => void,
) {
  const [searchQuery, setSearchQuery] = useState("");
  const [replaceText, setReplaceText] = useState("");
  const [searchCaseSensitive, setSearchCaseSensitive] = useState(false);
  const [searchMatches, setSearchMatches] = useState<SearchMatch[]>([]);
  const [isSearching, setIsSearching] = useState(false);
  const [hasSearched, setHasSearched] = useState(false);

  const resetSearch = useCallback(() => {
    setSearchQuery("");
    setReplaceText("");
    setSearchMatches([]);
    setHasSearched(false);
  }, []);

  const runSearch = useCallback(async () => {
    if (!hasProject) return;
    const q = searchQuery.trim();
    if (!q) {
      setSearchMatches([]);
      setHasSearched(false);
      return;
    }
    setNotice(null);
    setIsSearching(true);
    try {
      await saveAllDirtyTabs();
      const hits = await searchProject(q, searchCaseSensitive);
      setSearchMatches(hits);
      setHasSearched(true);
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      setNotice(`Project search failed: ${message}`);
    } finally {
      setIsSearching(false);
    }
  }, [hasProject, searchQuery, searchCaseSensitive, saveAllDirtyTabs, setNotice]);

  const runReplaceAll = useCallback(async () => {
    if (!hasProject || !searchQuery) return;
    if (
      !window.confirm(
        `Replace all occurrences of "${searchQuery}" with "${replaceText}" across project text files?`,
      )
    ) {
      return;
    }
    setNotice(null);
    setIsSearching(true);
    try {
      await saveAllDirtyTabs();
      const summary = await replaceInProject(
        searchQuery,
        replaceText,
        searchCaseSensitive,
      );
      await reloadOpenTabs();
      setNotice(
        summary.replacements > 0
          ? `Replaced ${summary.replacements} occurrence(s) across ${summary.filesChanged} file(s).`
          : `No matches found for "${searchQuery}".`,
      );
      if (searchQuery.trim()) {
        const hits = await searchProject(searchQuery.trim(), searchCaseSensitive);
        setSearchMatches(hits);
        setHasSearched(true);
      }
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      setNotice(`Replace failed: ${message}`);
    } finally {
      setIsSearching(false);
    }
  }, [
    hasProject,
    searchQuery,
    replaceText,
    searchCaseSensitive,
    saveAllDirtyTabs,
    reloadOpenTabs,
    setNotice,
  ]);

  return {
    searchQuery,
    setSearchQuery,
    replaceText,
    setReplaceText,
    searchCaseSensitive,
    setSearchCaseSensitive,
    searchMatches,
    isSearching,
    hasSearched,
    resetSearch,
    runSearch,
    runReplaceAll,
  };
}
