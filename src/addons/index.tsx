import type { ComponentType, ReactNode } from "react";
import { FastSendBridge } from "./fastSend/FastSendBridge";
import { FastSendController } from "./fastSend/FastSendController";
import { FastSendIcon } from "./fastSend/FastSendIcon";
import { FastSendPage } from "./fastSend/FastSendPage";
import "./addons.css";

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
  readonly tags: readonly string[];
  readonly Icon: ComponentType<{ size?: number }>;
  renderPage(onBack: () => void): ReactNode;
}

/** Builds every add-on. `isLive` says whether system actions are allowed. */
export function createAddons(isLive: () => boolean): readonly Addon[] {
  const fastSend = new FastSendController(new FastSendBridge(isLive));
  return [
    {
      page: "fast-send",
      name: "Fast Send",
      summary: "Send huge files straight to a friend over IPv6. No upload limits.",
      tags: ["Direct IPv6", "Resumable"],
      Icon: FastSendIcon,
      renderPage: onBack => <FastSendPage controller={fastSend} onBack={onBack} />,
    },
  ];
}

/** An add-on's card in the Tool Library. */
export function AddonCard({ addon, onOpen }: { addon: Addon; onOpen: () => void }) {
  const { Icon } = addon;
  return (
    <button className="tool-card" onClick={onOpen}>
      <div className="tool-art">
        <div className="art-grid" />
        <div className="friend-orbit addon-orbit"><Icon size={64} /></div>
      </div>
      <div className="tool-body">
        <div className="tool-title"><h2>{addon.name}</h2></div>
        <p>{addon.summary}</p>
        <div className="tool-tags">
          {addon.tags.map(tag => <span key={tag}><span className="ui-label">{tag}</span></span>)}
        </div>
      </div>
    </button>
  );
}
