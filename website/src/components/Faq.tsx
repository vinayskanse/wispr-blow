import { useState } from "react";
import { track } from "../analytics";
import { FAQ } from "../content";

export default function Faq() {
  const [open, setOpen] = useState(0);
  return (
    <section className="wrap" aria-labelledby="q-title">
      <h2 id="q-title" className="center">Questions, <em>answered</em></h2>
      <div className="faq">
        <div className="rail" aria-hidden="true" style={{ gridRow: `1 / span ${FAQ.length}` }} />
        {FAQ.map(([question, answer], i) => (
          <details key={question} name="faq" open={open === i}>
            <summary style={{ gridRow: i + 1 }} onClick={(e) => { e.preventDefault(); setOpen(i); track("faq_open", { question: question.slice(0, 80), position: i + 1 }); }}>{question}</summary>
            <p>{answer}</p>
          </details>
        ))}
      </div>
    </section>
  );
}
