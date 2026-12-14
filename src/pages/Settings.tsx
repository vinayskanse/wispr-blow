import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import CheckIcon from "@mui/icons-material/CheckRounded";
import CopyIcon from "@mui/icons-material/ContentCopyRounded";
import FeedbackIcon from "@mui/icons-material/ChatBubbleOutlineRounded";
import SoundIcon from "@mui/icons-material/VolumeUpRounded";
import LicenceIcon from "@mui/icons-material/GavelRounded";
import ModelsIcon from "@mui/icons-material/ModelTrainingRounded";
import UpdateIcon from "@mui/icons-material/SystemUpdateAltRounded";
import DailyIcon from "@mui/icons-material/EventRepeatRounded";
import LanguageIcon from "@mui/icons-material/LanguageRounded";
import Downloading from "../components/Downloading";
import { LanguageChoice, useLanguages } from "../components/Languages";
import MeetingIcon from "@mui/icons-material/GroupsRounded";
import BarIcon from "@mui/icons-material/HorizontalRuleRounded";
import MenuIcon from "@mui/icons-material/MenuOpenRounded";
import TitleIcon from "@mui/icons-material/TitleRounded";
import CleanIcon from "@mui/icons-material/AutoFixHighRounded";
import KeyboardIcon from "@mui/icons-material/KeyboardRounded";
import ShieldIcon from "@mui/icons-material/VerifiedUserRounded";
import { useLive } from "../hooks";
import type { Settings, Update } from "../types";
import Models from "./Models";

const FEEDBACK_EMAIL = "kanasevinay9451@gmail.com";

