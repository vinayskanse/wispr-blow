/* Draws the pictures X shows for a shared race result, and a small page for each: public/r/.
   X takes a post's picture from the linked page, so there is one page per result, by how many
   times faster the voice was (1.1 to 8.0), and one for a tie. Run `bun run cards` after a change. */
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { chromium } from "playwright-core";

const SITE = "https://wisprblow.web.app";
const NAME = "Wispr Blow";
const font = (file) => `url(data:font/woff2;base64,${readFileSync(`node_modules/${file}`).toString("base64")}) format("woff2")`;

const card = (times) => {
  const share = times ? 1 / times : 1;
  const bar = (name, width, color) => `<div class="row"><span>${name}</span><div><i style="width:${width}%;background:${color}"></i></div></div>`;
  return `<style>
@font-face { font-family: serif1; font-style: italic; src: ${font("@fontsource/instrument-serif/files/instrument-serif-latin-400-italic.woff2")}; }
@font-face { font-family: sans1; font-weight: 100 900; src: ${font("@fontsource-variable/inter/files/inter-latin-wght-normal.woff2")}; }
body { margin: 0; width: 1200px; height: 628px; box-sizing: border-box; padding: 60px 80px; background: #FBFAF1; color: #141414; font-family: sans1; display: flex; flex-direction: column; }
p { margin: 0; text-align: center; }
.top { font-size: 24px; font-weight: 600; letter-spacing: .14em; color: #63615A; }
h1 { margin: 22px 0 54px; text-align: center; font: italic 400 96px/1.1 serif1; }
.row { display: grid; grid-template-columns: 220px 1fr; align-items: center; margin-bottom: 40px; font-size: 34px; font-weight: 600; }
.row div { height: 56px; background: #E8E4D5; border-radius: 28px; }
.row i { display: block; height: 100%; min-width: 56px; border-radius: 28px; }
footer { margin-top: auto; display: flex; justify-content: space-between; font-size: 30px; font-weight: 800; }
footer span:last-child { font-weight: 500; color: #63615A; }
</style>
<p class="top">MY FINGERS AGAINST MY VOICE</p>
<h1>${times ? `My voice was ${times.toFixed(1)}× faster.` : "My fingers kept up."}</h1>
${bar("Typing", 100, "#141414")}${bar("Speaking", share * 100, "#1E4B44")}
<footer><span>${NAME}</span><span>${SITE.replace("https://", "")}</span></footer>`;
};

const page = (key, times) => {
  const title = times ? `My voice was ${times.toFixed(1)}× faster than my fingers` : "My fingers kept up with my voice";
  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>${title}</title>
<meta property="og:title" content="${title}">
<meta property="og:description" content="Race your own fingers against your voice.">
<meta property="og:image" content="${SITE}/r/${key}.jpg">
<meta property="og:url" content="${SITE}/r/${key}.html">
<meta name="twitter:card" content="summary_large_image">
<meta name="twitter:title" content="${title}">
<meta name="twitter:image" content="${SITE}/r/${key}.jpg">
<script>location.replace("/#try")</script>
</head>
<body><a href="/#try">Race your own fingers against your voice</a></body>
</html>
`;
};

mkdirSync("public/r", { recursive: true });
const browser = await chromium.launch({ channel: "chrome" });
const tab = await browser.newPage({ viewport: { width: 1200, height: 628 } });
const results = [["tie", 0], ...Array.from({ length: 70 }, (_, i) => [String(i + 11), (i + 11) / 10])];
for (const [key, times] of results) {
  await tab.setContent(card(times));
  await tab.evaluate(() => document.fonts.ready);
  await tab.screenshot({ path: `public/r/${key}.jpg`, type: "jpeg", quality: 82 });
  writeFileSync(`public/r/${key}.html`, page(key, times));
}
await browser.close();
console.log(`${results.length} cards`);
