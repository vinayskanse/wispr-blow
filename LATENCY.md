# How fast is Wispr Blow?

The wait is the time from when you stop talking to when the text appears.
Measured on a MacBook Pro (M2 Pro, 16 GB), December 2026.

## Result

Real dictations, Whisper Large v3 Turbo with Qwen 3.5 4B cleanup:

- **Before:** 116 seconds of speech, 310 words: waited **25.3 s**, and cleanup gave up.
- **Now:** 99 seconds of speech, 234 words: waited **1.8 s**, cleaned.

## What we changed

- Speech is now written while you talk, in pieces of 5 to 10 seconds, cut at a pause.
- Only the last piece is left to do when you stop.
- Earlier words are cleaned again only when you take something back ("no", "actually", "sorry").

## By model

English speech, each clip handled in one go. The audio is the Mac's own `say` voice, not a person.

| Speech + cleanup | 18 words | 37 words | 93 words |
| --- | --- | --- | --- |
| Parakeet English + 2B | **0.4 s** | **0.7 s** | **1.9 s** |
| Parakeet English + 4B | 0.8 s | 1.4 s | 3.4 s |
| Whisper Turbo + 2B | 1.1 s | 1.6 s | 2.7 s |
| Whisper Turbo + 4B | 1.5 s | 2.2 s | 4.2 s |

- **Only English:** Parakeet English + 2B is the fastest. Tick English alone to get Parakeet.
- **Hindi or Marathi mixed in:** use Whisper. Parakeet English cannot write them.
- A long message is cut into pieces, so it should wait about as long as its last piece.

## Check your own

Open **Insights → Speed**: your last wait, your running average, and each pair of models you have used, by message length. **Switch models** takes you to the list.

To repeat the model table with your own recordings (16 kHz, mono, float `.wav`):

```sh
cd src-tauri
BENCH_DIR=/path/to/clips cargo test --release benchmarks_models -- --ignored --nocapture
```
