import type { ErrorNotice } from "./AppState";
import { Timeout } from "./Timeout";

const VISIBLE_MS = 8_000;

/** The error toast's lifetime: shown errors clear themselves unless asked to stay. */
export class ErrorToast {
  private readonly expiry = new Timeout();

  constructor(private readonly display: (error: ErrorNotice | null) => void) {}

  /** Shows `error`, or clears the toast with `null`. */
  show(error: ErrorNotice | null, { stays = false } = {}): void {
    this.expiry.clear();
    this.display(error);
    if (error && !stays) this.expiry.start(VISIBLE_MS, () => this.display(null));
  }

  cancel(): void {
    this.expiry.clear();
  }
}
