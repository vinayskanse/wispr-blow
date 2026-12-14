import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import BackIcon from "@mui/icons-material/ArrowBackRounded";
import CloseIcon from "@mui/icons-material/CloseRounded";
import DeleteIcon from "@mui/icons-material/DeleteOutlineRounded";
import DownloadIcon from "@mui/icons-material/DownloadRounded";
import OpenIcon from "@mui/icons-material/OpenInNewRounded";
import { useLive } from "../hooks";
import type { ModelCard, ModelsView } from "../types";

const size = (mb: number) => (mb >= 1000 ? `${(mb / 1000).toFixed(1)} GB` : `${mb} MB`);

/** "fr" becomes "French". Codes the browser does not know are shown as they are. */
function languageName(code: string) {
  try {
    // Whisper uses the old code "jw" for Javanese.
    return new Intl.DisplayNames(["en"], { type: "language" }).of(code === "jw" ? "jv" : code) ?? code;
  } catch {
    return code;
  }
}

function Languages({ codes, errors }: { codes: string[]; errors: [string, number][] }) {
  const [open, setOpen] = useState(false);
  const score = new Map(errors);
  const english = score.get("en");
  const label = (code: string) => {
    const error = score.get(code);
    return error === undefined ? languageName(code) : `${languageName(code)} ${error.toFixed(1)}%`;
  };
  const names = codes.map((c) => [languageName(c), label(c)]).sort((a, b) => a[0].localeCompare(b[0]));
  return (
    <>
      {codes.length === 1 ? (
        <span>{languageName(codes[0])} only</span>
      ) : (
        <button className="link" onClick={() => setOpen(!open)}>
          {codes.length} languages {open ? "▴" : "▾"}
        </button>
      )}
      {english !== undefined && <span>Errors in English: {english.toFixed(1)}%</span>}
      {open && <div className="languages">{names.map((n) => n[1]).join(" · ")}</div>}
    </>
  );
}

function Card({ kind, model, memoryMb }: { kind: "speech" | "text"; model: ModelCard; memoryMb: number }) {
  const choose = () => invoke("choose_model", { kind, id: model.id });
  const remove = () => invoke("remove_model", { kind, id: model.id });
  const progress = model.progress;
  const percent = progress && progress.total ? Math.min(100, Math.round((progress.done / progress.total) * 100)) : 0;
  const mac = `${Math.round(memoryMb / 1024)} GB`;

  return (
    <li className={model.active ? "model on" : "model"}>
      <div className="grow">
        <div className="title">
          <strong>{model.name}</strong>
          {model.recommended && (
            <span
              className="tag good"
              title={
                kind === "text"
                  ? "The largest model that fits this Mac and cleaned a sentence in under a second in our test."
                  : "Our default."
              }
            >
              Recommended
            </span>
          )}
          {!model.verified && (
            <span
              className="tag"
              title="We have not run this model inside Wispr Blow ourselves yet. It should load, but if it fails, choose another model."
            >
              Not tested in this app yet
            </span>
          )}
          {!model.fits && (
            <span
              className="tag warn"
              title={`The model file is ${size(model.megabytes)} and is loaded into memory while it runs. This Mac has ${mac}, and macOS and your other apps need room too. We warn when a model would take more than half.`}
            >
              Uses over half of this Mac's memory
            </span>
          )}
        </div>
        <div className="muted small">{model.help}</div>
        <div className="muted small facts">
          {kind === "speech" && <Languages codes={model.languages} errors={model.errors} />}
          <span>Needs about {size(model.megabytes)} of memory</span>
          {model.secs > 0 && kind === "text" && <span>Cleans a sentence in about {model.secs.toFixed(1)} s (our test, M2 Pro)</span>}
          {model.secs > 0 && kind === "speech" && (
            <span>Transcribes 5 s of speech in about {model.secs.toFixed(2)} s (our test, M2 Pro)</span>
          )}
        </div>
        <div className="muted small facts">
          <span>Licence: {model.license}</span>
          <button className="link" onClick={() => invoke("open_link", { url: model.infoUrl })}>
            Official page <OpenIcon sx={{ fontSize: 12 }} />
          </button>
        </div>
        {progress && (
          <div className="download">
            <progress max={100} value={percent} />
            <span className="muted small">
              {size(Math.round(progress.done / 1e6))} of {size(Math.round(progress.total / 1e6))}
            </span>
          </div>
        )}
      </div>
      {progress ? (
        <button onClick={() => invoke("cancel_download", { id: model.id })}>
          <CloseIcon fontSize="small" /> Cancel
        </button>
      ) : model.active ? (
        <span className="tag on">In use</span>
      ) : model.installed ? (
        <>
          <button className="primary" onClick={choose}>
            Use
          </button>
          <button className="icon" aria-label={`Delete ${model.name}`} onClick={remove}>
            <DeleteIcon fontSize="small" />
          </button>
        </>
      ) : (
        <button onClick={choose}>
          <DownloadIcon fontSize="small" /> Download
        </button>
      )}
    </li>
  );
}

function Models({ onBack }: { onBack: () => void }) {
  const view = useLive<ModelsView>("get_models", "models");
  if (!view) return null;

  return (
    <div className="column">
      <button className="back" onClick={onBack}>
        <BackIcon fontSize="small" /> Settings
      </button>
      <h1>Models</h1>
      <p className="muted">
        Everything runs on this Mac. A model you download starts working as soon as it finishes.
        {view.memoryMb > 0 && ` This Mac has ${Math.round(view.memoryMb / 1024)} GB of memory.`}
      </p>
      <p className="muted small">
        Errors are the share of words wrong on a public test set (FLEURS), from Handy's published results: lower is
        better. A model's file is loaded into memory while it runs. Each model links to its maker's own page.
      </p>

      <section>
        <h2>Speech to text</h2>
        <p className="muted small">Turns your voice into words. Bigger models are usually more accurate and slower.</p>
        <ul className="card list rows models">
          {view.speech.map((m) => (
            <Card key={m.id} kind="speech" model={m} memoryMb={view.memoryMb} />
          ))}
        </ul>
      </section>

      <section>
        <h2>Text cleanup</h2>
        <p className="muted small">
          Removes filler words and applies your corrections. A larger model follows corrections more carefully but takes
          longer for each dictation. Turn cleanup on or off in Settings.
        </p>
        {!view.serverFound && (
          <p className="warning">
            Cleanup's helper is missing from this install, so text is typed as you said it. Reinstall Wispr Blow to fix it.
          </p>
        )}
        <ul className="card list rows models">
          {view.text.map((m) => (
            <Card key={m.id} kind="text" model={m} memoryMb={view.memoryMb} />
          ))}
        </ul>
      </section>
    </div>
  );
}

export default Models;
