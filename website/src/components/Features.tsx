import Heat from "./Heat";
import Tones from "./Tones";

export default function Features() {
  return (
    <>
      <section className="wrap" id="features" aria-labelledby="f-title">
        <h2 id="f-title">Built around <em>how you work</em></h2>
        <p className="intro">Cleanup is done by a small AI model on your Mac. It can make mistakes, so read important messages before you send them.</p>
        <div className="grid">
          <article className="card span4">
            <h3>Removes fillers, applies corrections</h3>
            <p>Drops “um” and “uh”, stutters and repeated words. When you take something back, it keeps the correction.</p>
            <p className="example"><s>I think</s> I think we should <s>uh we should</s> ship it <s>if</s> if it’s ready</p>
          </article>

          <Tones />

          <article className="card span2">
            <h3>Dictionary</h3>
            <p>Teach it the names and terms you want spelled your way.</p>
            <p className="example"><s>Shivon</s> <b>Siobhan</b></p>
          </article>

          <article className="card span2">
            <h3>Snippets</h3>
            <p>Say a short phrase and the full text is typed: an address, a link, a reply you send often.</p>
            <p className="example">“my booking link” <span aria-label="becomes">→</span> <b>example.com/book-a-call</b></p>
          </article>

          <article className="card span2">
            <h3>Transforms</h3>
            <p>Select text and press <kbd>fn</kbd> + <kbd>1</kbd> to <kbd>5</kbd> to rewrite it in place. It starts with three, and you can write your own.</p>
            <ul className="chips"><li><kbd>1</kbd> Polish</li><li><kbd>2</kbd> Shorter</li><li><kbd>3</kbd> Bullet points</li></ul>
          </article>

          <article className="card span3">
            <h3>Command mode</h3>
            <p>Hold <kbd>fn</kbd> + <kbd>Control</kbd> and say what you want done, to the selected text or from scratch.</p>
            <p className="example">“make this friendlier”<br />“write a thank you note”</p>
          </article>

          <article className="card span3">
            <h3>Flow bar</h3>
            <p>A small bar shows when it is listening. Click it to start, or drag it to another edge of the screen.</p>
            <div className="screen" aria-hidden="true"><span></span></div>
          </article>

          <article className="card span6 row">
            <div>
              <h3>History and insights</h3>
              <p>Find something you dictated in the past week. See your words a minute, your streak, which apps you talk into most, and an estimate of the typing time saved.</p>
            </div>
            <Heat />
          </article>
        </div>
      </section>
    </>
  );
}
