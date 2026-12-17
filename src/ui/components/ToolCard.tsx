import type { ReactNode } from "react";

export interface ToolTag {
  readonly icon: ReactNode;
  readonly label: string;
}

/**
 * A tool's card in the Tool Library. Every tool, built in or add-on, uses
 * this one layout so cards share size and style.
 */
export function ToolCard({ name, summary, art, status, tags, onOpen }: {
  name: string;
  summary: string;
  /** The tool's mark, shown large in the art panel. */
  art: ReactNode;
  /** An optional live status line at the bottom of the art panel. */
  status?: ReactNode;
  tags: readonly ToolTag[];
  onOpen: () => void;
}) {
  return (
    <button className="tool-card" onClick={onOpen}>
      <div className="tool-art">
        <div className="art-grid" />
        <div className="friend-orbit">{art}</div>
        {status && <span className="art-status">{status}</span>}
      </div>
      <div className="tool-body">
        <div className="tool-title">
          <h2>{name}</h2>
        </div>
        <p>{summary}</p>
        <div className="tool-tags">
          {tags.map(tag => <span key={tag.label}>{tag.icon} <span className="ui-label">{tag.label}</span></span>)}
        </div>
      </div>
    </button>
  );
}
