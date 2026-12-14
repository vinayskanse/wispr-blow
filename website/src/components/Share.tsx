import { SITE_URL } from "../config";

export type Round = { seconds: number; wpm: number };

/* One click opens X with the text filled in. The link leads to a page made by scripts/cards.mjs,
   and X puts that page's picture in the post. */
export default function Share({ typing, speaking }: { typing: Round; speaking: Round }) {
  const times = typing.seconds / Math.max(speaking.seconds, 0.5);
  // The same rounding and limits as the cards that exist.
  const tenths = Math.min(80, Math.round(times * 10));
  const faster = tenths >= 11;
  const message = faster
    ? `I type at ${typing.wpm} wpm but talk at ${speaking.wpm} wpm. My voice beat my fingers ${(tenths / 10).toFixed(1)}×. Race yours:`
    : `I type at ${typing.wpm} wpm and my fingers kept up with my voice. Can yours?`;
  const link = `${SITE_URL}/r/${faster ? tenths : "tie"}.html`;

  return (
    <p className="share center">
      <a className="x" href={`https://x.com/intent/post?text=${encodeURIComponent(message)}&url=${encodeURIComponent(link)}`} target="_blank" rel="noreferrer">
        Share on X
      </a>
    </p>
  );
}
