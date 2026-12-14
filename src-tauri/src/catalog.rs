//! Every model the app can use. Speech models come from the catalog of Handy
//! (MIT licence, github.com/cjpais/Handy), which lists files that work with
//! transcribe.cpp; the text models are Qwen3.5 files from Unsloth. Each links to
//! the maker's own page. The speaker model is from Handy's publisher too. Accuracy is Handy's published result on the FLEURS test set.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Speech,
    Text,
}

#[derive(Clone, Copy)]
pub struct Entry {
    pub id: &'static str,
    pub name: &'static str,
    pub help: &'static str,
    /// Language codes the model transcribes. Empty for text models.
    pub languages: &'static [&'static str],
    /// Published error rate in percent for a language (lower is better).
    pub errors: &'static [(&'static str, f32)],
    pub file: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub bytes: u64,
    /// From our own runs on an M2 Pro; 0 if not run. Text models: seconds to clean a
    /// spoken sentence. Speech models: seconds to transcribe a 5.5 second clip.
    pub secs: f32,
    /// How long cleanup may take on this model before the raw text is typed.
    pub timeout_secs: u64,
    /// The maker's own page for the model.
    pub info_url: &'static str,
    pub license: &'static str,
    /// We have run it in this app ourselves.
    pub verified: bool,
}

