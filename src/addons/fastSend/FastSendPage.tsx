import { useEffect, useRef, useSyncExternalStore, type ReactNode } from "react";
import { ModalFrame, ModalHeading } from "../../ui/components/ModalFrame";
import { IconAlert, IconBack, IconCheck, IconClose, IconDownload, IconFolder, IconPause, IconPlay, IconPlus, IconShare, IconSpinner, IconUpload, IconWifi, IconWifiOff } from "../../ui/components/PixelIcons";
import type { GroupStatus } from "./FastSendBridge";
import type { FastSendController, FastSendState } from "./FastSendController";
import { ConnectedBadge, FastSendIcon } from "./FastSendIcon";
import { itemViews, type ItemAction, type ItemView } from "./FastSendView";
import "./fast-send.css";

type PanelProps = { controller: FastSendController; state: FastSendState };

export function FastSendPage({ controller, onBack }: { controller: FastSendController; onBack: () => void }) {
  useEffect(() => {
    controller.start();
    return () => controller.stop();
  }, [controller]);
  const state = useSyncExternalStore(controller.subscribe, controller.getSnapshot);
  const panel = { controller, state };
  const group = state.status.group;
  const inGroup = group?.phase === "connected";

  return (
    <>
      <section className={`tool-page fast-send-page${inGroup ? " is-connected" : ""}`}>
        <div className="page-heading tool-page-heading">
          <button className="tool-back" onClick={onBack} aria-label="Back to tool library" title="Back to tool library">
            <IconBack size={41} />
          </button>
          <span className="fast-send-mark"><FastSendIcon size={60} /></span>
          <h1>LoadShare</h1>
        </div>
        {!controller.isLive && <p className="fast-send-note">LoadShare works in the installed desktop app.</p>}
        {group ? <GroupScreen {...panel} group={group} /> : (
          <>
            {state.form === "create" ? <CreateForm {...panel} /> : state.form === "join" ? <JoinForm {...panel} /> : <SavedGroups {...panel} />}
            {state.error && <ActionError message={state.error} />}
          </>
        )}
      </section>
      {state.confirm && (
        <ModalFrame dismissible closeDisabled={false} onDismiss={() => void controller.answer(false)} onClose={() => void controller.answer(false)}>
          <ModalHeading icon={<IconAlert className="accent" size={26} />} title={state.confirm.title} />
          <p className="modal-intro">{state.confirm.message}</p>
          <div className="modal-actions">
            <button className="secondary-button" onClick={() => void controller.answer(false)}><span className="ui-label">{state.confirm.no}</span></button>
            <button className="primary-button" onClick={() => void controller.answer(true)}><span className="ui-label">{state.confirm.yes}</span></button>
          </div>
        </ModalFrame>
      )}
    </>
  );
}

function ActionError({ message }: { message: string }) {
  const error = useRef<HTMLDivElement>(null);
  useEffect(() => { error.current?.scrollIntoView({ block: "nearest" }); }, [message]);
  return (
    <div className="fast-send-error" ref={error} role="alert">
      <IconAlert size={20} />
      <Explanation message={message} />
    </div>
  );
}

/** Your saved groups: connect to one, or create or join another. */
function SavedGroups({ controller, state }: PanelProps) {
  const { groups } = state.status;
  return (
    <section className="control-card">
      <h2><IconWifi size={26} /><span className="ui-label">{groups.length ? "Saved groups" : "Share groups"}</span></h2>
      <p>{groups.length
        ? "Choose a group to connect. You can be in one group at a time."
        : "Start a group or join one with a code. Everyone chooses what to download."}</p>
      {groups.length === 0 ? (
        <p className="fast-send-empty">No saved groups yet. Groups you create or join show up here.</p>
      ) : (
        <ul className="fast-send-group-list">
          {groups.map(saved => (
            <li key={saved.id}>
              <button className="fast-send-group-pick" disabled={state.busy || !controller.isLive} onClick={() => void controller.connect(saved.id)}>
                <FastSendIcon size={20} />
                <span className="ui-label fast-send-group-name">{saved.name}</span>
              </button>
              <button className="fast-send-group-forget" disabled={state.busy} onClick={() => controller.forgetGroup(saved.id)}
                aria-label={`Forget ${saved.name}`} title={`Forget ${saved.name}`}>
                <IconClose size={16} />
              </button>
            </li>
          ))}
        </ul>
      )}
      <div className="fast-send-row">
        <button className="primary-button" disabled={!controller.isLive || state.busy} onClick={() => controller.showForm("create")}>
          <IconPlus size={18} /><span className="ui-label">Create group</span>
        </button>
        <button className="primary-button" disabled={!controller.isLive || state.busy} onClick={() => controller.showForm("join")}>
          <IconWifi size={13} /><span className="ui-label">Join group</span>
        </button>
      </div>
    </section>
  );
}

