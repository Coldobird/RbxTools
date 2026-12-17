import { Store } from "../../app/Store";
import { DesktopError } from "../../platform/DesktopError";
import { IDLE_STATUS, type FastSendBridge, type FastSendStatus, type SharedItem } from "./FastSendBridge";

const POLL_MS = 500;
const COPIED_MS = 2_000;
const CODE_PREFIX = "rbx3-";
/** `rbx3-` and 46 characters: a member's address, port and the group secret. */
const WHOLE_CODE = /^rbx3-[A-Za-z0-9_-]{46}$/;

/** What the page shows when you're not inside a group. */
export type FastSendForm = "groups" | "create" | "join";

/** A step that needs a yes first, because it interrupts someone. */
export interface FastSendConfirm {
  readonly title: string;
  readonly message: string;
  readonly yes: string;
  readonly no: string;
  readonly run: () => Promise<void>;
}

export interface FastSendState {
  readonly status: FastSendStatus;
  readonly form: FastSendForm;
  readonly groupName: string;
  /** Your name as typed in settings, until it's saved. */
  readonly nameInput: string | null;
  readonly codeInput: string;
  /** What's wrong with the form, shown under the field it belongs to. */
  readonly hints: { readonly groupName?: string; readonly name?: string; readonly code?: string };
  readonly error: string | null;
  /** A request is on its way to the backend. */
  readonly busy: boolean;
  readonly copied: boolean;
  readonly confirm: FastSendConfirm | null;
}

/**
 * Owns the LoadShare page: your saved groups, the one you're in, what you
 * share and what you download. Polls the backend while the page is open.
 */
export class FastSendController {
  private readonly store = new Store<FastSendState>({
    status: IDLE_STATUS, form: "groups", groupName: "", nameInput: null, codeInput: "",
    hints: {}, error: null, busy: false, copied: false, confirm: null,
  });
  private poll: ReturnType<typeof setInterval> | null = null;
  private copiedTimer: ReturnType<typeof setTimeout> | null = null;
  /** Counts statuses from commands, so a poll that started earlier is dropped. */
  private statusVersion = 0;
  /** Requests still running; the page is busy until all are done. */
  private pending = 0;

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

  /** The name field's text: what you typed, else your name. */
  get nameText(): string {
    return this.state.nameInput ?? this.state.status.name;
  }

  /** Reads the status once, for settings shown while the page is closed. */
  async load(): Promise<void> {
    await this.refresh();
  }

  showForm(form: FastSendForm): void {
    this.store.update({ form, hints: {}, error: null });
  }

  setGroupName(groupName: string): void {
    this.store.update({ groupName, hints: { ...this.state.hints, groupName: undefined } });
  }

  setName(name: string): void {
    this.store.update({ nameInput: name, hints: { ...this.state.hints, name: undefined } });
  }

  setCodeInput(text: string): void {
    this.store.update({ codeInput: text, hints: { ...this.state.hints, code: codeHint(clean(text)) ?? undefined } });
  }

  /** Saves the name you typed; groups you open from now on use it. */
  async saveName(): Promise<void> {
    const name = this.state.nameInput?.trim();
    if (name === undefined) return;
    if (!name) return this.store.update({ hints: { ...this.state.hints, name: "Choose the name the others see." } });
    if (name === this.state.status.name) return this.store.update({ nameInput: null });
    try {
      const status = await this.bridge.setName(name);
      this.statusVersion++;
      this.store.update({ status, nameInput: null });
    } catch (error) {
      this.store.update({ hints: { ...this.state.hints, name: DesktopError.from(error).message } });
    }
  }

  async createGroup(): Promise<void> {
    const groupName = this.state.groupName.trim();
    if (!groupName) return this.store.update({ hints: { groupName: "Give the group a name." } });
    if (await this.request(() => this.bridge.createGroup(groupName))) {
      this.store.update({ groupName: "", form: "groups", copied: false });
    }
  }

  async join(): Promise<void> {
    const code = clean(this.state.codeInput);
    const hint = code ? codeHint(code) : "Paste the group code.";
    if (hint) return this.store.update({ hints: { code: hint } });
    if (await this.request(() => this.bridge.join(code))) {
      // A failed join isn't saved, so the code stays to try again.
      const joined = this.state.status.group?.phase === "connected";
      this.store.update({ ...(joined && { codeInput: "", form: "groups" as const }), copied: false });
    }
  }

  async connect(id: string): Promise<void> {
    if (await this.request(() => this.bridge.connect(id))) this.store.update({ copied: false });
  }

  /** Leaves the group, asking first when that would interrupt someone. */
  async disconnect(): Promise<void> {
    const leave = async () => {
      if (await this.request(() => this.bridge.disconnect())) this.store.update({ copied: false });
    };
    const { group } = this.state.status;
    const effects = this.leaveEffects();
    if (!group || !effects) return leave();
    this.ask({ title: `Leave ${group.name}?`, message: effects, yes: "Leave", no: "Stay here", run: leave });
  }

