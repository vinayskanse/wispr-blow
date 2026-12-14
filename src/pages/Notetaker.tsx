import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import DeleteIcon from "@mui/icons-material/DeleteOutlineRounded";
import CopyIcon from "@mui/icons-material/ContentCopyRounded";
import OpenIcon from "@mui/icons-material/OpenInNewRounded";
import CheckIcon from "@mui/icons-material/CheckRounded";
import MoreIcon from "@mui/icons-material/MoreVertRounded";
import DownloadIcon from "@mui/icons-material/FileDownloadOutlined";
import StopIcon from "@mui/icons-material/StopRounded";
import RecordIcon from "@mui/icons-material/FiberManualRecordRounded";
import TodayIcon from "@mui/icons-material/CalendarTodayRounded";
import FolderIcon from "@mui/icons-material/FolderOutlined";
import AddIcon from "@mui/icons-material/AddRounded";
import WaveIcon from "@mui/icons-material/GraphicEqRounded";
import SparkIcon from "@mui/icons-material/AutoAwesomeRounded";
import SendIcon from "@mui/icons-material/ArrowUpwardRounded";
import PeopleIcon from "@mui/icons-material/PeopleAltRounded";
import CloseIcon from "@mui/icons-material/CloseRounded";
import Calendar from "../components/Calendar";
import { CreateFolder, FolderPicker } from "../components/Folders";
import { useLive } from "../hooks";
import type { Meeting, MeetingLine, MeetingStatus } from "../types";

type Tab = "thoughts" | "transcript" | "summary";

const clock = (s: number) => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
const when = (ms: number) =>
  new Date(ms).toLocaleString([], { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });

// Fewer spoken words than this, and nothing typed, is probably a mistake. Also in notetaker.rs.
const FEW_WORDS = 20;
const wordCount = (m: Meeting) => m.lines.reduce((sum, l) => sum + l.text.split(/\s+/).filter(Boolean).length, 0);

const day = (ms: number) =>
  new Date(ms).toDateString() === new Date().toDateString()
    ? "Today"
    : new Date(ms).toLocaleDateString([], { month: "short", day: "numeric" });

const TABS: { id: Tab; label: string; Icon?: typeof WaveIcon }[] = [
  { id: "thoughts", label: "My thoughts" },
  { id: "transcript", label: "Transcript", Icon: WaveIcon },
  { id: "summary", label: "Summary", Icon: SparkIcon },
];

// What a line is labelled. The same is in notetaker.rs.
const speakerName = (m: Meeting, l: MeetingLine) => (l.speaker ? m.names[l.speaker] || `Speaker ${l.speaker}` : l.who);

const markdown = (m: Meeting) =>
  [
    `# ${m.title.trim() || `Meeting, ${when(m.id)}`}`,
    m.attendees.length && `Invited: ${m.attendees.join(", ")}`,
    m.summary && `${m.summary}`,
    m.thoughts.trim() && `## My notes\n${m.thoughts.trim()}`,
    m.lines.length && `## Transcript\n${m.lines.map((l) => `**${speakerName(m, l)}** (${clock(l.at)}): ${l.text}`).join("\n\n")}`,
  ]
    .filter(Boolean)
    .join("\n\n");

/** One box for each of the others who were told apart, to give them a name. */
function SpeakerNames({ meeting }: { meeting: Meeting }) {
  // The box being typed in is not overwritten by what was last saved.
  const [draft, setDraft] = useState<{ speaker: number; name: string } | null>(null);
  const speakers = [...new Set(meeting.lines.map((l) => l.speaker ?? 0))].filter(Boolean).sort((a, b) => a - b);
  if (speakers.length === 0) return null;
  return (
    <div className="speakers">
      {speakers.map((speaker) => (
        <input
          key={speaker}
          className="chip"
          aria-label={`Name of speaker ${speaker}`}
          title="Type a name"
          placeholder={`Speaker ${speaker}`}
          value={draft?.speaker === speaker ? draft.name : (meeting.names[speaker] ?? "")}
          onFocus={() => setDraft({ speaker, name: meeting.names[speaker] ?? "" })}
          onBlur={() => setDraft(null)}
          onChange={(e) => {
            setDraft({ speaker, name: e.target.value });
            invoke("meeting_name", { id: meeting.id, speaker, name: e.target.value });
          }}
        />
      ))}
    </div>
  );
}

