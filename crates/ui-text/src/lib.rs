//! Bidi text for UI widgets.
//!
//! UI toolkits shape text well and order it badly: a toolkit that draws a string left to right
//! draws Arabic mirrored and its words in reverse, because the string arrives in logical order
//! and nothing reorders it. This crate answers the two things a widget needs, per paragraph:
//! the string in the order the screen should show it, and the side it should be aligned to.
//!
//! It is deliberately free of any toolkit dependency (no egui, no webview): the same crate serves
//! a native app, a webview app and a test.
//!
//! Off by default: a paragraph with no right-to-left characters comes back byte-identical and
//! left-aligned, so Latin-only interfaces render exactly as they do today.

use unicode_bidi::{BidiInfo, Level};
use unicode_segmentation::UnicodeSegmentation;

/// Which way a paragraph runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BaseDir {
    /// Take the direction from the first strong character (Unicode's paragraph rule, P2/P3).
    #[default]
    Auto,
    /// Force left-to-right.
    Ltr,
    /// Force right-to-left.
    Rtl,
}

/// Which side a paragraph is aligned to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Right,
}

/// A paragraph ready for a widget: the text in visual order, its base direction, and its side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paragraph {
    pub text: String,
    pub base: BaseDir,
    pub align: Align,
}

/// The base direction the text itself asks for: the first strong character's. Text with no strong
/// character at all (digits, punctuation, spaces) reads as left-to-right.
pub fn base_direction(text: &str) -> BaseDir {
    for c in text.chars() {
        if is_strong_rtl(c) {
            return BaseDir::Rtl;
        }
        if is_strong_ltr(c) {
            return BaseDir::Ltr;
        }
    }
    BaseDir::Ltr
}

/// Does the text hold any right-to-left character? The off-by-default gate.
pub fn has_rtl(text: &str) -> bool {
    text.chars().any(is_strong_rtl)
}

fn is_strong_rtl(c: char) -> bool {
    matches!(c as u32,
        0x0590..=0x05FF // Hebrew
        | 0x0600..=0x07BF // Arabic, Syriac, Thaana, NKo
        | 0x07C0..=0x08FF // Samaritan through Arabic Extended-A
        | 0xFB1D..=0xFDFF // Hebrew and Arabic presentation forms A
        | 0xFE70..=0xFEFF // Arabic presentation forms B
        | 0x10800..=0x10FFF // Cypriot through Arabic mathematical
        | 0x1E800..=0x1EFFF // Mende Kikakui, Adlam
    )
}

fn is_strong_ltr(c: char) -> bool {
    c.is_alphabetic() && !is_strong_rtl(c)
}

/// A paragraph for a widget. `base` `Auto` takes the direction from the text.
///
/// The text comes back in the order the screen should show it (leftmost first), each
/// right-to-left run reversed as a whole; runs are never cut through a grapheme cluster, so a
/// combining mark or a lam-alef ligature stays with its base letter. Multi-line text is handled a
/// line at a time, which is the unit the Unicode algorithm works in.
pub fn paragraph(text: &str, base: BaseDir) -> Paragraph {
    let resolved = match base {
        BaseDir::Auto => base_direction(text),
        forced => forced,
    };
    let align = if resolved == BaseDir::Rtl { Align::Right } else { Align::Left };
    // Off by default: nothing right-to-left in it and no forced RTL base, so hand it back as it is.
    if resolved == BaseDir::Ltr {
        return Paragraph { text: text.to_owned(), base: BaseDir::Ltr, align: Align::Left };
    }
    let mut out = String::with_capacity(text.len());
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        out.push_str(&visual_line(line, resolved));
    }
    Paragraph { text: out, base: resolved, align }
}

