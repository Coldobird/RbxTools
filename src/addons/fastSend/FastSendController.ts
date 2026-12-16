import { Store } from "../../app/Store";
import { DesktopError } from "../../platform/DesktopError";
import { IDLE_STATUS, type FastSendBridge, type FastSendDirection, type FastSendPlan, type FastSendStatus } from "./FastSendBridge";

const POLL_MS = 500;
const COPIED_MS = 2_000;

export interface FastSendState {
  readonly direction: FastSendDirection;
  /** Files and folders chosen to send. */
  readonly paths: readonly string[];
  /** Folder to save received files in. */
  readonly folder: string | null;
  readonly codeInput: string;
  readonly status: FastSendStatus;
  readonly error: string | null;
  /** A host or join request is on its way to the backend. */
  readonly starting: boolean;
  readonly copied: boolean;
}

/**
 * Owns the Fast Send page: what to send or where to save, the code, and the
 * running transfer's status, polled while the page is open.
 */
export class FastSendController {
  private readonly store = new Store<FastSendState>({
    direction: "send", paths: [], folder: null, codeInput: "",
    status: IDLE_STATUS, error: null, starting: false, copied: false,
  });
  private poll: ReturnType<typeof setInterval> | null = null;
  private copiedTimer: ReturnType<typeof setTimeout> | null = null;

  constructor(private readonly bridge: FastSendBridge) {}

  readonly subscribe = (listener: () => void): (() => void) => this.store.subscribe(listener);
  readonly getSnapshot = (): FastSendState => this.store.getSnapshot();

  get isLive(): boolean {
    return this.bridge.isLive;
  }

  private get state(): FastSendState {
    return this.store.getSnapshot();
  }

  start(): void {
    this.stop();
    void this.refresh();
    this.poll = setInterval(() => void this.refresh(), POLL_MS);
  }

  stop(): void {
    if (this.poll) clearInterval(this.poll);
    this.poll = null;
  }

  setDirection(direction: FastSendDirection): void {
    if (!this.isBusy) this.store.update({ direction, error: null });
  }

  setCodeInput(codeInput: string): void {
    this.store.update({ codeInput, error: null });
  }

  async chooseFiles(): Promise<void> {
    await this.attempt(async () => {
      const files = await this.bridge.chooseFiles();
      if (files.length) this.addPaths(files);
    });
  }

  async chooseSendFolder(): Promise<void> {
    await this.attempt(async () => {
      const folder = await this.bridge.chooseFolder("Choose a folder to send");
      if (folder) this.addPaths([folder]);
    });
  }

  clearPaths(): void {
    this.store.update({ paths: [] });
  }

  async chooseSaveFolder(): Promise<void> {
    await this.attempt(async () => {
      const folder = await this.bridge.chooseFolder("Choose where to save the files");
      if (folder) this.store.update({ folder });
    });
  }

  /** Makes a code for the other person to enter. */
  async makeCode(): Promise<void> {
    const plan = this.plan();
    if (plan) await this.begin(() => this.bridge.host(plan));
  }

  /** Connects with the other person's code. */
  async enterCode(): Promise<void> {
    const plan = this.plan();
    const code = this.state.codeInput.trim();
    if (!plan) return;
    if (!code) {
      this.store.update({ error: "Paste the code the other person sent you." });
      return;
    }
    await this.begin(() => this.bridge.join(plan, code));
  }

  /** Stops a running transfer, or clears a finished one. */
  async cancel(): Promise<void> {
    await this.attempt(async () => this.store.update({ status: await this.bridge.cancel() }));
  }

  async copyCode(): Promise<void> {
    const code = this.state.status.code;
    if (!code) return;
    await navigator.clipboard.writeText(code);
    this.store.update({ copied: true });
    if (this.copiedTimer) clearTimeout(this.copiedTimer);
    this.copiedTimer = setTimeout(() => this.store.update({ copied: false }), COPIED_MS);
  }

  get isBusy(): boolean {
    const phase = this.state.status.phase;
    return this.state.starting || phase === "waiting" || phase === "connecting" || phase === "transferring";
  }

  get canStart(): boolean {
    if (this.isBusy || !this.isLive) return false;
    return this.state.direction === "send" ? this.state.paths.length > 0 : this.state.folder !== null;
  }

  private addPaths(paths: string[]): void {
    this.store.update({ paths: [...new Set([...this.state.paths, ...paths])], error: null });
  }

  private plan(): FastSendPlan | null {
    const { direction, paths, folder } = this.state;
    if (direction === "send") {
      if (paths.length) return { direction, paths };
      this.store.update({ error: "Choose files or a folder to send first." });
    } else {
      if (folder) return { direction, folder };
      this.store.update({ error: "Choose where to save the files first." });
    }
    return null;
  }

  private async begin(request: () => Promise<FastSendStatus>): Promise<void> {
    this.store.update({ starting: true, error: null });
    try {
      this.store.update({ status: await request() });
    } catch (error) {
      this.store.update({ error: DesktopError.from(error).message });
    } finally {
      this.store.update({ starting: false });
    }
  }

  private async refresh(): Promise<void> {
    try {
      const status = await this.bridge.status();
      const direction = status.direction ?? this.state.direction;
      this.store.update({ status, direction });
    } catch {
      // A missed reading is replaced by the next one.
    }
  }

  private async attempt(work: () => Promise<void>): Promise<void> {
    try {
      await work();
    } catch (error) {
      this.store.update({ error: DesktopError.from(error).message });
    }
  }
}
