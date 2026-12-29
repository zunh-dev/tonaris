//! Unicode 18 default folding and the two different search conventions in TS-50.
use crate::tables::SPELLINGS;
use icu_normalizer::{ComposingNormalizerBorrowed, DecomposingNormalizerBorrowed};
use icu_properties::{
    CodePointMapData,
    props::{GeneralCategory, GeneralCategoryGroup},
};
include!(concat!(env!("OUT_DIR"), "/fold.rs"));

pub fn case_fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii() {
            out.push(c.to_ascii_lowercase());
        } else if let Ok(i) = FOLD.binary_search_by_key(&c, |v| v.0) {
            out.push_str(FOLD[i].1);
        } else {
            out.push(c);
        }
    }
    out
}

// ECMAScript whitespace includes the BOM and excludes NEXT LINE.
pub const fn space(c: char) -> bool {
    c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}')
}
fn category(c: char) -> GeneralCategory {
    CodePointMapData::<GeneralCategory>::new().get(c)
}
fn mark(c: char) -> bool {
    GeneralCategoryGroup::Mark.contains(category(c))
}
pub(crate) fn word(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_alphanumeric();
    }
    let kind = category(c);
    GeneralCategoryGroup::Letter.contains(kind) || GeneralCategoryGroup::Number.contains(kind)
}

pub fn name_key(name: &str) -> String {
    let nfc = ComposingNormalizerBorrowed::new_nfc();
    nfc.normalize(&case_fold(&nfc.normalize(name.trim_matches(space))))
        .into_owned()
}

fn plain(text: &str) -> String {
    DecomposingNormalizerBorrowed::new_nfkd()
        .normalize(text)
        .chars()
        .filter(|c| !mark(*c))
        .collect()
}

pub fn search_key(text: &str) -> String {
    let stripped = if text.is_ascii() {
        text.to_ascii_lowercase()
    } else {
        plain(&case_fold(&plain(text)))
    };
    stripped
        .split(space)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn spellings(c: char) -> Option<&'static [&'static str]> {
    SPELLINGS
        .binary_search_by_key(&c, |v| v.0)
        .ok()
        .map(|i| SPELLINGS[i].1)
}

#[derive(Debug, Clone)]
pub struct SearchText {
    pub key: String,
    // At a byte offset in the key, all possible spellings of that letter.
    alternatives: Vec<(usize, &'static [&'static str])>,
}

