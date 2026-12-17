import { afterEach, expect, it, vi } from "vitest";
import { FastSendBridge, IDLE_STATUS, type FastSendStatus, type GroupStatus } from "./FastSendBridge";
import { FastSendController } from "./FastSendController";

const tauri = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: tauri.invoke }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));

/** The LoadShare backend, answering every command with one status. */
class Backend {
  readonly commands: string[] = [];

  constructor(private readonly status: FastSendStatus) {
    tauri.invoke.mockImplementation(async (command: string) => {
      this.commands.push(command);
      return this.status;
    });
  }

  /** A controller that has read this backend's status once. */
  async controller(): Promise<FastSendController> {
    const controller = new FastSendController(new FastSendBridge(() => true));
    controller.start();
    controller.stop();
    await vi.waitFor(() => expect(controller.getSnapshot().status).toBe(this.status));
    return controller;
  }

  changes(): string[] {
    return this.commands.filter(command => command !== "fast_send_status");
  }
}

const group = (fields: Partial<GroupStatus>): GroupStatus => ({
  id: "night", name: "Night Shift", code: "rbx3-code", phase: "connected", error: null, uploads: 0,
  members: [{ id: 1, name: "Bea", you: true }], offline: [], items: [], ...fields,
});
const running = { item: "i", name: "game", owner: "Mina", phase: "transferring", totalBytes: 10, doneBytes: 1, bytesPerSecond: 1, fileCount: 1, error: null } as const;
const saved = [{ id: "night", name: "Night Shift" }, { id: "crew", name: "Studio Crew" }];

afterEach(() => tauri.invoke.mockReset());

it("says why a pasted code can't join while it's typed", async () => {
  const controller = await new Backend(IDLE_STATUS).controller();
  const hintFor = (text: string) => {
    controller.setCodeInput(text);
    return controller.getSnapshot().hints.code;
  };
  expect(hintFor("rbx1-AAAA")).toContain("old two-person code");
  expect(hintFor("rbx3-AAAA")).toContain("cut off");
  expect(hintFor("hello")).toContain("isn't a LoadShare group code");
  expect(hintFor("rbx")).toBeUndefined();
});

it("keeps the pasted code when no one answers", async () => {
  const backend = new Backend({ ...IDLE_STATUS, name: "Bea", group: group({ phase: "failed", members: [], error: "No answer." }) });
  const controller = await backend.controller();
  const code = `rbx3-${"A".repeat(46)}`;
  controller.showForm("join");
  controller.setCodeInput(code);
  await controller.join();
  expect(backend.changes()).toContain("fast_send_join");
  expect(controller.getSnapshot()).toMatchObject({ codeInput: code, form: "join" });
});

it("asks before leaving a group would interrupt downloads", async () => {
  const backend = new Backend({ ...IDLE_STATUS, name: "Bea", groups: saved, group: group({ uploads: 1 }), downloads: [running] });
  const controller = await backend.controller();
  await controller.disconnect();
  expect(controller.getSnapshot().confirm?.message).toContain("Your download pauses");
  expect(controller.getSnapshot().confirm?.message).toContain("Downloads from you stop");
  expect(backend.changes()).toEqual([]);
  await controller.answer(true);
  expect(backend.changes()).toEqual(["fast_send_disconnect"]);
});

it("saves the name typed in settings only when it changed, and never an empty one", async () => {
  const backend = new Backend({ ...IDLE_STATUS, name: "DESKTOP-7Q2" });
  const controller = await backend.controller();
  expect(controller.nameText).toBe("DESKTOP-7Q2");
  controller.setName("  ");
  await controller.saveName();
  expect(controller.getSnapshot().hints.name).toBe("Choose the name the others see.");
  controller.setName("DESKTOP-7Q2");
  await controller.saveName();
  expect(backend.changes()).toEqual([]);
  controller.setName("Bea");
  await controller.saveName();
  expect(backend.changes()).toEqual(["fast_send_set_name"]);
});

it("leaves a group straight away when no one is interrupted", async () => {
  const backend = new Backend({ ...IDLE_STATUS, name: "Bea", groups: saved, group: group({}) });
  const controller = await backend.controller();
  await controller.disconnect();
  expect(controller.getSnapshot().confirm).toBeNull();
  expect(backend.changes()).toEqual(["fast_send_disconnect"]);
});

it("shows the code was copied for a moment, or how to copy it by hand", async () => {
  vi.useFakeTimers();
  const clipboard = { writeText: vi.fn().mockResolvedValue(undefined) };
  vi.stubGlobal("navigator", { clipboard });
  try {
    const controller = await new Backend({ ...IDLE_STATUS, name: "Bea", groups: saved, group: group({}) }).controller();
    await controller.copyCode();
    expect(clipboard.writeText).toHaveBeenCalledWith("rbx3-code");
    expect(controller.getSnapshot().copied).toBe(true);
    vi.advanceTimersByTime(2_000);
    expect(controller.getSnapshot().copied).toBe(false);
    clipboard.writeText.mockRejectedValue(new Error("denied"));
    await controller.copyCode();
    expect(controller.getSnapshot().error).toContain("rbx3-code");
  } finally {
    vi.unstubAllGlobals();
    vi.useRealTimers();
  }
});

it("asks before it stops sharing something others are downloading", async () => {
  const lighting = { id: "l", name: "Lighting.rbxm", owner: "Bea", totalBytes: 10, fileCount: 1, folder: false, mine: true, uploads: 2 };
  const backend = new Backend({ ...IDLE_STATUS, name: "Bea", groups: saved, group: group({ items: [lighting] }) });
  const controller = await backend.controller();
  await controller.unshare(lighting);
  expect(controller.getSnapshot().confirm?.message).toContain("2 people are downloading Lighting.rbxm");
  await controller.answer(true);
  expect(backend.changes()).toEqual(["fast_send_unshare"]);
});
