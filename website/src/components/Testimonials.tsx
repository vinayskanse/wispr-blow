import { TESTIMONIALS } from "../content";

export default function Testimonials() {
  if (!TESTIMONIALS.length) return null;
  return (
    <section className="wrap" id="testimonials" aria-labelledby="t-title">
      <h2 id="t-title">From people who use it</h2>
      <div className="grid">
        {TESTIMONIALS.map(({ quote, name, role }) => (
          <figure className="card span2" key={name + quote}>
            <blockquote>“{quote}”</blockquote>
            <figcaption>
              {name}
              {role && `, ${role}`}
            </figcaption>
          </figure>
        ))}
      </div>
    </section>
  );
}
