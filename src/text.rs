//! Small text helpers shared by the features: search matching, one-line previews, and the
//! display transform for right-to-left scripts (egui 0.32 lays every glyph out left to right and
//! does not shape Arabic).

use arabic_reshaper::ArabicReshaper;
use std::borrow::Cow;
use std::sync::OnceLock;

/// True when every word of `query` appears in `haystack`, ignoring case and accents.
pub fn matches(query: &str, haystack: &str) -> bool {
    let hay = fold(haystack);
    fold(query).split_whitespace().all(|w| hay.contains(w))
}

/// Lowercase without accents, so "fleche" finds "Flèche" and "oeuvre" finds "Œuvre".
pub fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.to_lowercase().chars() {
        match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => out.push('a'),
            'ç' => out.push('c'),
            'è' | 'é' | 'ê' | 'ë' => out.push('e'),
            'ì' | 'í' | 'î' | 'ï' => out.push('i'),
            'ñ' => out.push('n'),
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => out.push('o'),
            'ù' | 'ú' | 'û' | 'ü' => out.push('u'),
            'ý' | 'ÿ' => out.push('y'),
            'œ' => out.push_str("oe"),
            'æ' => out.push_str("ae"),
            c => out.push(c),
        }
    }
    out
}

/// The first line of `text`, cut to `max` characters, with "…" when anything was left out.
pub fn one_line(text: &str, max: usize) -> String {
    let line = text.trim().lines().next().unwrap_or("").trim();
    let mut out: String = line.chars().take(max).collect();
    if line.chars().count() > max || text.trim().lines().count() > 1 {
        out.push('…');
    }
    out
}

/// True when `text` has any strong right-to-left character (Hebrew, Arabic, Syriac, Thaana,
/// N'Ko and their presentation forms).
pub fn has_rtl(text: &str) -> bool {
    text.chars()
        .any(|c| matches!(unicode_bidi::bidi_class(c), unicode_bidi::BidiClass::R | unicode_bidi::BidiClass::AL))
}

fn is_arabic(c: char) -> bool {
    matches!(c as u32, 0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF)
}

/// The writing direction of a paragraph: the first strong character (Unicode rule P2/P3),
/// left to right when there is none.
pub fn paragraph_rtl(text: &str) -> bool {
    for c in text.chars() {
        match unicode_bidi::bidi_class(c) {
            unicode_bidi::BidiClass::L => return false,
            unicode_bidi::BidiClass::R | unicode_bidi::BidiClass::AL => return true,
            _ => {}
        }
    }
    false
}

/// One line in the order egui has to draw it: Arabic letters replaced by their contextual
/// presentation forms, then bidirectional runs reordered into visual left-to-right order.
/// `rtl` is the writing direction of the paragraph the line belongs to.
pub fn display_line(line: &str, rtl: bool) -> String {
    if !has_rtl(line) {
        return line.to_owned();
    }
    let shaped = if line.chars().any(is_arabic) { reshape(line) } else { line.to_owned() };
    let base = if rtl { unicode_bidi::Level::rtl() } else { unicode_bidi::Level::ltr() };
    let bidi = unicode_bidi::BidiInfo::new(&shaped, Some(base));
    let mut out = String::with_capacity(shaped.len());
    for para in &bidi.paragraphs {
        let (levels, runs) = bidi.visual_runs(para, para.range.clone());
        for run in runs {
            let text = &shaped[run.clone()];
            if levels[run.start].is_rtl() {
                out.push_str(&reverse_run(text));
            } else {
                out.push_str(text);
            }
        }
    }
    out
}

/// Arabic letters in their joined forms. The vowel marks are kept (the reshaper drops them by
/// default) and stay with their letter when an RTL run is reversed.
fn reshape(line: &str) -> String {
    static RESHAPER: OnceLock<ArabicReshaper<'static>> = OnceLock::new();
    RESHAPER
        .get_or_init(|| {
            let mut reshaper = ArabicReshaper::new();
            reshaper.configuration.insert("delete_harakat", false);
            reshaper
        })
        .reshape(line)
}

fn is_mark(c: char) -> bool {
    unicode_bidi::bidi_class(c) == unicode_bidi::BidiClass::NSM
}

/// An RTL run in the order it is drawn left to right. Letters are reversed, but a vowel or
/// cantillation mark stays after the letter it belongs to (rule L3), and paired punctuation is
/// mirrored (rule L4), which `unicode_bidi::BidiInfo::reorder_line` leaves to the renderer.
fn reverse_run(run: &str) -> String {
    let mut clusters: Vec<Vec<char>> = Vec::new();
    for c in run.chars() {
        if is_mark(c) && !clusters.is_empty() {
            clusters.last_mut().unwrap().push(c);
        } else {
            clusters.push(vec![c]);
        }
    }
    let mut out = String::with_capacity(run.len());
    for cluster in clusters.iter().rev() {
        for &c in cluster {
            out.push(mirror(c));
        }
    }
    out
}

