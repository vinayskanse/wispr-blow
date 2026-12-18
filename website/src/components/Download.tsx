import { useState } from "react";
import { track } from "../analytics";
import { APP_NAME, BREW_COMMAND, CURL_COMMAND, DOWNLOAD_URL } from "../config";

const WAYS = ["Download", "Homebrew", "Terminal"] as const;

/* A command with a button that copies it. */
function Command({ text }: { text: string }) {
  const [copied, setCopied] = useState(false);
  return (
    <div className="command">
      <code>{text}</code>
      <button
        type="button"
        onClick={() =>
          navigator.clipboard.writeText(text).then(() => {
            setCopied(true);
            track("copy_command", { command: text.startsWith("brew") ? "homebrew" : "terminal" });
            setTimeout(() => setCopied(false), 1500);
          })
        }
      >
        {copied ? "Copied" : "Copy"}
      </button>
    </div>
  );
}

/* What macOS asks on the first open, because the app is not notarised. Say so up front. */
function Allow() {
  return (
    <>
      <li>
        Open {APP_NAME}. macOS says it cannot verify the developer, because there is no paid Apple account behind the app.
        Click “Done”.
      </li>
      <li>Go to System Settings › Privacy &amp; Security, scroll down and click “Open Anyway”. You do this once.</li>
    </>
  );
}

const SETUP = <li>Follow the setup screens. They download the models, a few GB, once.</li>;

export default function Download() {
  const [way, setWay] = useState<(typeof WAYS)[number]>("Download");
  return (
    <section className="sheet teal" id="download" aria-labelledby="d-title">
      <div className="wrap join">
        <img src="/assets/icon.png" alt="" width={220} height={220} />
        <div>
          <h2 id="d-title">Get {APP_NAME}</h2>
          <p>Free, for Apple silicon Macs with macOS 14 or newer.</p>
          <div className="ways" role="tablist" aria-label="Ways to install">
            {WAYS.map((name) => (
              <button key={name} type="button" role="tab" aria-selected={way === name} onClick={() => { setWay(name); track("install_tab", { tab: name }); }}>
                {name}
              </button>
            ))}
          </div>
          <div role="tabpanel">
            {way === "Download" && (
              <>
                <p>
                  <a className="button" href={DOWNLOAD_URL} download>
                    Download for Mac
                  </a>
                </p>
                <ol className="install">
                  <li>Open the downloaded file and drag {APP_NAME} onto Applications.</li>
                  <Allow />
                  {SETUP}
                </ol>
              </>
            )}
            {way === "Homebrew" && (
              <>
                <p>If you have Homebrew, paste this into Terminal.</p>
                <Command text={BREW_COMMAND} />
                <ol className="install">
                  <Allow />
                  {SETUP}
                </ol>
              </>
            )}
            {way === "Terminal" && (
              <>
                <p>The shortest way. Paste this into Terminal.</p>
                <Command text={CURL_COMMAND} />
                <ol className="install">
                  <li>It downloads {APP_NAME}, checks the file, puts it in Applications and opens it.</li>
                  {SETUP}
                </ol>
                <p className="small-print">
                  macOS does not show its warning this way, because it does not check files fetched from Terminal. You are
                  trusting this script, so <a href="/install.sh">read it first</a> if you like.
                </p>
              </>
            )}
          </div>
        </div>
      </div>
    </section>
  );
}
