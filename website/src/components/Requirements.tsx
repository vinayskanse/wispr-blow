import { SPECS } from "../content";

export default function Requirements() {
  return (
    <>
      <section className="wrap" id="needs" aria-labelledby="n-title">
        <h2 id="n-title">Requirements</h2>
        <dl className="specs">
          {SPECS.map(([term, detail]) => (
            <div key={term}><dt>{term}</dt><dd>{detail}</dd></div>
          ))}
        </dl>
      </section>
    </>
  );
}
