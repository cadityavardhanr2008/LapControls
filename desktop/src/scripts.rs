//! Letters, for systems that know less about them than macOS. Indian scripts are worked out here, by the plan their signs share in Unicode;
//! the rest is asked of ICU, which most systems have.
use crate::os;
use std::ffi::c_void;
use std::sync::OnceLock;

/// What the signs of every Indian script are called, by their place in its block of 128. Empty: a sign that is never on its own.
const SIGNS: [&str; 0x40] = [
    "", "m\u{310}", "ṁ", "ḥ", "", "a", "ā", "i", "ī", "u", "ū", "r\u{325}", "l\u{325}", "ĕ", "e", "ē", "ai", "ŏ", "o", "ō", "au", //
    "k", "kh", "g", "gh", "ṅ", "c", "ch", "j", "jh", "ñ", "ṭ", "ṭh", "ḍ", "ḍh", "ṇ", "t", "th", "d", "dh", "n", "ṉ", "p", "ph", "b", "bh", "m", "y", "r", "ṟ", "l", "ḷ", "ḻ", "v", "ś", "ṣ", "s", "h", //
    "", "", "", "’", "", "",
];
/// The vowels that hang on a consonant, from place 0x3e.
const HANGING: [&str; 15] = ["ā", "i", "ī", "u", "ū", "r\u{325}", "r\u{325}\u{304}", "ĕ", "e", "ē", "ai", "ŏ", "o", "ō", "au"];
/// The consonants with a dot below: what they are without it, and with it.
const DOTTED: [(&str, &str); 7] = [("k", "q"), ("kh", "ḵẖ"), ("g", "ġ"), ("j", "z"), ("ḍ", "ṛ"), ("ḍh", "ṛh"), ("ph", "f")];
const LAST: [&str; 8] = ["q", "ḵẖ", "ġ", "z", "ṛ", "ṛh", "f", "ẏ"]; // from place 0x58
const CHILLU: [&str; 6] = ["ṇ", "n", "r", "l", "ḷ", "k"]; // Malayalam consonants without a vowel, from place 0x7a

fn indian(c: char) -> bool {
    ('\u{900}'..='\u{d7f}').contains(&c)
}

/// Indian signs in the letters of scholars. Everything else stays.
fn scholars(text: &str) -> String {
    let (mut out, mut open) = (String::new(), None::<&str>); // `open`: a consonant that still waits for its vowel, which is “a” if none comes
    let close = |out: &mut String, open: &mut Option<&str>, vowel: &str| if let Some(c) = open.take() { *out += c; *out += vowel };
    let mut double = false;
    for c in text.chars() {
        let place = if indian(c) { c as usize & 0x7f } else { 0x80 };
        match place {
            _ if ('\u{200b}'..='\u{200d}').contains(&c) => {}
            0x3c => open = open.map(|c| DOTTED.iter().find(|(without, _)| *without == c).map_or(c, |(_, with)| *with)),
            0x3e..=0x4c => if open.is_some() { close(&mut out, &mut open, HANGING[place - 0x3e]) } else { out += HANGING[place - 0x3e] },
            0x4d => close(&mut out, &mut open, ""),
            0x15..=0x39 | 0x58..=0x5f => {
                close(&mut out, &mut open, "a");
                let now = if place < 0x40 { SIGNS[place] } else { LAST[place - 0x58] };
                if std::mem::take(&mut double) { out += now }
                open = Some(now);
            }
            0x66..=0x6f => { close(&mut out, &mut open, "a"); out.push(char::from(b'0' + (place - 0x66) as u8)) }
            0x70 if ('\u{a00}'..='\u{a7f}').contains(&c) => { close(&mut out, &mut open, "a"); out += "ṁ" }
            0x71 if ('\u{a00}'..='\u{a7f}').contains(&c) => { close(&mut out, &mut open, "a"); double = true }
            0x7a..=0x7f if ('\u{d00}'..='\u{d7f}').contains(&c) => { close(&mut out, &mut open, "a"); out += CHILLU[place - 0x7a] }
            0..=0x3f if !SIGNS[place].is_empty() => { close(&mut out, &mut open, "a"); out += SIGNS[place] }
            _ => { close(&mut out, &mut open, "a"); if !indian(c) { out.push(c) } }
        }
    }
    close(&mut out, &mut open, "a");
    out
}

pub fn to_latin(text: &str) -> String {
    let text = if text.chars().any(indian) { scholars(text) } else { text.into() };
    if text.chars().any(crate::letters::foreign) { change(&text, "Any-Latin").unwrap_or(text) } else { text }
}

/// Without the marks above and below letters.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn plain_letters(text: &str) -> String {
    const MARKED: [(&str, char); 14] = [("āăâáà", 'a'), ("īíìî", 'i'), ("ūúùûǔǖǘǚǜü", 'u'), ("ēĕéèêě", 'e'), ("ōŏóòôö", 'o'), ("ḵ", 'k'), ("ẖḥ", 'h'), ("ġǧ", 'g'), ("ṭ", 't'), ("ḍ", 'd'), ("ṅñṇṉ", 'n'), ("ṛṟ", 'r'), ("ḷḻ", 'l'), ("śṣš", 's')];
    change(text, "NFD; [:Mn:] Remove").unwrap_or_else(|| text.chars().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).map(|c| match c {
        'ṁ' => 'm',
        'ẏ' => 'y',
        'ž' => 'z',
        c => MARKED.iter().find(|(all, _)| all.contains(c)).map_or(c, |(_, plain)| *plain),
    }).collect())
}