function CreateForm({ controller, state }: PanelProps) {
  return (
    <form className="control-card fast-send-form" onSubmit={event => { event.preventDefault(); void controller.createGroup(); }}>
      <FormHeading icon={<IconPlus size={26} />} title="Create group" onClose={() => controller.showForm("groups")} />
      <p>Send its code to invite people. Anyone in the group can invite others, and it goes on while you're away.</p>
      <Field id="fast-send-group-name" label="Group name" value={state.groupName} hint={state.hints.groupName}
        onChange={value => controller.setGroupName(value)} autoFocus />
      <SubmitButton busy={state.busy} label="Create group" busyLabel="Creating" />
    </form>
  );
}

function JoinForm({ controller, state }: PanelProps) {
  return (
    <form className="control-card fast-send-form" onSubmit={event => { event.preventDefault(); void controller.join(); }}>
      <FormHeading icon={<IconWifi size={26} />} title="Join group" onClose={() => controller.showForm("groups")} />
      <p>Paste the code someone in the group sent you. There's no password: the code is the key.</p>
      <Field id="fast-send-code" label="Group code" value={state.codeInput} hint={state.hints.code}
        help="Group codes start with rbx3-." maxLength={200} onChange={value => controller.setCodeInput(value)} autoFocus />
      <SubmitButton busy={state.busy} label="Join group" busyLabel="Joining" />
    </form>
  );
}

/** A form's title, with an X that goes back to the saved groups. */
function FormHeading({ icon, title, onClose }: { icon: ReactNode; title: string; onClose: () => void }) {
  return (
    <div className="fast-send-form-heading">
      <h2>{icon}<span className="ui-label">{title}</span></h2>
      <button type="button" className="fast-send-form-close" onClick={onClose} aria-label="Cancel" title="Cancel">
        <IconClose size={20} />
      </button>
    </div>
  );
}

function Field({ id, label, value, hint, help, onChange, autoFocus, maxLength = 32 }: {
  id: string; label: string; value: string; hint?: string; help?: string; onChange: (value: string) => void; autoFocus?: boolean; maxLength?: number;
}) {
  return (
    <div className="fast-send-field">
      <label className="ui-label" htmlFor={id}>{label}</label>
      <input id={id} className="text-input" value={value} spellCheck={false} autoComplete="off" autoFocus={autoFocus} maxLength={maxLength}
        aria-invalid={Boolean(hint)} aria-describedby={hint ?? help ? `${id}-hint` : undefined} onChange={event => onChange(event.target.value)} />
      {(hint ?? help) && <span id={`${id}-hint`} className={`ui-label fast-send-hint${hint ? " is-wrong" : ""}`}>{hint ?? help}</span>}
    </div>
  );
}

function SubmitButton({ busy, label, busyLabel }: { busy: boolean; label: string; busyLabel: string }) {
  return (
    <button type="submit" className="primary-button" disabled={busy}>
      {busy && <IconSpinner size={18} />}<span className="ui-label">{busy ? busyLabel : label}</span>
    </button>
  );
}

/** Inside a group: who's here, the code, and what everyone shares. */
function GroupScreen({ controller, state, group }: PanelProps & { group: GroupStatus }) {
  const views = itemViews(group.items, state.status.downloads, group.phase !== "connected");
  return (
    <>
      <GroupBar controller={controller} state={state} group={group} />
      {group.phase === "connected" && <SharePanel controller={controller} state={state} group={group} />}
      {state.error && <ActionError message={state.error} />}
      {(group.phase === "connected" || views.length > 0) && (
        <section className="fast-send-items" aria-label="Shared items" tabIndex={views.length ? 0 : undefined}>
          <div className="fast-send-items-heading">
            <span className="ui-label">{group.phase === "connected" ? "Shared items" : "Your downloads"}</span>
            <span className="ui-label">{itemsNote(views)}</span>
          </div>
          {views.length === 0
            ? <p className="fast-send-empty">Nothing shared yet. Share files or a folder to make them available to everyone here.</p>
            : views.map(view => <ItemRow key={view.id} view={view} controller={controller} />)}
        </section>
      )}
    </>
  );
}

