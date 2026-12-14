import { useEffect, useMemo, useRef, useState } from "react";
import { APP_NAME } from "../config";
import Share from "./Share";

/* A two-round game: type the line, then say it. Lower case and no punctuation, so both rounds are about words. */
const LINE = "bring the draft on friday because the whole team wants to read it before we send it out";
const WORDS = LINE.split(" ");

/* The browser's own speech recognition. Chrome and Safari have it; elsewhere we only time the voice. */
type Heard = { resultIndex: number; results: ArrayLike<ArrayLike<{ transcript: string }>> };
type Recognition = {
  lang: string; continuous: boolean; interimResults: boolean;
  start(): void; stop(): void; abort(): void;
  onspeechstart: (() => void) | null;
  onresult: ((e: Heard) => void) | null;
  onerror: ((e: { error: string }) => void) | null;
  onend: (() => void) | null;
};
const speechApi = (window as unknown as { SpeechRecognition?: new () => Recognition; webkitSpeechRecognition?: new () => Recognition });
const Speech = speechApi.SpeechRecognition ?? speechApi.webkitSpeechRecognition;

const split = (text: string) => text.toLowerCase().replace(/[^a-z\s]/g, "").split(/\s+/).filter(Boolean);

/* Which words of the line were heard, in order (longest common subsequence). */
function matches(said: string[]) {
  const table = WORDS.map(() => new Array<number>(said.length + 1).fill(0));
  table.push(new Array<number>(said.length + 1).fill(0));
  for (let i = WORDS.length - 1; i >= 0; i--)
    for (let j = said.length - 1; j >= 0; j--)
      table[i][j] = WORDS[i] === said[j] ? table[i + 1][j + 1] + 1 : Math.max(table[i + 1][j], table[i][j + 1]);
  const hit = new Set<number>();
  for (let i = 0, j = 0; i < WORDS.length && j < said.length; )
    if (WORDS[i] === said[j]) { hit.add(i); i++; j++; }
    else if (table[i + 1][j] >= table[i][j + 1]) i++;
    else j++;
  return hit;
}

type Score = { seconds: number; accuracy: number | null };
const wpm = (words: number, seconds: number) => Math.round((words * 60) / Math.max(seconds, 0.5));

/* Seconds since `from`, ticking while it is set. */
function useClock(from: number) {
  const [now, setNow] = useState(0);
  useEffect(() => {
    if (!from) return;
    const timer = setInterval(() => setNow(performance.now()), 100);
    return () => clearInterval(timer);
  }, [from]);
  return from ? Math.max(0, now - from) / 1000 : 0;
}

function Typing({ done }: { done: (score: Score) => void }) {
  const [text, setText] = useState("");
  const [start, setStart] = useState(0);
  const [focused, setFocused] = useState(false);
  const seconds = useClock(start);
  const right = [...text].filter((c, i) => c === LINE[i]).length;

  const type = (next: string) => {
    // One key at a time: no pasting, dictating or autocomplete jumps.
    if (next.length > text.length + 2) return;
    const began = start || performance.now();
    if (!start) setStart(began);
    setText(next);
    if (next.length >= LINE.length)
      done({
        seconds: (performance.now() - began) / 1000,
        accuracy: Math.round(([...next].filter((c, i) => c === LINE[i]).length / LINE.length) * 100),
      });
  };

  return (
    <>
      <p className="round">Round 1 of 2: type it as fast as you can</p>
      <div className="typer" data-focused={focused || undefined}>
        <p aria-hidden="true">
          {[...LINE].map((c, i) => (
            <span key={i} className={[i < text.length && (text[i] === c ? "ok" : "bad"), i === text.length && "caret"].filter(Boolean).join(" ")}>
              {c}
            </span>
          ))}
        </p>
        <input
          aria-label={`Type this: ${LINE}`}
          value={text}
          onChange={(e) => type(e.target.value)}
          onFocus={() => setFocused(true)}
          onBlur={() => setFocused(false)}
          onPaste={(e) => e.preventDefault()}
          onDrop={(e) => e.preventDefault()}
          autoCapitalize="none"
          autoComplete="off"
          autoCorrect="off"
          spellCheck={false}
        />
      </div>
      <p className="meter">
        <b>{seconds.toFixed(1)} s</b>
        <b>{seconds > 1 ? wpm(right / 5, seconds) : 0} wpm</b>
        <span>{focused ? "The clock starts with your first key." : "Click the text to start."}</span>
      </p>
    </>
  );
}

