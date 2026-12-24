//! Texts in which a word depends on a value.

use std::borrow::Cow;
use std::fmt::Write as _;

use fluent_syntax::ast::{
    Entry, Expression, InlineExpression, Pattern, PatternElement, Variant, VariantKey,
};
use fluent_syntax::parser::parse;
use fluent_syntax::unicode::unescape_unicode;
use intl_pluralrules::{PluralCategory, PluralRuleType, PluralRules};
use unic_langid::LanguageIdentifier;

/// More braces are not looked into, so that none can go too deep.
const MOST: usize = 256;

/// Whether the text uses the format at all. All others are left alone, with every brace in them.
fn is_message(text: &str) -> bool {
    let mut rest = text;
    while let Some(at) = rest.find('{') {
        rest = rest[at + 1..].trim_start();
        // `{ $coins }` or `{ NUMBER($coins) }`
        let name = |sign: char| sign.is_ascii_uppercase() || "_-".contains(sign);
        let inner = rest.trim_start_matches(name);
        if rest.starts_with('$') || (inner.len() < rest.len() && inner.starts_with('(')) {
            return true;
        }
    }
    false
}

fn read(text: &str) -> Result<Pattern<String>, String> {
    if text.matches('{').count() > MOST {
        return Err(format!("more than {MOST} braces"));
    }
    // Authors also write everything in one line.
    parsed(text).or_else(|error| parsed(&spread(text)).map_err(|_| error))
}

/// The format wants every variant of a choice in a line of its own.
fn spread(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 2);
    // Whether what the open braces hold is a choice, and whether that is one between words.
    let mut open: Vec<(bool, Option<bool>)> = Vec::new();
    let mut quoted = false;
    let mut before = ' ';
    for (at, sign) in text.char_indices() {
        // In a choice they are only signs of its texts.
        if sign == '"' && before != '\\' && open.last().is_some_and(|(chooses, _)| !chooses) {
            quoted = !quoted;
        }
        before = sign;
        if quoted {
            out.push(sign);
            continue;
        }
        let rest = &text[at..];
        let chooses = open.last().is_some_and(|(chooses, _)| *chooses);
        let key = rest.strip_prefix('*').unwrap_or(rest).strip_prefix('[');
        let key = key.and_then(|key| key.split_once(']'));
        let name = |sign: char| sign.is_ascii_alphanumeric() || "-_. ".contains(sign);
        let mut starts = false;
        if let (Some((key, _)), Some((true, words))) = (key, open.last_mut()) {
            let word = category(key.trim()).is_none() && key.trim().parse::<f64>().is_err();
            // `[VIP]` in a text about numbers is no part of the choice.
            starts = key.chars().all(name) && (!word || *words.get_or_insert(word));
            words.get_or_insert(word);
        }
        match sign {
            '{' => open.push((false, None)),
            '}' if open.pop().is_some_and(|(chooses, _)| chooses) => out.push('\n'),
            '-' if rest.starts_with("->") => {
                if let Some((chooses, _)) = open.last_mut() {
                    *chooses = true;
                }
            }
            '*' | '[' if chooses && starts && !out.ends_with('*') => out.push('\n'),
            _ => {}
        }
        out.push(sign);
    }
    out
}

fn parsed(text: &str) -> Result<Pattern<String>, String> {
    // Lines that go on have to be set in.
    let source = format!("text =\n    {}\n", text.trim().replace('\n', "\n    "));
    let file = parse(source).map_err(|(_, errors)| {
        let error = errors.first().map(ToString::to_string);
        error.unwrap_or_default()
    })?;
    match file.body.into_iter().next() {
        Some(Entry::Message(message)) => message.value.ok_or("it is empty".to_owned()),
        _ => Err("it is no text".to_owned()),
    }
}

/// What is wrong with a text in this format, if anything is. It is shown as it is written then.
pub fn check(text: &str) -> Option<String> {
    is_message(text).then(|| read(text).err()).flatten()
}

fn category(name: &str) -> Option<PluralCategory> {
    Some(match name {
        "zero" => PluralCategory::ZERO,
        "one" => PluralCategory::ONE,
        "two" => PluralCategory::TWO,
        "few" => PluralCategory::FEW,
        "many" => PluralCategory::MANY,
        "other" => PluralCategory::OTHER,
        _ => return None,
    })
}

