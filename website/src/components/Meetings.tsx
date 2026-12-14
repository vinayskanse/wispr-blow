import { APP_NAME } from "../config";

export default function Meetings() {
  return (
    <>
      <section className="wrap split" id="meetings" aria-labelledby="m-title">
        <div>
          <h2 id="m-title">Meeting notes</h2>
          <p>Press <kbd>fn</kbd> + <kbd>M</kbd> for a call, a lecture or a video. {APP_NAME} listens to your microphone and the sound from your Mac.</p>
          <ul className="ticks">
            <li>A live transcript, plus a space for your own thoughts</li>
              <li>Other people, on the call or in the room, are labelled Speaker 1, Speaker 2 and so on. It can tell apart up to 4 voices on your mic, yours included, and 4 on the call, and can get them wrong.</li>
            <li>A summary when you stop, kept in folders you name</li>
            <li>Ask the meeting a question, even “What did I miss?”</li>
            <li>Optional: connect your Mac’s calendar to see today’s events and name notes after them. It is off until you connect it.</li>
            <li>It can offer to take notes when a call seems to be starting</li>
          </ul>
          <p className="note">Tell people before you take notes of them. In some places the law requires their consent. Headphones help, so your mic does not hear your speakers. For very long meetings, the summary reads the beginning and end and skips part of the middle.</p>
        </div>
        <figure className="notes">
          <figcaption className="sr">Illustration of a meeting note with a summary and a question box</figcaption>
          <p className="title">Launch planning</p>
          <p className="chips"><span>Today</span><span>Work</span></p>
          <p className="tabs"><span>My thoughts</span><span>Transcript</span><span className="on">Summary</span></p>
          <h4>Decisions</h4>
          <ul><li>Ship the beta to friends first</li><li>Write the welcome email this week</li></ul>
          <h4>Next steps</h4>
          <ul><li>Sam drafts the email by Friday</li></ul>
          <p className="ask"><span>Ask anything</span><b>What did I miss?</b></p>
        </figure>
      </section>
    </>
  );
}
