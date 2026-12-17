import type { AppState, ErrorNotice, Notice } from "../AppState";
import type { AppAbout } from "./AppAbout";
import { StateView } from "./StateView";
import { UpdateView } from "./UpdateView";

/** What the error and notice toasts show. */
export class ToastView extends StateView {
  readonly update: UpdateView;

  constructor(state: AppState, private readonly about: AppAbout) {
    super(state);
    this.update = new UpdateView(state);
  }

  get error(): ErrorNotice | null {
    return this.state.error;
  }

  get notice(): Notice | null {
    return this.state.notice;
  }

  /** Desktop and test-view errors come from the system; browser-preview ones explain the preview. */
  get isSystemError(): boolean {
    return this.about.isDesktop || this.state.testView;
  }

  /** The error is fixed by restarting Steam, and a restart can start now. */
  get showsRestartButton(): boolean {
    return !!this.error?.offersSteamRestart;
  }

  get canRestart(): boolean {
    return this.state.running.canStart("restart");
  }

  get showsUpdateButton(): boolean {
    return !!this.notice?.offersUpdate && this.update.version !== null;
  }
}