function itemsNote(views: readonly ItemView[]): string {
  const running = views.filter(view => view.isRunning).length;
  if (running) return `${running} ${running === 1 ? "download" : "downloads"} in progress`;
  return views.some(view => !view.item?.mine) ? "Choose what to download." : "";
}

/** The group you're in, how it's going, and the ways out. */
function GroupBar({ controller, state, group }: PanelProps & { group: GroupStatus }) {
  const me = group.members.find(member => member.you)?.name ?? state.status.name ?? "";
  const subtitle = group.phase === "connecting" ? "Joining" : group.phase === "connected" ? `Connected as ${me}` : "Couldn't join";
  return (
    <section className={`control-card fast-send-bar-card is-${group.phase}`} aria-label="Group">
      <div className="fast-send-group-bar">
        {group.phase === "connected" ? <ConnectedBadge /> : group.phase === "connecting"
          ? <span className="fast-send-bar-icon"><IconSpinner size={24} /></span>
          : <span className="fast-send-bar-icon"><IconWifiOff size={26} /></span>}
        <div className="fast-send-bar-text">
          <span className="ui-label fast-send-bar-name" title={group.name}>{group.name}</span>
          <span className="ui-label fast-send-bar-state">{subtitle}</span>
        </div>
        <div className="fast-send-group-actions">
          {group.phase === "connected" && (
            <button className="small-button fast-send-copy" title="Copies your code for this group. Anyone with it can join."
              onClick={() => void controller.copyCode()}>
              <span hidden={state.copied}><IconShare size={13} /><span className="ui-label">Share code</span></span>
              <span hidden={!state.copied}><IconCheck size={13} /><span className="ui-label">Copied</span></span>
            </button>
          )}
        </div>
        <button className="text-button" onClick={() => void controller.disconnect()}>
          <IconClose size={16} /><span className="ui-label">{group.phase === "connected" ? "Disconnect" : group.phase === "connecting" ? "Cancel" : "Close"}</span>
        </button>
      </div>
      {group.phase === "failed" && group.error && (
        <div className="fast-send-lost"><Explanation message={group.error} /></div>
      )}
    </section>
  );
}

function SharePanel({ controller, state, group }: PanelProps & { group: GroupStatus }) {
  const folder = state.status.saveFolder;
  return (
    <section className="control-card fast-send-share">
      <h2><IconUpload size={26} /><span className="ui-label">Share with everyone</span></h2>
      <ul className="fast-send-members" aria-label="Online">
        <li className="fast-send-online"><IconWifi size={13} /><span className="ui-label">{group.members.length} online</span></li>
        {group.members.map(member => (
          <li key={member.id} className={member.you ? "is-you" : undefined}>
            <span className="ui-label">{member.name}{member.you && " (you)"}</span>
          </li>
        ))}
      </ul>
      {group.offline.length > 0 && (
        <ul className="fast-send-members is-offline" aria-label="Offline">
          <li className="fast-send-offline"><IconWifiOff size={13} /><span className="ui-label">{group.offline.length} offline</span></li>
          {group.offline.map(name => <li key={name}><span className="ui-label">{name}</span></li>)}
        </ul>
      )}
      <div className="fast-send-row">
        <button className="primary-button" disabled={state.busy} onClick={() => void controller.shareFiles()}>
          <IconPlus size={18} /><span className="ui-label">Share files</span>
        </button>
        <button className="primary-button" disabled={state.busy} onClick={() => void controller.shareFolder()}>
          <IconFolder size={18} /><span className="ui-label">Share folder</span>
        </button>
      </div>
      <div className="fast-send-save">
        <IconDownload size={20} />
        <span className="ui-label fast-send-save-text">Downloads go to</span>
        <button className="fast-send-folder" title={`Open ${folder}`} onClick={() => void controller.openSaveFolder()}>
          <IconFolder size={16} /><span className="ui-label">{folder}</span>
        </button>
        <button className="text-button" disabled={state.busy} onClick={() => void controller.changeSaveFolder()}><span className="ui-label">Change</span></button>
      </div>
    </section>
  );
}

