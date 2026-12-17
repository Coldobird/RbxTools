import { AddonCard, type Addon } from "../../addons";
import type { AppController } from "../../app/AppController";
import type { SteamToolView } from "../../app/views/SteamToolView";
import { IconPlus, IconRestart, IconWifi, SteamFriendLogo } from "../components/PixelIcons";
import { StatusIcon } from "../components/StatusIcon";
import { ToolCard } from "../components/ToolCard";

/** The tool cards, plus a slot for the next tool. */
export function ToolLibraryPage({ steamTool, addons = [], actions }: {
  steamTool: SteamToolView;
  addons?: readonly Addon[];
  actions: Pick<AppController, "showPage">;
}) {
  return (
    <section className="library-page">
      <div className="page-heading">
        <h1>Tool Library</h1>
      </div>

      <div className="tools-grid">
        <ToolCard
          name="Steamy Friends"
          summary="Restart Steam or briefly pause its network connection."
          art={<SteamFriendLogo />}
          status={<>
            <StatusIcon state={steamTool.toolIcon} label={steamTool.toolLabel} />
            <span className="ui-label">{steamTool.toolLabel}</span>
          </>}
          tags={[
            { icon: <IconRestart size={13} />, label: "Restart Steam" },
            { icon: <IconWifi size={13} />, label: "Network control" },
          ]}
          onOpen={() => actions.showPage("steamy")}
        />

        {addons.map(addon => <AddonCard key={addon.page} addon={addon} onOpen={() => actions.showPage(addon.page)} />)}

        <div className="empty-slot" aria-hidden="true">
          <div className="slot-icon"><IconPlus size={24} /></div>
          <h2>Room for more.</h2>
          <p>The next useful little tool belongs here.</p>
        </div>
      </div>
    </section>
  );
}
