import { invoke } from "@tauri-apps/api/core";
import EventIcon from "@mui/icons-material/EventRounded";
import { useLive } from "../hooks";
import type { CalendarView } from "../types";

const time = (s: number) => new Date(s * 1000).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });

/** Today's events still to come, or the button that connects the Mac's calendar. */
function Calendar() {
  // Read again often: events end, and access can change in System Settings.
  const view = useLive<CalendarView>("calendar_view", "calendar", 5000);
  if (!view) return null;
  const connect = () => invoke("calendar_connect");
  const disconnect = (
    <button className="link" onClick={() => invoke("calendar_disconnect")}>
      Disconnect calendar
    </button>
  );

  if (view.state === "off" || view.state === "ask") {
    return (
      <div className="calendar">
        <button onClick={connect}>
          <EventIcon fontSize="small" /> Connect calendar
        </button>
        <p className="muted small">See today's meetings and name your notes after them. It stays on this Mac.</p>
      </div>
    );
  }
  if (view.state === "denied") {
    return (
      <div className="calendar">
        <p className="warn-text small">
          Calendar access is off. Allow Wispr Blow under Calendars in System Settings, then open Wispr Blow again if nothing
          changes.
        </p>
        <button onClick={() => invoke("open_calendar_settings")}>Open System Settings</button>
        {disconnect}
      </div>
    );
  }

  const now = Date.now() / 1000;
  const midnight = new Date().setHours(24, 0, 0, 0) / 1000;
  const today = view.events.filter((e) => e.end > now && e.start < midnight);
  return (
    <div className="calendar">
      <h2>Today</h2>
      {today.length === 0 && <p className="muted small">No more events today.</p>}
      <ul>
        {today.map((e) => (
          <li key={`${e.start} ${e.end} ${e.title}`} title={[e.title, ...e.attendees].join("\n")}>
            <time className={e.start <= now ? "now" : ""}>{e.start <= now ? "Now" : time(e.start)}</time>
            <span>{e.title || "Untitled event"}</span>
          </li>
        ))}
      </ul>
      {disconnect}
    </div>
  );
}

export default Calendar;
