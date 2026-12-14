import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import CheckIcon from "@mui/icons-material/CheckRounded";
import CopyIcon from "@mui/icons-material/ContentCopyRounded";
import DeleteIcon from "@mui/icons-material/DeleteOutlineRounded";
import type { Entry } from "../types";

function dayName(time: number) {
  const day = new Date(time);
  const yesterday = new Date(Date.now() - 86_400_000);
  if (day.toDateString() === new Date().toDateString()) return "Today";
  if (day.toDateString() === yesterday.toDateString()) return "Yesterday";
  return day.toLocaleDateString(undefined, { weekday: "long", day: "numeric", month: "short" });
}

/** Dictations grouped by day, newest first, with copy and delete. */
function Entries({ entries }: { entries: Entry[] }) {
  const [copied, setCopied] = useState<number | null>(null);
  const days = new Map<string, Entry[]>();
  for (const entry of entries) {
    const day = dayName(entry.time);
    days.set(day, [...(days.get(day) ?? []), entry]);
  }

  const copy = async (entry: Entry) => {
    await navigator.clipboard.writeText(entry.text);
    setCopied(entry.time);
    setTimeout(() => setCopied(null), 1500);
  };

  return [...days].map(([day, list]) => (
    <section key={day}>
      <h2>{day}</h2>
      <ul className="timeline">
        {list.map((entry) => (
          <li key={entry.time}>
            <time>
              {new Date(entry.time).toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" })}
            </time>
            <div className="bubble">
              <p>{entry.text}</p>
              {entry.raw && <p className="heard">Heard: {entry.raw}</p>}
              <div className="tools">
                <button className="icon" aria-label="Copy" onClick={() => copy(entry)}>
                  {copied === entry.time ? <CheckIcon fontSize="small" /> : <CopyIcon fontSize="small" />}
                </button>
                <button className="icon" aria-label="Delete" onClick={() => invoke("delete_history", { time: entry.time })}>
                  <DeleteIcon fontSize="small" />
                </button>
              </div>
            </div>
          </li>
        ))}
      </ul>
    </section>
  ));
}

export default Entries;
