export default function Privacy() {
  return (
    <>
      <section className="sheet dark" id="privacy" aria-labelledby="p-title">
        <div className="wrap">
        <div className="lede">
            <div>
              <h2 id="p-title">Your voice <em>stays on your Mac</em></h2>
            <p className="intro">Speech recognition and text cleanup run on the computer in front of you. There is no account to make.</p>
            </div>
          </div>
          <div className="two">
          <div className="card good">
            <h3>Stays on your Mac</h3>
            <ul>
              <li>Your voice and the turning of it into text</li>
              <li>Cleanup, rewrites, meeting summaries and answers</li>
              <li>Dictation history, deleted after one week</li>
              <li>Your dictionary, snippets and meeting notes</li>
              <li>Usage counts for insights (no dictated text)</li>
            </ul>
          </div>
          <div className="card">
            <h3>When the app uses the internet</h3>
            <ul>
              <li>To download its speech, cleanup and speaker-labelling models</li>
              <li>To check for new versions. You can switch the daily check off, and nothing installs until you say so.</li>
            </ul>
            <p>The text you dictate goes into whatever app you choose. From there, that app’s own rules apply.</p>
          </div>
        </div>
        </div>
      </section>
    </>
  );
}
