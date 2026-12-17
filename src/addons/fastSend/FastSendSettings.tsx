import { useEffect, useSyncExternalStore } from "react";
import type { FastSendController } from "./FastSendController";

/** LoadShare's row in Settings: the name the others see. */
export function FastSendSettings({ controller }: { controller: FastSendController }) {
  useEffect(() => { void controller.load(); }, [controller]);
  const state = useSyncExternalStore(controller.subscribe, controller.getSnapshot);
  const hint = state.hints.name;
  return (
    <div className="setting-row fast-send-name-setting">
      <div>
        <label htmlFor="fast-send-name"><strong>LoadShare name</strong></label>
        <p id="fast-send-name-hint" className={hint ? "is-wrong" : undefined}>
          {hint ?? "The others in your groups see this."}
        </p>
      </div>
      <input id="fast-send-name" className="text-input fast-send-name-input" value={controller.nameText} maxLength={32}
        spellCheck={false} autoComplete="off" aria-invalid={Boolean(hint)} aria-describedby="fast-send-name-hint"
        onChange={event => controller.setName(event.target.value)} onBlur={() => void controller.saveName()}
        onKeyDown={event => { if (event.key === "Enter") event.currentTarget.blur(); }} />
    </div>
  );
}
