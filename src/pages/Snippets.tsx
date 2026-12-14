import { type FormEvent, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import AddIcon from "@mui/icons-material/AddRounded";
import DeleteIcon from "@mui/icons-material/DeleteOutlineRounded";
import EditIcon from "@mui/icons-material/EditRounded";
import { useLive } from "../hooks";
import type { Snippet } from "../types";

function Snippets() {
  const snippets = useLive<Snippet[]>("get_snippets", "snippets") ?? [];
  const [trigger, setTrigger] = useState("");
  const [text, setText] = useState("");
  const [error, setError] = useState("");
  /** The phrase being changed, if any. */
  const [editing, setEditing] = useState<string | null>(null);
  const first = useRef<HTMLInputElement>(null);

  const reset = () => {
    setEditing(null);
    setTrigger("");
    setText("");
  };

  const save = (next: Snippet[]) =>
    invoke("save_snippets", { snippets: next }).then(
      () => setError(""),
      (e) => setError(String(e)),
    );

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    const phrase = trigger.trim();
    if (!phrase || !text) return;
    const entry = { trigger: phrase, text };
    const same = (s: Snippet, p: string) => s.trigger.toLowerCase() === p.toLowerCase();
    const next = editing
      ? snippets.filter((s) => s.trigger === editing || !same(s, phrase)).map((s) => (s.trigger === editing ? entry : s))
      : [entry, ...snippets.filter((s) => !same(s, phrase))];
    await save(next);
    reset();
  };

  return (
    <div className="column">
      <h1>Snippets</h1>
      <p className="muted">
        Say a short phrase and get the full text typed, such as your email address, a link or a reply you send often.
      </p>

      <form className="card add" onSubmit={submit}>
        <label>
          <span>When I say</span>
          <input ref={first} value={trigger} onChange={(e) => setTrigger(e.target.value)} placeholder="my portfolio" />
        </label>
        <label className="wide">
          <span>Type this</span>
          <textarea value={text} onChange={(e) => setText(e.target.value)} placeholder="https://vinayskanse.in" rows={3} />
        </label>
        <button className="primary" disabled={!trigger.trim() || !text}>
          {!editing && <AddIcon fontSize="small" />} {editing ? "Save" : "Add"}
        </button>
        {editing && (
          <button type="button" onClick={reset}>
            Cancel
          </button>
        )}
      </form>
      {error && <p className="warning">{error}</p>}

      {snippets.length === 0 ? (
        <p className="muted">No snippets yet.</p>
      ) : (
        <ul className="card list rows">
          {snippets.map((s) => (
            <li key={s.trigger}>
              <div>
                <strong>{s.trigger}</strong>
                <div className="muted small clip">{s.text}</div>
              </div>
              <button
                className="icon"
                aria-label={`Edit ${s.trigger}`}
                onClick={() => {
                  setEditing(s.trigger);
                  setTrigger(s.trigger);
                  setText(s.text);
                  first.current?.focus();
                }}
              >
                <EditIcon fontSize="small" />
              </button>
              <button
                className="icon"
                aria-label={`Delete ${s.trigger}`}
                onClick={() => {
                  if (editing === s.trigger) reset();
                  save(snippets.filter((x) => x.trigger !== s.trigger));
                }}
              >
                <DeleteIcon fontSize="small" />
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

export default Snippets;