/// The first one is the default.
pub const SPEECH: [Entry; 7] = [
    Entry {
        id: "parakeet-unified-en",
        name: "Parakeet Unified English",
        help: "English only. Quickest, and never switches language.",
        languages: &["en"],
        errors: &[("en", 3.99)],
        file: "parakeet-unified-en-0.6b-Q8_0.gguf",
        url: "https://huggingface.co/handy-computer/parakeet-unified-en-0.6b-gguf/resolve/7e948f21b7bdbac698d3318db9d350f1096f3b6c/parakeet-unified-en-0.6b-Q8_0.gguf",
        sha256: "4b50b6dd862bf6e346929aaf4f5eaacec003bfa3f56462d6c874b41ef2f38795",
        bytes: 731357568,
        secs: 0.09,
        timeout_secs: 0,
        info_url: "https://huggingface.co/nvidia/parakeet-unified-en-0.6b",
        license: "NVIDIA's own licence (read it on the model page)",
        verified: true,
    },
    Entry {
        id: "parakeet-v3",
        name: "Parakeet V3",
        help: "Many European languages. May guess the wrong language for very short speech.",
        languages: &["bg", "hr", "cs", "da", "nl", "en", "et", "fi", "fr", "de", "el", "hu", "it", "lv", "lt", "mt", "pl", "pt", "ro", "ru", "sk", "sl", "es", "sv", "uk"],
        errors: &[("bg", 12.81), ("cs", 12.31), ("da", 18.64), ("de", 5.24), ("el", 35.33), ("en", 4.83), ("es", 3.65), ("et", 17.96), ("fi", 13.3), ("fr", 5.3), ("hr", 12.59), ("hu", 16.06), ("it", 3.02), ("lt", 22.2), ("lv", 23.77), ("mt", 20.63), ("nl", 7.66), ("pl", 7.37), ("pt", 4.96), ("ro", 12.62), ("ru", 6.54), ("sk", 10.19), ("sl", 24.3), ("sv", 15.25), ("uk", 6.84)],
        file: "parakeet-tdt-0.6b-v3-Q8_0.gguf",
        url: "https://huggingface.co/handy-computer/parakeet-tdt-0.6b-v3-gguf/resolve/85ac09ea12fc4b1112fa76810059364bc6adc9de/parakeet-tdt-0.6b-v3-Q8_0.gguf",
        sha256: "5859f77944efcd8eafa23a6350731960b2b55b2203df51f319665c807d802cc7",
        bytes: 739508576,
        secs: 0.0,
        timeout_secs: 0,
        info_url: "https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3",
        license: "CC BY 4.0",
        verified: true,
    },
    Entry {
        id: "whisper-small",
        name: "Whisper Small",
        help: "Small and quick, but less accurate than the others.",
        languages: &["af", "am", "ar", "as", "az", "ba", "be", "bg", "bn", "bo", "br", "bs", "ca", "cs", "cy", "da", "de", "el", "en", "es", "et", "eu", "fa", "fi", "fo", "fr", "gl", "gu", "haw", "ha", "he", "hi", "hr", "ht", "hu", "hy", "id", "is", "it", "ja", "jw", "ka", "kk", "km", "kn", "ko", "la", "lb", "ln", "lo", "lt", "lv", "mg", "mi", "mk", "ml", "mn", "mr", "ms", "mt", "my", "ne", "nl", "nn", "no", "oc", "pa", "pl", "ps", "pt", "ro", "ru", "sa", "sd", "si", "sk", "sl", "sn", "so", "sq", "sr", "su", "sv", "sw", "ta", "te", "tg", "th", "tk", "tl", "tr", "tt", "uk", "ur", "uz", "vi", "yi", "yo", "zh"],
        errors: &[("af", 62.2), ("am", 128.3), ("ar", 32.15), ("as", 104.15), ("az", 51.64), ("be", 76.85), ("bg", 40.39), ("bn", 103.04), ("bs", 42.35), ("ca", 14.19), ("cs", 40.57), ("cy", 64.47), ("da", 35.52), ("de", 9.86), ("el", 33.98), ("en", 6.51), ("es", 5.92), ("et", 54.79), ("fa", 58.44), ("fi", 26.48), ("fil", 28.52), ("fr", 13.3), ("gl", 32.72), ("gu", 104.02), ("ha", 94.21), ("he", 46.06), ("hi", 42.05), ("hr", 36.05), ("hu", 42.39), ("hy", 87.84), ("id", 18.02), ("is", 74.54), ("it", 7.97), ("ja", 12.81), ("jv", 94.42), ("ka", 130.64), ("kk", 73.54), ("km", 116.96), ("kn", 99.65), ("ko", 7.7), ("lb", 110.02), ("ln", 98.65), ("lo", 101.52), ("lt", 70.21), ("lv", 57.42), ("mi", 62.82), ("mk", 41.53), ("ml", 100.35), ("mn", 142.37), ("mr", 63.66), ("ms", 21.48), ("mt", 97.32), ("my", 132.91), ("nb", 25.53), ("ne", 70.48), ("nl", 18.48), ("oc", 90.43), ("pa", 101.31), ("pl", 16.82), ("ps", 93.61), ("pt", 7.65), ("ro", 33.88), ("ru", 11.9), ("sd", 112.24), ("sk", 36.05), ("sl", 52.7), ("sn", 132.9), ("so", 103.39), ("sr", 44.91), ("sv", 23.1), ("sw", 76.22), ("ta", 35.35), ("te", 102.23), ("tg", 86.78), ("th", 22.55), ("tr", 15.95), ("uk", 20.42), ("ur", 39.75), ("uz", 114.92), ("vi", 22.47), ("yo", 118.5), ("zh", 23.06)],
        file: "whisper-small-Q8_0.gguf",
        url: "https://huggingface.co/handy-computer/whisper-small-gguf/resolve/c0214bd34be9296695486f838e0142f900803159/whisper-small-Q8_0.gguf",
        sha256: "9b9c8811bbcc82a7766f0fb0925614bdacb0923b2cc630daeac17108b655b860",
        bytes: 269751136,
        secs: 0.32,
        timeout_secs: 0,
        info_url: "https://huggingface.co/openai/whisper-small",
        license: "Apache 2.0",
        verified: true,
    },
    Entry {
        id: "whisper-large-v3-turbo",
        name: "Whisper Large v3 Turbo",
        help: "Accurate across many languages; slower than Parakeet.",
        languages: &["af", "am", "ar", "as", "az", "ba", "be", "bg", "bn", "bo", "br", "bs", "ca", "cs", "cy", "da", "de", "el", "en", "es", "et", "eu", "fa", "fi", "fo", "fr", "gl", "gu", "haw", "ha", "he", "hi", "hr", "ht", "hu", "hy", "id", "is", "it", "ja", "jw", "ka", "kk", "km", "kn", "ko", "la", "lb", "ln", "lo", "lt", "lv", "mg", "mi", "mk", "ml", "mn", "mr", "ms", "mt", "my", "ne", "nl", "nn", "no", "oc", "pa", "pl", "ps", "pt", "ro", "ru", "sa", "sd", "si", "sk", "sl", "sn", "so", "sq", "sr", "su", "sv", "sw", "ta", "te", "tg", "th", "tk", "tl", "tr", "tt", "uk", "ur", "uz", "vi", "yi", "yo", "yue", "zh"],
        errors: &[("af", 36.06), ("am", 146.29), ("ar", 15.48), ("as", 101.22), ("az", 23.15), ("be", 50.65), ("bg", 13.58), ("bn", 67.53), ("bs", 14.77), ("ca", 5.42), ("cs", 11.81), ("cy", 36.42), ("da", 13.6), ("de", 4.54), ("el", 13.26), ("en", 4.38), ("es", 3.12), ("et", 18.44), ("fa", 30.56), ("fi", 8.29), ("fil", 12.08), ("fr", 5.51), ("gl", 12.76), ("gu", 78.95), ("ha", 97.24), ("he", 29.71), ("hi", 18.85), ("hr", 12.54), ("hu", 15.07), ("hy", 45.62), ("id", 7.2), ("is", 21.39), ("it", 2.77), ("ja", 4.82), ("jv", 53.8), ("ka", 109.21), ("kk", 21.27), ("km", 95.2), ("kn", 32.57), ("ko", 5.24), ("lb", 87.21), ("ln", 75.39), ("lo", 115.41), ("lt", 25.11), ("lv", 19.53), ("mi", 48.91), ("mk", 17.85), ("ml", 98.75), ("mn", 101.49), ("mr", 36.12), ("ms", 8.64), ("mt", 70.92), ("my", 121.67), ("nb", 9.1), ("ne", 43.15), ("nl", 5.98), ("oc", 70.94), ("pa", 99.53), ("pl", 5.81), ("ps", 91.81), ("pt", 4.17), ("ro", 10.9), ("ru", 5.93), ("sd", 122.1), ("sk", 10.21), ("sl", 20.56), ("sn", 110.94), ("so", 101.29), ("sr", 32.36), ("sv", 8.72), ("sw", 33.96), ("ta", 27.41), ("te", 63.03), ("tg", 106.06), ("th", 13.15), ("tr", 6.97), ("uk", 7.31), ("ur", 23.19), ("uz", 102.52), ("vi", 9.48), ("yo", 99.38), ("yue", 34.62), ("zh", 8.5)],
        file: "whisper-large-v3-turbo-Q8_0.gguf",
        url: "https://huggingface.co/handy-computer/whisper-large-v3-turbo-gguf/resolve/18ada752005f5fddef499256f9a458d0b37a203a/whisper-large-v3-turbo-Q8_0.gguf",
        sha256: "257aa7ec9121c22c167d5e2c49e3e76b4ba0e6e27ebc13074eba0a80f8190220",
        bytes: 886381728,
        secs: 0.89,
        timeout_secs: 0,
        info_url: "https://huggingface.co/openai/whisper-large-v3-turbo",
        license: "MIT",
        verified: true,
    },
    Entry {
        id: "cohere-nano",
        name: "Cohere Transcribe 2 Nano",
        help: "Fast, accurate dictation.",
        languages: &["en", "fr", "de", "it", "es", "pt", "el", "nl", "pl", "zh", "ja", "ko", "vi", "ar"],
        errors: &[("ar", 10.42), ("de", 4.4), ("el", 8.07), ("en", 4.05), ("es", 3.31), ("fr", 4.86), ("it", 2.25), ("ja", 4.57), ("ko", 4.77), ("nl", 5.38), ("pl", 6.34), ("pt", 4.16), ("vi", 6.71), ("zh", 10.04)],
        file: "cohere-transcribe-2.0-nano-Q8_0.gguf",
        url: "https://huggingface.co/handy-computer/cohere-transcribe-2.0-nano-gguf/resolve/e964315c3683c5c767418452ccce0819f455ac11/cohere-transcribe-2.0-nano-Q8_0.gguf",
        sha256: "2afb16bce03e75f2c25aefc3dbc0eaba8734a98a6ddb3bba50147d6b6fcbcd89",
        bytes: 527797280,
        secs: 0.08,
        timeout_secs: 0,
        info_url: "https://huggingface.co/CohereLabs/cohere-transcribe-2.0-nano",
        license: "Apache 2.0",
        verified: true,
    },
    Entry {
        id: "qwen3-asr",
        name: "Qwen3-ASR 1.7B",
        help: "Large and accurate.",
        languages: &["zh", "en", "yue", "ar", "de", "fr", "es", "pt", "id", "it", "ko", "ru", "th", "vi", "ja", "tr", "hi", "ms", "nl", "sv", "da", "fi", "pl", "cs", "fil", "fa", "el", "ro", "hu", "mk"],
        errors: &[("ar", 14.91), ("cs", 22.97), ("da", 21.23), ("de", 4.25), ("el", 29.22), ("en", 3.23), ("es", 3.31), ("fa", 28.29), ("fi", 25.48), ("fil", 24.29), ("fr", 4.52), ("hi", 7.84), ("hu", 32.84), ("id", 5.37), ("it", 2.68), ("ja", 5.29), ("ko", 4.6), ("mk", 18.22), ("ms", 10.42), ("nl", 7.43), ("pl", 12.5), ("pt", 4.37), ("ro", 20.46), ("ru", 6.25), ("sv", 19.68), ("th", 6.89), ("tr", 9.46), ("vi", 6.15), ("yue", 6.13), ("zh", 7.14)],
        file: "Qwen3-ASR-1.7B-Q8_0.gguf",
        url: "https://huggingface.co/handy-computer/Qwen3-ASR-1.7B-gguf/resolve/92282af1610a2db19d66f2bef1e260f5deca782d/Qwen3-ASR-1.7B-Q8_0.gguf",
        sha256: "9a0d81792dfea2d5f278b8a63deb3ea6e02139ce42c2301f32ea19c4f77526b7",
        bytes: 2185030624,
        secs: 0.55,
        timeout_secs: 0,
        info_url: "https://huggingface.co/Qwen/Qwen3-ASR-1.7B",
        license: "Apache 2.0",
        verified: true,
    },
    Entry {
        id: "cohere",
        name: "Cohere Transcribe 2",
        help: "Most accurate multilingual model here, from Cohere's description.",
        languages: &["en", "fr", "de", "it", "es", "pt", "el", "nl", "pl", "zh", "ja", "ko", "vi", "ar"],
        errors: &[("ar", 9.19), ("de", 3.31), ("el", 5.32), ("en", 3.27), ("es", 2.92), ("fr", 3.68), ("it", 1.99), ("ja", 3.14), ("ko", 4.05), ("nl", 4.48), ("pl", 3.72), ("pt", 3.54), ("vi", 4.15), ("zh", 7.63)],
        file: "cohere-transcribe-2.0-Q8_0.gguf",
        url: "https://huggingface.co/handy-computer/cohere-transcribe-2.0-gguf/resolve/c5ee570b152bafdede71a08da15a10526d889209/cohere-transcribe-2.0-Q8_0.gguf",
        sha256: "5541edf296d1c2eac72aa299d653ad750dc1161c8986e1a3df560c3f1507d9ca",
        bytes: 2352361856,
        secs: 0.21,
        timeout_secs: 0,
        info_url: "https://huggingface.co/CohereLabs/cohere-transcribe-2.0",
        license: "Apache 2.0",
        verified: true,
    },
];

