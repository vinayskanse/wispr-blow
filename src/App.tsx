import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import HistoryIcon from "@mui/icons-material/HistoryRounded";
import InsightsIcon from "@mui/icons-material/BarChartRounded";
import DictionaryIcon from "@mui/icons-material/MenuBookRounded";
import NotesIcon from "@mui/icons-material/EditNoteRounded";
import StyleIcon from "@mui/icons-material/TextFieldsRounded";
import TransformsIcon from "@mui/icons-material/AutoAwesomeRounded";
import SnippetsIcon from "@mui/icons-material/ContentCutRounded";
import MeetingIcon from "@mui/icons-material/GroupsRounded";
import HomeIcon from "@mui/icons-material/HomeRounded";
import SettingsIcon from "@mui/icons-material/SettingsRounded";
import logo from "./logo.png";
import Onboarding from "./Onboarding";
import Dictionary from "./pages/Dictionary";
import History from "./pages/History";
import Home from "./pages/Home";
import Insights from "./pages/Insights";
import Notetaker from "./pages/Notetaker";
import Scratchpad from "./pages/Scratchpad";
import Snippets from "./pages/Snippets";
import Style from "./pages/Style";
import Transforms from "./pages/Transforms";
import SettingsPage from "./pages/Settings";
import "./App.css";

const PAGES = [
  { id: "home", label: "Home", Icon: HomeIcon },
  { id: "history", label: "History", Icon: HistoryIcon },
  { id: "insights", label: "Insights", Icon: InsightsIcon },
  { id: "dictionary", label: "Dictionary", Icon: DictionaryIcon },
  { id: "snippets", label: "Snippets", Icon: SnippetsIcon },
  { id: "style", label: "Style", Icon: StyleIcon },
  { id: "transforms", label: "Transforms", Icon: TransformsIcon },
  { id: "notetaker", label: "Notetaker", Icon: MeetingIcon },
  { id: "scratchpad", label: "Scratchpad", Icon: NotesIcon },
  { id: "settings", label: "Settings", Icon: SettingsIcon },
] as const;

type PageId = (typeof PAGES)[number]["id"];

function App() {
  const [setUp, setSetUp] = useState<boolean | null>(null);
  const [page, setPage] = useState<PageId>("home");
  // A meeting the side panel asked to show.
  const [openMeeting, setOpenMeeting] = useState<number | undefined>();

  // Set when Insights sends the person straight to the models.
  const [settingsView, setSettingsView] = useState<"main" | "models">("main");

  useEffect(() => {
    const stop = listen<number>("goto-meeting", (event) => {
      setPage("notetaker");
      setOpenMeeting(event.payload);
    });
    return () => void stop.then((unlisten) => unlisten());
  }, []);

  useEffect(() => {
    invoke<boolean>("is_set_up").then(setSetUp);
  }, []);

  const finishSetUp = async () => {
    await invoke("finish_setup");
    setSetUp(true);
  };

  if (setUp === null) return null;
  if (!setUp)
    return (
      <>
        <div className="drag" data-tauri-drag-region />
        <Onboarding onDone={finishSetUp} />
      </>
    );

  return (
    <div className="layout">
      <div className="drag" data-tauri-drag-region />
      <nav className="sidebar">
        <div className="brand">
          <img src={logo} alt="" width={26} height={26} /> Wispr Blow
        </div>
        {PAGES.map(({ id, label, Icon }) => (
          <button
            key={id}
            className={["nav", page === id && "active", id === "settings" && "bottom"].filter(Boolean).join(" ")}
            onClick={() => {
              setSettingsView("main");
              setPage(id);
            }}
          >
            <Icon fontSize="small" /> {label}
          </button>
        ))}
      </nav>
      <main className="page">
        {page === "home" && <Home onFixPermissions={() => setSetUp(false)} />}
        {page === "history" && <History />}
        {page === "insights" && (
          <Insights
            onModels={() => {
              setSettingsView("models");
              setPage("settings");
            }}
          />
        )}
        {page === "dictionary" && <Dictionary />}
        {page === "snippets" && <Snippets />}
        {page === "style" && <Style />}
        {page === "transforms" && <Transforms />}
        {page === "notetaker" && <Notetaker open={openMeeting} />}
        {page === "scratchpad" && <Scratchpad />}
        {page === "settings" && <SettingsPage start={settingsView} onSetUp={() => setSetUp(false)} />}
      </main>
    </div>
  );
}

export default App;
