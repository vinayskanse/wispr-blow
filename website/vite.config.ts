import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
import { APP_NAME } from "./src/config.ts";

/* The name goes into the HTML, so link previews show it without running JavaScript.
   The security policy is added to the built page only: the dev server needs inline scripts. */
const page = (build: boolean): Plugin => ({
  name: "page",
  transformIndexHtml: (html) => ({
    html: html.replaceAll("%APP_NAME%", APP_NAME),
    tags: build
      ? [
          {
            tag: "meta",
            attrs: {
              "http-equiv": "Content-Security-Policy",
              content:
                "default-src 'self'; script-src 'self' https://www.googletagmanager.com; connect-src 'self' https:; img-src 'self' https://i.ytimg.com https://www.google-analytics.com https://www.googletagmanager.com https://*.google-analytics.com; frame-src https://www.youtube-nocookie.com; base-uri 'none'",
            },
            injectTo: "head-prepend",
          },
        ]
      : [],
  }),
});

export default defineConfig(({ command }) => ({ plugins: [react(), page(command === "build")] }));
