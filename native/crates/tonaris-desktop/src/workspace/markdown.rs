//! The parser only admits web links. Native text uses UTF-8 byte ranges.
use crate::style;
use gpui_kit::{
    Div, FontStyle, FontWeight, HighlightStyle, InteractiveText, StyledText, UnderlineStyle, div,
    prelude::*, px, rgb,
};
use std::ops::Range;
use tonaris_sync::core::description::{Block, Line, Run, parse};

#[derive(Default)]
struct Text {
    body: String,
    spans: Vec<(Range<usize>, HighlightStyle)>,
    links: Vec<(Range<usize>, String)>,
}
impl Text {
    fn extend(&mut self, runs: &Line, style: HighlightStyle) {
        for run in runs {
            match run {
                Run::Text(text) => {
                    let start = self.body.len();
                    self.body.push_str(text);
                    self.spans.push((start..self.body.len(), style));
                }
                Run::Strong(children) => self.extend(
                    children,
                    HighlightStyle {
                        font_weight: Some(FontWeight::SEMIBOLD),
                        ..style
                    },
                ),
                Run::Emphasis(children) => self.extend(
                    children,
                    HighlightStyle {
                        font_style: Some(FontStyle::Italic),
                        ..style
                    },
                ),
                Run::Link { href, label } => {
                    let start = self.body.len();
                    self.extend(
                        label,
                        HighlightStyle {
                            color: Some(rgb(style::FG_PRIMARY).into()),
                            underline: Some(UnderlineStyle {
                                thickness: px(1.),
                                ..Default::default()
                            }),
                            ..style
                        },
                    );
                    self.links.push((start..self.body.len(), href.clone()));
                }
            }
        }
    }
    fn lines(&mut self, lines: &[Line]) {
        for (i, line) in lines.iter().enumerate() {
            if i > 0 {
                self.body.push('\n');
            }
            self.extend(line, HighlightStyle::default());
        }
    }
    fn new(source: &str) -> Self {
        let mut text = Self::default();
        for block in parse(source) {
            if !text.body.is_empty() {
                text.body.push_str("\n\n");
            }
            match block {
                Block::Paragraph(lines) => text.lines(&lines),
                Block::List {
                    ordered,
                    start,
                    items,
                } => {
                    for (i, lines) in items.iter().enumerate() {
                        if i > 0 {
                            text.body.push('\n');
                        }
                        if ordered {
                            text.body.push_str(&(usize::from(start) + i).to_string());
                            text.body.push_str(". ");
                        } else {
                            text.body.push_str("• ");
                        }
                        text.lines(lines);
                    }
                }
            }
        }
        text
    }
}
pub(super) fn plain(source: &str) -> String {
    Text::new(source).body
}

pub(super) fn render(id: &'static str, source: &str) -> Div {
    let text = Text::new(source);
    let (ranges, urls): (Vec<_>, Vec<_>) = text.links.into_iter().unzip();
    let rich = StyledText::new(text.body).with_highlights(text.spans);
    div()
        .w_full()
        .text_color(rgb(style::FG_SECONDARY))
        .line_height(px(20.))
        .child(
            InteractiveText::new(id, rich).on_click(ranges, move |i, _, cx| {
                if let Some(url) = urls.get(i) {
                    cx.open_url(url);
                }
            }),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn links_survive_unicode_without_html() {
        let text = Text::new(
            "**京都** *Rain* [Open](https://example.org/)\n\n- <i>literal</i>\n- [file](file:///a)",
        );
        assert_eq!(text.links.len(), 1);
        assert_eq!(&text.body[text.links[0].0.clone()], "Open");
        assert!(text.body.contains("• <i>literal</i>"));
    }
}