/// Tells voices apart in meeting notes: up to 4 people. Not one of the choices on
/// the models screen; it is fetched with meeting notes.
pub const SPEAKERS: Entry = Entry {
    id: "sortformer-4spk",
    name: "Streaming Sortformer",
    help: "Tells the people in a meeting apart.",
    languages: &[],
    errors: &[],
    file: "diar_streaming_sortformer_4spk-v2.1-Q8_0.gguf",
    url: "https://huggingface.co/handy-computer/diar_streaming_sortformer_4spk-v2.1-gguf/resolve/60ebab3ef7cae9869be0abcde13360347e96ba03/diar_streaming_sortformer_4spk-v2.1-Q8_0.gguf",
    sha256: "a5dacdc650790266c7a362e54e6bf51952015487edaa606c4e11632bc32442a9",
    bytes: 139310336,
    secs: 0.0,
    timeout_secs: 0,
    info_url: "https://huggingface.co/nvidia/diar_streaming_sortformer_4spk-v2.1",
    license: "NVIDIA Open Model License",
    verified: true,
};

/// The first one is the default.
pub const TEXT: [Entry; 4] = [
    Entry {
        id: "qwen3.5-2b",
        name: "Qwen3.5 2B",
        help: "The default. Quick, and cleans reliably. Misses some repeated words.",
        languages: &[],
        errors: &[],
        file: "Qwen3.5-2B-Q4_K_M.gguf",
        url: "https://huggingface.co/unsloth/Qwen3.5-2B-GGUF/resolve/f6d5376be1edb4d416d56da11e5397a961aca8ae/Qwen3.5-2B-Q4_K_M.gguf",
        sha256: "aaf42c8b7c3cab2bf3d69c355048d4a0ee9973d48f16c731c0520ee914699223",
        bytes: 1281000000,
        secs: 0.26,
        timeout_secs: 10,
        info_url: "https://huggingface.co/Qwen/Qwen3.5-2B",
        license: "Apache 2.0",
        verified: true,
    },
    Entry {
        id: "qwen3.5-0.8b",
        name: "Qwen3.5 0.8B",
        help: "Experimental. Quickest, but in tests it sometimes answered the text instead of cleaning it.",
        languages: &[],
        errors: &[],
        file: "Qwen3.5-0.8B-Q4_K_M.gguf",
        url: "https://huggingface.co/unsloth/Qwen3.5-0.8B-GGUF/resolve/6ab461498e2023f6e3c1baea90a8f0fe38ab64d0/Qwen3.5-0.8B-Q4_K_M.gguf",
        sha256: "bd258782e35f7f458f8aced1adc053e6e92e89bc735ba3be89d38a06121dc517",
        bytes: 533000000,
        secs: 0.15,
        timeout_secs: 10,
        info_url: "https://huggingface.co/Qwen/Qwen3.5-0.8B",
        license: "Apache 2.0",
        verified: true,
    },
    Entry {
        id: "qwen3.5-4b",
        name: "Qwen3.5 4B",
        help: "More careful: catches repeated words and corrections the 2B misses.",
        languages: &[],
        errors: &[],
        file: "Qwen3.5-4B-Q4_K_M.gguf",
        url: "https://huggingface.co/unsloth/Qwen3.5-4B-GGUF/resolve/e87f176479d0855a907a41277aca2f8ee7a09523/Qwen3.5-4B-Q4_K_M.gguf",
        sha256: "00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4",
        bytes: 2741000000,
        secs: 0.61,
        timeout_secs: 20,
        info_url: "https://huggingface.co/Qwen/Qwen3.5-4B",
        license: "Apache 2.0",
        verified: true,
    },
    Entry {
        id: "qwen3.5-9b",
        name: "Qwen3.5 9B",
        help: "The largest here. Slower.",
        languages: &[],
        errors: &[],
        file: "Qwen3.5-9B-Q4_K_M.gguf",
        url: "https://huggingface.co/unsloth/Qwen3.5-9B-GGUF/resolve/3885219b6810b007914f3a7950a8d1b469d598a5/Qwen3.5-9B-Q4_K_M.gguf",
        sha256: "03b74727a860a56338e042c4420bb3f04b2fec5734175f4cb9fa853daf52b7e8",
        bytes: 5681000000,
        secs: 0.84,
        timeout_secs: 40,
        info_url: "https://huggingface.co/Qwen/Qwen3.5-9B",
        license: "Apache 2.0",
        verified: true,
    },
];

