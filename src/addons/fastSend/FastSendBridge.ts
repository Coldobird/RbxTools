import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { DesktopError } from "../../platform/DesktopError";

export type GroupPhase = "connecting" | "connected" | "failed";
export type DownloadPhase = "starting" | "transferring" | "pausing" | "paused" | "done" | "failed";

export interface SavedGroup {
  readonly id: string;
  readonly name: string;
}

export interface GroupMember {
  readonly id: number;
  readonly name: string;
  readonly you: boolean;
}

export interface SharedItem {
  readonly id: string;
  readonly name: string;
  readonly owner: string;
  readonly totalBytes: number;
  readonly fileCount: number;
  readonly folder: boolean;
  readonly mine: boolean;
  /** Members downloading it from you, for your own items. */
  readonly uploads: number;
}

export interface GroupStatus {
  readonly id: string;
  readonly name: string;
  readonly code: string;
  readonly phase: GroupPhase;
  readonly error: string | null;
  /** Downloads from you running now. */
  readonly uploads: number;
  readonly members: readonly GroupMember[];
  /** Names of members seen here before who aren't online now. */
  readonly offline: readonly string[];
  readonly items: readonly SharedItem[];
}

export interface Download {
  readonly item: string;
  readonly name: string;
  readonly owner: string;
  readonly phase: DownloadPhase;
  readonly totalBytes: number;
  readonly doneBytes: number;
  readonly bytesPerSecond: number;
  readonly fileCount: number;
  readonly error: string | null;
}

/** The backend's view of your groups and downloads. */
export interface FastSendStatus {
  /** Your name in every group: the one you chose, else this computer's. */
  readonly name: string;
  readonly saveFolder: string;
  readonly groups: readonly SavedGroup[];
  /** The group you're in, or the one that just ended on its own. */
  readonly group: GroupStatus | null;
  /** Downloads in the current group, newest first. */
  readonly downloads: readonly Download[];
}

export const IDLE_STATUS: FastSendStatus = { name: "", saveFolder: "", groups: [], group: null, downloads: [] };

/**
 * LoadShare's door to the computer: its commands and the file pickers.
 * Outside the live desktop app it reads no groups and changes nothing.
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

  setName(name: string): Promise<FastSendStatus> {
    return this.call("fast_send_set_name", { name });
  }

  createGroup(name: string): Promise<FastSendStatus> {
    return this.call("fast_send_create_group", { name });
  }

  join(code: string): Promise<FastSendStatus> {
    return this.call("fast_send_join", { code });
  }

  connect(id: string): Promise<FastSendStatus> {
    return this.call("fast_send_connect", { id });
  }

  disconnect(): Promise<FastSendStatus> {
    return this.call("fast_send_disconnect");
  }

  forgetGroup(id: string): Promise<FastSendStatus> {
    return this.call("fast_send_forget_group", { id });
  }

  share(paths: readonly string[]): Promise<FastSendStatus> {
    return this.call("fast_send_share", { paths });
  }

  unshare(id: string): Promise<FastSendStatus> {
    return this.call("fast_send_unshare", { id });
  }

  download(item: string): Promise<FastSendStatus> {
    return this.call("fast_send_download", { item });
  }

  pause(item: string): Promise<FastSendStatus> {
    return this.call("fast_send_pause", { item });
  }

  setSaveFolder(folder: string): Promise<FastSendStatus> {
    return this.call("fast_send_set_save_folder", { folder });
  }

  openSaveFolder(): Promise<void> {
    return this.call("fast_send_open_save_folder");
  }

  showDownload(item: string): Promise<void> {
    return this.call("fast_send_show_download", { item });
  }

  async chooseFiles(): Promise<string[]> {
    this.requireLive();
    const picked = await open({ multiple: true, directory: false, title: "Choose files to share" });
    return picked ?? [];
  }

  async chooseFolder(title: string): Promise<string | null> {
    this.requireLive();
    return await open({ multiple: false, directory: true, title });
  }

  private requireLive(): void {
    if (!this.isLive) throw new DesktopError("failed", "LoadShare works in the installed desktop app.");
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
