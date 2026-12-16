import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { DesktopError } from "../../platform/DesktopError";

export type FastSendDirection = "send" | "receive";
export type FastSendPhase = "idle" | "waiting" | "connecting" | "transferring" | "done" | "failed" | "cancelled";

/** The backend's view of the current or last transfer. */
export interface FastSendStatus {
  readonly phase: FastSendPhase;
  readonly direction: FastSendDirection | null;
  /** The code to share, while this computer waits for the other. */
  readonly code: string | null;
  readonly totalBytes: number;
  readonly doneBytes: number;
  readonly bytesPerSecond: number;
  readonly fileCount: number;
  readonly peer: string | null;
  readonly error: string | null;
}

export type FastSendPlan =
  | { readonly direction: "send"; readonly paths: readonly string[] }
  | { readonly direction: "receive"; readonly folder: string };

export const IDLE_STATUS: FastSendStatus = {
  phase: "idle", direction: null, code: null, totalBytes: 0, doneBytes: 0,
  bytesPerSecond: 0, fileCount: 0, peer: null, error: null,
};

/**
 * Fast Send's door to the computer: its four commands and the file pickers.
 * Outside the live desktop app it reads an idle transfer and changes nothing.
 */
export class FastSendBridge {
  constructor(private readonly liveCheck: () => boolean) {}

  get isLive(): boolean {
    return this.liveCheck();
  }

  async status(): Promise<FastSendStatus> {
    if (!this.isLive) return IDLE_STATUS;
    return this.call("fast_send_status");
  }

  host(plan: FastSendPlan): Promise<FastSendStatus> {
    return this.call("fast_send_host", { plan });
  }

  join(plan: FastSendPlan, code: string): Promise<FastSendStatus> {
    return this.call("fast_send_join", { plan, code });
  }

  cancel(): Promise<FastSendStatus> {
    return this.call("fast_send_cancel");
  }

  async chooseFiles(): Promise<string[]> {
    this.requireLive();
    const picked = await open({ multiple: true, directory: false, title: "Choose files to send" });
    return picked ?? [];
  }

  async chooseFolder(title: string): Promise<string | null> {
    this.requireLive();
    return await open({ multiple: false, directory: true, title });
  }

  private requireLive(): void {
    if (!this.isLive) throw new DesktopError("failed", "Fast Send works in the installed desktop app.");
  }

  private async call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
    this.requireLive();
    try {
      return await invoke<T>(command, args);
    } catch (error) {
      throw DesktopError.from(error);
    }
  }
}
