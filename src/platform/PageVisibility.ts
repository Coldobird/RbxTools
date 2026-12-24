/** Whether the app window is visible and in use, and when it becomes so again. */
export class PageVisibility {
  get isHidden(): boolean {
    return document.hidden;
  }

  /** Whether the window has the keyboard focus. */
  get isFocused(): boolean {
    return document.hasFocus();
  }

  /** Calls `listener` each time the page becomes visible; returns an unsubscribe function. */
  onVisible(listener: () => void): () => void {
    const handler = () => {
      if (!document.hidden) listener();
    };
    document.addEventListener("visibilitychange", handler);
    return () => document.removeEventListener("visibilitychange", handler);
  }

  /** Calls `listener` each time the window gets the focus; returns an unsubscribe function. */
  onFocused(listener: () => void): () => void {
    window.addEventListener("focus", listener);
    return () => window.removeEventListener("focus", listener);
  }
}
