//! Words of any script in English letters, and Hindi ones in Telugu letters: how they sound, not what they mean. Each system knows the letters;
//! how people usually write Indian languages with them is worked out here.
use crate::os;

/// Every line in English letters, and in Telugu ones if it is Hindi. What needs no change stays empty.
pub fn letters(lines: &[&str]) -> Vec<[String; 2]> {
    let kana = |c: char| ('\u{3040}'..='\u{30ff}').contains(&c);
    let japanese = lines.iter().any(|l| l.chars().any(kana)); // a line of only signs could be Chinese too, so the whole song decides
    lines.iter().map(|l| if l.chars().any(foreign) { [latin(l, japanese), if l.chars().any(hindi) { telugu(l) } else { String::new() }] } else { Default::default() }).collect()
}

pub fn foreign(c: char) -> bool {
    c.is_alphabetic() && c >= '\u{370}' && !('\u{1e00}'..='\u{1eff}').contains(&c)
}

fn hindi(c: char) -> bool {
    ('\u{900}'..='\u{97f}').contains(&c)
}

fn from_china(c: char) -> bool {
    ('\u{4e00}'..='\u{9fff}').contains(&c)
}

fn indian(c: char) -> bool {
    ('\u{900}'..='\u{d7f}').contains(&c)
}

/// Changes each word in letters that `of` knows and keeps all else, so that an English word between them stays as it is.
fn words(text: &str, of: fn(char) -> bool, to: impl Fn(&str) -> String) -> String {
    let mut out = String::new();
    for part in text.split_inclusive(|c: char| !of(c) && !('\u{200b}'..='\u{200d}').contains(&c)) {
        let end = part.char_indices().next_back().filter(|(_, c)| !of(*c)).map_or(part.len(), |(at, _)| at);
        let (word, rest) = part.split_at(end);
        if !word.is_empty() {
            out += &to(word);
        }
        out += rest;
    }
    out
}

fn telugu(text: &str) -> String {
    words(text, hindi, |word| {
        let all = sounds(word);
        let mut out = String::new();
        for (i, s) in all.iter().enumerate() {
            if i > 0 && vowel(s) && vowel(&all[i - 1]) {
                out.push('\''); // two vowels, not a long one
            }
            out += match s.as_str() {
                "ṛ" => "ḍ", // sounds and signs that Telugu has no letter of its own for
                "ṛh" => "ḍh",
                "m\u{310}" => "ṁ",
                "ŏ" => "ā",
                "ĕ" => "e",
                other => other,
            };
        }
        os::to_telugu(&out)
    })
}

fn latin(text: &str, japanese: bool) -> String {
    let mut out = if japanese { os::spoken(text) } else { String::new() };
    if out.is_empty() {
        if japanese && text.contains(from_china) {
            return out; // the sounds they have in China would be wrong here
        }
        out = os::to_latin(&words(text, indian, usual));
    }
    let out: String = os::plain_letters(&out).chars().filter(|c| !('\u{2b0}'..='\u{2ff}').contains(c)).collect();
    if out.chars().any(foreign) {
        return String::new(); // this computer doesn’t know these letters
    }
    let mut all = out.trim().chars();
    all.next().map_or(String::new(), |c| c.to_uppercase().chain(all).collect())
}

fn vowel(s: &String) -> bool {
    s.starts_with(|c| "aāiīuūeēĕoōŏæ".contains(c)) || s == "r\u{325}"
}

/// Hindi, Bengali, Punjabi and Gujarati leave out an “a” that is written but not said.
fn north(word: &str) -> bool {
    word.starts_with(|c| c < '\u{b00}')
}

/// An Indian word as its sounds, each in the letters of scholars.
fn sounds(word: &str) -> Vec<String> {
    let mut sounds: Vec<String> = Vec::new();
    for c in os::to_latin(word).replace("ḵẖ", "kh").replace('ġ', "g").replace('q', "k").chars() {
        match (sounds.last_mut(), c) {
            (Some(last), 'h') if ["k", "g", "c", "j", "ṭ", "ḍ", "t", "d", "p", "b", "ṛ"].contains(&last.as_str()) => last.push('h'),
            (Some(last), 'i' | 'u') if last == "a" => last.push(c),
            (Some(last), '\u{300}'..='\u{36f}') => last.push(c),
            (_, '\'' | '’') => {}
            _ => sounds.push(c.into()),
        }
    }
    if north(word) {
        let many = sounds.iter().filter(|s| vowel(s)).count();
        if many > 1 && sounds.last().is_some_and(|s| s == "a") && !vowel(&sounds[sounds.len() - 2]) {
            sounds.pop();
        }
        for i in (2..sounds.len().saturating_sub(2)).rev() {
            if sounds[i] == "a" && !vowel(&sounds[i - 1]) && vowel(&sounds[i - 2]) && !vowel(&sounds[i + 1]) && vowel(&sounds[i + 2]) {
                sounds.remove(i);
            }
        }
    }
    sounds
}

/// From the letters of scholars to those people type: “kr̥ṣṇā” is “krishna”, “cūśāka” is “chushaka”.
fn usual(word: &str) -> String {
    let (sounds, north) = (sounds(word), north(word));
    let lips = |s: Option<&String>| s.is_some_and(|s| s.starts_with(['p', 'b', 'm']));
    (0..sounds.len()).map(|i| match sounds[i].as_str() {
        "c" => "ch",
        "ch" => "chh",
        "ś" | "ṣ" => "sh",
        "r\u{325}" | "r\u{325}\u{304}" => if north { "ri" } else { "ru" },
        "ḻ" => "zh",
        "ṁ" | "ṃ" | "m\u{310}" if lips(sounds.get(i + 1)) || (!north && i + 1 == sounds.len()) => "m",
        "ṁ" | "ṃ" | "m\u{310}" => "n",
        other => other,
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn songs_are_written_as_people_type_them() {
        let one = |words: &str| letters(&[words]).remove(0)[0].clone();
        assert_eq!(one("ప్రేమలో చూశాక నిన్నే హృదయం"), "Premalo chushaka ninne hrudayam");
        assert_eq!(one("ज़िंदगी में प्यार करता नहीं हूँ, धड़कन"), "Zindagi men pyar karta nahin hun, dharkan");
        assert_eq!(one("కమాన్ baby, చెప్పు"), "Kaman baby, cheppu");
        assert_eq!(one("我爱你"), "Wo ai ni");
        assert_eq!(one("Привет"), "Privet");
        assert_eq!(letters(&["夢を見ていた", "東京"]).into_iter().map(|[l, _]| l).collect::<Vec<_>>(), if cfg!(target_os = "macos") { ["Yume wo mi te i ta", "Toukyou"] } else { [""; 2] });
        assert_eq!(letters(&["Café, déjà vu", "♪", "It’s me"]).concat(), vec![""; 6]);
        let one = |words: &str| letters(&[words]).remove(0)[1].clone();
        assert_eq!(one("ज़िंदगी में प्यार नहीं, baby"), "జిందగీ మేం ప్యార్ నహీం, baby");
        assert_eq!(one("गई आँखों में ख़्वाब धड़कन डॉक्टर"), "గఈ ఆంఖోం మేం ఖ్వాబ్ ధడ్కన్ డాక్టర్");
        assert_eq!(one("ప్రేమ"), "");
    }
}
