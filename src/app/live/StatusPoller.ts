import type { SteamStatus } from "../../domain/SteamStatus";

export interface StatusPollerOptions {
  read: () => Promise<SteamStatus>;
  /** False while an action runs or the window is hidden. */
  canPoll: () => boolean;
  /** True while nobody uses the window, which makes readings rarer. */
  isIdle: () => boolean;
  /** Bumped by every action, so readings that started before it are dropped. */
  generation: () => number;
  onStatus: (status: SteamStatus) => void;
  onError: (error: unknown) => void;
}

/** Every reading starts a helper process, which costs a game CPU time. */
const INTERVAL_MS = 3_000;
const IDLE_INTERVAL_MS = 10_000;

/**
 * Reads Steam's status on an interval, a longer one while the window is idle.
 * The next read is scheduled only after the previous one settles, so slow
 * native calls never pile up.
 */
export class StatusPoller {
  private active = false;
  private pending = false;
  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor(private readonly options: StatusPollerOptions) {}

  /** Reads now, then keeps reading every interval until stopped. */
  start(): void {
    this.active = true;
    void this.refresh();
  }

  /** Reads now, unless a read is already in flight. */
  async refresh(): Promise<void> {
    if (!this.active || this.pending) return;
    clearTimeout(this.timer);
    if (!this.options.canPoll()) {
      this.scheduleNext();
      return;
    }
    this.pending = true;
    const generation = this.options.generation();
    const stillCurrent = () => this.active && generation === this.options.generation() && this.options.canPoll();
    try {
      const next = await this.options.read();
      if (stillCurrent()) this.options.onStatus(next);
    } catch (error) {
      if (stillCurrent()) this.options.onError(error);
    } finally {
      this.pending = false;
      this.scheduleNext();
    }
  }

  stop(): void {
    this.active = false;
    clearTimeout(this.timer);
  }

  private scheduleNext(): void {
    if (!this.active) return;
    const interval = this.options.isIdle() ? IDLE_INTERVAL_MS : INTERVAL_MS;
    this.timer = setTimeout(() => void this.refresh(), interval);
  }
}