function Speaking({ done }: { done: (score: Score) => void }) {
  const [state, setState] = useState<"ask" | "listening">("ask");
  const [start, setStart] = useState(0);
  const [hit, setHit] = useState(new Set<number>());
  const [problem, setProblem] = useState("");
  const seconds = useClock(start);
  const stop = useRef(() => {});
  useEffect(() => () => stop.current(), []);

  const listen = () => {
    if (!Speech) return void timeOnly();
    const mic = new Speech();
    let began = 0;
    let last = 0;
    let heard = new Set<number>();
    let quiet = 0;
    let over = false;
    const finish = () => {
      if (over) return;
      over = true;
      clearTimeout(quiet);
      mic.abort();
      if (!heard.size) return fail("I did not catch that. Try again, a little louder.");
      done({ seconds: (last - began) / 1000, accuracy: Math.round((heard.size / WORDS.length) * 100) });
    };
    mic.lang = "en-US";
    mic.continuous = true;
    mic.interimResults = true;
    mic.onspeechstart = () => { if (!began) { began = performance.now(); setStart(began); } };
    mic.onresult = (e) => {
      mic.onspeechstart?.();
      last = performance.now();
      const said = split(Array.from(e.results, (r) => r[0].transcript).join(" "));
      heard = matches(said);
      setHit(heard);
      clearTimeout(quiet);
      // The last word ends it at once; otherwise a pause does.
      if (heard.has(WORDS.length - 1) && heard.size >= WORDS.length * 0.7) finish();
      else quiet = window.setTimeout(finish, 2500);
    };
    mic.onerror = (e) => {
      if (over || e.error === "aborted") return;
      over = true;
      clearTimeout(quiet);
      fail(e.error === "not-allowed" ? "The microphone is blocked. Allow it in your browser, then try again." : "Your browser could not listen just now. Try again.");
    };
    mic.onend = () => finish();
    stop.current = () => { over = true; clearTimeout(quiet); mic.abort(); };
    setProblem("");
    setState("listening");
    mic.start();
  };

  /* No speech recognition: time the voice by its loudness, all inside the page. */
  const timeOnly = async () => {
    try {
      const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
      const audio = new AudioContext();
      const meter = audio.createAnalyser();
      audio.createMediaStreamSource(stream).connect(meter);
      const wave = new Uint8Array(meter.fftSize);
      let began = 0;
      let last = 0;
      const close = () => { clearInterval(timer); stream.getTracks().forEach((t) => t.stop()); void audio.close(); };
      const timer = window.setInterval(() => {
        meter.getByteTimeDomainData(wave);
        const now = performance.now();
        if (wave.some((v) => Math.abs(v - 128) > 12)) {
          if (!began) { began = now; setStart(now); }
          last = now;
        } else if (began && now - last > 1800) {
          close();
          done({ seconds: (last - began) / 1000, accuracy: null });
        }
      }, 50);
      stop.current = close;
      setProblem("");
      setState("listening");
    } catch {
      fail("The microphone is blocked. Allow it in your browser, then try again.");
    }
  };

  const fail = (why: string) => {
    stop.current();
    setProblem(why);
    setState("ask");
    setStart(0);
    setHit(new Set());
  };

  return (
    <>
      <p className="round">Round 2 of 2: now say it out loud</p>
      <p className="say">
        {WORDS.map((w, i) => (
          <span key={i} className={hit.has(i) ? "ok" : undefined}>{w} </span>
        ))}
      </p>
      {state === "ask" ? (
        <>
          <p className="center">
            <button type="button" className="button" onClick={listen}>Turn on the mic</button>
          </p>
          <p className="fine center">
            {Speech
              ? `This demo uses your browser’s speech recognition, which may send the audio to the browser’s maker. ${APP_NAME} itself runs on your Mac.`
              : "Your browser cannot turn speech into text, so this only times you. The audio stays in this page."}
          </p>
          {problem && <p className="problem center" role="alert">{problem}</p>}
        </>
      ) : (
        <p className="meter">
          <span className="listening" aria-hidden="true"><i /><i /><i /><i /><i /></span>
          <b>{seconds.toFixed(1)} s</b>
          <span role="status">{start ? "Listening…" : "Listening. Start when you like."}</span>
        </p>
      )}
    </>
  );
}

export default function Race() {
  const [typed, setTyped] = useState<Score | null>(null);
  const [said, setSaid] = useState<Score | null>(null);
  const [run, setRun] = useState(0);
  const again = () => { setTyped(null); setSaid(null); setRun(run + 1); };
  // Kept the same object between renders, so the picture is drawn once.
  const shared = useMemo(() => {
    const round = (s: Score | null) => ({ seconds: s?.seconds ?? 1, wpm: wpm(WORDS.length, s?.seconds ?? 1) });
    return { typing: round(typed), speaking: round(said) };
  }, [typed, said]);

  let result = null;
  if (typed && said) {
    const longest = Math.max(typed.seconds, said.seconds);
    const times = typed.seconds / Math.max(said.seconds, 0.5);
    const rows = [
      { name: "Typing", score: typed, look: "" },
      { name: "Speaking", score: said, look: "voice-bar" },
    ];
    result = (
      <div aria-live="polite">
        <p className="verdict">
          {times >= 1.05 ? <>Your voice was <em>{times.toFixed(1)}× faster.</em></> : <>You type as fast as you talk. <em>Respect.</em></>}
        </p>
        <div className="bars">
          {rows.map(({ name, score, look }) => (
            <div className="bar-row" key={name}>
              <span>{name}</span>
              <div><i className={look} style={{ width: `${(score.seconds / longest) * 100}%` }} /></div>
              <b>{score.seconds.toFixed(1)} s</b>
              <small>{wpm(WORDS.length, score.seconds)} wpm{score.accuracy !== null && `, ${score.accuracy}% right`}</small>
            </div>
          ))}
        </div>
        <p className="center result-actions">
          <a className="button" href="#download">Download for Mac</a>
          <button type="button" onClick={again}>Play again</button>
        </p>
        <Share typing={shared.typing} speaking={shared.speaking} />
      </div>
    );
  }

  return (
    <section className="wrap race" id="try" aria-labelledby="r-title">
      <p className="eyebrow center">Try it yourself</p>
      <h2 id="r-title" className="center">Your fingers <em>against your voice.</em></h2>
      <div className="game" key={run}>
        {!typed ? <Typing done={setTyped} /> : !said ? <Speaking done={setSaid} /> : result}
      </div>
    </section>
  );
}
