import { invoke } from "@tauri-apps/api/core";

export interface RuntimeInfo {
  version: string;
  platform: string;
  architecture: string;
}

export function getRuntimeInfo(): Promise<RuntimeInfo> {
  return invoke<RuntimeInfo>("runtime_info");
}
