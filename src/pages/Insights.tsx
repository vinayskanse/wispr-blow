import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useLive } from "../hooks";
import type { EnergyHour, Footprint, Record } from "../types";

/** An ordinary typing speed, used to estimate the time saved. */
const TYPING_WPM = 40;
const WEEKS = 26;

const dayKey = (d: Date) => `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`;
const addDays = (d: Date, n: number) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + n);
const sum = (list: Record[], value: (r: Record) => number) => list.reduce((total, r) => total + value(r), 0);

function streaks(days: Map<string, number>, records: Record[]) {
  const today = new Date();
  // Today without a dictation yet does not break the streak.
  let day = days.has(dayKey(today)) ? today : addDays(today, -1);
  let current = 0;
  for (; days.has(dayKey(day)); day = addDays(day, -1)) current++;

  let longest = 0;
  for (const r of records) {
    const start = new Date(r.time);
    if (days.has(dayKey(addDays(start, -1)))) continue;
    let length = 0;
    for (let d = start; days.has(dayKey(d)); d = addDays(d, 1)) length++;
    longest = Math.max(longest, length);
  }
  return { current, longest };
}

function funFact(words: number) {
  if (words >= 50_000) return `That is a whole novel's worth of words.`;
  if (words >= 5_000) return `That is about ${Math.round(words / 500)} pages of a book.`;
  if (words >= 500) return `That is about ${Math.round(words / 50)} text messages you did not type.`;
  return "Keep talking. The fun numbers start at 500 words.";
}

/** A MacBook battery, used when this Mac has none (a desktop). */
const TYPICAL_LAPTOP_WH = 70;
const wattHours = (joules: number) => joules / 3600;
const showEnergy = (joules: number) => {
  const wh = wattHours(joules);
  return wh < 1 ? `${(wh * 1000).toFixed(wh < 0.01 ? 1 : 0)} mWh` : `${wh.toFixed(wh < 10 ? 2 : 1)} Wh`;
};

/** Puts the energy next to this Mac's battery, in words anyone can picture. */
function batteryLine(used: number, battery: number | null | undefined) {
  const percent = (used / (battery ?? TYPICAL_LAPTOP_WH)) * 100;
  const shown = percent < 0.01 ? "less than 0.01%" : `${percent.toFixed(percent < 1 ? 2 : 1)}%`;
  return `That is ${shown} of ${battery ? "your battery" : "a typical MacBook battery"}.`;
}

const LENGTHS = [
  { name: "Up to 30 words", fits: (r: Record) => r.words <= 30 },
  { name: "31 to 100", fits: (r: Record) => r.words > 30 && r.words <= 100 },
  { name: "Over 100", fits: (r: Record) => r.words > 100 },
];

/** Average wait of these dictations, or a dash when there are none. */
const average = (list: Record[]) => (list.length ? `${(sum(list, (r) => r.wait_ms) / list.length / 1000).toFixed(1)} s` : "–");

/** Dictations grouped by the pair of models used, the pair in use now first. */
function bySetup(timed: Record[]) {
  const setups = new Map<string, Record[]>();
  for (const r of timed) {
    const key = `${r.speech} + ${r.cleanup || "no cleanup"}`;
    setups.set(key, [...(setups.get(key) ?? []), r]);
  }
  return [...setups].sort((a, b) => b[1][b[1].length - 1].time - a[1][a[1].length - 1].time);
}

/** How long the text takes to appear, live, by message length and pair of models. */
/** Words one percent of this battery pays for, once enough dictations have been measured.
    By word, not by dictation: one very long recording then counts for what it wrote. */
const perPercent = (list: Record[], capacity: number) => {
  const measured = list.filter((r) => (r.joules ?? 0) > 0);
  if (measured.length < 5) return "–";
  const words = sum(measured, (r) => r.words);
  if (!words) return "–";
  return Math.floor((capacity * 36 * words) / sum(measured, (r) => r.joules ?? 0)).toLocaleString();
};

