import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import ChatIcon from "@mui/icons-material/ChatRounded";
import WorkIcon from "@mui/icons-material/WorkRounded";
import MailIcon from "@mui/icons-material/MailRounded";
import OtherIcon from "@mui/icons-material/AppsRounded";
import type { Tone, Tones } from "../types";

const KINDS = [
  { id: "personal", Icon: ChatIcon, title: "Personal messages", apps: "WhatsApp, Messages, Telegram, Signal, Discord, Instagram" },
  { id: "work", Icon: WorkIcon, title: "Work messages", apps: "Slack, Teams, Google Chat" },
  { id: "email", Icon: MailIcon, title: "Email", apps: "Mail, Outlook, Spark, Superhuman, Mimestream" },
  { id: "other", Icon: OtherIcon, title: "Everything else", apps: "Other apps, including websites in a browser" },
] as const;

const TONES: { id: Tone; name: string; example: string }[] = [
  { id: "formal", name: "Formal", example: "Hey, I'm running late. See you at 5." },
  { id: "casual", name: "Casual", example: "Hey, I'm running late. See you at 5" },
  { id: "veryCasual", name: "Very casual", example: "hey, I'm running late. see you at 5" },
];

function Style() {
  const [tones, setTones] = useState<Tones | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    invoke<Tones>("get_style").then(setTones);
  }, []);
  if (!tones) return null;

  const choose = (kind: keyof Tones, tone: Tone) => {
    const next = { ...tones, [kind]: tone };
    setTones(next);
    invoke("save_style", { tones: next }).then(
      () => setError(""),
      (e) => setError(String(e)),
    );
  };

  return (
    <div className="column">
      <h1>Style</h1>
      <p className="muted">
        Choose how your text looks in each kind of app. Only capitals and the last full stop change, never your words.
      </p>
      {error && <p className="warning">{error}</p>}
      <ul className="card list rows">
        {KINDS.map(({ id, Icon, title, apps }) => (
          <li key={id}>
            <Icon fontSize="small" />
            <div>
              <strong>{title}</strong>
              <div className="muted small">{apps}</div>
              <div className="small">{TONES.find((t) => t.id === tones[id])?.example}</div>
            </div>
            <select aria-label={title} value={tones[id]} onChange={(e) => choose(id, e.target.value as Tone)}>
              {TONES.map((t) => (
                <option key={t.id} value={t.id}>
                  {t.name}
                </option>
              ))}
            </select>
          </li>
        ))}
      </ul>
    </div>
  );
}

export default Style;
