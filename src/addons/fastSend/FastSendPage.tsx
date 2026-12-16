import { useEffect, useSyncExternalStore } from "react";
import { IconBack, IconCheck, IconClose, IconFolder, IconPlus } from "../../ui/components/PixelIcons";
import type { FastSendController } from "./FastSendController";
import { FastSendIcon } from "./FastSendIcon";
import { FastSendView } from "./FastSendView";
import "./fast-send.css";

/** Fast Send: choose what to send or where to save, share a code, transfer. */
export function FastSendPage({ controller, onBack }: { controller: FastSendController; onBack: () => void }) {
  useEffect(() => {
    controller.start();
    return () => controller.stop();
  }, [controller]);
  const state = useSyncExternalStore(controller.subscribe, controller.getSnapshot);
  const view = new FastSendView(state);
  const locked = controller.isBusy;

  return (
    <section className="tool-page fast-send-page">
      <div className="page-heading tool-page-heading">
        <button className="tool-back" onClick={onBack} aria-label="Back to tool library" title="Back to tool library">
          <IconBack size={41} />
        </button>
        <span className="fast-send-mark"><FastSendIcon size={40} /></span>
        <h1>Fast Send</h1>
      </div>

      {!controller.isLive && (
        <p className="fast-send-note">Fast Send works in the installed desktop app.</p>
      )}

      <div className="control-grid">
        <section className="control-card">
          <h2>1. What</h2>
          <div className="fast-send-switch" role="radiogroup" aria-label="Send or receive">
            {(["send", "receive"] as const).map(direction => (
              <button key={direction} role="radio" aria-checked={state.direction === direction}
                className={state.direction === direction ? "is-selected" : ""}
                disabled={locked} onClick={() => controller.setDirection(direction)}>
                <span className="ui-label">{direction === "send" ? "Send" : "Receive"}</span>
              </button>
            ))}
          </div>

          {state.direction === "send" ? (
            <>
              <p>Pick files or whole folders. Your friend picks where to save them.</p>
              <div className="control-status"><span className="ui-label fast-send-path">{view.pathSummary}</span></div>
              <div className="fast-send-row">
                <button className="secondary-button" disabled={locked} onClick={() => void controller.chooseFiles()}>
                  <IconPlus size={15} /> <span className="ui-label">Files</span>
                </button>
                <button className="secondary-button" disabled={locked} onClick={() => void controller.chooseSendFolder()}>
                  <IconFolder size={15} /> <span className="ui-label">Folder</span>
                </button>
              </div>
              {state.paths.length > 0 && (
                <button className="text-button" disabled={locked} onClick={() => controller.clearPaths()}>
                  <IconClose size={15} /> <span className="ui-label">Clear selection</span>
                </button>
              )}
            </>
          ) : (
            <>
              <p>Pick where the files go. A stopped transfer resumes in the same folder.</p>
              <div className="control-status"><span className="ui-label fast-send-path" title={state.folder ?? undefined}>{view.folderSummary}</span></div>
              <button className="secondary-button" disabled={locked} onClick={() => void controller.chooseSaveFolder()}>
                <IconFolder size={15} /> <span className="ui-label">Choose folder</span>
              </button>
            </>
          )}
        </section>

        <section className="control-card">
          <h2>2. Connect</h2>
          <p>One of you makes a code, the other enters it. If it won't connect, swap who makes it.</p>
          <button className="primary-button" disabled={!controller.canStart} onClick={() => void controller.makeCode()}>
            <span className="ui-label">Make a code</span>
          </button>
          <div className="fast-send-divider"><span className="ui-label">or</span></div>
          <form className="fast-send-join" onSubmit={event => { event.preventDefault(); void controller.enterCode(); }}>
            <input value={state.codeInput} disabled={locked} spellCheck={false} autoComplete="off"
              placeholder="Paste their code" aria-label="The other person's code"
              onChange={event => controller.setCodeInput(event.target.value)} />
            <button className="secondary-button" type="submit" disabled={!controller.canStart}>
              <span className="ui-label">Connect</span>
            </button>
          </form>
        </section>
      </div>

      {state.error && <p className="fast-send-error" role="alert">{state.error}</p>}

      {view.hasTransfer && (
        <section className={`control-card fast-send-progress is-${view.status.phase}`} aria-live="polite">
          <div className="fast-send-progress-head">
            <h2>{view.heading}</h2>
            {view.status.phase === "done" && <IconCheck size={24} />}
          </div>
          <p>{view.detail}</p>

          {view.status.code && (
            <div className="fast-send-code">
              <code>{view.status.code}</code>
              <button className="secondary-button" onClick={() => void controller.copyCode()}>
                <span className="ui-label">{state.copied ? "Copied" : "Copy"}</span>
              </button>
            </div>
          )}

          {(view.status.phase === "transferring" || view.status.phase === "done") && (
            <>
              <div className="fast-send-bar" role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(view.percent)}>
                <span style={{ width: `${view.percent}%` }} />
              </div>
              <div className="fast-send-stats">
                <span className="ui-label">{view.percent.toFixed(1)}%</span>
                {view.speed && <span className="ui-label">{view.speed}</span>}
                {view.timeLeft && <span className="ui-label">{view.timeLeft}</span>}
              </div>
            </>
          )}

          <button className={view.isRunning ? "secondary-button" : "text-button"} onClick={() => void controller.cancel()}>
            <span className="ui-label">{view.isRunning ? "Cancel" : "Close"}</span>
          </button>
        </section>
      )}
    </section>
  );
}
