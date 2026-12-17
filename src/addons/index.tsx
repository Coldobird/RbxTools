import type { ComponentType, ReactNode } from "react";
import { FastSendBridge } from "./fastSend/FastSendBridge";
import { FastSendController } from "./fastSend/FastSendController";
import { FastSendIcon } from "./fastSend/FastSendIcon";
import { FastSendPage } from "./fastSend/FastSendPage";
import { FastSendSettings } from "./fastSend/FastSendSettings";
import { IconRestart, IconWifi } from "../ui/components/PixelIcons";
import { ToolCard } from "../ui/components/ToolCard";

/** The pages add-ons add to the app. */
export type AddonPage = "fast-send";

/**
 * An optional tool. The app lists it in the library and sidebar and shows
 * its page; everything else lives in the add-on's own folder.
 */
export interface Addon {
  readonly page: AddonPage;
  readonly name: string;
  readonly summary: string;
  readonly tags: readonly { readonly Icon: ComponentType<{ size?: number }>; readonly label: string }[];
  readonly Icon: ComponentType<{ size?: number }>;
  renderPage(onBack: () => void): ReactNode;
  /** The add-on's rows in Settings. */
  renderSettings?(): ReactNode;
}

/** Builds every add-on. `isLive` says whether system actions are allowed. */
export function createAddons(isLive: () => boolean): readonly Addon[] {
  const fastSend = new FastSendController(new FastSendBridge(isLive));
  return [
    {
      page: "fast-send",
      name: "LoadShare",
      summary: "Share huge files with a group straight over IPv6. Everyone picks what to download.",
      tags: [{ Icon: IconWifi, label: "Share groups" }, { Icon: IconRestart, label: "Resumable" }],
      Icon: FastSendIcon,
      renderPage: onBack => <FastSendPage controller={fastSend} onBack={onBack} />,
      renderSettings: () => <FastSendSettings controller={fastSend} />,
    },
  ];
}

/** An add-on's card in the Tool Library, in the same layout as every tool. */
export function AddonCard({ addon, onOpen }: { addon: Addon; onOpen: () => void }) {
  const { Icon } = addon;
  return (
    <ToolCard
      name={addon.name}
      summary={addon.summary}
      art={<Icon size={60} />}
      tags={addon.tags.map(({ Icon: TagIcon, label }) => ({ icon: <TagIcon size={13} />, label }))}
      onOpen={onOpen}
    />
  );
}
