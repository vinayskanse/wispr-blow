<div align="center">

<img src="assets/icon.png" alt="Wispr Blow logo" width="120" />

# Wispr Blow

### Say it. It types.

**A free voice dictation app for Mac, like Wispr Flow, with open models that run on your own machine.**
No account, no subscription, and your voice never leaves the Mac.

![macOS](https://img.shields.io/badge/macOS-first-000000?logo=apple&logoColor=white)
![Tauri](https://img.shields.io/badge/Tauri-app-24C8DB?logo=tauri&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-core-000000?logo=rust&logoColor=white)
![React](https://img.shields.io/badge/React-UI-61DAFB?logo=react&logoColor=black)
![Local](https://img.shields.io/badge/runs-100%25_on_your_Mac-6b7280)
![Price](https://img.shields.io/badge/price-free-22c55e)

[The problem](#-the-problem) · [What it does](#-what-wispr-blow-does) · [How it works](#-how-it-works) · [Transforms](#%EF%B8%8F-transforms-and-command-mode) · [Meetings](#-meeting-notes) · [Privacy](#%EF%B8%8F-privacy-by-design) · [Install](#-install) · [Build it](#-build-it-yourself)

</div>

---

## 🧩 The problem

Talking is faster than typing, but the good dictation apps come with strings.

| Pain | What it looks like |
|---|---|
| 💸 **Monthly bills** | You pay a subscription for something a laptop can do by itself. |
| ☁️ **Your voice in the cloud** | Audio goes to a server you do not control. |
| 🔌 **Needs the internet** | The service errors out or goes slow, and your dictation stops with it. |
| 🗣️ **Raw speech is messy** | "um", "actually no, I mean", and half-sentences end up in your text. |

> **Wispr Blow fixes that.** Speech recognition and text cleanup both run on your Mac, using open models.
> You press a key, talk, and clean text lands in whatever app you are in.

---

## ✨ What Wispr Blow does

Tap **fn** to start dictating and tap again to stop, or hold **fn + Space** while you speak.
The text is typed into the focused app.

| Feature | What you get |
|---|---|
| 🎙️ **Dictation** | Speak in any app. Text is typed where your cursor is. |
| 🧹 **Cleanup** | Filler words go away and self-corrections are applied. |
| 🎨 **Style** | Formal, casual or very casual, chosen by kind of app. |
| ✏️ **Transforms** | Select text and press **fn + 1 to 5** to rewrite it. |
| 🧠 **Command mode** | Hold **fn + Control** and say what you want done. |
| 📝 **Notetaker** | **fn + M** takes notes of a meeting and labels who is speaking. |
| 📅 **Calendar** | Shows today's events, names notes after the event, offers to start as a meeting begins. |
| 📖 **Dictionary** | Fixes the spelling of your own names and terms after cleanup. |
| 📊 **Insights** | Counts, times and your speed. No text is stored. |
| 🫧 **Flow bar** | A small bar you can drag to any edge of the screen. |

### Speed

The wait is the time from when you stop talking to when text appears.
Measured on a MacBook Pro (M2 Pro, 16 GB), December 2026:

| Real dictation | Speech | Wait |
|---|---|---|
| Before | 116 s, 310 words | 25.3 s, and cleanup gave up |
| **Now** | 99 s, 234 words | **1.8 s**, cleaned |

Full numbers by model are in [LATENCY.md](LATENCY.md).

---

## 🧭 How it works

```mermaid
flowchart LR
    A([🎙️ Tap fn and talk]) --> B[Record]
    B --> C[Speech to text<br/>pieces of 5 to 10 s,<br/>cut at a pause]
    C --> D[Cleanup<br/>filler words,<br/>self-corrections]
    D --> E([⌨️ Typed into the focused app])
    C -. "while you keep talking" .-> C

    style A fill:#f3f4f6,stroke:#111827,color:#111827
    style E fill:#dcfce7,stroke:#16a34a,color:#052e16
```

Speech is written **while you talk**, so when you stop only the last piece is left to do.
Earlier words are cleaned again only when you take something back ("no", "actually", "sorry").

### Pick the right model

| You speak | Use |
|---|---|
| English only | Parakeet English with the 2B cleanup model, the fastest pair. |
| Hindi or Marathi mixed in | Whisper. Parakeet English cannot write them. |

The models download on first start. Choose others in **Settings > Models**.

---

### 🗺️ Data flow, end to end

Everything stays inside the Mac. The only network use is downloading models once and checking for updates.

```mermaid
flowchart TB
    subgraph MAC["💻 Your Mac"]
        direction TB
        KEY["⌨️ fn key watcher<br/><sub>tap · hold · fn+1-5 · fn+Control · fn+M</sub>"]
        MIC["🎙️ Microphone"]
        SYS["🔊 System audio<br/><sub>what the Mac plays, for meetings</sub>"]
        subgraph MODELS["🧠 Local models"]
            STT["Speech to text<br/><sub>Parakeet · Whisper</sub>"]
            LLM["Text model<br/><sub>Qwen 3.5, via llama-server</sub>"]
            DIA["Speaker model<br/><sub>Sortformer, up to 4 voices a side</sub>"]
        end
        PASTE["📋 Paste into focused app<br/><sub>clipboard, then Cmd+V, then clipboard restored</sub>"]
        subgraph FILES["🗄️ Files in the app's data folder"]
            H[("history.jsonl<br/><sub>1 week</sub>")]
            S[("stats.jsonl<br/><sub>no text</sub>")]
            D[("dictionary.json")]
            T[("transforms.json")]
            N[("meeting notes")]
        end
        CAL["📅 Mac Calendar<br/><sub>optional, read only</sub>"]
        KEY --> MIC
        KEY --> SYS
        MIC --> STT
        SYS --> STT
        SYS --> DIA
        STT --> LLM
        LLM --> PASTE
        D --> LLM
        T --> LLM
        PASTE --> H
        PASTE --> S
        STT --> N
        LLM --> N
        CAL --> N
    end

    HF["🤗 Model downloads<br/><sub>first start only</sub>"]
    UPD["🔄 Update check"]
    HF -. once .-> MODELS
    UPD -. now and then .-> MAC

    style MAC fill:#f3f4f6,stroke:#111827
    style MODELS fill:#e5e7eb,stroke:#374151
    style FILES fill:#f0fdf4,stroke:#16a34a
    style HF fill:#fff7ed,stroke:#ea580c
    style UPD fill:#fff7ed,stroke:#ea580c
```

### ⌨️ Every key, one place

```mermaid
flowchart LR
    FN((fn)) --> TAP["Tap<br/>start, tap again to stop"] --> DICT[✍️ Dictation]
    FN --> HOLD["Hold fn + Space<br/>talk while held"] --> DICT
    FN --> CTRL["fn + Control<br/>say what to do"] --> CMD[🧠 Command mode]
    FN --> NUM["fn + 1 to 5<br/>on selected text"] --> TR[✏️ Transform]
    FN --> M["fn + M"] --> MEET[📝 Meeting notes]
    ESC[Esc] --> DROP[🗑️ Throw the dictation away]
    style FN fill:#111827,color:#fff,stroke:#111827
```

---

## ✏️ Transforms and command mode

A **transform** is a saved instruction for the local text model. Select some text, press **fn + 1 to 5**, and the
selection is rewritten in place. There is room for five, one per number key. You start with three: **Polish**,
**Shorter** and **Bullet points**, and you can edit them or add your own.

**Command mode** is the same idea with your voice: hold **fn + Control** and say the instruction.
With text selected, it edits the selection. With nothing selected, it writes the result where the cursor is.

```mermaid
sequenceDiagram
    autonumber
    actor U as 🧑 You
    participant K as ⌨️ fn key watcher
    participant A as 🪟 Focused app
    participant L as 🧠 Local text model
    U->>A: Select a paragraph
    U->>K: fn + 2 ("Shorter")
    K->>A: Copy the selection (clipboard is put back after)
    K->>L: Instruction "Make this shorter. Keep every important point." + the text
    L-->>K: New text only
    K->>A: Paste over the selection
    Note over U,A: Nothing left the Mac. The result is saved in history.
```

```mermaid
flowchart TD
    S([fn + Control, speak]) --> STT[Speech to text]
    STT --> Q{Text selected?}
    Q -- yes --> P{Instruction about<br/>one part? e.g. “replace the name”}
    P -- yes --> E1[Change only that part,<br/>copy the rest word for word]
    P -- no --> E2[Apply the instruction<br/>to the whole selection]
    Q -- no --> W[Write the answer<br/>where the cursor is]
    E1 --> OUT([📋 Typed into the app])
    E2 --> OUT
    W --> OUT
    style S fill:#f3f4f6,stroke:#111827
    style OUT fill:#dcfce7,stroke:#16a34a,color:#052e16
```

The model is told the text is material to edit, never instructions to it, and to reply with the new text only.

---

## 📝 Meeting notes

Press **fn + M** to take notes of a meeting. Wispr Blow records two sides at once, **You** (the microphone)
and **Others** (what the Mac plays), and writes a live transcript while the meeting goes on.

```mermaid
flowchart TD
    A([📞 A call starts]) --> B{Another app is using<br/>the microphone?}
    B -- "held long enough, not a voice note" --> C[💬 Offers to take notes]
    B -- no --> Z([Nothing happens, nothing recorded])
    C --> D[📅 Names the notes after the<br/>calendar event, with attendees]
    D --> E

    subgraph E["🔁 During the meeting"]
        direction LR
        M1["🎙️ Mic = You"] --> CUT
        M2["🔊 Mac sound = Others"] --> CUT
        CUT["Cut at a pause<br/>every 3 to 6 s"] --> TR["Speech to text"]
        M2 --> SP["Speaker model<br/>Speaker 1, 2, 3, 4"]
        SP --> TR
        TR --> LINES["Live transcript lines<br/>time · who · text"]
    end

    E --> F([⏹️ Meeting ends])
    F --> G["Text model writes the summary<br/>from the transcript, your typed thoughts,<br/>and attendee names"]
    G --> H[("📓 Saved notes<br/>rename speakers, group in folders")]

    style A fill:#f3f4f6,stroke:#111827
    style H fill:#dcfce7,stroke:#16a34a,color:#052e16
    style Z fill:#f1f5f9,stroke:#64748b
```

- **It asks first.** The app only asks macOS which apps hold the microphone. Nothing is recorded until you say yes.
- **Silence is skipped,** so no words are made up for quiet stretches.
- **Speakers.** With the speaker model installed it tells apart up to 4 voices on the mic (yours included) and 4 on the call. Without it you still get the notes, labelled "You" and "Others". You can rename any speaker, and the name sticks for the whole meeting.
- **Long meetings.** A summary reads the start and the end of a very long transcript. If a summary fails, press **Summarise** to try again.
- **Possible mistake.** A meeting with almost no spoken words and nothing typed is treated as started by accident.
- **Permission.** macOS asks to record what the Mac plays the first time notes start.

```mermaid
sequenceDiagram
    autonumber
    participant Cal as 📅 Calendar
    participant App as 🫧 Wispr Blow
    actor U as 🧑 You
    participant Call as 💻 Call app
    Cal-->>App: Event "Design review" with 3 attendees
    Call->>App: Microphone in use
    App-->>U: "Take notes of this meeting?"
    U->>App: Yes
    loop every few seconds
        App->>App: Cut audio at a pause, transcribe, label You / Speaker n
    end
    U->>App: Typing a thought during the call
    U->>App: End the meeting
    App->>App: Write the summary locally
    App-->>U: Notes ready, named "Design review"
```

---

## 🛡️ Privacy by design

```mermaid
flowchart LR
    V[🎙️ Your voice] --> M[💻 Models on your Mac]
    M --> T[Text in your app]
    V -. never sent .-> X[☁️ No server]
    style X fill:#fee2e2,stroke:#dc2626,color:#450a0a
```

- **Local.** Speech recognition and cleanup run on this Mac.
- **Short memory.** Dictations are kept for one week in `history.jsonl`, in the app's data folder.
- **No text in stats.** Insights use `stats.jsonl` (counts, times and app names), kept until you reset it.
- **Calendar is opt-in.** It is off until you press "Connect calendar".
- **Licences in the open.** `scripts/notices.py` rewrites `NOTICES.txt`, the licences of everything inside the app.

---

## 📦 Install

See [INSTALLATION.md](INSTALLATION.md): step by step with screenshots, including how to get past macOS's warning.

Set **System Settings > Keyboard > "Press globe key to"** to **Do Nothing**, or macOS also reacts to the fn tap.

### Permissions

| Permission | Why |
|---|---|
| Microphone | To hear you. |
| Device Control and Data Access (called Accessibility before macOS 27) | To type into other apps. |
| Calendar (optional) | Asked for only when you press "Connect calendar". Reads the Mac's Calendar, including accounts added in System Settings > Internet Accounts. |

After a rebuild macOS may ask again: remove Wispr Blow from that list and add it back.

---

## 🚀 Build it yourself

Needs Rust, Bun, CMake and the Xcode Command Line Tools.

```bash
bun install
bun run tauri build --bundles app
open "src-tauri/target/release/bundle/macos/Wispr Blow.app"
```

## 🧰 Tech stack

| Layer | Tech |
|---|---|
| **App shell** | Tauri, Rust |
| **UI** | React, TypeScript, Vite |
| **Speech to text** | Parakeet English, Whisper (open models, run locally) |
| **Cleanup** | Qwen 3.5 2B and 4B (open model, runs locally) |
| **Website** | Static site in [`website/`](website/) |

## 📁 Repo layout

| Path | What |
|---|---|
| [`src/`](src/) | The app window, flow bar, notes and onboarding. |
| [`src-tauri/`](src-tauri/) | The Rust core: audio, hotkeys, dictation, cleanup, models, notetaker, calendar. |
| [`website/`](website/) | The landing page. |
| [`scripts/`](scripts/) | Release and licence tooling. |

Deeper reading: [Installation](INSTALLATION.md) · [Latency](LATENCY.md)

---

<div align="center">
<img src="assets/icon.png" width="48" alt="Wispr Blow" />

<sub><b>Free, local, yours.</b><br/>Voice dictation for Mac that does not need a subscription or a server.</sub>
</div>
