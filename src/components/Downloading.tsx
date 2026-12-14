import { useLive } from "../hooks";
import type { ModelsView } from "../types";

/** What a new install is still fetching, so that waiting does not look like a fault. */
function Downloading() {
  const view = useLive<ModelsView>("get_models", "models", 3000);
  if (!view) return null;
  const speech = view.speech.find((m) => m.active);
  // A model for newly chosen languages; the old one stays in use until it is ready.
  const next = view.speech.find((m) => m.progress);
  const text = view.text.find((m) => m.active);
  const lines = [
    next?.progress && `Downloading ${next.name}: ${Math.floor((next.progress.done * 100) / next.progress.total)}% of ${(next.megabytes / 1000).toFixed(1)} GB.`,
    speech && !speech.installed && !next && `Downloading the speech model (${speech.megabytes} MB). Dictation starts after it.`,
    text?.progress &&
      `Downloading the text cleanup model: ${Math.floor((text.progress.done * 100) / text.progress.total)}% of ${(text.megabytes / 1000).toFixed(1)} GB. Until then text is typed as heard.`,
  ].filter(Boolean);
  return (
    <>
      {lines.map((line, i) => (
        <p key={i} className="muted small downloading">
          {line}
        </p>
      ))}
    </>
  );
}

export default Downloading;