function ItemRow({ view, controller }: { view: ItemView; controller: FastSendController }) {
  const phase = view.download?.phase ?? (view.item?.mine ? "mine" : "offered");
  const Arrow = view.item?.mine ? IconUpload : IconDownload;
  const showBar = view.isRunning || (view.download && ["paused", "failed"].includes(view.download.phase) && view.download.doneBytes > 0);
  return (
    <article className={`control-card fast-send-item is-${phase}${view.item?.mine ? " is-mine" : ""}`}>
      <div className="fast-send-item-head">
        <span className={`fast-send-direction is-${view.activity}`} title={view.activityLabel}><Arrow size={24} /></span>
        <div className="fast-send-item-info">
          <span className="ui-label fast-send-item-name" title={view.name}>
            {view.item?.folder && <IconFolder size={16} />}{view.name}
          </span>
          <span className="ui-label fast-send-item-summary">{view.summary}</span>
        </div>
        {view.state && (
          <span className="fast-send-item-state">
            <StateIcon phase={phase} /><span className="ui-label">{view.state}</span>
          </span>
        )}
        <ItemButton view={view} controller={controller} />
      </div>
      {showBar && (
        <div className="fast-send-meter" role="progressbar" aria-label={`${view.name} progress`}
          aria-valuemin={0} aria-valuemax={100} aria-valuenow={phase === "starting" ? undefined : Math.round(view.percent)}>
          <span style={{ width: `${view.percent}%` }} />
        </div>
      )}
      {(view.progress && showBar) || view.error ? (
        <div className="fast-send-stats">
          {view.error ? <Explanation message={view.error} /> : <span className="ui-label">{view.progress}</span>}
          {view.speed && (
            <span className="fast-send-rate">
              <span className="ui-label">{view.speed}</span>
              <span className="ui-label">{view.timeLeft}</span>
            </span>
          )}
        </div>
      ) : null}
    </article>
  );
}

function StateIcon({ phase }: { phase: string }) {
  if (phase === "done") return <IconCheck size={18} />;
  return phase === "failed" ? <IconAlert size={18} /> : null;
}

/** Download is a small button; every other row action is an icon key. */
function ItemButton({ view, controller }: { view: ItemView; controller: FastSendController }) {
  const action = view.action;
  if (!action) return null;
  const [label, run] = ({
    "download": ["Download", () => controller.download(view.id)],
    "resume": ["Resume", () => controller.download(view.id)],
    "pause": ["Pause", () => controller.pause(view.id)],
    "pausing": ["Pause", undefined],
    "show": ["Show in folder", () => controller.showDownload(view.id)],
    "stop-sharing": ["Stop sharing", () => controller.unshare(view.item!)],
  } satisfies Record<ItemAction, [string, (() => unknown) | undefined]>)[action];
  if (action !== "download") {
    const key = action === "pausing" ? "pause" : action;
    const Icon = { pause: IconPause, resume: IconPlay, show: IconFolder, "stop-sharing": IconClose }[key];
    return (
      <button className={`fast-send-item-action fast-send-toggle is-${key}`} disabled={!run}
        aria-label={`${label} ${view.name}`} title={label} onClick={() => void run?.()}>
        <Icon size={key === "resume" ? 16 : 24} />
      </button>
    );
  }
  return (
    <button className="small-button fast-send-item-action" disabled={!run} aria-label={`${label} ${view.name}`} onClick={() => void run?.()}>
      <span className="ui-label">{label}</span>
    </button>
  );
}

/** A backend error, with any "What to do:" advice set apart below the reason. */
function Explanation({ message }: { message: string }) {
  const [reason, advice] = message.split(/\r?\nWhat to do:\s*/);
  return (
    <div className="fast-send-explanation">
      <p className="ui-label">{reason}</p>
      {advice && (
        <div className="fast-send-advice">
          <p className="ui-label fast-send-advice-title">What to do</p>
          <p className="ui-label">{advice}</p>
        </div>
      )}
    </div>
  );
}
