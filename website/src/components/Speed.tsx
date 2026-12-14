/* Measured numbers only. See LATENCY.md before changing any of them. */
const ROWS = [
  ["Parakeet English + 2B", "0.4 s", "0.7 s", "1.9 s"],
  ["Parakeet English + 4B", "0.8 s", "1.4 s", "3.4 s"],
  ["Whisper Turbo + 2B", "1.1 s", "1.6 s", "2.7 s"],
  ["Whisper Turbo + 4B", "1.5 s", "2.2 s", "4.2 s"],
];

export default function Speed() {
  return (
    <section className="sheet teal" aria-labelledby="s-title">
      <div className="wrap split">
        <div>
          <p className="eyebrow">Speed</p>
          <h2 id="s-title">A 1.8 second wait, <em>cleaned.</em></h2>
          <p>On real dictations, with Whisper Large v3 Turbo and Qwen 3.5 4B, an earlier version of the app made you wait 25.3 s on 310 words. It is now 1.8 s on 234 words.</p>
        </div>
        <div className="mock">
          <table className="speeds">
            <caption>English, each clip handled in one go</caption>
            <thead>
              <tr><th scope="col">Speech + cleanup</th><th scope="col">18 words</th><th scope="col">37 words</th><th scope="col">93 words</th></tr>
            </thead>
            <tbody>
              {ROWS.map(([name, ...times]) => (
                <tr key={name}><th scope="row">{name}</th>{times.map((t, i) => <td key={i}>{t}</td>)}</tr>
              ))}
            </tbody>
          </table>
          <p className="fine">Measured on a MacBook Pro (M2 Pro, 16 GB), December 2026.</p>
        </div>
      </div>
    </section>
  );
}