function Speed({ records, battery, onModels }: { records: Record[]; battery: number; onModels: () => void }) {
  const timed = records.filter((r) => r.wait_ms > 0);
  const recent = timed.slice(-10);
  const latest = timed[timed.length - 1];
  const rows = bySetup(timed);

  return (
    <section className="card">
      <header>
        <h2>Speed and battery</h2>
        <button onClick={onModels}>Switch models</button>
      </header>
      {!latest && <p className="muted">Dictate something and the wait shows up here.</p>}
      {latest && (
        <>
          <div className="energy">
            <div>
              <strong>{average([latest])}</strong>
              <span>last dictation</span>
            </div>
            <div>
              <strong>{average(recent)}</strong>
              <span>average of last {recent.length}</span>
            </div>
            <div>
              <strong>{average(timed)}</strong>
              <span>average of all {timed.length}</span>
            </div>
          </div>
          <table className="speeds">
            <thead>
              <tr>
                <th>Models</th>
                {LENGTHS.map((l) => (
                  <th key={l.name}>{l.name}</th>
                ))}
                <th>Words per 1% battery</th>
              </tr>
            </thead>
            <tbody>
              {rows.map(([setup, list]) => (
                <tr key={setup}>
                  <td>{setup}</td>
                  {LENGTHS.map((l) => (
                    <td key={l.name}>{average(list.filter(l.fits))}</td>
                  ))}
                  <td>{perPercent(list, battery)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </>
      )}
      <p className="muted small">
        The wait is from when you stop talking to when the text appears. Both speed and battery use depend on the
        models, so compare the rows. A battery figure appears after 5 dictations with the same pair.
      </p>
    </section>
  );
}

const size = (bytes: number) =>
  bytes >= 1e9 ? `${(bytes / 1e9).toFixed(1)} GB` : bytes >= 1e6 ? `${Math.round(bytes / 1e6)} MB` : `${Math.round(bytes / 1e3)} KB`;

function Insights({ onModels }: { onModels: () => void }) {
  const usage = useLive<Footprint>("get_footprint", "usage", 5000);
  const energy = useLive<EnergyHour[]>("get_energy", "energy", 10_000) ?? [];
  const [battery, setBattery] = useState<number | null | undefined>(undefined);
  useEffect(() => {
    invoke<number | null>("get_battery").then(setBattery);
  }, []);
  const records = useLive<Record[]>("get_stats", "history") ?? [];
  const [confirming, setConfirming] = useState(false);

  const words = sum(records, (r) => r.words);
  const seconds = sum(records, (r) => r.seconds);
  const timed = records.filter((r) => r.seconds > 0);
  const speed = seconds ? Math.round((sum(timed, (r) => r.words) * 60) / seconds) : 0;
  const saved = Math.max(0, Math.round(words / TYPING_WPM - seconds / 60));
  const fixed = sum(records, (r) => r.fixed);

  const days = new Map<string, number>();
  for (const r of records) {
    const key = dayKey(new Date(r.time));
    days.set(key, (days.get(key) ?? 0) + r.words);
  }
  const busiest = Math.max(1, ...days.values());
  const { current, longest } = streaks(days, records);

  const apps = new Map<string, number>();
  for (const r of records) if (r.app) apps.set(r.app, (apps.get(r.app) ?? 0) + r.words);
  const topApps = [...apps].sort((a, b) => b[1] - a[1]).slice(0, 5);
  const appWords = [...apps.values()].reduce((a, b) => a + b, 0);

  // Columns are weeks, Sunday first, ending with this week.
  const today = new Date();
  const first = addDays(today, -today.getDay() - (WEEKS - 1) * 7);
  const cells = Array.from({ length: WEEKS * 7 }, (_, i) => addDays(first, i));

  const startOfToday = new Date().setHours(0, 0, 0, 0);
  const used = (since: number) => energy.filter((e) => e.hour + 3_600_000 > since).reduce((t, e) => t + e.cpu + e.gpu, 0);
  const totalCpu = energy.reduce((t, e) => t + e.cpu, 0);
  const totalGpu = energy.reduce((t, e) => t + e.gpu, 0);
  const totalEnergy = totalCpu + totalGpu;

  const reset = async () => {
    if (!confirming) return setConfirming(true);
    await invoke("clear_stats");
    setConfirming(false);
  };

  // No dictated text and no app names: only counts and which models did the work.
  const share = () => {
    const capacity = battery ?? TYPICAL_LAPTOP_WH;
    const lines = [
      `Words dictated: ${words.toLocaleString()} in ${records.length.toLocaleString()} dictations`,
      speed > 0 && `Speaking speed: ${speed} words a minute`,
      `Time saved: about ${saved} minutes`,
      `Longest streak: ${longest} days`,
      totalEnergy > 0 && `Energy used: ${showEnergy(totalEnergy)}. ${batteryLine(wattHours(totalEnergy), battery)}`,
      ...bySetup(records.filter((r) => r.wait_ms > 0)).map(([setup, list]) => {
        const each = perPercent(list, capacity);
        const cost = each === "–" ? "" : `, ${each} words per 1% battery`;
        return `${setup}: ${list.length} dictations, ${average(list)} average wait${cost}`;
      }),
    ];
    invoke("share_insights", { numbers: lines.filter(Boolean).join("\n") });
  };

  return (
    <div className="column">
      <header>
        <h1>Insights</h1>
        {records.length > 0 && (
          <div className="head-actions">
            <button onClick={share} title="Please share. It gives me feedback, and it makes me happy to know someone is using it.">
              Share with Vinay
            </button>
            <button onClick={reset} onBlur={() => setConfirming(false)}>
              {confirming ? "Click again to reset" : "Reset"}
            </button>
          </div>
        )}
      </header>
      <p className="muted">{funFact(words)}</p>

      <div className="tiles">
        <div className="card tile">
          <svg viewBox="0 0 120 68" className="gauge" aria-hidden="true">
            <path d="M10 60 A50 50 0 0 1 110 60" pathLength="100" className="track" />
            <path
              d="M10 60 A50 50 0 0 1 110 60"
              pathLength="100"
              className="fill"
              strokeDasharray={`${Math.min(100, speed / 2)} 100`}
            />
          </svg>
          <strong>{speed || "–"}</strong>
          <span>words a minute</span>
          {speed > 0 && <em>{(speed / TYPING_WPM).toFixed(1)}× faster than typing</em>}
        </div>
        <div className="card tile">
          <strong>{words.toLocaleString()}</strong>
          <span>words dictated</span>
          <em>{records.length.toLocaleString()} dictations</em>
        </div>
        <div className="card tile">
          <strong>{saved < 60 ? `${saved} min` : `${(saved / 60).toFixed(1)} h`}</strong>
          <span>saved</span>
          <em>against typing {TYPING_WPM} words a minute</em>
        </div>
        <div className="card tile">
          <strong>{fixed.toLocaleString()}</strong>
          <span>words tidied up</span>
          <em>ums, repeats and corrections</em>
        </div>
      </div>

      <Speed records={records} battery={battery ?? TYPICAL_LAPTOP_WH} onModels={onModels} />

      <section className="card">
        <h2>Where your words go</h2>
        {topApps.length === 0 && <p className="muted">Dictate into an app and it shows up here.</p>}
        {topApps.map(([app, count]) => (
          <div className="bar" key={app}>
            <span>{app}</span>
            <div>
              <i style={{ width: `${(count / topApps[0][1]) * 100}%` }} />
            </div>
            <b>{Math.round((count / appWords) * 100)}%</b>
          </div>
        ))}
      </section>

      <section className="card">
        <h2>Energy used</h2>
        <div className="energy">
          <div>
            <strong>{showEnergy(used(startOfToday))}</strong>
            <span>today</span>
          </div>
          <div>
            <strong>{showEnergy(used(Date.now() - 7 * 86_400_000))}</strong>
            <span>last 7 days</span>
          </div>
          <div>
            <strong>{showEnergy(totalEnergy)}</strong>
            <span>so far</span>
          </div>
        </div>
        {totalEnergy > 0 && (
          <p className="muted small">
            {batteryLine(wattHours(totalEnergy), battery)}
          </p>
        )}
        <p className="muted small">
          Measured by macOS: the processor use of Wispr Blow and its helpers, plus the graphics chip while Wispr Blow is
          writing or tidying text. The screen and other apps are not counted.
        </p>
      </section>

      <section className="card">
        <h2>Memory and space</h2>
        <div className="energy">
          <div>
            <strong>{usage ? size(usage.ramNow) : "–"}</strong>
            <span>in memory now</span>
          </div>
          <div>
            <strong>{usage?.ramAverage ? size(usage.ramAverage) : "–"}</strong>
            <span>average</span>
          </div>
          <div>
            <strong>{usage?.ramPeak ? size(usage.ramPeak) : "–"}</strong>
            <span>highest</span>
          </div>
        </div>
        {usage && (
          <p className="muted small">
            On disk: the app is {size(usage.appBytes)}, the models you downloaded take {size(usage.modelsBytes)}, and
            your history and notes take {size(usage.dataBytes)}.
          </p>
        )}
        <p className="muted small">
          A rough figure from macOS: memory held by Wispr Blow and its helper while models are loaded. Memory the
          graphics chip keeps for itself may not show.
        </p>
      </section>

      <section className="card">
        <header>
          <h1>{current} day streak</h1>
          <h2>Longest: {longest} days</h2>
        </header>
        <div className="heatmap">
          {cells.map((day) => {
            const count = days.get(dayKey(day)) ?? 0;
            const level = count ? Math.ceil((count / busiest) * 4) : 0;
            return (
              <i
                key={dayKey(day)}
                className={day > today ? "future" : `level${level}`}
                title={`${day.toLocaleDateString()}: ${count} words`}
              />
            );
          })}
        </div>
      </section>
      <p className="muted small">Everything on this page stays on your Mac unless you share it. Sharing opens a Gmail draft you can edit first.</p>
    </div>
  );
}

export default Insights;
