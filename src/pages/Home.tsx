import MicIcon from "@mui/icons-material/MicRounded";
import WarningIcon from "@mui/icons-material/WarningAmberRounded";
import Downloading from "../components/Downloading";
import Entries from "../components/Entries";
import { useLive } from "../hooks";
import type { Entry, Status } from "../types";

const LABELS: Record<string, string> = {
  preparing: "Loading the speech model…",
  ready: "Ready when you are",
  recording: "Listening…",
  working: "Writing…",
};

const countWords = (text: string) => text.split(/\s+/).filter(Boolean).length;

function Home({ onFixPermissions }: { onFixPermissions: () => void }) {
  const status = useLive<Status>("get_status", "status");
  const history = useLive<Entry[]>("get_history", "history") ?? [];
  if (!status) return null;

  const words = history.reduce((sum, e) => sum + countWords(e.text), 0);
  // Speaking speed, from the dictations that recorded how long they took.
  const timed = history.filter((e) => e.seconds > 0);
  const seconds = timed.reduce((sum, e) => sum + e.seconds, 0);
  const speed = seconds ? Math.round((timed.reduce((sum, e) => sum + countWords(e.text), 0) * 60) / seconds) : 0;
  const today = history.filter((e) => new Date(e.time).toDateString() === new Date().toDateString());
  const stats = [
    { label: "words this week", value: words.toLocaleString() },
    { label: "words a minute", value: speed || "–" },
    { label: "dictations today", value: today.length },
  ];

  return (
    <div className="home">
      <div>
        <div className={`hero ${status.state}`}>
          <div className="orb">
            <MicIcon />
          </div>
          <div>
            <h1>{LABELS[status.state] ?? "Starting…"}</h1>
            <p>
              Tap <kbd>fn</kbd> to start and stop, or hold <kbd>fn</kbd> <kbd>Space</kbd>. Works with this window
              closed.
            </p>
          </div>
        </div>

        <Downloading />

        {!status.canPaste && (
          <div className="warning">
            <WarningIcon fontSize="small" />
            <span>A permission is missing, so Wispr Blow cannot type into other apps.</span>
            <button className="primary" onClick={onFixPermissions}>
              Fix
            </button>
          </div>
        )}
        {status.error && (
          <div className="warning">
            <WarningIcon fontSize="small" />
            <span>{status.error}</span>
          </div>
        )}

        {history.length === 0 && <p className="muted">Your dictations will appear here.</p>}
        <Entries entries={history.slice(0, 5)} />
      </div>

      <aside>
        <div className="card">
          {stats.map((s) => (
            <div className="stat" key={s.label}>
              <strong>{s.value}</strong>
              <span>{s.label}</span>
            </div>
          ))}
        </div>
      </aside>
    </div>
  );
}

export default Home;
