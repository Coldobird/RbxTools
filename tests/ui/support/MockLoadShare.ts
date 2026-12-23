import type { Locator, Page } from "@playwright/test";
import type { Download, FastSendStatus, SharedItem } from "../../../src/addons/fastSend/FastSendBridge";

type MockWindow = Window & { loadShareMock: { status: FastSendStatus; refusal: string | null; calls: string[] } };

const GROUP = { id: "g1", name: "Night Shift" };

/**
 * LoadShare open against a stand-in backend with one saved group. Nothing
 * leaves the page: tests set what the backend reports next.
 */
export class MockLoadShare {
  static readonly saves: SharedItem = { id: "saves", name: "Saves", owner: "Mina", totalBytes: 4096, fileCount: 3, folder: true, mine: false, uploads: 0 };

  private constructor(private readonly page: Page) {}

  static async open(page: Page): Promise<MockLoadShare> {
    await page.addInitScript(({ group }) => {
      const idle: FastSendStatus = { name: "Kit", saveFolder: "C:\\Downloads\\LoadShare", groups: [group], group: null, downloads: [] };
      const mock: MockWindow["loadShareMock"] = { status: idle, refusal: null, calls: [] };
      let callbackId = 0;
      Object.assign(window, {
        isTauri: true,
        loadShareMock: mock,
        __TAURI_INTERNALS__: {
          transformCallback: () => ++callbackId,
          unregisterCallback: () => {},
          invoke: async (command: string, args: Record<string, unknown>) => {
            if (command === "get_status") return { steamPath: "C:\\Steam\\steam.exe", steamRunning: true, steamOnline: true, networkPaused: false };
            if (command === "find_update") return { update: null };
            if (command === "log_timing") return;
            if (command === "fast_send_status") return mock.status;
            mock.calls.push([command, ...Object.values(args ?? {})].join(" "));
            if (mock.refusal) throw { kind: "failed", message: mock.refusal };
            if (command === "fast_send_disconnect") mock.status = idle;
            if (["fast_send_connect", "fast_send_create_group", "fast_send_join"].includes(command)) {
              mock.status = {
                ...idle,
                group: {
                  ...group, code: "rbx3-code", phase: "connected", error: null, uploads: 0, items: [], offline: ["Bea"],
                  members: [{ id: 1, name: "Kit", you: true }, { id: 2, name: "Mina", you: false }],
                },
              };
            }
            return mock.status;
          },
        },
      });
    }, { group: GROUP });
    await page.goto("/");
    await page.locator(".nav-item").filter({ hasText: "LoadShare" }).click();
    return new MockLoadShare(page);
  }

  button(name: string): Locator {
    return this.page.getByRole("button", { name, exact: true });
  }

  get alert(): Locator {
    return this.page.getByRole("alert");
  }

  /** The row of the item called `name`. */
  item(name: string): Locator {
    return this.page.locator(".fast-send-item").filter({ hasText: name });
  }

  async connect(): Promise<void> {
    await this.button(GROUP.name).click();
  }

  /** What the backend reports the others share, and your downloads. */
  async report(items: SharedItem[], downloads: Download[] = []): Promise<void> {
    await this.page.evaluate(({ items, downloads }) => {
      const mock = (window as unknown as MockWindow).loadShareMock;
      mock.status = { ...mock.status, group: { ...mock.status.group!, items }, downloads };
    }, { items, downloads });
  }

  /** Ends joining the way the backend does when nobody answers. */
  async failJoin(error: string): Promise<void> {
    await this.page.evaluate(error => {
      const mock = (window as unknown as MockWindow).loadShareMock;
      mock.status = { ...mock.status, group: { ...mock.status.group!, phase: "failed", error, members: [], items: [] } };
    }, error);
  }

  /** Refuses every command from now on. */
  async refuse(message: string): Promise<void> {
    await this.page.evaluate(message => { (window as unknown as MockWindow).loadShareMock.refusal = message; }, message);
  }

  /** The commands sent so far, with their arguments. */
  calls(): Promise<string[]> {
    return this.page.evaluate(() => (window as unknown as MockWindow).loadShareMock.calls);
  }
}