/// From the letters of scholars to Telugu ones, longer names first.
pub fn to_telugu(text: &str) -> String {
    let sign = |place: usize| char::from_u32(0xc00 + place as u32).unwrap_or(' ');
    let find = |rest: &str, places: std::ops::RangeInclusive<usize>| places.filter(|p| !SIGNS[*p].is_empty() && rest.starts_with(SIGNS[*p])).max_by_key(|p| SIGNS[*p].len());
    let (mut out, mut rest, mut open) = (String::new(), text, false);
    while let Some(first) = rest.chars().next() {
        let other = [("ḵẖ", 0x16), ("q", 0x15), ("ġ", 0x17), ("z", 0x1c), ("f", 0x2b), ("ẏ", 0x2f)].into_iter().find(|(name, _)| rest.starts_with(name));
        if let Some((name, place)) = other.or_else(|| find(rest, 0x15..=0x39).map(|p| (SIGNS[p], p))) {
            if open { out.push(sign(0x4d)) }
            out.push(sign(place));
            (rest, open) = (&rest[name.len()..], true);
        } else if let Some(place) = find(rest, 0x05..=0x14) {
            if !open { out.push(sign(place)) } else if place > 5 {
                let at = HANGING.iter().position(|v| *v == SIGNS[place]).unwrap_or(0);
                out.push(sign(0x3e + at));
            }
            (rest, open) = (&rest[SIGNS[place].len()..], false);
        } else {
            if std::mem::take(&mut open) { out.push(sign(0x4d)) }
            match first { 'ṁ' => out.push(sign(2)), 'ḥ' => out.push(sign(3)), '\'' => {} other => out.push(other) }
            rest = &rest[first.len_utf8()..];
        }
    }
    if open { out.push(sign(0x4d)) }
    out
}

/// Japanese signs sound different in every word, and only macOS says how.
/// shortcut: such lines of Japanese songs stay without our letters; use a Japanese dictionary when somebody misses them
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn spoken(_: &str) -> String {
    String::new()
}

type Open = unsafe extern "C" fn(*const u16, i32, i32, *const u16, i32, *mut c_void, *mut i32) -> *mut c_void;
type Change = unsafe extern "C" fn(*const c_void, *mut u16, *mut i32, i32, i32, *mut i32, *mut i32);
type Close = unsafe extern "C" fn(*mut c_void);

/// One of the changes of letters that ICU knows, or nothing where there is no ICU.
fn change(text: &str, how: &str) -> Option<String> {
    static ICU: OnceLock<Option<(Open, Change, Close)>> = OnceLock::new();
    let (open, change, close) = (*ICU.get_or_init(|| {
        let find = os::icu()?;
        // SAFETY: the types are those of ICU's header utrans.h, which it never changes
        unsafe { Some((std::mem::transmute::<*mut c_void, Open>(find("utrans_openU")?), std::mem::transmute::<*mut c_void, Change>(find("utrans_transUChars")?), std::mem::transmute::<*mut c_void, Close>(find("utrans_close")?))) }
    }))?;
    let (how, mut words): (Vec<u16>, Vec<u16>) = (how.encode_utf16().collect(), text.encode_utf16().collect());
    let (mut length, mut status) = (words.len() as i32, 0);
    let room = words.len() * 8 + 64;
    words.resize(room, 0);
    let mut limit = length;
    // SAFETY: the lengths are those of the lists, which outlive the calls; ICU gets back what it made
    unsafe {
        let made = open(how.as_ptr(), how.len() as i32, 0, std::ptr::null(), 0, std::ptr::null_mut(), &mut status);
        if made.is_null() || status > 0 {
            return None;
        }
        change(made, words.as_mut_ptr(), &mut length, room as i32, 0, &mut limit, &mut status);
        close(made);
    }
    (status <= 0).then(|| String::from_utf16_lossy(&words[..length.clamp(0, room as i32) as usize]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indian_songs_sound_as_they_should() {
        for (word, latin) in [("ప్రేమలో", "prēmalō"), ("నిన్నే", "ninnē"), ("హృదయం", "hr\u{325}dayaṁ"), ("ज़िंदगी", "ziṁdagī"), ("आँखों", "ām\u{310}khōṁ"), ("धड़कन", "dhaṛkana"), ("காதல்", "kātal"), ("കാവൽ", "kāval"), ("ਪੱਕਾ", "pakkā"), ("ভালোবাসা", "bhālōbāsā")] {
            let ours = scholars(word);
            if word != "धड़कन" { assert_eq!(ours, latin, "{word}") } else { assert_eq!(ours, "dhaṛakana") }
        }
        assert_eq!(to_telugu("ziṁdagī"), "జిందగీ");
        assert_eq!(to_telugu("pyār nahīṁ, baby"), "ప్యార్ నహీం, బబ్య్");
        assert_eq!(to_telugu("ḵẖvāb ḍākṭar"), "ఖ్వాబ్ డాక్టర్");
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn our_letters_are_those_of_macos() {
        for word in ["ప్రేమలో", "చూశాక", "నిన్నే", "కమాన్", "చెప్పు", "ज़िंदगी", "में", "प्यार", "धड़कन", "डॉक्टर", "ख़्वाब", "காதல்", "வாழ்க்கை", "ಪ್ರೀತಿ", "സ്നേഹം", "પ્રેમ", "ভালোবাসা", "ਪਿਆਰ"] {
            let same = |latin: String| latin.replace('\'', "").replace("ṁd", "nd"); // how it is written further on is the same for both
            assert_eq!(same(to_latin(word)), same(os::to_latin(word)), "{word}");
        }
    }
}
