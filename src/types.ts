export type Status = {
  state: string;
  lastText: string;
  rawText: string;
  error: string;
  canPaste: boolean;
  fromBar: boolean;
};

export type Entry = { time: number; text: string; raw: string; seconds: number };

export type Settings = {
  fnKey: boolean;
  cleanup: boolean;
  bar: boolean;
  menuText: boolean;
  tray: boolean;
  meetingNotes: boolean;
  sounds: boolean;
  speechModel: string;
  textModel: string;
};

export type Update = {
  version: string;
  /** False until an address for updates is in tauri.conf.json. */
  setUp: boolean;
  auto: boolean;
  /** The newer version found, if any. */
  available: string | null;
  phase: "" | "checking" | "installing";
  message: string;
};

export type ModelCard = {
  id: string;
  name: string;
  help: string;
  /** Size of the download. */
  megabytes: number;
  /** Seconds to clean a spoken sentence in our own run. 0 if not run. */
  secs: number;
  /** Language codes, for speech models. */
  languages: string[];
  /** Published error rate in percent per language code (lower is better). */
  errors: [string, number][];
  verified: boolean;
  infoUrl: string;
  license: string;
  installed: boolean;
  active: boolean;
  progress: { done: number; total: number } | null;
  fits: boolean;
  recommended: boolean;
};

export type ModelsView = {
  memoryMb: number;
  serverFound: boolean;
  speech: ModelCard[];
  text: ModelCard[];
};

export type Record = { time: number; words: number; seconds: number; fixed: number; app: string; wait_ms: number; speech: string; cleanup: string; joules?: number };

/** `speaker` is which other person spoke, from 1; 0 or missing for "You" and if not told apart. */
export type MeetingLine = { at: number; who: string; text: string; speaker?: number };
export type Meeting = { id: number; seconds: number; thoughts: string; lines: MeetingLine[]; names: { [speaker: number]: string }; summary: string; title: string; folder: string; attendees: string[]; undecided: boolean };
// Times are seconds since 1970.
export type CalendarEvent = { title: string; start: number; end: number; attendees: string[]; others: boolean; call: boolean };
export type CalendarView = { state: "off" | "ask" | "denied" | "granted"; events: CalendarEvent[] };
export type MeetingStatus = { state: "idle" | "recording" | "summarizing"; id: number; error: string };
export type EnergyHour = { hour: number; cpu: number; gpu: number };
export type Footprint = { ramNow: number; ramAverage: number; ramPeak: number; appBytes: number; modelsBytes: number; dataBytes: number };
export type Snippet = { trigger: string; text: string };
export type Note = { id: number; body: string; title: string; updated: number };
export type Term = { word: string; heard: string[] };
export type Tone = "formal" | "casual" | "veryCasual";
export type Tones = { personal: Tone; work: Tone; email: Tone; other: Tone };
export type Transform = { name: string; instruction: string };
