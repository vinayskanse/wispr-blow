import { VIDEOS } from "../content";

export default function Videos() {
  if (!VIDEOS.length) return null;
  return (
    <section className="wrap" id="videos" aria-labelledby="v-title">
      <h2 id="v-title">See it work</h2>
      <div className="videos">
        {VIDEOS.map(({ id, title }) => (
          <iframe
            key={id}
            src={`https://www.youtube-nocookie.com/embed/${id}`}
            title={title}
            loading="lazy"
            allow="encrypted-media; picture-in-picture; fullscreen"
          />
        ))}
      </div>
    </section>
  );
}
