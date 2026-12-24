import { invoke } from "@tauri-apps/api/core";
import type { SnapshotComparison, SnapshotSummary } from "./types";

export async function listSnapshots(): Promise<SnapshotSummary[]> {
  return invoke<SnapshotSummary[]>("list_snapshots");
}

export async function compareSnapshots(
  olderId: string,
  newerId: string,
): Promise<SnapshotComparison> {
  return invoke<SnapshotComparison>("compare_snapshots", { olderId, newerId });
}

export async function restoreSnapshot(snapshotId: string): Promise<number> {
  return invoke<number>("restore_snapshot", { snapshotId });
}

export async function readSnapshotPdf(snapshotId: string): Promise<Uint8Array> {
  const bytes = await invoke<ArrayBuffer>("read_snapshot_pdf", { snapshotId });
  return new Uint8Array(bytes);
}