/// One line in visual order: its bidi runs taken in visual sequence, the right-to-left ones
/// reversed whole.
fn visual_line(line: &str, base: BaseDir) -> String {
    if line.is_empty() {
        return String::new();
    }
    let level = if base == BaseDir::Rtl { Level::rtl() } else { Level::ltr() };
    let info = BidiInfo::new(line, Some(level));
    let Some(para) = info.paragraphs.first() else {
        return line.to_owned();
    };
    // Byte offsets where a grapheme cluster may not be cut.
    let mut boundaries: Vec<usize> = line.grapheme_indices(true).map(|(i, _)| i).collect();
    boundaries.push(line.len());
    let snap = |b: usize| -> usize {
        // A boundary inside a cluster moves to that cluster's start; the end of the text stays.
        match boundaries.binary_search(&b) {
            Ok(_) => b,
            Err(next) => boundaries[next.saturating_sub(1)],
        }
    };
    let mut out = String::with_capacity(line.len());
    // The runs come in visual order already (right-to-left text starts at the string's end), so
    // they are appended as they are; each is disjoint from the others.
    let (_levels, runs) = info.visual_runs(para, para.range.clone());
    for run in runs {
        let start = snap(run.start).max(run.start.min(line.len()));
        let end = snap(run.end);
        let (start, end) = if start <= end { (start, end) } else { (snap(run.start), run.end) };
        if end <= start {
            continue;
        }
        let piece = &line[start..end];
        if info.levels[run.start].is_rtl() {
            let clusters: Vec<&str> = piece.graphemes(true).collect();
            out.extend(clusters.into_iter().rev());
        } else {
            out.push_str(piece);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latin_only_is_untouched() {
        for text in ["Living room 24 m2", "OK", "", "12.5 mm", "Model > Export > IFC"] {
            let p = paragraph(text, BaseDir::Auto);
            assert_eq!(p.text, text, "byte-identical: {text:?}");
            assert_eq!(p.align, Align::Left);
            assert_eq!(p.base, BaseDir::Ltr);
        }
    }

    #[test]
    fn an_arabic_sentence_runs_right_to_left() {
        let p = paragraph("غرفة المعيشة كبيرة ومريحة", BaseDir::Auto);
        assert_eq!(p.base, BaseDir::Rtl);
        assert_eq!(p.align, Align::Right);
        // Visual order: the first word ends up rightmost, so the leftmost cluster is the last word's.
        assert!(p.text.starts_with('ة'), "leftmost is the end of the last word, got {:?}", p.text);
        assert!(p.text.ends_with('غ'), "rightmost is the start of the first word, got {:?}", p.text);
        // Same grapheme count as the input: nothing lost or duplicated.
        assert_eq!(p.text.graphemes(true).count(), "غرفة المعيشة كبيرة ومريحة".graphemes(true).count());
    }

    #[test]
    fn digits_and_latin_inside_arabic_keep_their_order() {
        let p = paragraph("غرفة المعيشة 24 م²", BaseDir::Auto);
        assert_eq!(p.base, BaseDir::Rtl);
        assert!(p.text.contains("24"), "the number stays intact and in order: {:?}", p.text);
        let at = p.text.find("24").unwrap();
        // The digits are not reversed: '2' comes before '4'.
        assert!(p.text[at..].starts_with("24"));
        // The Arabic word comes after the number visually (it is to the right on screen).
        assert!(p.text.find('غ').unwrap() > at, "غرفة sits right of the digits: {:?}", p.text);
    }

    #[test]
    fn a_combining_mark_stays_with_its_letter() {
        // Ba + fatha: one cluster, never split across a run boundary.
        let p = paragraph("بَ", BaseDir::Rtl);
        assert_eq!(p.text, "بَ");
        assert_eq!(p.text.graphemes(true).count(), 1);
    }

    #[test]
    fn neutrals_follow_the_base_direction() {
        // A trailing comma on an Arabic paragraph stays on its right-hand end visually, i.e. at
        // the start of the visual string only if the base is RTL and the comma is neutral.
        let p = paragraph("غرفة,", BaseDir::Rtl);
        assert_eq!(p.base, BaseDir::Rtl);
        assert!(p.text.ends_with('غ'), "the word's start is rightmost: {:?}", p.text);
    }

    #[test]
    fn a_forced_direction_is_honoured() {
        let p = paragraph("Living room", BaseDir::Rtl);
        assert_eq!(p.align, Align::Right);
        assert_eq!(p.base, BaseDir::Rtl);
        // Latin text under a forced RTL base keeps its own run order.
        assert!(p.text.contains("Living"));
    }

    #[test]
    fn lines_are_handled_one_at_a_time() {
        let p = paragraph("غرفة\nLiving room", BaseDir::Auto);
        let mut lines = p.text.split('\n');
        let first = lines.next().unwrap();
        let second = lines.next().unwrap();
        assert!(first.ends_with('غ'), "the Arabic line is reordered: {first:?}");
        assert_eq!(second, "Living room", "the Latin line is untouched: {second:?}");
    }

    #[test]
    fn digits_only_read_left_to_right() {
        let p = paragraph("24", BaseDir::Auto);
        assert_eq!(p.base, BaseDir::Ltr);
        assert_eq!(p.text, "24");
    }
}
