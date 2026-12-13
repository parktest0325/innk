//! [B31 코드 강조](../../docs/features.md#b31)
use comrak::{adapters::SyntaxHighlighterAdapter, html};
use std::{borrow::Cow, collections::HashMap, fmt, sync::LazyLock};
use syntect::{
    html::{ClassStyle, ClassedHTMLGenerator},
    parsing::SyntaxSet,
    util::LinesWithEndings,
};

pub(super) struct Highlighter;
type Attributes<'a> = HashMap<&'static str, Cow<'a, str>>;

impl SyntaxHighlighterAdapter for Highlighter {
    fn write_highlighted(
        &self,
        out: &mut dyn fmt::Write,
        lang: Option<&str>,
        code: &str,
    ) -> fmt::Result {
        static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(SyntaxSet::load_defaults_newlines);
        let Some(lang) = lang.filter(|lang| !lang.is_empty()) else {
            return html::escape(out, code);
        };
        let Some(syntax) = SYNTAXES.find_syntax_by_token(lang) else {
            return html::escape(out, code);
        };
        let mut renderer = ClassedHTMLGenerator::new_with_class_style(
            syntax,
            &SYNTAXES,
            ClassStyle::SpacedPrefixed { prefix: "syn-" },
        );
        for line in LinesWithEndings::from(code) {
            if renderer
                .parse_html_for_line_which_includes_newline(line)
                .is_err()
            {
                return html::escape(out, code);
            }
        }
        out.write_str(&renderer.finalize())
    }

    fn write_pre_tag(&self, out: &mut dyn fmt::Write, attrs: Attributes<'_>) -> fmt::Result {
        html::write_opening_tag(out, "pre", attrs)
    }
    fn write_code_tag(&self, out: &mut dyn fmt::Write, attrs: Attributes<'_>) -> fmt::Result {
        html::write_opening_tag(out, "code", attrs)
    }
}
