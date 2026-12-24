import { invoke } from "@tauri-apps/api/core";
import type { CheckProfile, CheckReport } from "./types";

export async function getDefaultCheckProfiles(): Promise<CheckProfile[]> {
  return invoke<CheckProfile[]>("default_check_profiles");
}

export async function loadCheckProfiles(): Promise<CheckProfile[]> {
  return invoke<CheckProfile[]>("load_check_profiles");
}

export async function saveCustomCheckProfile(
  profile: CheckProfile,
): Promise<CheckProfile[]> {
  return invoke<CheckProfile[]>("save_custom_check_profile", { profile });
}

export async function runSubmissionCheck(
  profile: CheckProfile,
): Promise<CheckReport> {
  return invoke<CheckReport>("run_submission_check", { profile });
}
