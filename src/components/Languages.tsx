import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

const CODES = ["en", "hi", "mr", "gu", "bn", "ta", "te", "kn", "ml", "es", "fr", "de", "it", "pt", "nl", "ru", "ar", "zh", "ja", "ko"];
const names = new Intl.DisplayNames(["en"], { type: "language" });

export type Plan = { chosen: string[]; model: string; megabytes: number; installed: boolean; using: string | null; covered: boolean };

/** What is saved, and the model the picked languages would need. */
export function useLanguages() {
  const [codes, setCodes] = useState<string[] | null>(null);
  const [plan, setPlan] = useState<Plan | null>(null);
  useEffect(() => {
    invoke<Plan>("language_plan", { codes: codes ?? [] }).then((next) => {
      setPlan(next);
      if (!codes) setCodes(next.chosen.length ? next.chosen : ["en"]);
    });
  }, [codes]);
  return { codes: codes ?? [], setCodes, plan };
}

/** Buttons to tick the languages you speak. The first one ticked is the main one. */
export function LanguageChoice({ codes, onChange, plan }: { codes: string[]; onChange: (codes: string[]) => void; plan: Plan | null }) {
  const toggle = (code: string) => {
    const next = codes.includes(code) ? codes.filter((c) => c !== code) : [...codes, code];
    if (next.length) onChange(next);
  };
  return (
    <div className="languages-choice">
      <div className="choices">
        {CODES.map((code) => (
          <button key={code} className={codes.includes(code) ? "on" : ""} aria-pressed={codes.includes(code)} onClick={() => toggle(code)}>
            {names.of(code)}
            {codes.length > 1 && codes[0] === code && <span> · main</span>}
          </button>
        ))}
      </div>
      {plan && !plan.using && (
        <p className="muted small">
          Speech model: {plan.model}
          {plan.installed ? ", already on this Mac." : `, a ${(plan.megabytes / 1000).toFixed(1)} GB download.`}
        </p>
      )}
      {plan?.using && (
        <p className="muted small">
          Speech model: {plan.using}, your choice. It stays.
          {!plan.covered &&
            ` It does not know all of these languages. ${plan.model} does${plan.installed ? "" : " and is downloaded when you save"}; pick it in Settings › Models.`}
        </p>
      )}
    </div>
  );
}
