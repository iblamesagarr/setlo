import { useCallback, useEffect, useState } from "react";
import {
  loadAppSettings,
  loadProjectSettings,
  recordRecentProject,
  saveLastSession,
  saveProjectSettings,
} from "../project/api";
import type {
  AppSettings,
  LastSession,
  ProjectSettings,
  RecentProject,
} from "../project/types";

export function useAppSettings() {
  const [recentProjects, setRecentProjects] = useState<RecentProject[]>([]);
  const [loadedSettings, setLoadedSettings] = useState<AppSettings | null>(null);

  useEffect(() => {
    loadAppSettings()
      .then((settings) => {
        setLoadedSettings(settings);
        setRecentProjects(settings.recentProjects);
      })
      .catch(() => {
        // Ignore outside Tauri runtime.
      });
  }, []);

  const trackRecentProject = useCallback(async (path: string, name: string) => {
    try {
      const updated = await recordRecentProject(path, name);
      setRecentProjects(updated.recentProjects);
    } catch {
      // Ignore persistence errors.
    }
  }, []);

  const persistSession = useCallback(async (session: LastSession) => {
    try {
      await saveLastSession(session);
    } catch {
      // Ignore persistence errors.
    }
  }, []);

  const readPerProjectSettings = useCallback(async (): Promise<ProjectSettings | null> => {
    try {
      return await loadProjectSettings();
    } catch {
      return null;
    }
  }, []);

  const writePerProjectSettings = useCallback(async (settings: ProjectSettings) => {
    try {
      await saveProjectSettings(settings);
    } catch {
      // Ignore persistence errors.
    }
  }, []);

  return {
    recentProjects,
    initialSession: loadedSettings?.lastSession ?? null,
    trackRecentProject,
    persistSession,
    readPerProjectSettings,
    writePerProjectSettings,
  };
}
