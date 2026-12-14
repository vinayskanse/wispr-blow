import { useEffect, useRef, useState, type ReactNode } from "react";
import Demo from "./Demo";

const STEPS: { name: string; visual: ReactNode; text: ReactNode }[] = [
  {
    name: "Press fn",
    visual: <kbd className="bigkey">fn</kbd>,
    text: <>Tap <kbd>fn</kbd> to start and tap again to stop. Or hold <kbd>fn</kbd> + <kbd>Space</kbd> while you speak.</>,
  },
  {
    name: "Talk like yourself",
    visual: <Demo />,
    text: <>Pausing or correcting yourself is fine. Cleanup drops the fillers. Press <kbd>Esc</kbd> to throw a dictation away.</>,
  },
  {
    name: "It lands where you are",
    visual: <ul className="apps">{["Email", "Chat", "Documents", "Search boxes", "Code editors", "AI tools"].map((a) => <li key={a}>{a}</li>)}</ul>,
    text: <>The text is typed into the app you are in. There is nothing to plug in or connect.</>,
  },
];

export default function Steps() {
  const [at, setAt] = useState(0);
  const items = useRef<(HTMLLIElement | null)[]>([]);

  useEffect(() => {
    // The step crossing the middle of the screen is the one shown.
    const seen = new IntersectionObserver(
      (entries) => entries.forEach((e) => e.isIntersecting && setAt(items.current.indexOf(e.target as HTMLLIElement))),
      { rootMargin: "-50% 0px -50% 0px" },
    );
    items.current.forEach((li) => li && seen.observe(li));
    return () => seen.disconnect();
  }, []);

  return (
    <section className="wrap" aria-labelledby="how">
      <p className="eyebrow center">Three steps</p>
      <h2 id="how" className="center">How it <em>works</em></h2>
      <div className="how">
        <ol>
          {STEPS.map((step, i) => (
            <li key={step.name} ref={(li) => { items.current[i] = li; }} className={at === i ? "on" : undefined}>
              <h3>{step.name}</h3>
              <p>{step.text}</p>
              <div className="visual inline">{step.visual}</div>
            </li>
          ))}
        </ol>
        <div className="stage">
          <div className="visual" key={at}>{STEPS[at].visual}</div>
        </div>
      </div>
    </section>
  );
}
