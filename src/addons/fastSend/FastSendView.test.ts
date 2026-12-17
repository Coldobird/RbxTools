import { expect, it } from "vitest";
import type { Download, SharedItem } from "./FastSendBridge";
import { itemViews } from "./FastSendView";

const item = (fields: Partial<SharedItem>): SharedItem => ({
  id: "i", name: "Files", owner: "Mina", totalBytes: 100, fileCount: 1, folder: false, mine: false, uploads: 0, ...fields,
});
const download = (fields: Partial<Download>): Download => ({
  item: "i", name: "Files", owner: "Mina", phase: "transferring", totalBytes: 100, doneBytes: 40, bytesPerSecond: 10, fileCount: 1, error: null, ...fields,
});

it("offers each item the one action its download allows", () => {
  const views = itemViews([
    item({ id: "offered" }),
    item({ id: "running" }),
    item({ id: "paused" }),
    item({ id: "done" }),
    item({ id: "mine", mine: true, uploads: 2 }),
  ], [
    download({ item: "running" }),
    download({ item: "paused", phase: "paused" }),
    download({ item: "done", phase: "done" }),
  ], false);
  expect(views.map(view => [view.id, view.action, view.state, view.activity, view.activityLabel])).toEqual([
    ["offered", "download", null, "idle", "Not downloaded yet"],
    ["running", "pause", null, "downloading", "Downloading"],
    ["paused", "resume", "Paused", "idle", "Paused"],
    ["done", "show", "Downloaded", "idle", "Downloaded"],
    ["mine", "stop-sharing", null, "uploading", "2 downloading from you"],
  ]);
});

it("keeps downloads whose item is gone, without a way to resume them", () => {
  const gone = download({ item: "gone", phase: "paused" });
  const [inGroup] = itemViews([], [gone], false);
  expect([inGroup.action, inGroup.state, inGroup.progress]).toEqual([null, "No longer shared", "40 B of 100 B · 40.0%"]);
  const [outside] = itemViews([], [gone], true);
  expect(outside.state).toBe("Paused");
});
