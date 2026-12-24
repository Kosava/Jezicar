use crate::{LineRow, MarkedPair};
use jezicar_core::{
    review::changes,
    tokens::{tokenize, Kind},
};
use slint::StyledText;
use std::fmt::Write;

// Escape Markdown syntax, including literal subtitle tags and whitespace.
fn marked(text: &str, flags: impl Iterator<Item = bool>, color: &str) -> StyledText {
    let mut flags = flags;
    let mut out = String::new();
    for token in tokenize(text) {
        let active = token.kind == Kind::Word && flags.next().unwrap_or(false);
        if active {
            write!(out, r#"<u><font color="{color}">"#).unwrap();
        }
        for c in token.text.chars() {
            if c.is_ascii_punctuation() || c.is_ascii_whitespace() {
                write!(out, "&#{};", c as u32).unwrap();
            } else {
                out.push(c);
            }
        }
        if active {
            out.push_str("</font></u>");
        }
    }
    StyledText::from_markdown(&out).unwrap_or_else(|_| StyledText::from_plain_text(text))
}

// Only visible rows request styling. Keep raw strings for editing, copying and saving.
pub fn pair(row: LineRow, dark: bool) -> MarkedPair {
    if !row.changed {
        return MarkedPair {
            original: StyledText::from_plain_text(&row.before),
            result: StyledText::from_plain_text(&row.after),
        };
    }
    let diff = changes(&row.before, &row.after);
    let original = diff
        .iter()
        .filter(|d| !d.before.is_empty())
        .map(|d| d.before != d.after);
    let result = diff
        .iter()
        .filter(|d| !d.after.is_empty())
        .map(|d| d.before != d.after);
    MarkedPair {
        original: marked(
            &row.before,
            original,
            if dark { "#ff9d94" } else { "#b3261e" },
        ),
        result: marked(&row.after, result, if dark { "#7ddba3" } else { "#17693a" }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn compare(a: &str, b: &str) -> MarkedPair {
        pair(
            LineRow {
                before: a.into(),
                after: b.into(),
                changed: true,
                ..Default::default()
            },
            false,
        )
    }
    #[test]
    fn marks_both_sides() {
        let p = compare("Radit ću danas.", "Radiću danas.");
        assert_eq!(p.original, StyledText::from_markdown(r##"<u><font color="#b3261e">Radit</font></u> <u><font color="#b3261e">ću</font></u> danas."##).unwrap());
        assert_eq!(
            p.result,
            StyledText::from_markdown(r##"<u><font color="#17693a">Radiću</font></u> danas."##)
                .unwrap()
        );
    }
    #[test]
    fn preserves_literal_text() {
        let a = "  <i>***Čekaj***</i>  [a](b) &amp; {\\an8}  ";
        assert_eq!(
            marked(a, std::iter::repeat(false), "#17693a"),
            StyledText::from_plain_text(a)
        );
    }
}
