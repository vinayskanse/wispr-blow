import { type FormEvent, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import AddIcon from "@mui/icons-material/AddRounded";
import DeleteIcon from "@mui/icons-material/DeleteOutlineRounded";
import EditIcon from "@mui/icons-material/EditRounded";
import type { Transform } from "../types";

const MOST = 5;

function Transforms() {
  const [list, setList] = useState<Transform[] | null>(null);
  const [name, setName] = useState("");
  const [instruction, setInstruction] = useState("");
  const [error, setError] = useState("");
  /** Which one is being changed, if any. */
  const [editing, setEditing] = useState<number | null>(null);
  const first = useRef<HTMLInputElement>(null);
  useEffect(() => {
    invoke<Transform[]>("get_transforms").then(setList);
  }, []);
  if (!list) return null;

  const reset = () => {
    setEditing(null);
    setName("");
    setInstruction("");
  };

  const save = (next: Transform[]) =>
    invoke("save_transforms", { list: next }).then(
      () => {
        setList(next);
        setError("");
      },
      (e) => setError(String(e)),
    );

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    const entry = { name: name.trim(), instruction: instruction.trim() };
    if (!entry.name || !entry.instruction) return;
    await save(editing === null ? [...list, entry] : list.map((t, i) => (i === editing ? entry : t)));
    reset();
  };

  const full = editing === null && list.length >= MOST;

  return (
    <div className="column">
      <h1>Transforms</h1>
      <p className="muted">
        Select text in any app, then press <kbd>fn</kbd> and a number to rewrite it where it is.
      </p>
      <p className="muted">
        <strong>Command mode:</strong> hold <kbd>fn</kbd> + <kbd>Control</kbd> and say what you want, such as "make this
        friendlier" with text selected, or "write a thank you note" with nothing selected.
      </p>
      <p className="muted small">
        Transforms and command mode work better with bigger text models. The current models might not do this very well.
        We are working on an option to add your own.
      </p>

      <ul className="card list rows">
        {list.map((t, i) => (
          <li key={i}>
            <kbd>fn+{i + 1}</kbd>
            <div>
              <strong>{t.name}</strong>
              <div className="muted small">{t.instruction}</div>
            </div>
            <button
              className="icon"
              aria-label={`Edit ${t.name}`}
              onClick={() => {
                setEditing(i);
                setName(t.name);
                setInstruction(t.instruction);
                first.current?.focus();
              }}
            >
              <EditIcon fontSize="small" />
            </button>
            <button
              className="icon"
              aria-label={`Delete ${t.name}`}
              onClick={() => {
                reset();
                save(list.filter((_, j) => j !== i));
              }}
            >
              <DeleteIcon fontSize="small" />
            </button>
          </li>
        ))}
      </ul>

      <section>
        <form className="card add" onSubmit={submit}>
          <label>
            <span>Name</span>
            <input ref={first} value={name} onChange={(e) => setName(e.target.value)} placeholder="Friendlier" />
          </label>
          <label className="wide">
            <span>What to do with the text</span>
            <textarea
              value={instruction}
              onChange={(e) => setInstruction(e.target.value)}
              placeholder="Make this warmer and friendlier."
              rows={3}
            />
          </label>
          <button className="primary" disabled={full || !name.trim() || !instruction.trim()}>
            {editing === null && <AddIcon fontSize="small" />} {editing === null ? "Add" : "Save"}
          </button>
          {editing !== null && (
            <button type="button" onClick={reset}>
              Cancel
            </button>
          )}
        </form>
      </section>
      {full && <p className="muted small">All five numbers are used. Edit or delete one to make room.</p>}
      {error && <p className="warning">{error}</p>}
    </div>
  );
}

export default Transforms;
