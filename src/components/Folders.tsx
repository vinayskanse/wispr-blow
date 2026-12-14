import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import FolderIcon from "@mui/icons-material/FolderOutlined";
import SearchIcon from "@mui/icons-material/SearchRounded";
import AddIcon from "@mui/icons-material/AddRounded";
import CheckIcon from "@mui/icons-material/CheckRounded";
import CloseIcon from "@mui/icons-material/CloseRounded";

/** The window that names a new folder. `onCreated` gets the name as saved. */
export function CreateFolder({ onCreated, onClose }: { onCreated: (name: string) => void; onClose: () => void }) {
  const [name, setName] = useState("");

  useEffect(() => {
    const escape = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", escape);
    return () => window.removeEventListener("keydown", escape);
  }, [onClose]);

  return (
    <div className="shade" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <form
        className="dialog"
        role="dialog"
        aria-label="Create folder"
        onSubmit={async (e) => {
          e.preventDefault();
          if (name.trim()) onCreated(await invoke<string>("folder_create", { name }));
        }}
      >
        <header>
          <strong>Create folder</strong>
          <button type="button" className="icon" aria-label="Close" onClick={onClose}>
            <CloseIcon fontSize="small" />
          </button>
        </header>
        <label htmlFor="folder-name">Name</label>
        <div className="box">
          <FolderIcon fontSize="small" />
          <input id="folder-name" autoFocus value={name} placeholder="Folder name" onChange={(e) => setName(e.target.value)} />
        </div>
        <button className="primary" disabled={!name.trim()}>
          Create
        </button>
      </form>
    </div>
  );
}

/** The folder chip on a note, with the list of folders under it. */
export function FolderPicker({ folders, value, onPick }: { folders: string[]; value: string; onPick: (folder: string) => void }) {
  const [open, setOpen] = useState(false);
  const [creating, setCreating] = useState(false);
  const [search, setSearch] = useState("");
  const found = folders.filter((f) => f.toLowerCase().includes(search.trim().toLowerCase()));

  const pick = (folder: string) => {
    onPick(folder);
    setOpen(false);
    setCreating(false);
  };

  return (
    <div className="menu-wrap">
      <button
        className={value ? "chip" : "chip empty"}
        onClick={() => {
          setSearch("");
          setOpen(!open);
        }}
      >
        <FolderIcon /> {value || "Add folder"}
      </button>
      {open && (
        <>
          <div className="backdrop" onClick={() => setOpen(false)} />
          <div className="menu folders">
            <div className="box">
              <SearchIcon fontSize="small" />
              <input autoFocus value={search} placeholder="Search folders" onChange={(e) => setSearch(e.target.value)} />
            </div>
            <div className="list">
              {found.length === 0 && <p className="muted small">{folders.length ? "No folder by that name." : "No folders yet."}</p>}
              {found.map((f) => (
                // Picking the folder it is already in takes the note out of it.
                <button key={f} className={f === value ? "on" : ""} onClick={() => pick(f === value ? "" : f)}>
                  <span className="tick">{f === value && <CheckIcon fontSize="small" />}</span> {f}
                </button>
              ))}
            </div>
            <button
              className="create"
              onClick={() => {
                setOpen(false);
                setCreating(true);
              }}
            >
              <AddIcon fontSize="small" /> Create new folder
            </button>
          </div>
        </>
      )}
      {creating && <CreateFolder onCreated={pick} onClose={() => setCreating(false)} />}
    </div>
  );
}
