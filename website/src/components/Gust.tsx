import { useEffect, useRef, useState } from "react";
import { APP_NAME } from "../config";

/* Messy speech blows into the voice pill, clean text blows out. [word] is a filler that cleanup drops. */
const RAW = "[um] so let’s meet at [2 uh actually] 3 tomorrow [and] and bring [the] the draft [you know] before lunch";
const CLEAN = "So let’s meet at 3 tomorrow, and bring the draft before lunch.";
const REPEAT = 6;
const SPEED = 55; // viewBox units a second

const raw = RAW.split(/(\[[^\]]+\])/).map((bit, i) =>
  bit.startsWith("[") ? <tspan key={i} className="filler">{bit.slice(1, -1)}</tspan> : bit,
);

export default function Gust() {
  const [paused, setPaused] = useState(() => matchMedia("(prefers-reduced-motion: reduce)").matches);
  const into = useRef<SVGTextPathElement>(null);
  const out = useRef<SVGTextPathElement>(null);
  const travelled = useRef(0);

  useEffect(() => {
    let frame = 0;
    let last = 0;
    const draw = (now: number) => {
      if (last && !paused) travelled.current += ((now - last) / 1000) * SPEED;
      last = now;
      for (const path of [into.current, out.current]) {
        if (!path) continue;
        const unit = path.getComputedTextLength() / REPEAT;
        if (unit) path.setAttribute("startOffset", String((travelled.current % unit) - unit));
      }
      if (!paused) frame = requestAnimationFrame(draw);
    };
    document.fonts.ready.then(() => (frame = requestAnimationFrame(draw)));
    return () => cancelAnimationFrame(frame);
  }, [paused]);

  return (
    <div className="gust">
      <svg viewBox="0 0 1440 260" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
        <path id="gust-in" fill="none" d="M-60 40 C 200 -10, 330 250, 720 140" />
        <path id="gust-out" className="band" d="M720 140 C 1080 40, 1180 230, 1520 120" />
        <text className="raw" dy="7">
          <textPath ref={into} href="#gust-in">
            {Array.from({ length: REPEAT }, (_, i) => <tspan key={i}>{raw}{"\u00a0\u00a0\u00a0\u00a0"}</tspan>)}
          </textPath>
        </text>
        <text className="clean" dy="6">
          <textPath ref={out} href="#gust-out">
            {Array.from({ length: REPEAT }, (_, i) => <tspan key={i}>{CLEAN}{"\u00a0\u00a0\u00a0\u00a0"}</tspan>)}
          </textPath>
        </text>
      </svg>
      <span className="blowpill" data-paused={paused || undefined} aria-hidden="true">
        <i /><i /><i /><i /><i />
      </span>
      <p className="sr">
        Example: you say “um so let’s meet at 2 uh actually 3 tomorrow”, and {APP_NAME} types “So let’s meet at 3 tomorrow.”
      </p>
      <button type="button" onClick={() => setPaused(!paused)}>{paused ? "Play" : "Pause"}</button>
    </div>
  );
}
