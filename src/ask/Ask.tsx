import { useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useLive } from "../hooks";
import logo from "../logo.png";

export type Prompt = { kind: string; title: string; text: string; yes: string; no: string; meeting: number };

/** The card next to the flow bar. */
function Ask() {
  const prompt = useLive<Prompt | null>("get_prompt", "prompt");
  useEffect(() => {
    const stop = listen<boolean>("card-below", (event) => document.body.classList.toggle("below", event.payload));
    return () => void stop.then((unlisten) => unlisten());
  }, []);
  if (!prompt) return null;
  const answer = (yes: boolean | null) => invoke("prompt_answer", { yes });
  return (
    <div className="card" role="alertdialog" aria-label={prompt.title}>
      <header>
        <img src={logo} alt="" width={30} height={30} />
        <strong>{prompt.title}</strong>
        <button className="close" aria-label="Close" onClick={() => answer(null)}>
          ✕
        </button>
      </header>
      <p>{prompt.text}</p>
      <footer>
        <button onClick={() => answer(false)}>{prompt.no}</button>
        <button className="yes" onClick={() => answer(true)}>
          {prompt.yes}
        </button>
      </footer>
    </div>
  );
}

export default Ask;
