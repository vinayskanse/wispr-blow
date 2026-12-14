import { useEffect, useRef, useState, type CSSProperties, type PointerEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useLive } from "../hooks";
import type { Status } from "../types";

/** How tall each bar of the waveform can get, tallest in the middle. */
const SHAPE = [0.35, 0.55, 0.75, 0.9, 1, 0.9, 0.75, 0.55, 0.35];
const NOTICE_MS = 1600;
/// Each hint is shown this many times, then never again.
const HINT_TIMES = 3;
/// A press that moves further than this drags the bar instead of clicking it.
const DRAG_PX = 4;

/** Where the window has put the pill; bar.rs works it out for each edge. */
type Layout = { pillX: number; down: boolean; notesLeft: boolean };

/** True for the first few calls with this name, counted across restarts. */
function firstTimes(name: string): boolean {
  const key = `hint-${name}`;
  const seen = Number(localStorage.getItem(key) ?? 0);
  if (seen >= HINT_TIMES) return false;
  localStorage.setItem(key, String(seen + 1));
  return true;
}

function Wave() {
  const bars = useRef<(HTMLElement | null)[]>([]);
  useEffect(() => {
    let level = 0;
    let shown = 0;
    let frame = 0;
    const draw = (time: number) => {
      // Rise quickly, fall slowly.
      shown += (level - shown) * (level > shown ? 0.45 : 0.12);
      bars.current.forEach((bar, i) => {
        const wobble = 0.75 + 0.25 * Math.sin(time / 90 + i * 1.7);
        if (bar) bar.style.height = `${3 + shown * SHAPE[i] * wobble * 17}px`;
      });
      frame = requestAnimationFrame(draw);
    };
    frame = requestAnimationFrame(draw);
    const stop = listen<number>("level", (event) => (level = event.payload));
    return () => {
      cancelAnimationFrame(frame);
      stop.then((unlisten) => unlisten());
    };
  }, []);

  return (
    <div className="wave">
      {SHAPE.map((_, i) => (
        <i key={i} ref={(bar) => void (bars.current[i] = bar)} />
      ))}
    </div>
  );
}

function Bar() {
  const status = useLive<Status>("get_status", "status");
  const [hover, setHover] = useState(false);
  const [notice, setNotice] = useState("");
  const [notesHint, setNotesHint] = useState(false);
  const [teachDictate, setTeachDictate] = useState(false);
  const [teachNotes, setTeachNotes] = useState(false);
  const layout = useLive<Layout | null>("get_bar_layout", "bar-layout");
  const pillX = layout?.pillX ?? 180;
  const press = useRef<{ x: number; y: number } | null>(null);
  const dragged = useRef(false);

  useEffect(() => {
    const stops = [
      listen<boolean>("bar-hover", (event) => setHover(event.payload)),
      listen<string>("bar-notice", (event) => setNotice(event.payload)),
    ];
    return () => stops.forEach((stop) => stop.then((unlisten) => unlisten()));
  }, []);

  useEffect(() => {
    if (!notice) return;
    const timer = setTimeout(() => setNotice(""), NOTICE_MS);
    return () => clearTimeout(timer);
  }, [notice]);

  const state = status?.state;
  const mode =
    state === "recording"
      ? status?.fromBar
        ? "buttons"
        : "listening"
      : state === "working" || state === "preparing"
        ? "working"
        : notice
          ? "notice"
          : hover
            ? "hover"
            : "idle";

  // Decide once per hover whether the hint is still worth showing.
  useEffect(() => {
    if (mode === "hover") setTeachDictate(firstTimes("dictate"));
  }, [mode === "hover"]);

  const act = (action: string) => invoke("bar_action", { action });
  const pressDown = (event: PointerEvent<HTMLDivElement>) => {
    dragged.current = false;
    press.current = null;
    if (event.button !== 0 || (event.target as Element).closest("button")) return;
    press.current = { x: event.screenX, y: event.screenY };
    // Keeps the moves coming if the mouse leaves the small pill at once.
    event.currentTarget.setPointerCapture(event.pointerId);
  };
  const pressMove = (event: PointerEvent) => {
    const from = press.current;
    if (!from || !(event.buttons & 1) || Math.hypot(event.screenX - from.x, event.screenY - from.y) < DRAG_PX) return;
    press.current = null;
    dragged.current = true;
    invoke("bar_drag");
  };
  const hint =
    mode === "hover" && notesHint && teachNotes ? (
      <>
        Start Notetaker <b>fn+M</b>
      </>
    ) : mode === "hover" && !notesHint && teachDictate ? (
      <>
        Click or tap <b>fn</b> to dictate
      </>
    ) : mode === "working" && state === "preparing" ? (
      "Loading the speech model…"
    ) : null;

  return (
    <div className={`stage ${layout?.down ? "down" : ""}`} style={{ "--x": `${pillX}px` } as CSSProperties}>
      <div className={`hint ${hint ? "show" : ""}`}>{hint}</div>
      <button
        className={`notes-button ${mode === "hover" || mode === "idle" ? "" : "gone"} ${mode === "hover" ? "show" : ""} ${layout?.notesLeft ? "left" : ""}`}
        aria-label="Start Notetaker"
        onMouseEnter={() => {
          setNotesHint(true);
          setTeachNotes(firstTimes("notes"));
        }}
        onMouseLeave={() => setNotesHint(false)}
        onClick={() => act("notes")}
      >
        <svg viewBox="0 0 12 12">
          <circle cx="6" cy="6" r="3.6" />
          <circle cx="6" cy="6" r="1.5" className="fill" />
        </svg>
      </button>
      <div
        // Near the left side, Finish goes first so that it is what ends up under the mouse.
        className={`pill ${mode} ${pillX < 68 ? "reverse" : ""}`}
        onPointerDown={pressDown}
        onPointerMove={pressMove}
        // The pill follows the mouse, so letting go after a drag also clicks it.
        onClick={mode === "hover" ? () => !dragged.current && act("start") : undefined}
      >
        {mode === "hover" && (
          <svg className="mic" viewBox="0 0 12 12">
            <rect x="4.3" y="1" width="3.4" height="6" rx="1.7" />
            <path d="M2.6 5.6a3.4 3.4 0 0 0 6.8 0M6 9v2" />
          </svg>
        )}
        {mode === "listening" && <Wave />}
        {mode === "buttons" && (
          <>
            <button className="cancel" aria-label="Cancel" onClick={() => act("cancel")}>
              <svg viewBox="0 0 12 12">
                <path d="M3 3l6 6M9 3l-6 6" />
              </svg>
            </button>
            <Wave />
            <button className="done" aria-label="Finish" onClick={() => act("finish")}>
              <svg viewBox="0 0 12 12">
                <path d="M2.5 6.3l2.4 2.4 4.6-5" />
              </svg>
            </button>
          </>
        )}
        {mode === "working" && (
          <div className="dots loading">
            {SHAPE.map((_, i) => (
              <i key={i} style={{ animationDelay: `${i * 80}ms` }} />
            ))}
          </div>
        )}
        {mode === "notice" && <span className="text">{notice}</span>}
      </div>
    </div>
  );
}

export default Bar;