/// The mirrored glyph for common paired punctuation drawn in a right-to-left run.
fn mirror(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        '«' => '»',
        '»' => '«',
        '‹' => '›',
        '›' => '‹',
        '⟨' => '⟩',
        '⟩' => '⟨',
        '（' => '）',
        '）' => '（',
        '［' => '］',
        '］' => '［',
        '｛' => '｝',
        '｝' => '｛',
        '〈' => '〉',
        '〉' => '〈',
        '《' => '》',
        '》' => '《',
        '「' => '」',
        '」' => '「',
        '『' => '』',
        '』' => '『',
        '【' => '】',
        '】' => '【',
        _ => c,
    }
}

/// `text` ready for egui to draw left to right: every line shaped and reordered for its own
/// direction. Borrowed unchanged when there is no right-to-left character.
pub fn display(text: &str) -> Cow<'_, str> {
    if !has_rtl(text) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        out.push_str(&display_line(line, paragraph_rtl(line)));
    }
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching_and_previews() {
        assert!(matches("clip HIST", "Clipboard History"));
        assert!(!matches("clip case", "Clipboard History"));
        assert!(matches("moitié", "moitie gauche"));
        assert_eq!(one_line("  hello  ", 10), "hello");
        assert_eq!(one_line("hello world", 5), "hello…");
        assert_eq!(one_line("a\nb", 10), "a…");
        assert_eq!(fold("Flèche À Œuvre"), "fleche a oeuvre");
    }
}

#[cfg(test)]
mod rtl_tests {
    use super::*;

    fn visual(text: &str) -> String {
        display_line(text, paragraph_rtl(text))
    }

    #[test]
    fn left_to_right_text_is_borrowed_unchanged() {
        assert!(matches!(display("Hello 123 — été"), Cow::Borrowed("Hello 123 — été")));
        assert!(!has_rtl("Hello 123"));
        assert!(!has_rtl("123٤٥٦"));
        assert!(has_rtl("مرحبا"));
        assert!(has_rtl("ﻣﺮﺣﺒﺎ"));
    }

    #[test]
    fn arabic_is_shaped_and_reversed() {
        let out = display("مرحبا");
        let shaped = arabic_reshaper::arabic_reshape("مرحبا");
        assert_eq!(out, shaped.chars().rev().collect::<String>());
        assert!(out.chars().all(|c| (0xFE70..=0xFEFF).contains(&(c as u32))));
    }

    #[test]
    fn right_to_left_paragraph_puts_its_first_word_on_the_right() {
        // "عدد 123 مرحبا" reads عدد first (rightmost) and مرحبا last.
        let out = display("عدد 123 مرحبا");
        assert!(out.ends_with(&visual("عدد")));
        assert!(out.starts_with(&visual("مرحبا")));
        assert!(out.contains(" 123 "));
    }

    #[test]
    fn left_to_right_paragraph_keeps_its_arabic_word_in_place() {
        let out = display("Open ملف now");
        assert!(out.starts_with("Open "));
        assert!(out.ends_with(" now"));
        assert!(out.contains(&visual("ملف")));
    }

    #[test]
    fn hebrew_is_reordered() {
        assert_eq!(display_line("שלום עולם", true), "םלוע םולש");
    }

    #[test]
    fn lines_keep_their_own_direction() {
        let out = display("Hello\nمرحبا\nworld");
        let lines: Vec<&str> = out.split('\n').collect();
        assert_eq!(lines[0], "Hello");
        assert_eq!(lines[2], "world");
        assert!(lines[1].chars().all(|c| (0xFE70..=0xFEFF).contains(&(c as u32))));
    }

    #[test]
    fn punctuation_in_a_right_to_left_run_is_mirrored() {
        assert_eq!(
            display_line("مرحبا (عالم)", true),
            format!("({}) {}", visual("عالم"), visual("مرحبا"))
        );
        assert_eq!(display_line("[اختبار]", true), format!("[{}]", visual("اختبار")));
        // Parentheses in a left-to-right paragraph keep their shape.
        assert_eq!(display("Open (ملف) now"), format!("Open ({}) now", visual("ملف")));
    }

    #[test]
    fn vowel_marks_stay_with_their_letter() {
        assert_eq!(reverse_run("a\u{0301}b"), "ba\u{0301}");
        let shaped = reshape("مَرْحَبًا");
        let marks = |s: &str| s.chars().filter(|c| is_mark(*c)).count();
        assert!(marks(&shaped) > 0);
        assert_eq!(marks(&display_line("مَرْحَبًا", true)), marks(&shaped));
    }
}