function SettingsPage({ onSetUp, start = "main" }: { onSetUp: () => void; start?: "main" | "models" }) {
  const settings = useLive<Settings>("get_settings", "settings");
  const [copied, setCopied] = useState(false);
  const [view, setView] = useState(start);
  const { codes, setCodes, plan } = useLanguages();
  const [editing, setEditing] = useState(false);
  const moved = useLive<boolean>("bar_moved", "bar-moved");
  const update = useLive<Update>("get_update", "update");
  const spoken = codes.map((c) => new Intl.DisplayNames(["en"], { type: "language" }).of(c)).join(", ");
  if (!settings) return null;
  if (view === "models") return <Models onBack={() => setView("main")} />;

  const switches = [
    {
      name: "fnKey",
      Icon: KeyboardIcon,
      title: "Fn key dictation",
      help: "Off lets fn work as a normal key. Turns on again when the app restarts.",
    },
    { name: "cleanup", Icon: CleanIcon, title: "Clean up text", help: "Removes filler words and applies corrections." },
    { name: "meetingNotes", Icon: MeetingIcon, title: "Meeting notes", help: "Writes down calls, labels who is speaking and offers to start when a meeting begins." },
    { name: "sounds", Icon: SoundIcon, title: "Sounds", help: "A soft sound when dictation starts and stops." },
    { name: "bar", Icon: BarIcon, title: "Show flow bar", help: "The small bar. Drag it to any edge of the screen." },
    { name: "tray", Icon: MenuIcon, title: "Menu bar icon", help: "Off by default: the flow bar is enough. Open the app again from Spotlight to see this window." },
    { name: "menuText", Icon: TitleIcon, title: "Status text in menu bar", help: "Shows REC next to the menu bar icon while listening. Off by default." },
  ] as const;

  return (
    <div className="column">
      <h1 className="serif">Settings</h1>
      <ul className="card list rows">
        {switches.map(({ name, Icon, title, help }) => (
          <li key={name}>
            <Icon fontSize="small" />
            <div>
              <strong>{title}</strong>
              <div className="muted small">{help}</div>
            </div>
            {name === "bar" && moved && <button onClick={() => invoke("reset_bar")}>Move to bottom</button>}
            <input
              type="checkbox"
              role="switch"
              aria-label={title}
              checked={settings[name]}
              onChange={(e) => invoke("set_setting", { name, on: e.target.checked })}
            />
          </li>
        ))}
        <li className="wrap">
          <LanguageIcon fontSize="small" />
          <div>
            <strong>Languages you speak</strong>
            <div className="muted small">{spoken}</div>
          </div>
          <button
            onClick={async () => {
              if (editing) await invoke("set_languages", { codes });
              setEditing(!editing);
            }}
          >
            {editing ? "Save" : "Change"}
          </button>
          {editing && <LanguageChoice codes={codes} onChange={setCodes} plan={plan} />}
          <Downloading />
        </li>
        <li>
          <ModelsIcon fontSize="small" />
          <div>
            <strong>Models</strong>
            <div className="muted small">
              Speech: {settings.speechModel}. Cleanup: {settings.textModel}.
            </div>
          </div>
          <button onClick={() => setView("models")}>Manage</button>
        </li>
        <li>
          <ShieldIcon fontSize="small" />
          <div>
            <strong>Setup and permissions</strong>
            <div className="muted small">Microphone, Device Control and the fn key.</div>
          </div>
          <button onClick={onSetUp}>Open</button>
        </li>
        {update && (
          <li>
            <UpdateIcon fontSize="small" />
            <div>
              <strong>Version {update.version}</strong>
              <div className="muted small">
                {!update.setUp
                  ? "Updates are not set up yet."
                  : update.phase === "checking"
                    ? "Checking…"
                    : update.phase === "installing"
                      ? "Downloading the update. Wispr Blow restarts when it is done."
                      : update.message || (update.available ? `Wispr Blow ${update.available} is ready to install.` : "")}
              </div>
            </div>
            {update.setUp &&
              (update.available ? (
                <button className="primary" disabled={update.phase !== ""} onClick={() => invoke("install_update")}>
                  Update now
                </button>
              ) : (
                <button onClick={() => invoke("check_update")}>Check for updates</button>
              ))}
          </li>
        )}
        {update?.setUp && (
          <li>
            <DailyIcon fontSize="small" />
            <div>
              <strong>Check for updates automatically</strong>
              <div className="muted small">Once a day. Nothing is installed until you say so.</div>
            </div>
            <input
              type="checkbox"
              role="switch"
              aria-label="Check for updates automatically"
              checked={update.auto}
              onChange={(e) => invoke("set_auto_update", { on: e.target.checked })}
            />
          </li>
        )}
        <li>
          <LicenceIcon fontSize="small" />
          <div>
            <strong>Licences</strong>
            <div className="muted small">The open software inside Wispr Blow.</div>
          </div>
          <button onClick={() => invoke("open_licences")}>Open</button>
        </li>
        <li>
          <FeedbackIcon fontSize="small" />
          <div>
            <strong>Send feedback</strong>
            <div className="muted tiny">A bug, something you dislike, or kind words. Opens a Gmail draft in your browser.</div>
            <div className="muted tiny address-line">
              <span className="address">{FEEDBACK_EMAIL}</span>
              <button
                className="icon"
                title="Copy address"
                aria-label="Copy address"
                onClick={() => {
                  navigator.clipboard.writeText(FEEDBACK_EMAIL);
                  setCopied(true);
                  setTimeout(() => setCopied(false), 1500);
                }}
              >
                {copied ? <CheckIcon sx={{ fontSize: 14 }} /> : <CopyIcon sx={{ fontSize: 14 }} />}
              </button>
            </div>
          </div>
          <div className="actions">
            <button onClick={() => invoke("send_feedback", { kind: "bug" })}>Bug</button>
            <button onClick={() => invoke("send_feedback", { kind: "idea" })}>Dislike</button>
            <button onClick={() => invoke("send_feedback", { kind: "praise" })}>Kind words</button>
          </div>
        </li>
      </ul>
    </div>
  );
}

export default SettingsPage;
