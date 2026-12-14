import { useState } from "react";

const TONES = [
  ["Formal", "Hey, I'm running late. See you at 5."],
  ["Casual", "Hey, I'm running late. See you at 5"],
  ["Very casual", "hey, I'm running late. see you at 5"],
];

export default function Tones() {
  const [tone, setTone] = useState(0);
  return (
    <article className="card span2">
      <h3>Style, by kind of app</h3>
      <p>Pick a tone for personal chats, work messages, email and everything else. Only capitals and the last full stop change.</p>
      <div className="tones" role="group" aria-label="Try a tone">
        {TONES.map(([name], i) => (
          <button key={name} type="button" aria-pressed={tone === i} onClick={() => setTone(i)}>
            {name}
          </button>
        ))}
      </div>
      <p className="example" id="tone" aria-live="polite">
        {TONES[tone][1]}
      </p>
    </article>
  );
}
