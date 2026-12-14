import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import AddIcon from "@mui/icons-material/AddRounded";
import DeleteIcon from "@mui/icons-material/DeleteOutlineRounded";
import { useLive } from "../hooks";
import type { Note } from "../types";

const title = (note: Note) => note.title.trim() || note.body.trim().split("\n")[0]?.slice(0, 60) || "New note";
const when = (ms: number) =>
  new Date(ms).toLocaleString([], { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });

function Scratchpad() {
  const notes = useLive<Note[]>("get_notes", "notes") ?? [];
  const [id, setId] = useState<number | null>(null);
  const [body, setBody] = useState("");
  const [name, setName] = useState("");
  const editor = useRef<HTMLTextAreaElement>(null);
  // Becomes true after the first change, so opening a note does not rewrite it.
  const changed = useRef(false);

  const open = (note: Note) => {
    setId(note.id);
    setBody(note.body);
    setName(note.title);
    changed.current = false;
    editor.current?.focus();
  };

  // Show the newest note at first.
  useEffect(() => {
    if (id === null && notes.length) open(notes[0]);
  }, [notes, id]);

  // Save a moment after typing stops.
  useEffect(() => {
    if (id === null || !changed.current) return;
    const timer = setTimeout(() => invoke("save_note", { id, body }), 500);
    return () => clearTimeout(timer);
  }, [id, body]);

  const create = async () => {
    // Re-use an empty note instead of piling up blank ones.
    const blank = notes.find((n) => !n.body.trim() && !n.title.trim());
    if (blank) return open(blank);
    open(await invoke<Note>("save_note", { id: 0, body: "" }));
  };

  const remove = async (note: Note) => {
    await invoke("delete_note", { id: note.id });
    if (note.id === id) {
      setId(null);
      setBody("");
      setName("");
    }
  };

  return (
    <div className="pad">
      <aside>
        <button className="primary" onClick={create}>
          <AddIcon fontSize="small" /> New note
        </button>
        <ul>
          {notes.map((note) => (
            <li key={note.id} className={note.id === id ? "on" : ""}>
              <button className="pick" onClick={() => open(note)}>
                <strong>{note.id === id ? title({ ...note, body, title: name }) : title(note)}</strong>
                <span className="muted small">{when(note.updated)}</span>
              </button>
              <button className="icon" aria-label="Delete note" onClick={() => remove(note)}>
                <DeleteIcon fontSize="small" />
              </button>
            </li>
          ))}
        </ul>
      </aside>
      <section>
        {id === null ? (
          <p className="muted">
            Make a note, click in it and dictate. Tap <kbd>fn</kbd>, speak, tap <kbd>fn</kbd>.
          </p>
        ) : (
          <>
            <input
              className="name"
              aria-label="Note name"
              value={name}
              placeholder="Name this note"
              onChange={(e) => {
                setName(e.target.value);
                invoke("rename_note", { id, title: e.target.value });
              }}
            />
            <textarea
            ref={editor}
            autoFocus
            value={body}
            placeholder="Type, or tap fn and speak…"
            onChange={(e) => {
              changed.current = true;
              setBody(e.target.value);
            }}
          />
          </>
        )}
      </section>
    </div>
  );
}

export default Scratchpad;
