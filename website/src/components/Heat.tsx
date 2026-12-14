/* Decorative activity squares. */
export default function Heat() {
  return (
    <div className="heat" aria-hidden="true" id="heat">
      {Array.from({ length: 98 }, (_, i) => (
        <i key={i} className={`l${(i * 7 + Math.floor(i / 5) * 3) % 5}`} />
      ))}
    </div>
  );
}
