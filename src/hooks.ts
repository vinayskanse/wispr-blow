import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** A value from the app that is read again whenever the app says it changed. */
export function useLive<T>(command: string, event: string, every?: number): T | null {
  const [value, setValue] = useState<T | null>(null);
  const refresh = useCallback(() => invoke<T>(command).then(setValue), [command]);

  useEffect(() => {
    const unlisten = listen(event, refresh);
    unlisten.then(refresh);
    // Catches changes made outside the app, such as a permission being granted.
    window.addEventListener("focus", refresh);
    // Windows opened after the event was sent would otherwise show old values.
    const timer = every ? setInterval(refresh, every) : undefined;
    return () => {
      if (timer) clearInterval(timer);
      window.removeEventListener("focus", refresh);
      unlisten.then((stop) => stop());
    };
  }, [event, refresh, every]);

  return value;
}