fn find(list: &'static [Entry], id: &str) -> &'static Entry {
    list.iter().find(|m| m.id == id).unwrap_or(&list[0])
}

pub fn list(kind: Kind) -> &'static [Entry] {
    match kind {
        Kind::Speech => &SPEECH,
        Kind::Text => &TEXT,
    }
}

pub fn speech(id: &str) -> &'static Entry {
    find(&SPEECH, id)
}

pub fn text(id: &str) -> &'static Entry {
    find(&TEXT, id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_and_files_are_unique_and_checksums_look_right() {
        let all: Vec<&Entry> = SPEECH.iter().chain(TEXT.iter()).chain([&SPEAKERS]).collect();
        for (i, a) in all.iter().enumerate() {
            assert_eq!(a.sha256.len(), 64, "{}", a.id);
            assert!(a.url.starts_with("https://huggingface.co/") && a.url.ends_with(a.file), "{}", a.id);
            for b in &all[i + 1..] {
                assert!(a.id != b.id && a.file != b.file, "{} and {}", a.id, b.id);
            }
        }
    }

    #[test]
    fn unknown_ids_fall_back_to_the_default() {
        assert_eq!(speech("nope").id, SPEECH[0].id);
        assert_eq!(text("nope").id, TEXT[0].id);
    }
}
