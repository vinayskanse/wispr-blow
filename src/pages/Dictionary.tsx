import { type FormEvent, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import AddIcon from "@mui/icons-material/AddRounded";
import DeleteIcon from "@mui/icons-material/DeleteOutlineRounded";
import EditIcon from "@mui/icons-material/EditRounded";
import { useLive } from "../hooks";
import type { Term } from "../types";

function Dictionary() {
  const terms = useLive<Term[]>("get_dictionary", "dictionary") ?? [];
  const [word, setWord] = useState("");
  const [heard, setHeard] = useState("");
  const [error, setError] = useState("");
  /** The word being changed, if any. */
  const [editing, setEditing] = useState<string | null>(null);
  const first = useRef<HTMLInputElement>(null);

  const reset = () => {
    setEditing(null);
    setWord("");
    setHeard("");
  };

  const edit = (term: Term) => {
    setEditing(term.word);
    setWord(term.word);
    setHeard(term.heard.join(", "));
    first.current?.focus();
  };

  const save = (next: Term[]) =>
    invoke("save_dictionary", { terms: next }).then(
      () => setError(""),
      (e) => setError(String(e)),
    );

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    const name = word.trim();
    if (!name) return;
    const entry = { word: name, heard: heard.split(",").map((h) => h.trim()).filter(Boolean) };
    // An edited word keeps its place. Another entry with the same word is replaced.
    const same = (t: Term, w: string) => t.word.toLowerCase() === w.toLowerCase();
    const next = editing
      ? terms.filter((t) => t.word === editing || !same(t, name)).map((t) => (t.word === editing ? entry : t))
      : [entry, ...terms.filter((t) => !same(t, name))];
    await save(next);
    reset();
  };

  return (
    <div className="column">
      <h1>Dictionary</h1>
      <p className="muted">
        Names and terms you want spelled your way. Start with your full name: names of two or more words are also matched
        by sound. For a single word, list the wrong spellings you see, with commas between.
      </p>

      <form className="card add" onSubmit={submit}>
        <label>
          <span>How it should be written</span>
          <input ref={first} value={word} onChange={(e) => setWord(e.target.value)} placeholder="Vinay" />
        </label>
        <label>
          <span>What gets typed by mistake (optional)</span>
          <input value={heard} onChange={(e) => setHeard(e.target.value)} placeholder="Vinai, Winay" />
        </label>
        <button className="primary" disabled={!word.trim()}>
          {!editing && <AddIcon fontSize="small" />} {editing ? "Save" : "Add"}
        </button>
        {editing && (
          <button type="button" onClick={reset}>
            Cancel
          </button>
        )}
      </form>
      {error && <p className="warning">{error}</p>}

      {terms.length === 0 ? (
        <p className="muted">
          No words yet.
        </p>
      ) : (
        <ul className="card list rows">
          {terms.map((term) => (
            <li key={term.word}>
              <div>
                <strong>{term.word}</strong>
                {term.heard.length > 0 && <div className="muted small">Replaces: {term.heard.join(", ")}</div>}
              </div>
              <button className="icon" aria-label={`Edit ${term.word}`} onClick={() => edit(term)}>
                <EditIcon fontSize="small" />
              </button>
              <button
                className="icon"
                aria-label={`Delete ${term.word}`}
                onClick={() => {
                  if (editing === term.word) reset();
                  save(terms.filter((t) => t.word !== term.word));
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

export default Dictionary;
