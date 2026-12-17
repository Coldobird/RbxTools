import type { Download, SharedItem } from "./FastSendBridge";

/** The action a shared item's row offers. */
export type ItemAction = "download" | "pause" | "pausing" | "resume" | "show" | "stop-sharing";

/** What's happening to an item right now, shown by its row's arrow. */
export type ItemActivity = "downloading" | "uploading" | "checking" | "idle";

/**
 * Wording and numbers the page shows for one shared item and its download.
 * An item can be gone while its paused download stays listed.
 */
export class ItemView {
  /** `offline`: the group's list is out of reach, so a missing item may still be shared. */
  constructor(readonly item: SharedItem | null, readonly download: Download | null, private readonly offline = false) {}

  get id(): string {
    return this.item?.id ?? this.download!.item;
  }

  get name(): string {
    return this.item?.name ?? this.download!.name;
  }

  get isRunning(): boolean {
    return ["starting", "transferring", "pausing"].includes(this.download?.phase ?? "");
  }

  get action(): ItemAction | null {
    if (this.item?.mine) return "stop-sharing";
    switch (this.download?.phase) {
      case undefined: return "download";
      case "starting":
      // Only offered while listed: outside the group, a paused download can't resume yet.
      case "transferring": return this.item ? "pause" : null;
      case "pausing": return "pausing";
      case "done": return "show";
      default: return this.item ? "resume" : null;
    }
  }

  /** Who shares it, and how big it is. */
  get summary(): string {
    const owner = this.item ? (this.item.mine ? "You" : this.item.owner) : this.download!.owner;
    const total = this.item?.totalBytes ?? this.download!.totalBytes;
    const files = this.item?.fileCount ?? this.download!.fileCount;
    const parts = [owner];
    if (this.item?.folder) parts.push("Folder", `${files} ${files === 1 ? "file" : "files"}`);
    if (total > 0) parts.push(formatBytes(total));
    return parts.join(" · ");
  }

  get activity(): ItemActivity {
    if (this.item?.mine) return this.item.uploads ? "uploading" : "idle";
    if (this.download?.phase === "starting") return "checking";
    return this.download?.phase === "transferring" ? "downloading" : "idle";
  }

  /** What the row's arrow says on hover. */
  get activityLabel(): string {
    switch (this.activity) {
      case "checking": return "Checking saved parts";
      case "downloading": return "Downloading";
      case "uploading": return `${this.item!.uploads} downloading from you`;
      case "idle": return this.item?.mine ? "Shared by you" : this.state ?? "Not downloaded yet";
    }
  }

  /** How it ended up, shown at the row's right; what's happening now
   * shows in its arrow instead. */
  get state(): string | null {
    if (this.item?.mine) return null;
    switch (this.download?.phase) {
      case undefined:
      case "starting":
      case "transferring": return null;
      case "pausing": return "Pausing";
      case "paused": return this.item || this.offline ? "Paused" : "No longer shared";
      case "done": return "Downloaded";
      case "failed": return "Stopped";
    }
  }

  get percent(): number {
    if (!this.download) return 0;
    const { totalBytes, doneBytes, phase } = this.download;
    if (phase === "done") return 100;
    return totalBytes > 0 ? Math.min(100, (doneBytes / totalBytes) * 100) : 0;
  }

  /** Bytes and percent so far, for running and paused downloads. */
  get progress(): string | null {
    const download = this.download;
    if (!download || download.phase === "done" || download.totalBytes === 0) return null;
    const bytes = `${formatBytes(download.doneBytes)} of ${formatBytes(download.totalBytes)}`;
    return download.phase === "starting" ? bytes : `${bytes} · ${this.percent.toFixed(1)}%`;
  }

  get speed(): string | null {
    if (this.download?.phase !== "transferring") return null;
    return `${formatBytes(this.download.bytesPerSecond)}/s`;
  }

  get timeLeft(): string | null {
    if (this.download?.phase !== "transferring") return null;
    const { bytesPerSecond, totalBytes, doneBytes } = this.download;
    if (bytesPerSecond < 1) return "Estimating time left";
    return formatDuration((totalBytes - doneBytes) / bytesPerSecond);
  }

  get error(): string | null {
    if (this.download?.phase !== "failed") return null;
    const reason = this.download.error ?? "The download stopped.";
    return this.action === "resume" ? `${reason} Press Resume to get the rest.` : reason;
  }
}

/** Pairs each shared item with its download, then lists downloads whose item is gone. */
export function itemViews(items: readonly SharedItem[], downloads: readonly Download[], offline: boolean): ItemView[] {
  const views = items.map(item => new ItemView(item, downloads.find(d => d.item === item.id) ?? null));
  const orphans = downloads.filter(d => !items.some(i => i.id === d.item)).map(d => new ItemView(null, d, offline));
  return [...views, ...orphans];
}

export function formatBytes(bytes: number): string {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit++;
  }
  return `${value.toFixed(unit === 0 || value >= 100 ? 0 : 1)} ${units[unit]}`;
}

function formatDuration(seconds: number): string {
  if (seconds < 60) return `${Math.ceil(seconds)}s left`;
  const minutes = Math.ceil(seconds / 60);
  if (minutes < 60) return `${minutes} min left`;
  return `${Math.floor(minutes / 60)} h ${minutes % 60} min left`;
}
