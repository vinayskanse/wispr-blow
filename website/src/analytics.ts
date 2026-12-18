/* Visitor analytics (Firebase / Google Analytics 4).
   Counts who comes, from where, how far they read, what they click and whether they download.
   It sends no text, no names and no emails. Off on localhost only. */
import type { Analytics } from "firebase/analytics";

/* The web key below is public by design. It only identifies the site. */
const FIREBASE_CONFIG = {
  apiKey: "AIzaSyApFhk7Q1rjj0VHqxq7x3KZ3Tidt128-jw",
  authDomain: "chatterbird.firebaseapp.com",
  projectId: "chatterbird",
  storageBucket: "chatterbird.firebasestorage.app",
  messagingSenderId: "344894656345",
  appId: "1:344894656345:web:d51c337b76f515259e4648",
  measurementId: "G-9ZNKVJWSWP",
};

type Params = Record<string, string | number | boolean | undefined>;

let analytics: Analytics | null = null;
let logEvent: typeof import("firebase/analytics").logEvent | null = null;
const queue: [string, Params][] = [];

/* Send an event. Events sent before Firebase has loaded wait in a queue. */
export function track(name: string, params: Params = {}) {
  if (analytics && logEvent) logEvent(analytics, name, params);
  else queue.push([name, params]);
}

const enabled = () => !["localhost", "127.0.0.1"].includes(location.hostname);


/* The nearest section's heading, so every click says where on the page it happened. */
function sectionOf(el: Element | null): string {
  const s = el?.closest("section, header, footer");
  if (!s) return "page";
  if (s.tagName === "HEADER") return "header";
  if (s.tagName === "FOOTER") return "footer";
  return s.id || s.querySelector("h1, h2")?.textContent?.trim().toLowerCase().replace(/[^a-z0-9]+/g, "-").slice(0, 40) || "section";
}

const text = (el: Element) => (el.getAttribute("aria-label") || el.textContent || "").trim().replace(/\s+/g, " ").slice(0, 60);

function watchClicks() {
  document.addEventListener(
    "click",
    (e) => {
      const el = (e.target as Element | null)?.closest("a, button, summary");
      if (!el) return;
      const label = text(el);
      const section = sectionOf(el);
      if (el instanceof HTMLAnchorElement) {
        const url = new URL(el.href, location.href);
        if (el.hasAttribute("download") || url.pathname.endsWith(".dmg")) {
          track("download_click", { source: section, label, file: url.pathname.split("/").pop() });
        } else if (url.hostname === "mail.google.com") {
          track("feedback_click", { kind: label, source: section });
        } else if (url.hostname === "x.com") {
          track("share_click", { network: "x", source: section });
        } else if (url.origin !== location.origin) {
          track("outbound_click", { url: url.href.slice(0, 100), label, source: section });
        } else if (url.hash) {
          track("link_click", { target: url.hash, label, source: section });
        } else if (url.pathname === "/install.sh") {
          track("script_view", { source: section });
        }
      } else if (el.tagName === "BUTTON") {
        track("button_click", { label, source: section });
      }
    },
    { capture: true },
  );
}

/* Each section counts once per visit, when a third of it is on screen. */
function watchSections() {
  const seen = new Set<string>();
  const io = new IntersectionObserver(
    (entries) => {
      for (const entry of entries) {
        if (!entry.isIntersecting) continue;
        const key = sectionOf(entry.target);
        if (seen.has(key)) continue;
        seen.add(key);
        track("section_view", { section: key, order: seen.size });
        io.unobserve(entry.target);
      }
    },
    { threshold: 0.3 },
  );
  // React draws the page after this runs, so look again until the sections exist.
  let tries = 0;
  const find = () => {
    const found = document.querySelectorAll("main > section, main > div > section, footer");
    found.forEach((s) => io.observe(s));
    if (!found.length && tries++ < 20) setTimeout(find, 250);
  };
  find();
}

/* How far down, how long, and the last word on each visit. */
function watchVisit() {
  const start = Date.now();
  let maxScroll = 0;
  const marks = new Set<number>();
  addEventListener(
    "scroll",
    () => {
      const room = document.documentElement.scrollHeight - innerHeight;
      if (room <= 0) return;
      const pct = Math.min(100, Math.round((scrollY / room) * 100));
      maxScroll = Math.max(maxScroll, pct);
      for (const mark of [25, 50, 75, 100]) {
        if (pct >= mark && !marks.has(mark)) {
          marks.add(mark);
          track("scroll_depth", { percent: mark });
        }
      }
    },
    { passive: true },
  );
  // Only count time while the tab is in front.
  let visibleSince = document.hidden ? 0 : Date.now();
  let visibleMs = 0;
  const stops = [10, 30, 60, 120, 300];
  const timer = setInterval(() => {
    const total = visibleMs + (visibleSince ? Date.now() - visibleSince : 0);
    while (stops.length && total >= stops[0] * 1000) track("time_on_page", { seconds: stops.shift() });
    if (!stops.length) clearInterval(timer);
  }, 2000);
  let left = false;
  const leave = () => {
    if (left) return;
    left = true;
    if (visibleSince) visibleMs += Date.now() - visibleSince;
    track("visit_end", { seconds_visible: Math.round(visibleMs / 1000), seconds_total: Math.round((Date.now() - start) / 1000), max_scroll: maxScroll });
  };
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) {
      if (visibleSince) visibleMs += Date.now() - visibleSince;
      visibleSince = 0;
      leave();
    } else {
      visibleSince = Date.now();
      left = false;
    }
  });
  addEventListener("pagehide", leave);
}

/* A click inside a YouTube frame cannot be seen, but it takes focus from the page. */
function watchVideos() {
  const played = new Set<string>();
  addEventListener("blur", () => {
    setTimeout(() => {
      const frame = document.activeElement;
      if (frame instanceof HTMLIFrameElement && !played.has(frame.src)) {
        played.add(frame.src);
        track("video_play", { title: frame.title, id: frame.src.split("/embed/")[1]?.split("?")[0] });
      }
    }, 0);
  });
}

function watchErrors() {
  addEventListener("error", (e) => track("js_error", { message: String(e.message).slice(0, 100), file: (e.filename || "").split("/").pop() }));
}

/* Who the visitor is, without naming them. */
function visitor(): Params {
  const ua = navigator.userAgent;
  const params = new URLSearchParams(location.search);
  return {
    device: /Mobi|Android|iPhone|iPad/.test(ua) ? "mobile" : "desktop",
    is_mac: /Macintosh|Mac OS X/.test(ua) && !/iPhone|iPad/.test(ua),
    screen: `${screen.width}x${screen.height}`,
    color_scheme: matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light",
    language: navigator.language,
    referrer_host: document.referrer ? new URL(document.referrer).hostname : "direct",
    landing_hash: location.hash || undefined,
    share_card: location.pathname.startsWith("/r/") ? location.pathname : undefined,
    utm_source: params.get("utm_source") ?? undefined,
  };
}

export async function startAnalytics() {
  if (!enabled()) return;
  const [{ initializeApp }, fa] = await Promise.all([import("firebase/app"), import("firebase/analytics")]);
  if (!(await fa.isSupported())) return;
  analytics = fa.getAnalytics(initializeApp(FIREBASE_CONFIG));
  logEvent = fa.logEvent;
  fa.setUserProperties(analytics, { device: String(visitor().device), is_mac: String(visitor().is_mac), language: navigator.language });
  const v = visitor();
  track("visit_start", v);
  for (const [name, params] of queue.splice(0)) track(name, params);
  watchClicks();
  watchSections();
  watchVisit();
  watchVideos();
  watchErrors();
}