/** Shown when meeting notes need the system audio permission. Starts them once it is given. */
function PermissionCard({ onGranted }: { onGranted: () => void }) {
  useEffect(() => {
    const timer = setInterval(async () => {
      if ((await invoke<string>("system_audio_state")) === "granted") onGranted();
    }, 1000);
    return () => clearInterval(timer);
  }, [onGranted]);
  return (
    <div className="permission">
      <strong>Allow system audio</strong>
      <p className="muted small">
        Meeting notes need permission to hear the sound on this Mac, such as the other people on a call or video. It
        listens only while notes are running. Allow it in the box macOS shows, or in System Settings.
      </p>
      <button className="primary" onClick={() => invoke("request_system_audio")}>
        Allow
      </button>
    </div>
  );
}

function Notetaker({ compact = false, open }: { compact?: boolean; open?: number }) {
  const meetings = useLive<Meeting[]>("meetings", "meetings", 1000) ?? [];
  const status = useLive<MeetingStatus>("meeting_status", "meeting-status", 1000);
  const [picked, setPicked] = useState<number | null>(null);
  const [tab, setTab] = useState<Tab>("transcript");
  const [thoughts, setThoughts] = useState("");
  const [label, setLabel] = useState({ title: "", folder: "" });
  // Which folder the list shows; empty means all of them.
  const [only, setOnly] = useState("");
  const [problem, setProblem] = useState("");
  const [copied, setCopied] = useState(false);
  const [menu, setMenu] = useState(false);
  const changed = useRef(false);
  // The box being typed in is not overwritten by what was last saved.
  const typing = useRef("");
  const [creating, setCreating] = useState(false);
  const [question, setQuestion] = useState("");
  const [asked, setAsked] = useState<{ id: number; question: string; answer: string } | null>(null);
  const [asking, setAsking] = useState(false);
  const feed = useRef<HTMLDivElement>(null);

  const busy = status?.state === "recording" || status?.state === "summarizing";
  const live = status?.state === "recording" ? status.id : null;
  const id = picked ?? live ?? meetings[0]?.id ?? null;
  const meeting = meetings.find((m) => m.id === id) ?? null;
  const folders = useLive<string[]>("folders", "meetings", 1000) ?? [];
  const listed = folders.includes(only) ? meetings.filter((m) => m.folder === only) : meetings;
  const loaded = meeting !== null;

  // The side panel asked for this meeting, with its summary.
  useEffect(() => {
    if (open === undefined) return;
    setPicked(open);
    setTab("summary");
  }, [open]);

  // A new meeting starts empty on the transcript; when it ends, show the summary.
  useEffect(() => {
    if (status?.state === "recording") {
      setPicked(status.id);
      setTab("transcript");
    } else if (status?.state === "summarizing") {
      setPicked(status.id);
      setTab("summary");
    }
  }, [status?.state, status?.id]);

  // Show what is saved, including what was typed in the other window.
  useEffect(() => {
    changed.current = false;
    typing.current = "";
  }, [id]);

  useEffect(() => {
    if (typing.current !== "thoughts") setThoughts(meeting?.thoughts ?? "");
    if (typing.current !== "title") setLabel({ title: meeting?.title ?? "", folder: meeting?.folder ?? "" });
  }, [id, loaded, meeting?.thoughts, meeting?.title, meeting?.folder]);

  const rename = (next: typeof label) => {
    setLabel(next);
    if (id !== null) invoke("meeting_label", { id, ...next });
  };

  const ask = async (text: string) => {
    if (id === null || asking || !text.trim()) return;
    setAsking(true);
    setQuestion("");
    setAsked({ id, question: text.trim(), answer: "" });
    const answer = await invoke<string>("meeting_ask", { id, question: text.trim() }).catch((e) => String(e));
    setAsked({ id, question: text.trim(), answer });
    setAsking(false);
  };

  useEffect(() => {
    if (id === null || !changed.current) return;
    const timer = setTimeout(() => invoke("meeting_thoughts", { id, text: thoughts }), 500);
    return () => clearTimeout(timer);
  }, [id, thoughts]);

  // Follow the newest words while recording.
  useEffect(() => {
    if (live && tab === "transcript") feed.current?.scrollTo({ top: feed.current.scrollHeight });
  }, [meeting?.lines.length, live, tab]);

  // Seconds counter for the running meeting.
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    if (!live) return;
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, [live]);

  const starting = useRef(false);
  const start = async () => {
    if (starting.current) return;
    starting.current = true;
    setProblem("");
    try {
      const started = await invoke<number>("meeting_start");
      setPicked(started);
      setTab("transcript");
    } catch (e) {
      setProblem(String(e));
    } finally {
      starting.current = false;
    }
  };

  const copy = async () => {
    if (!meeting) return;
    await navigator.clipboard.writeText(markdown(meeting));
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  const download = async () => {
    if (!meeting) return;
    setMenu(false);
    try {
      await invoke("meeting_download", { id: meeting.id, text: markdown(meeting) });
    } catch (e) {
      setProblem(String(e));
    }
  };

  const remove = async (m: Meeting) => {
    await invoke("meeting_delete", { id: m.id });
    if (m.id === id) setPicked(null);
    window.dispatchEvent(new Event("focus"));
  };

  const recButton = live ? (
    <button className="primary rec" onClick={() => invoke("meeting_stop")}>
      <StopIcon fontSize="small" /> Stop · {clock(Math.max(0, Math.floor((now - live) / 1000)))}
    </button>
  ) : (
    <button className="primary" disabled={busy} onClick={start}>
      <RecordIcon fontSize="small" /> {status?.state === "summarizing" ? "Summarising…" : compact ? "Start" : "Start meeting"}
    </button>
  );

  const shown = problem || (status && (status.id === id || status.id === 0) ? status.error : "");
  const needsPermission = shown.startsWith("permission:");
  const error = needsPermission ? "" : shown;

  const words = meeting ? wordCount(meeting) : 0;
  const little = meeting !== null && words < FEW_WORDS && !thoughts.trim();

  const keep = (m: Meeting) => invoke("meeting_keep", { id: m.id });

  const actions = (
    <div className="actions">
      {compact && (
        <button className="icon" title="Open in the app" aria-label="Open in the app" onClick={() => id !== null && invoke("open_in_app", { id })}>
          <OpenIcon fontSize="small" />
        </button>
      )}
      <button className="icon" title="Copy as Markdown" aria-label="Copy as Markdown" onClick={copy}>
        {copied ? <CheckIcon fontSize="small" /> : <CopyIcon fontSize="small" />}
      </button>
      <div className="menu-wrap">
        <button className="icon" aria-label="More" onClick={() => setMenu(!menu)}>
          <MoreIcon fontSize="small" />
        </button>
        {menu && (
          <>
            <div className="backdrop" onClick={() => setMenu(false)} />
            <div className="menu">
              <button onClick={download}>
                <DownloadIcon fontSize="small" /> Download transcript
              </button>
            </div>
          </>
        )}
      </div>
    </div>
  );

  return (
    <div className={compact ? "pad compact" : "pad"}>
      <aside>
        {!compact && recButton}
        {!compact && <Calendar />}
        <div className="folder-list">
          <button className={folders.includes(only) ? "" : "on"} onClick={() => setOnly("")}>
            All notes
          </button>
          {folders.map((f) => (
            <div key={f} className="row">
              <button className={f === only ? "on" : ""} onClick={() => setOnly(f)}>
                <FolderIcon fontSize="small" /> {f}
              </button>
              <button className="icon" aria-label={`Delete folder ${f}`} title="Delete folder (its notes stay)" onClick={() => invoke("folder_delete", { name: f })}>
                <CloseIcon fontSize="small" />
              </button>
            </div>
          ))}
          <button className="add" onClick={() => setCreating(true)}>
            <AddIcon fontSize="small" /> New folder
          </button>
          {creating && (
            <CreateFolder
              onCreated={(name) => {
                setOnly(name);
                setCreating(false);
              }}
              onClose={() => setCreating(false)}
            />
          )}
        </div>
        <ul>
          {listed.map((m) => (
            <li key={m.id} className={m.id === id ? "on" : ""}>
              <button className="pick" onClick={() => setPicked(m.id)}>
                <strong>{m.title.trim() || when(m.id)}</strong>
                <span className="muted small">
                  {m.title.trim() ? `${when(m.id)} · ` : ""}
                  {m.id === live ? "Recording…" : m.seconds ? clock(m.seconds) : "No audio"}
                </span>
              </button>
              <button
                className="icon"
                aria-label="Delete meeting"
                disabled={busy && m.id === status?.id}
                onClick={() => remove(m)}
              >
                <DeleteIcon fontSize="small" />
              </button>
            </li>
          ))}
        </ul>
      </aside>
      <section className="meeting">
        {!meeting ? (
          <>
            <div className="intro">
              <p className="muted">
                Press <strong>Start meeting</strong> to write down a call, a lecture or a video. You are labelled <em>You</em>. Other people, on the call or
                in the room with you, are labelled Speaker 1, Speaker 2 and so on. Up to 4 voices on your mic and 4 on the call; it can get them wrong. Everything stays on this Mac.
              </p>
              <p className="muted small">Use headphones so your mic does not hear the speakers.</p>
              {error && <p className="warn-text">{error}</p>}
              {needsPermission && <PermissionCard onGranted={start} />}
            </div>
            {compact && <div className="bottom">{recButton}</div>}
          </>
        ) : (
          <>
            {actions}
            <input
              className="name"
              aria-label="Note title"
              value={label.title}
              placeholder="New note"
              onFocus={() => (typing.current = "title")}
              onBlur={() => (typing.current = "")}
              onChange={(e) => rename({ ...label, title: e.target.value })}
            />
            <div className="chips">
              <span className="chip" title={when(meeting.id)}>
                <TodayIcon /> {day(meeting.id)}
              </span>
              {meeting.attendees.length > 0 && (
                <span className="chip" title={meeting.attendees.join(", ")}>
                  <PeopleIcon /> {meeting.attendees.slice(0, 2).join(", ")}
                  {meeting.attendees.length > 2 && ` +${meeting.attendees.length - 2}`}
                </span>
              )}
              <FolderPicker folders={folders} value={label.folder} onPick={(folder) => rename({ ...label, folder })} />
            </div>
            <div className="tabs" role="tablist">
              {TABS.map(({ id: t, label: name, Icon }) => (
                <button key={t} role="tab" aria-selected={tab === t} className={tab === t ? "on" : ""} onClick={() => setTab(t)}>
                  {Icon && <Icon />} {name}
                </button>
              ))}
            </div>
            {error && <p className="warn-text">{error}</p>}
            {needsPermission && <PermissionCard onGranted={start} />}
            {tab === "thoughts" && (
              <textarea
                value={thoughts}
                placeholder="Write your notes here. We'll make a separate summary at the end."
                onFocus={() => (typing.current = "thoughts")}
                onBlur={() => (typing.current = "")}
                onChange={(e) => {
                  changed.current = true;
                  setThoughts(e.target.value);
                }}
              />
            )}
            {tab === "transcript" && <SpeakerNames key={meeting.id} meeting={meeting} />}
            {tab === "transcript" && (
              <div className="feed" ref={feed}>
                {meeting.lines.length === 0 && (
                  <p className="muted">{meeting.id === live ? "Listening… words appear after each pause." : "Nothing was heard."}</p>
                )}
                {meeting.lines.map((l, i) => (
                  <div key={i} className={`line ${l.who === "You" ? "me" : ""}`}>
                    <span className="muted small">
                      {speakerName(meeting, l)} · {clock(l.at)}
                    </span>
                    <p>{l.text}</p>
                  </div>
                ))}
              </div>
            )}
            {tab === "summary" && (
              <div className="feed">
                {status?.state === "summarizing" && status.id === meeting.id ? (
                  <p className="muted">Writing the summary…</p>
                ) : meeting.summary ? (
                  <pre className="summary">{meeting.summary}</pre>
                ) : little && meeting.id !== live ? (
                  <div className="confirm">
                    <strong>{words ? "Summarise this?" : "Nothing to summarise"}</strong>
                    <p className="muted small">
                      {words
                        ? `Only ${words} ${words === 1 ? "word was" : "words were"} captured, which may be too little for a useful summary.`
                        : "Nothing was heard and no notes were typed."}
                    </p>
                    <div>
                      <button onClick={() => remove(meeting)}>Discard</button>
                      {words > 0 && (
                        <button
                          className="primary"
                          disabled={busy}
                          onClick={async () => {
                            await keep(meeting);
                            invoke("meeting_summarize", { id: meeting.id });
                          }}
                        >
                          Summarise anyway
                        </button>
                      )}
                    </div>
                  </div>
                ) : (
                  <p className="muted">
                    {meeting.id === live ? "The summary appears after you stop." : "No summary yet."}{" "}
                    {meeting.id !== live && (
                      <button disabled={busy} onClick={() => invoke("meeting_summarize", { id: meeting.id })}>
                        Summarise
                      </button>
                    )}
                  </p>
                )}
              </div>
            )}
            {asked && asked.id === meeting.id && (
              <div className="answer">
                <button className="icon" aria-label="Close answer" onClick={() => setAsked(null)}>
                  <CloseIcon fontSize="small" />
                </button>
                <strong>{asked.question}</strong>
                <p className={asked.answer ? "" : "muted"}>{asked.answer || "Thinking…"}</p>
              </div>
            )}
            <div className="bottom">
              {compact && recButton}
              <form
                className="ask"
                onSubmit={(e) => {
                  e.preventDefault();
                  ask(question);
                }}
              >
                <input value={question} placeholder="Ask anything" onChange={(e) => setQuestion(e.target.value)} />
                {question.trim() ? (
                  <button className="send" aria-label="Ask" disabled={asking}>
                    <SendIcon />
                  </button>
                ) : (
                  <button type="button" className="chip" disabled={asking} onClick={() => ask("What did I miss?")}>
                    What did I miss?
                  </button>
                )}
              </form>
            </div>
          </>
        )}
      </section>
    </div>
  );
}

export default Notetaker;
