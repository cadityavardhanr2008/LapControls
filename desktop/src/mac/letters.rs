//! What macOS knows about letters: any script in English ones, and how Japanese words are said.
use objc2_core_foundation::{CFLocale, CFMutableString, CFRange, CFString, CFStringTokenizer, CFStringTokenizerTokenType, kCFStringTokenizerAttributeLatinTranscription, kCFStringTokenizerUnitWordBoundary, kCFStringTransformStripCombiningMarks, kCFStringTransformToLatin};








pub fn to_latin(text: &str) -> String {
    // SAFETY: a constant that is always there
    change(text, unsafe { kCFStringTransformToLatin }.unwrap_or(&CFString::from_static_str("Any-Latin")))
}

/// One of the changes of letters that macOS knows.
fn change(text: &str, how: &CFString) -> String {
    let Some(new) = CFMutableString::new(None, 0) else { return text.into() };
    // SAFETY: a new string that nobody else has, and no range means all of it
    unsafe {
        CFMutableString::append(Some(&new), Some(&CFString::from_str(text)));
        CFMutableString::transform(Some(&new), std::ptr::null_mut(), Some(how), false);
    }
    new.to_string()
}

/// Japanese signs sound different in every word, so macOS has to find the words first.
pub fn spoken(text: &str) -> String {
    let (words, units) = (CFString::from_str(text), text.encode_utf16().collect::<Vec<_>>());
    // SAFETY: the range is the whole string
    let found = unsafe { CFStringTokenizer::new(None, Some(&words), CFRange { location: 0, length: units.len() as isize }, kCFStringTokenizerUnitWordBoundary, CFLocale::new(None, Some(&CFString::from_static_str("ja"))).as_deref()) };
    let (mut out, Some(found)) = (String::new(), found) else { return String::new() };
    while found.advance_to_next_token() != CFStringTokenizerTokenType::None {
        let at = found.current_token_range();
        let own = String::from_utf16_lossy(&units[at.location as usize..(at.location + at.length) as usize]);
        let said = found.current_token_attribute(kCFStringTokenizerAttributeLatinTranscription).and_then(|a| a.downcast::<CFString>().ok()).map(|s| s.to_string()).filter(|_| own.chars().any(crate::letters::foreign));
        if said.is_some() && out.chars().next_back().is_some_and(char::is_alphanumeric) {
            out.push(' ');
        }
        out += &said.unwrap_or(own);
    }
    out
}






/// Without the marks above and below letters.
pub fn plain_letters(text: &str) -> String {
    // SAFETY: a constant that is always there
    change(text, unsafe { kCFStringTransformStripCombiningMarks }.unwrap_or(&CFString::from_static_str("NFD; [:Mn:] Remove")))
}

pub fn to_telugu(text: &str) -> String {
    change(text, &CFString::from_static_str("Latin-Telugu"))
}

/// macOS changes letters itself.
#[cfg(test)]
pub fn icu() -> Option<fn(&str) -> Option<*mut std::ffi::c_void>> {
    None
}
