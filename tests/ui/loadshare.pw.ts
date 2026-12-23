import { expect, test } from "@playwright/test";
import type { Download } from "../../src/addons/fastSend/FastSendBridge";
import { MockLoadShare } from "./support/MockLoadShare";

const { saves } = MockLoadShare;

function download(changes: Partial<Download>): Download {
  return {
    item: saves.id, name: saves.name, owner: saves.owner, phase: "transferring", totalBytes: 4096, doneBytes: 1024,
    bytesPerSecond: 512, fileCount: 3, error: null, ...changes,
  };
}

test("a download can be started, paused, resumed and found again", async ({ page }) => {
  const loadShare = await MockLoadShare.open(page);
  await loadShare.connect();
  await loadShare.report([saves]);
  const row = loadShare.item("Saves");
  await expect(row).toContainText("Mina · Folder · 3 files");
  await loadShare.button("Download Saves").click();

  await loadShare.report([saves], [download({})]);
  await expect(row.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "25");
  await loadShare.button("Pause Saves").click();

  await loadShare.report([saves], [download({ phase: "paused" })]);
  await expect(row).toContainText("Paused");
  await loadShare.button("Resume Saves").click();

  await loadShare.report([saves], [download({ phase: "done", doneBytes: 4096 })]);
  await expect(row).toContainText("Downloaded");
  await loadShare.button("Show in folder Saves").click();
  expect(await loadShare.calls()).toEqual([
    "fast_send_connect g1", "fast_send_download saves", "fast_send_pause saves", "fast_send_download saves", "fast_send_show_download saves",
  ]);
});

test("a stopped download says why and is never shown as downloaded", async ({ page }) => {
  const loadShare = await MockLoadShare.open(page);
  await loadShare.connect();
  await loadShare.report([saves], [download({ phase: "failed", error: "Refused an unsafe file name: ../thesis.docx" })]);
  const row = loadShare.item("Saves");
  await expect(row).toContainText("Stopped");
  await expect(row).toContainText("Refused an unsafe file name");
  await expect(row).not.toContainText("Downloaded");
});

test("a failed join explains what to do and leads back to the saved groups", async ({ page }) => {
  const loadShare = await MockLoadShare.open(page);
  await loadShare.connect();
  await loadShare.failJoin("Nobody in the group is online right now.\nWhat to do: try again later.");
  await expect(page.locator(".fast-send-lost")).toContainText("Nobody in the group is online");
  await expect(page.locator(".fast-send-advice")).toContainText("try again later");
  await loadShare.button("Close").click();
  await expect(loadShare.button("Night Shift")).toBeVisible();
});

test("a refused command shows its reason", async ({ page }) => {
  const loadShare = await MockLoadShare.open(page);
  await loadShare.refuse("Your saved groups couldn't be read, so nothing was saved over them.");
  await loadShare.connect();
  await expect(loadShare.alert).toContainText("couldn't be read");
  await expect(loadShare.button("Night Shift")).toBeEnabled();
});
