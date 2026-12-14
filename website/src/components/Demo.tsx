import { useEffect, useState } from "react";
import { APP_NAME } from "../config";

/* Pieces of speech: plain strings are kept, [text] is crossed out by cleanup. */
type Part = string | [string];
const SCENES: { where: string; said: Part[]; typed: string }[] = [
  { where: "Mail", said: [["um"], "so let’s meet at", ["2 uh actually"], "3 tomorrow"], typed: "So let’s meet at 3 tomorrow." },
  { where: "Messages · very casual", said: ["hey", ["um"], "I’m", ["running uh"], "running late, see you at 5"], typed: "hey, I’m running late. see you at 5" },
  { where: "Notes", said: ["and then", ["yeah like"], "after that we need", ["like"], "two things", ["like"], "a logo and a name"], typed: "And then after that we need two things, a logo and a name." },
];

const words = (part: Part) => (Array.isArray(part) ? part[0] : part).split(" ");
/* After the words: cleaning up, typed, then a pause before the next scene. */
const AFTER = [600, 1000, 3200];

export default function Demo() {
  const [still] = useState(() => matchMedia("(prefers-reduced-motion: reduce)").matches);
  const [paused, setPaused] = useState(false);
  const [hidden, setHidden] = useState(document.hidden);
  // With reduced motion, one finished example and nothing moves.
  const [at, setAt] = useState({ scene: 0, step: still ? Infinity : 0 });

  const scene = SCENES[at.scene];
  const count = scene.said.flatMap(words).length;
  const working = at.step > count;
  const done = at.step > count + 1;

  useEffect(() => {
    const check = () => setHidden(document.hidden);
    document.addEventListener("visibilitychange", check);
    return () => document.removeEventListener("visibilitychange", check);
  }, []);

  useEffect(() => {
    if (still || paused || hidden) return;
    const delay = at.step < count ? (at.step ? 190 : 400) : AFTER[at.step - count];
    const timer = setTimeout(
      () =>
        setAt(at.step < count + 2 ? { ...at, step: at.step + 1 } : { scene: (at.scene + 1) % SCENES.length, step: 0 }),
      delay,
    );
    return () => clearTimeout(timer);
  }, [at, count, still, paused, hidden]);

  let shown = 0;
  return (
    <div className={paused ? "demo paused" : "demo"} data-state={done ? "done" : working ? "working" : "listening"}>
      <div className="said">
        <p className="label">
          <i className="dot" aria-hidden="true" />
          You say
        </p>
        <p id="said" aria-hidden="true">
          “
          {scene.said.map((part, i) => (
            <span key={`${at.scene}-${i}`}>
              {i > 0 && " "}
              <span className={Array.isArray(part) ? (working ? "cut" : "cut pending") : undefined}>
                {words(part).map((word, j) => (
                  <span key={j}>
                    {j > 0 && " "}
                    <span className={shown++ < at.step ? "word on" : "word"}>{word}</span>
                  </span>
                ))}
              </span>
            </span>
          ))}
          ”
        </p>
      </div>
      <div className="pill" aria-hidden="true">
        {Array.from({ length: 9 }, (_, i) => (
          <i key={i} />
        ))}
      </div>
      <div className="window">
        <div className="titlebar" aria-hidden="true">
          <i />
          <i />
          <i />
          <span id="where">{scene.where}</span>
        </div>
        <p id="typed" aria-hidden="true">
          {done ? scene.typed : ""}
        </p>
      </div>
      <p className="sr">
        Example: you say “um so let’s meet at 2 uh actually 3 tomorrow”, and {APP_NAME} types “So let’s meet at 3
        tomorrow.”
      </p>
      <p className="caption">
        <span>An illustration of dictation and cleanup.</span>
        {!still && (
          <button type="button" id="pause" onClick={() => setPaused(!paused)}>
            {paused ? "Play" : "Pause"}
          </button>
        )}
      </p>
    </div>
  );
}
