//! Compact searchable Emoji & Kaomoji catalog inspired by Solis. Zero OS deps.

pub struct Entry {
    pub text: &'static str,
    pub tags: &'static str,
}

pub const EMOJIS: &[Entry] = &[
    Entry { text: "😀", tags: "smile happy grin" },
    Entry { text: "😂", tags: "laugh joy cry lol" },
    Entry { text: "😍", tags: "love heart eyes" },
    Entry { text: "🥰", tags: "love warm cute" },
    Entry { text: "😎", tags: "cool sunglasses" },
    Entry { text: "🤔", tags: "think hmm wonder" },
    Entry { text: "🥹", tags: "touched tear cute" },
    Entry { text: "😭", tags: "cry sad sob" },
    Entry { text: "😡", tags: "angry mad" },
    Entry { text: "🤯", tags: "mind blown shock" },
    Entry { text: "🥳", tags: "party celebrate" },
    Entry { text: "😴", tags: "sleep tired" },
    Entry { text: "👍", tags: "ok yes good like thumb" },
    Entry { text: "👎", tags: "no bad dislike" },
    Entry { text: "👏", tags: "clap bravo" },
    Entry { text: "🙌", tags: "yay hands praise" },
    Entry { text: "🙏", tags: "thanks please pray" },
    Entry { text: "🤝", tags: "deal handshake" },
    Entry { text: "✌️", tags: "peace victory" },
    Entry { text: "🤞", tags: "luck hope" },
    Entry { text: "❤️", tags: "heart love red" },
    Entry { text: "💙", tags: "heart blue" },
    Entry { text: "💚", tags: "heart green" },
    Entry { text: "💜", tags: "heart purple" },
    Entry { text: "🔥", tags: "fire hot lit" },
    Entry { text: "⭐", tags: "star favorite" },
    Entry { text: "✨", tags: "sparkle shine magic" },
    Entry { text: "⚡", tags: "bolt fast energy" },
    Entry { text: "🎉", tags: "party confetti" },
    Entry { text: "🚀", tags: "rocket launch ship" },
    Entry { text: "💡", tags: "idea light tip" },
    Entry { text: "🎵", tags: "music note song" },
    Entry { text: "🎬", tags: "video film movie studio" },
    Entry { text: "📸", tags: "camera photo" },
    Entry { text: "💻", tags: "laptop code dev" },
    Entry { text: "☀️", tags: "sun sunny day" },
    Entry { text: "🌙", tags: "moon night" },
    Entry { text: "🌈", tags: "rainbow" },
    Entry { text: "☕", tags: "coffee cafe" },
    Entry { text: "✅", tags: "check done yes" },
    Entry { text: "❌", tags: "cross wrong no" },
    Entry { text: "⚠️", tags: "warn alert" },
    Entry { text: "📌", tags: "pin save" },
    Entry { text: "🔒", tags: "lock secure" },
];

pub const KAOMOJI: &[Entry] = &[
    Entry { text: "(・ω・)ノ", tags: "wave hi hello" },
    Entry { text: "¯\\_(ツ)_/¯", tags: "shrug idk whatever" },
    Entry { text: "(╯°□°）╯︵ ┻━┻", tags: "flip table angry" },
    Entry { text: "┬─┬ ノ( ゜-゜ノ)", tags: "calm table fix" },
    Entry { text: "(≧▽≦)", tags: "happy joy excited" },
    Entry { text: "(づ｡◕‿‿◕｡)づ", tags: "hug cute love" },
    Entry { text: "(っ˘ω˘ς )", tags: "sleep calm rest" },
    Entry { text: "(¬‿¬)", tags: "smirk sly" },
    Entry { text: "(⊙_⊙;)", tags: "shock surprise" },
    Entry { text: "ಠ_ಠ", tags: "stare look disapprove" },
    Entry { text: "(✿◠‿◠)", tags: "flower smile warm" },
    Entry { text: "☆*: .｡. o(≧▽≦)o .｡.:*☆", tags: "sparkle celebrate" },
];

pub fn filter(list: &[Entry], query: &str) -> Vec<&'static str> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return list.iter().map(|e| e.text).collect();
    }
    list.iter().filter(|e| e.tags.contains(&q) || e.text.contains(&q)).map(|e| e.text).collect()
}
