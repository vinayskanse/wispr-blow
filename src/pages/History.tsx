import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import SearchIcon from "@mui/icons-material/SearchRounded";
import Entries from "../components/Entries";
import { useLive } from "../hooks";
import type { Entry } from "../types";

function History() {
  const history = useLive<Entry[]>("get_history", "history") ?? [];
  const [search, setSearch] = useState("");
  const [confirming, setConfirming] = useState(false);
  const shown = history.filter((e) => e.text.toLowerCase().includes(search.toLowerCase()));

  const clearAll = async () => {
    if (!confirming) return setConfirming(true);
    await invoke("clear_history");
    setConfirming(false);
  };

  return (
    <div className="column">
      <header>
        <h1>History</h1>
        {history.length > 0 && (
          <button onClick={clearAll} onBlur={() => setConfirming(false)}>
            {confirming ? "Click again to delete all" : "Clear all"}
          </button>
        )}
      </header>
      <p className="muted">Kept on this Mac for one week, then deleted.</p>
      <label className="search">
        <SearchIcon fontSize="small" />
        <input value={search} onChange={(e) => setSearch(e.target.value)} placeholder="Search your dictations" />
      </label>
      {shown.length === 0 && <p className="muted">{search ? "No matches." : "Nothing dictated yet."}</p>}
      <Entries entries={shown} />
    </div>
  );
}

export default History;
