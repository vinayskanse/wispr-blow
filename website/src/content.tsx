/* The text and lists that change most often. */
import type { ReactNode } from "react";

/* A video appears on the page once it is listed here. `id` is the part after "v=" in a YouTube link. */
export const VIDEOS: { id: string; title: string }[] = [];

/* Real words from real people, with their permission. The section stays hidden while this is empty. */
export const TESTIMONIALS: { quote: string; name: string; role?: string }[] = [];

export const SPECS: [string, string][] = [
  ["Chip", "Apple silicon (M1 or newer). Intel Macs are not supported."],
  ["macOS", "14 or newer. Meeting notes need 14.6 or newer."],
  ["Download", "About 2 GB of models for English, once, on first start. Some other languages need up to about 4 GB. Larger optional models take more."],
  ["Memory", "We have not set a minimum yet. It has been built and timed on a Mac with 16 GB."],
  ["Languages", "English works best. You can choose others, but they are less tested, and mixing languages can go wrong."],
  ["Price", "Free."],
];

export const FAQ: [string, ReactNode][] = [
  ["Is it like Wispr Flow?", "It is a free alternative to Wispr Flow that runs on your Mac. It does not have everything Wispr Flow has."],
  ["Why does macOS warn me when I open it?", "The app is not sold through the App Store and has no paid Apple account behind it. You allow it once in System Settings › Privacy & Security."],
  ["Is it on the Mac App Store?", "No. You download it from this page, and the first install takes an extra step or two."],
  ["What permissions will it ask for?", <>The microphone, to hear you. Device control (called Accessibility on older macOS), to type into other apps and use the <kbd>fn</kbd> key. System audio, only if you want meeting notes. Calendar is optional.</>],
  ["My fn key opens the emoji picker. Is that a problem?", "Set System Settings › Keyboard › “Press globe key to” to “Do Nothing”. The app’s setup screen takes you there."],
  ["Does it work without a connection?", "Dictation and cleanup run on your Mac once the models have downloaded. You need the internet for that first download and for updates."],
];
