import type { FastSendState } from "./FastSendController";

/** Wording and numbers the Fast Send page shows for a state. */
export class FastSendView {
  constructor(private readonly state: FastSendState) {}

  get status() {
    return this.state.status;
  }

  get hasTransfer(): boolean {
    return this.status.phase !== "idle";
  }

  get isRunning(): boolean {
    return ["waiting", "connecting", "transferring"].includes(this.status.phase);
  }

  get percent(): number {
    const { totalBytes, doneBytes } = this.status;
    if (this.status.phase === "done") return 100;
    return totalBytes > 0 ? Math.min(100, (doneBytes / totalBytes) * 100) : 0;
  }

  get heading(): string {
    const sending = this.status.direction === "send";
    switch (this.status.phase) {
      case "waiting": return "Waiting for the other computer";
      case "connecting": return "Connecting";
      case "transferring": return sending ? "Sending" : "Receiving";
      case "done": return sending ? "Sent" : "Received";
      case "failed": return "Transfer stopped";
      case "cancelled": return "Cancelled";
      default: return "";
    }
  }

  get detail(): string {
    const { phase, doneBytes, totalBytes, fileCount, error } = this.status;
    if (phase === "failed") return error ?? "Something went wrong.";
    if (phase === "waiting") return "Send them the code below. The transfer starts as soon as they enter it.";
    if (phase === "connecting") return "Opening 9 encrypted connections over IPv6.";
    if (phase === "cancelled") return "Start again with the same files and folder to resume.";
    const files = `${fileCount} ${fileCount === 1 ? "file" : "files"}`;
    return `${formatBytes(doneBytes)} of ${formatBytes(totalBytes)} · ${files}`;
  }

  get speed(): string | null {
    if (this.status.phase !== "transferring") return null;
    return `${formatBytes(this.status.bytesPerSecond)}/s`;
  }

  get timeLeft(): string | null {
    const { phase, bytesPerSecond, totalBytes, doneBytes } = this.status;
    if (phase !== "transferring" || bytesPerSecond < 1) return null;
    return formatDuration((totalBytes - doneBytes) / bytesPerSecond);
  }

  get pathSummary(): string {
    const { paths } = this.state;
    if (!paths.length) return "Nothing chosen yet.";
    const first = fileName(paths[0]);
    return paths.length === 1 ? first : `${first} and ${paths.length - 1} more`;
  }

  get folderSummary(): string {
    return this.state.folder ?? "No folder chosen yet.";
  }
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

function fileName(path: string): string {
  return path.split(/[\\/]/).filter(Boolean).pop() ?? path;
}
