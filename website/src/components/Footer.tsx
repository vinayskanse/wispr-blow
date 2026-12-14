import { APP_NAME } from "../config";

const EMAIL = "kanasevinay9451@gmail.com";

/* Each opens a Gmail draft with its subject filled in. */
const WRITE = [
  ["Report a bug", "bug"],
  ["Suggest an improvement", "idea"],
  ["Share a testimonial", "testimonial"],
];
const draft = (about: string) =>
  `https://mail.google.com/mail/?view=cm&fs=1&to=${EMAIL}&su=${encodeURIComponent(`${APP_NAME} ${about}`)}`;

export default function Footer() {
  return (
    <footer>
      <div className="wrap">
        <div className="talk">
          <h2>Send feedback</h2>
          <div>
            <p className="buttons">
              {WRITE.map(([label, about]) => (
                <a key={about} href={draft(about)} target="_blank" rel="noreferrer">
                  {label}
                </a>
              ))}
            </p>
            <p className="address">{EMAIL}</p>
          </div>
        </div>
        <div className="links">
          <p>{APP_NAME} types what you say. Free, for Apple silicon Macs.</p>
          <nav aria-label="Footer">
            <a href="#features">What it does</a>
            <a href="#meetings">Meetings</a>
            <a href="#privacy">Privacy</a>
            <a href="#needs">Requirements</a>
            <a href="#download">Download</a>
          </nav>
        </div>
        <p className="wordmark" aria-hidden="true">
          <img src="/assets/icon.png" alt="" />
          {APP_NAME}
        </p>
      </div>
    </footer>
  );
}
