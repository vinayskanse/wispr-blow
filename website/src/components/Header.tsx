import { APP_NAME } from "../config";

export default function Header() {
  return (
    <>
      <p className="announce">
        {APP_NAME} is free and runs on your Mac. <a href="#download">Download ›</a>
      </p>
      <header className="top">
        <a className="brand" href="#main"><img src="/assets/icon.png" alt="" width={34} height={34} />{APP_NAME}</a>
        <nav aria-label="Sections">
          <a href="#features">What it does</a>
          <a href="#meetings">Meetings</a>
          <a href="#privacy">Privacy</a>
          <a href="#needs">Requirements</a>
        </nav>
        <a className="button small" href="#download">Download</a>
      </header>
    </>
  );
}
