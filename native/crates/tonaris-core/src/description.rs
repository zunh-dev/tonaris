//! FR-03.5. Parse a small Markdown subset into native text runs. HTML stays text.
use crate::normalize::{space, word};
use url::Url;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Run {
    Text(String),
    Strong(Line),
    Emphasis(Line),
    Link { href: String, label: Line },
}
pub type Line = Vec<Run>;
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Paragraph(Vec<Line>),
    List {
        ordered: bool,
        start: u16,
        items: Vec<Vec<Line>>,
    },
}

fn marker(line: &str) -> Option<(bool, u16, &str)> {
    let s = line.trim_start_matches(' ');
    if line.len() - s.len() > 3 {
        return None;
    }
    let (ordered, n, tail) = if let Some(rest) = s.strip_prefix(['-', '+', '*']) {
        (false, 1, rest)
    } else {
        let at = s.find(['.', ')'])?;
        if at == 0 || at > 3 || !s[..at].bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        (true, s[..at].parse().ok()?, &s[at + 1..])
    };
    let body = tail.trim_start_matches([' ', '\t']);
    (body.len() < tail.len() && !body.is_empty() && !body.starts_with(space))
        .then_some((ordered, n, body))
}

pub fn parse(text: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut separated = true;
    for raw in text.replace("\r\n", "\n").replace('\r', "\n").lines() {
        let line = raw.trim_end_matches(space);
        if line.is_empty() {
            separated = true;
            continue;
        }
        if let Some((ordered, start, body)) = marker(line) {
            let item = vec![inline(body, true, 0)];
            if !separated
                && let Some(Block::List {
                    ordered: prior,
                    items,
                    ..
                }) = blocks.last_mut()
                && ordered == *prior
            {
                items.push(item);
            } else {
                blocks.push(Block::List {
                    ordered,
                    start,
                    items: vec![item],
                });
            }
        } else {
            let runs = inline(line.trim_start_matches(space), true, 0);
            match blocks.last_mut() {
                Some(Block::Paragraph(lines)) if !separated => lines.push(runs),
                Some(Block::List { items, .. })
                    if !separated && (line.starts_with("  ") || line.starts_with('\t')) =>
                {
                    if let Some(item) = items.last_mut() {
                        item.push(runs);
                    }
                }
                _ => blocks.push(Block::Paragraph(vec![runs])),
            }
        }
        separated = false;
    }
    blocks
}

fn web(href: &str) -> bool {
    !href.contains(|c: char| space(c) || matches!(c, '<' | '>'))
        && href.split_once("://").is_some_and(|(scheme, _)| {
            scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http")
        })
        && Url::parse(href)
            .is_ok_and(|url| url.has_host() && matches!(url.scheme(), "http" | "https"))
}

fn labeled(text: &str) -> Option<(&str, &str, usize)> {
    let mut chars = text.char_indices().skip(1);
    let at = loop {
        match chars.next()? {
            (_, '\\') => {
                chars.next()?;
            }
            (_, '[') => return None,
            (pos, ']') => break pos,
            _ => {}
        }
    };
    let label = &text[1..at];
    if label.trim_matches(space).is_empty() {
        return None;
    }
    let value = text[at + 1..].strip_prefix('(')?;
    let mut depth = 0;
    for (i, c) in value.char_indices() {
        match c {
            '(' => depth += 1,
            ')' if depth == 0 => {
                return web(&value[..i]).then_some((label, &value[..i], at + 3 + i));
            }
            ')' => depth -= 1,
            _ if space(c) => return None,
            _ => {}
        }
    }
    None
}

fn bare(text: &str) -> Option<&str> {
    let mut href = text
        .split(|c: char| space(c) || matches!(c, '<' | '>'))
        .next()?;
    loop {
        let trimmed = href.trim_end_matches(['.', ',', ';', ':', '!', '?', '\'', '"', '*', '_']);
        if trimmed.ends_with(')') && trimmed.matches(')').count() > trimmed.matches('(').count() {
            href = &trimmed[..trimmed.len() - 1];
        } else {
            return web(trimmed).then_some(trimmed);
        }
    }
}

fn emphasis(s: &str, mark: char, previous: Option<char>) -> Option<(bool, &str, usize)> {
    let strong = s[1..].starts_with(mark);
    let width = if strong { 2 } else { 1 };
    if s[width..].starts_with(space) || (mark == '_' && previous.is_some_and(word)) {
        return None;
    }
    let mut chars = s[width..].char_indices().skip(1);
    while let Some((i, c)) = chars.next() {
        if c == '\\' {
            chars.next();
            continue;
        }
        if c != mark {
            continue;
        }
        let mut close = width + i;
        let double = s[close + 1..].starts_with(mark);
        if !strong && double {
            chars.next();
            continue;
        }
        if (strong && !double) || s[..close].ends_with(space) {
            continue;
        }
        if strong && s[close + 2..].starts_with(mark) {
            close += 1;
        }
        if mark == '_' && s[close + width..].starts_with(word) {
            continue;
        }
        return Some((strong, &s[width..close], close + width));
    }
    None
}

fn inline(source: &str, links: bool, depth: usize) -> Line {
    if depth >= 32 {
        return vec![Run::Text(source.into())];
    }
    let mut line = vec![];
    let mut text = String::new();
    let mut at = 0;
    while let Some(c) = source[at..].chars().next() {
        let s = &source[at..];
        let previous = source[..at].chars().next_back();
        if c == '\\'
            && let Some(next) = s[1..].chars().next()
            && next.is_ascii_punctuation()
        {
            text.push(next);
            at += 2;
            continue;
        }
        let (run, len) = if links
            && c == '['
            && let Some((label, href, end)) = labeled(s)
        {
            (
                Run::Link {
                    href: href.into(),
                    label: inline(label, false, depth + 1),
                },
                end,
            )
        } else if links
            && matches!(c, 'h' | 'H')
            && previous.is_none_or(|ch| space(ch) || ch == '(')
            && let Some(href) = bare(s)
        {
            (
                Run::Link {
                    href: href.into(),
                    label: vec![Run::Text(href.into())],
                },
                href.len(),
            )
        } else if matches!(c, '*' | '_')
            && let Some((strong, body, end)) = emphasis(s, c, previous)
        {
            let children = inline(body, links, depth + 1);
            (
                if strong {
                    Run::Strong(children)
                } else {
                    Run::Emphasis(children)
                },
                end,
            )
        } else {
            text.push(c);
            at += c.len_utf8();
            continue;
        };
        if !text.is_empty() {
            line.push(Run::Text(std::mem::take(&mut text)));
        }
        line.push(run);
        at += len;
    }
    if !text.is_empty() {
        line.push(Run::Text(text));
    }
    line
}

/// # Errors
/// Return the domain refusal when the trimmed text exceeds the shared limit.
pub fn entered(text: &str) -> Result<Option<&str>, &'static str> {
    let body = text.trim_matches(space);
    if body.chars().count() > crate::tables::MAX_DESCRIPTION_LENGTH {
        return Err("Descriptions can be at most 2,000 characters.");
    }
    Ok((!body.is_empty()).then_some(body))
}
