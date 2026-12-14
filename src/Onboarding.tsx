import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  checkAccessibilityPermission,
  checkMicrophonePermission,
  requestAccessibilityPermission,
  requestMicrophonePermission,
} from "tauri-plugin-macos-permissions-api";
import Install from "./components/Install";
import { LanguageChoice, useLanguages } from "./components/Languages";

type Granted = { mic: boolean; control: boolean; audio: boolean; fnKey: boolean };

/** Asks macOS what is already allowed, once a second, so ticks appear by themselves. */
function usePermissions() {
  const [granted, setGranted] = useState<Granted>({ mic: false, control: false, audio: false, fnKey: false });
  useEffect(() => {
    const check = async () =>
      setGranted({
        mic: await checkMicrophonePermission(),
        control: await checkAccessibilityPermission(),
        audio: (await invoke<string>("system_audio_state")) === "granted",
        fnKey: await invoke<boolean>("fn_key_free"),
      });
    check();
    const timer = setInterval(check, 1000);
    return () => clearInterval(timer);
  }, []);
  return granted;
}

function Onboarding({ onDone }: { onDone: () => void }) {
  const granted = usePermissions();
  const { codes, setCodes, plan } = useLanguages();
  const [meetings, setMeetings] = useState(true);
  const [installing, setInstalling] = useState(false);
  // Opening setup again keeps what was chosen before.
  useEffect(() => {
    invoke<boolean>("is_set_up").then(async (setUp) => {
      if (setUp) setMeetings((await invoke<{ meetingNotes: boolean }>("get_settings")).meetingNotes);
    });
  }, []);
  const steps = [
    {
      title: "Microphone",
      why: "Wispr Blow listens only while you are dictating.",
      done: granted.mic,
      action: "Allow",
      run: async () => {
        await requestMicrophonePermission();
        // macOS asks only once; after a refusal it has to be changed in Settings.
        await invoke("open_microphone_settings");
      },
    },
    {
      title: "Device Control and Data Access",
      why: "Lets Wispr Blow type into other apps and use the fn key everywhere.",
      done: granted.control,
      action: "Allow",
      run: async () => {
        await requestAccessibilityPermission();
        await invoke("open_accessibility_settings");
      },
    },
    // Only meeting notes need this one.
    meetings && {
      title: "System audio",
      why: "For meeting notes and recording: lets Wispr Blow hear the other people on a call or video. It listens only while notes are running.",
      done: granted.audio,
      action: "Allow",
      run: () => invoke("request_system_audio"),
    },
    {
      title: "Free up the fn key",
      why: "Set “Press 🌐 key to” to “Do Nothing”, so a tap does not open emoji.",
      done: granted.fnKey,
      action: "Open",
      run: () => invoke("open_keyboard_settings"),
    },
  ].filter((step) => !!step);

  if (installing) return <Install codes={codes} meetings={meetings} onDone={onDone} />;

  return (
    <main>
      <h1>Set up Wispr Blow</h1>
      <ul className="steps">
        <li>
          <div>
            <strong>Meeting notes</strong>
            <p>Writes down your calls, labels who is speaking and sums them up. Adds a 139 MB model.</p>
          </div>
          <input type="checkbox" role="switch" aria-label="Meeting notes" checked={meetings} onChange={(e) => setMeetings(e.target.checked)} />
        </li>
      </ul>
      <ol className="steps">
        {steps.map((step, i) => (
          <li key={step.title}>
            <span className={step.done ? "badge done" : "badge"}>{step.done ? "✓" : i + 1}</span>
            <div>
              <strong>{step.title}</strong>
              <p>{step.why}</p>
            </div>
            {step.done ? (
              <span className="granted">Done</span>
            ) : (
              <button className="primary" onClick={step.run}>
                {step.action}
              </button>
            )}
          </li>
        ))}
      </ol>
      <h2>Languages you speak</h2>
      <p className="muted small">Pick all you use, your main one first. You can change this in Settings.</p>
      <LanguageChoice codes={codes} onChange={setCodes} plan={plan} />
      <button className="primary" disabled={!granted.mic || !granted.control || !codes.length} onClick={() => setInstalling(true)}>
        Continue
      </button>
    </main>
  );
}

export default Onboarding;
