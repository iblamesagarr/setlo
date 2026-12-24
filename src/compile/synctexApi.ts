import { invoke } from "@tauri-apps/api/core";

export interface BackwardJumpResult {
  file: string;
  line: number;
}

export interface ForwardJumpResult {
  page: number;
  xPt: number;
  yPt: number;
  widthPt: number;
  heightPt: number;
}

export async function synctexBackward(
  page: number,
  xPt: number,
  yPt: number,
): Promise<BackwardJumpResult | null> {
  return invoke<BackwardJumpResult | null>("synctex_backward", {
    page,
    xPt,
    yPt,
  });
}

export async function synctexForward(
  relFile: string,
  line: number,
): Promise<ForwardJumpResult | null> {
  return invoke<ForwardJumpResult | null>("synctex_forward", {
    relFile,
    line,
  });
}