  forgetGroup(id: string): void {
    const group = this.state.status.groups.find(g => g.id === id);
    if (!group) return;
    this.ask({
      title: "Forget group?",
      message: `${group.name} leaves your saved groups. You can join again with a code from anyone in it.`,
      yes: "Forget", no: "Keep it",
      run: async () => { await this.request(() => this.bridge.forgetGroup(id)); },
    });
  }

  async shareFiles(): Promise<void> {
    await this.attempt(async () => {
      const files = await this.bridge.chooseFiles();
      if (files.length) await this.request(() => this.bridge.share(files));
    });
  }

  async shareFolder(): Promise<void> {
    await this.attempt(async () => {
      const folder = await this.bridge.chooseFolder("Choose a folder to share");
      if (folder) await this.request(() => this.bridge.share([folder]));
    });
  }

  async unshare(item: SharedItem): Promise<void> {
    const stop = async () => { await this.request(() => this.bridge.unshare(item.id)); };
    if (item.uploads === 0) return stop();
    const people = item.uploads === 1 ? "Someone is" : `${item.uploads} people are`;
    this.ask({
      title: "Stop sharing?",
      message: `${people} downloading ${item.name}. Their downloads stop. They keep the parts they received.`,
      yes: "Stop sharing", no: "Keep sharing", run: stop,
    });
  }

  async download(item: string): Promise<void> {
    await this.request(() => this.bridge.download(item));
  }

  async pause(item: string): Promise<void> {
    await this.request(() => this.bridge.pause(item));
  }

  async changeSaveFolder(): Promise<void> {
    await this.attempt(async () => {
      const folder = await this.bridge.chooseFolder("Choose where to save downloads");
      if (folder) await this.request(() => this.bridge.setSaveFolder(folder));
    });
  }

  /** Opens the folder a finished download is in. */
  async showDownload(item: string): Promise<void> {
    await this.attempt(() => this.bridge.showDownload(item));
  }

  async openSaveFolder(): Promise<void> {
    await this.attempt(() => this.bridge.openSaveFolder());
  }

  async copyCode(): Promise<void> {
    const code = this.state.status.group!.code;
    try {
      await navigator.clipboard.writeText(code);
    } catch {
      this.store.update({ copied: false, error: `Couldn't copy automatically. Select the code below and press Ctrl+C.\n${code}` });
      return;
    }
    this.store.update({ copied: true, error: null });
    if (this.copiedTimer) clearTimeout(this.copiedTimer);
    this.copiedTimer = setTimeout(() => this.store.update({ copied: false }), COPIED_MS);
  }

  async answer(yes: boolean): Promise<void> {
    const confirm = this.state.confirm;
    this.store.update({ confirm: null });
    if (yes && confirm) await confirm.run();
  }

  /** What leaving the current group interrupts, or null if nothing. */
  private leaveEffects(): string | null {
    const { group, downloads } = this.state.status;
    if (!group) return null;
    const downloading = downloads.filter(d => d.phase === "starting" || d.phase === "transferring").length;
    const effects = [
      downloading ? `Your ${downloading === 1 ? "download pauses" : `${downloading} downloads pause`}; resume later to get the rest.` : null,
      group.uploads ? "Downloads from you stop, and what you share stops being shared." : null,
    ].filter(Boolean);
    return effects.length ? effects.join(" ") : null;
  }

  private ask(confirm: FastSendConfirm): void {
    this.store.update({ confirm });
  }

  /** Runs a backend request and shows its answer or its error. Says whether it worked. */
  private async request(work: () => Promise<FastSendStatus>): Promise<boolean> {
    this.pending++;
    this.store.update({ busy: true, error: null });
    try {
      const status = await work();
      this.statusVersion++;
      this.store.update({ status });
      return true;
    } catch (error) {
      this.store.update({ error: DesktopError.from(error).message });
      return false;
    } finally {
      this.pending--;
      this.store.update({ busy: this.pending > 0 });
    }
  }

  private async refresh(): Promise<void> {
    const version = this.statusVersion;
    try {
      const status = await this.bridge.status();
      // A command's newer answer wins over a poll that started before it.
      if (version === this.statusVersion) this.store.update({ status });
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

function clean(code: string): string {
  return code.replace(/\s+/g, "");
}

/** Why `code` can't be a group code, or null if it may be one. */
function codeHint(code: string): string | null {
  if (!code || WHOLE_CODE.test(code)) return null;
  if (code.startsWith("rbx1-")) return "That's an old two-person code. Ask for a group code: they start with rbx3-.";
  if (CODE_PREFIX.startsWith(code)) return null;
  if (!code.startsWith(CODE_PREFIX)) return `That isn't a LoadShare group code. Group codes start with ${CODE_PREFIX}`;
  return "That code is cut off. Copy the whole code and paste it again.";
}