impl SearchText {
    pub fn new(text: &str) -> Self {
        Self::fold(text, None)
    }
    fn fold(text: &str, mut offsets: Option<&mut Vec<(usize, usize)>>) -> Self {
        if text.is_ascii() && offsets.is_none() {
            return Self {
                key: search_key(text),
                alternatives: vec![],
            };
        }
        let mut key = String::new();
        let mut alternatives = vec![];
        let mut gap = false;
        let mut emit =
            |c: char, choices: Option<&'static [&'static str]>, range: (usize, usize)| {
                let from = key.len();
                if space(c) {
                    gap = !key.is_empty();
                    return;
                }
                if choices == Some(&[]) {
                    return;
                }
                if gap {
                    key.push(' ');
                    gap = false;
                }
                if let Some(options) = choices {
                    if options.len() > 1 {
                        alternatives.push((key.len(), options));
                    }
                    key.push_str(options[0]);
                } else {
                    key.push(c);
                }
                if let Some(map) = offsets.as_deref_mut() {
                    map.extend(std::iter::repeat_n(range, key.len() - from));
                }
            };
        let mut indices = text.char_indices().peekable();
        while let Some((start, _)) = indices.next() {
            while indices.peek().is_some_and(|(_, c)| mark(*c)) {
                indices.next();
            }
            let end = indices.peek().map_or(text.len(), |i| i.0);
            let cluster = &text[start..end];
            let composed = name_key(cluster);
            let mut chars = composed.chars();
            if let Some(head) = chars.next()
                && chars.all(mark)
                && let Some(options) = spellings(head)
            {
                emit(head, Some(options), (start, end));
            } else {
                for c in plain(&case_fold(&plain(cluster))).chars() {
                    emit(c, spellings(c), (start, end));
                }
            }
        }
        Self { key, alternatives }
    }

    /// Prefix, word boundary, other substring. The input is already a Latin key.
    pub fn tier(&self, query: &str) -> Option<u8> {
        self.locate(query).map(|hit| hit.0)
    }

    /// The matched byte range in the original UTF-8 title, including combining marks.
    pub fn highlight(text: &str, key: &str) -> Option<std::ops::Range<usize>> {
        let mut offsets = Vec::new();
        let (_, start, end) = Self::fold(text, Some(&mut offsets)).locate(key)?;
        Some(offsets.get(start)?.0..offsets.get(end.checked_sub(1)?)?.1)
    }
    fn locate(&self, query: &str) -> Option<(u8, usize, usize)> {
        if query.is_empty() {
            return None;
        }
        if self.alternatives.is_empty() {
            let mut start = 0;
            let mut first = None;
            while let Some(offset) = if query.len() == 1 {
                self.key[start..].find(char::from(query.as_bytes()[0]))
            } else {
                self.key[start..].find(query)
            } {
                let at = start + offset;
                if at == 0 {
                    return Some((0, at, at + query.len()));
                }
                if !self.key[..at].ends_with(word) {
                    return Some((1, at, at + query.len()));
                }
                first.get_or_insert((2, at, at + query.len()));
                start = self.key.ceil_char_boundary(at + 1);
            }
            return first;
        }
        // Keep only reachable query offsets. Never enumerate whole strings of alternatives.
        let mut states = Vec::<(usize, u8, usize)>::new();
        let mut reached = Vec::new();
        let mut best = None;
        let mut pos = 0;
        let mut choices = self.alternatives.iter().peekable();
        while pos < self.key.len() {
            let next = self.key.ceil_char_boundary(pos + 1);
            let one = [&self.key[pos..next]];
            let options = if let Some((at, list)) = choices.peek()
                && *at == pos
            {
                let value = *list;
                choices.next();
                value
            } else {
                &one
            };
            let tier = if pos == 0 {
                0
            } else if self.key[..pos].ends_with(word) {
                2
            } else {
                1
            };
            states.push((0, tier, pos));
            reached.clear();
            for &(matched, rank, begin) in &states {
                let rest = &query[matched..];
                for &option in options {
                    for (offset, _) in option.char_indices() {
                        if offset > 0 && matched > 0 {
                            break;
                        }
                        let part = &option[offset..];
                        let score = if offset == 0 { rank } else { 2 };
                        if part.starts_with(rest) {
                            let hit = (score, begin, pos + options[0].len());
                            if score == 0 {
                                return Some(hit);
                            }
                            best = Some(hit.min(best.unwrap_or(hit)));
                        } else if rest.starts_with(part) {
                            let state = (matched + part.len(), score, begin);
                            if !reached.iter().any(|&(n, r, _)| n == state.0 && r == score) {
                                reached.push(state);
                            }
                        }
                    }
                }
            }
            std::mem::swap(&mut states, &mut reached);
            pos += options[0].len();
        }
        best
    }
}

pub fn latin_key(text: &str) -> String {
    SearchText::new(text).key
}
pub fn matches(query: &str, text: &str) -> bool {
    SearchText::new(text).tier(&latin_key(query)).is_some()
}

/// JS compares UTF-16 code units, including for non-BMP names.
pub(crate) fn compare(a: &str, b: &str) -> std::cmp::Ordering {
    if a.is_ascii() && b.is_ascii() {
        a.cmp(b)
    } else {
        a.encode_utf16().cmp(b.encode_utf16())
    }
}

#[cfg(test)]
mod highlight_tests {
    use super::*;
    #[test]
    fn original_byte_ranges() {
        for (text, query, part) in [
            ("Trevino / Vi", "vi", "Vi"),
            ("Björk", "bjork", "Björk"),
            ("e\u{301}", "e", "e\u{301}"),
            ("Кино", "kino", "Кино"),
            ("Шум", "sh", "Ш"),
            ("Straße", "ss", "ß"),
        ] {
            let range = SearchText::highlight(text, query);
            assert_eq!(range.and_then(|r| text.get(r)), Some(part));
        }
    }
}