fn number(text: &str) -> Option<f64> {
    text.trim().parse().ok().filter(|it: &f64| it.is_finite())
}

/// The variant for a value. One for exactly this comes before one for numbers like it.
fn chosen<'a>(
    variants: &'a [Variant<String>],
    value: &str,
    rules: Option<&PluralRules>,
) -> Option<&'a Variant<String>> {
    let exact = variants.iter().find(|variant| match &variant.key {
        VariantKey::NumberLiteral { value: key } => {
            number(key).is_some_and(|key| number(value) == Some(key))
        }
        VariantKey::Identifier { name } => name == value,
    });
    exact.or_else(|| {
        let plain = value.trim().trim_start_matches('-');
        let own = number(plain).and_then(|_| rules?.select(plain).ok())?;
        variants.iter().find(|variant| match &variant.key {
            VariantKey::Identifier { name } => category(name).as_ref() == Some(&own),
            VariantKey::NumberLiteral { .. } => false,
        })
    })
}

struct Speaker<'a> {
    rules: Option<PluralRules>,
    value: &'a dyn Fn(&str) -> Option<String>,
}

impl Speaker<'_> {
    fn pattern(&self, pattern: &Pattern<String>, out: &mut String) {
        for element in &pattern.elements {
            match element {
                PatternElement::TextElement { value } => out.push_str(value),
                PatternElement::Placeable { expression } => self.expression(expression, out),
            }
        }
    }

    fn expression(&self, expression: &Expression<String>, out: &mut String) {
        match expression {
            Expression::Inline(inline) => self.inline(inline, out),
            Expression::Select { selector, variants } => {
                let value = self.selected(selector);
                let fitting = value.and_then(|value| chosen(variants, &value, self.rules.as_ref()));
                let chosen = fitting.or_else(|| variants.iter().find(|variant| variant.default));
                if let Some(chosen) = chosen {
                    self.pattern(&chosen.value, out);
                }
            }
        }
    }

    /// What a choice depends on.
    fn selected(&self, selector: &InlineExpression<String>) -> Option<String> {
        match selector {
            InlineExpression::VariableReference { id } => (self.value)(&id.name),
            InlineExpression::StringLiteral { value }
            | InlineExpression::NumberLiteral { value } => Some(value.clone()),
            // `NUMBER($coins)`
            InlineExpression::FunctionReference { arguments, .. } => {
                self.selected(arguments.positional.first()?)
            }
            _ => None,
        }
    }

    fn inline(&self, inline: &InlineExpression<String>, out: &mut String) {
        match inline {
            InlineExpression::StringLiteral { value } => {
                let _ = unescape_unicode(out, value);
            }
            InlineExpression::NumberLiteral { value } => out.push_str(value),
            // Values come in where the tags are read, so that what is in them is never a tag.
            InlineExpression::VariableReference { id }
            | InlineExpression::MessageReference { id, .. }
            | InlineExpression::TermReference { id, .. } => {
                let _ = write!(out, "{{{}}}", id.name);
            }
            InlineExpression::FunctionReference { arguments, .. } => {
                if let Some(first) = arguments.positional.first() {
                    self.inline(first, out);
                }
            }
            InlineExpression::Placeable { expression } => self.expression(expression, out),
        }
    }
}

/// The text as it is with these values, by the rules of its language. Values that are to be seen
/// are left in it as `{name}`.
pub fn say<'a>(
    language: &str,
    text: &'a str,
    value: &dyn Fn(&str) -> Option<String>,
) -> Cow<'a, str> {
    if !is_message(text) {
        return Cow::Borrowed(text);
    }
    let Ok(pattern) = read(text) else {
        return Cow::Borrowed(text);
    };
    // The rules only know languages, not where they are spoken, but for a few.
    let rules =
        |language: LanguageIdentifier| PluralRules::create(language, PluralRuleType::CARDINAL).ok();
    let language: Option<LanguageIdentifier> = language.parse().ok();
    let rules = language.and_then(|language| {
        rules(language.clone()).or_else(|| {
            rules(LanguageIdentifier::from_parts(
                language.language,
                None,
                None,
                &[],
            ))
        })
    });
    let mut out = String::with_capacity(text.len());
    Speaker { rules, value }.pattern(&pattern, &mut out);
    Cow::Owned(out)
}
