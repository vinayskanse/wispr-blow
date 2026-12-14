import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

type Item = {
  what: string;
  name: string;
  megabytes: number;
  installed: boolean;
  progress: { done: number; total: number } | null;
};

const size = (megabytes: number) => (megabytes < 1000 ? `${megabytes} MB` : `${(megabytes / 1000).toFixed(1)} GB`);

/** The last setup screen: every model, listed and downloaded before the app opens. */
function Install({ codes, meetings, onDone }: { codes: string[]; meetings: boolean; onDone: () => void }) {
  const [items, setItems] = useState<Item[] | null>(null);
  const [error, setError] = useState("");

  const start = () => {
    setError("");
    invoke("install_models", { codes, meetings }).catch((e) => setError(String(e)));
  };

  useEffect(() => {
    let timer: number | undefined;
    let gone = false;
    const check = async () => {
      const next = await invoke<Item[]>("setup_models", { codes, meetings });
      if (gone) return;
      setItems(next);
      timer = setTimeout(check, 500);
    };
    // Ask only after the downloads have begun, so none looks stopped.
    invoke("install_models", { codes, meetings })
      .catch((e) => setError(String(e)))
      .then(check);
    return () => {
      gone = true;
      clearTimeout(timer);
    };
  }, []);

  if (!items) return null;
  const ready = items.every((item) => item.installed);
  const stopped = !ready && items.every((item) => item.installed || !item.progress);
  const total = items.reduce((sum, item) => sum + item.megabytes, 0);

  return (
    <main>
      <h1>{ready ? "Wispr Blow is ready" : "Installing models"}</h1>
      <p className="muted small">
        {items.length} models, {size(total)} in all. They stay on this Mac and work offline.
      </p>
      <ul className="steps">
        {items.map((item) => {
          const percent = item.installed
            ? 100
            : item.progress?.total
              ? Math.min(100, Math.floor((item.progress.done * 100) / item.progress.total))
              : 0;
          return (
            <li key={item.name}>
              <div>
                <strong>{item.name}</strong>
                <p>
                  {item.what} · {size(item.megabytes)}
                </p>
                <div className="download">
                  <progress max={100} value={percent} aria-label={item.name} />
                  <span className="muted small">{item.installed ? "Installed" : item.progress ? `${percent}%` : "Stopped"}</span>
                </div>
              </div>
            </li>
          );
        })}
      </ul>
      {stopped && (
        <p className="muted small">
          {error || "A download stopped. Check the internet connection and free disk space."}{" "}
          <button className="link" onClick={start}>
            Try again
          </button>
          {" · "}
          <button className="link" onClick={onDone}>
            Continue without it
          </button>
        </p>
      )}
      <button className="primary" disabled={!ready} onClick={onDone}>
        Start using Wispr Blow
      </button>
    </main>
  );
}

export default Install;
