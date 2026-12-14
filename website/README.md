# Launch website

React and Vite.

    cd website
    bun install
    bun run dev       # preview, reloads as you edit
    bun run build     # the site to upload lands in dist/

## Where to change things

| To change | Edit |
|---|---|
| Name, download address | `src/config.ts` |
| Videos, testimonials, requirements, questions | `src/content.tsx` |
| Order of sections, add a section | `src/App.tsx` |
| One section's words | `src/components/` |
| Colours and layout | `src/styles.css` |

The Videos and Testimonials sections stay hidden until their lists have entries.

## Share pictures

`bun run cards` redraws the pictures X shows for a shared race result, in `public/r/`.
