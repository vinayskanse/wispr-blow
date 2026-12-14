import Gust from "./Gust";
import { APP_NAME } from "../config";

export default function Hero() {
  return (
    <section className="hero">
      <div className="wrap">
        <p className="eyebrow">{APP_NAME} dictation</p>
        <h1>Speak it. <em>{APP_NAME} types it.</em></h1>
        <p className="lead">Press <kbd>fn</kbd>, talk, and the text appears where your cursor is.</p>
        <p className="sub">Like Wispr Flow, with open models that run on your Mac.</p>
        <p className="cta"><a className="button" href="#download">Download for Mac</a><span>Free. No account in the app.</span></p>
      </div>
      <Gust />
    </section>
  );
}
