//! The label template, such as `{part_number}_v{version:3}`, and the SolidCraft text expression it
//! becomes. Part number and version stay parameters, so the label follows them in the model; the
//! other tokens are written as fixed words and refreshed at each check in.

pub const DEFAULT: &str = "{part_number}_v{version:3}";
pub const TOKENS: &[&str] = &["part_number", "version", "name", "revision", "project", "author", "date"];

/// The words of the tokens that are not parameters.
#[derive(Default, Clone, Debug)]
pub struct Words {
    pub name: String,
    pub revision: String,
    pub project: String,
    pub author: String,
    pub date: String,
}

enum Piece {
    Words(String),
    PartNumber,
    /// The version, with this many digits at least.
    Version(u32),
}

fn pieces(template: &str, words: &Words) -> Result<Vec<Piece>, String> {
    if template.trim().is_empty() {
        return Err("the label template is empty".into());
    }
    let mut out: Vec<Piece> = vec![];
    let mut push = |piece: Piece| match (out.last_mut(), piece) {
        (_, Piece::Words(w)) if w.is_empty() => {}
        (Some(Piece::Words(last)), Piece::Words(w)) => last.push_str(&w),
        (_, piece) => out.push(piece),
    };
    let mut rest = template;
    while let Some(at) = rest.find(['{', '}']) {
        push(Piece::Words(rest[..at].into()));
        if rest[at..].starts_with('}') {
            return Err(format!("`{template}` has a }} without its {{"));
        }
        let inner = &rest[at + 1..];
        let end = inner.find('}').ok_or_else(|| format!("`{template}` has a {{ without its }}"))?;
        let (name, digits) = match inner[..end].split_once(':') {
            Some((name, digits)) => (name.trim(), Some(digits.trim())),
            None => (inner[..end].trim(), None),
        };
        if digits.is_some() && name != "version" {
            return Err(format!("only {{version:3}} takes a number of digits, not {{{name}}}"));
        }
        push(match name {
            "part_number" => Piece::PartNumber,
            "version" => Piece::Version(match digits {
                None => 1,
                Some(d) => d.parse().ok().filter(|d| (1..=6).contains(d)).ok_or("the digits of {version:3} go from 1 to 6")?,
            }),
            "name" => Piece::Words(words.name.clone()),
            "revision" => Piece::Words(words.revision.clone()),
            "project" => Piece::Words(words.project.clone()),
            "author" => Piece::Words(words.author.clone()),
            "date" => Piece::Words(words.date.clone()),
            _ => {
                let known: Vec<String> = TOKENS.iter().map(|t| format!("{{{t}}}")).collect();
                return Err(format!("{{{name}}} is not one of {}", known.join(", ")));
            }
        });
        rest = &inner[end + 1..];
    }
    push(Piece::Words(rest.into()));
    Ok(out)
}

/// Words in quotes. The language has no escape, so words with both kinds are joined from parts.
pub fn quoted(words: &str) -> String {
    if !words.contains('\'') {
        return format!("'{words}'");
    }
    match words.find('"') {
        None => format!("\"{words}\""),
        Some(at) => format!("{} + {}", quoted(&words[..at]), quoted(&words[at..])),
    }
}

/// The version with at least `digits` digits: one `number()` per digit, as the language pads none.
fn version(digits: u32) -> String {
    if digits <= 1 {
        return "number(PV_Version, 0)".into();
    }
    let digit = |k: u32| match k {
        0 => "PV_Version".to_string(),
        k => format!("floor(PV_Version / {})", 10u32.pow(k)),
    };
    (0..digits).rev().map(|k| if k == digits - 1 { format!("number({}, 0)", digit(k)) } else { format!("number(mod({}, 10), 0)", digit(k)) }).collect::<Vec<_>>().join(" + ")
}

pub fn expression(template: &str, words: &Words) -> Result<String, String> {
    let pieces = pieces(template, words)?;
    if matches!(pieces[..], [Piece::PartNumber]) {
        return Ok("PV_PartNumber + ''".into());
    }
    let parts: Vec<String> = pieces
        .iter()
        .map(|p| match p {
            Piece::Words(w) => quoted(w),
            Piece::PartNumber => "PV_PartNumber".into(),
            Piece::Version(digits) => version(*digits),
        })
        .collect();
    Ok(parts.join(" + "))
}

/// The label as plain text, for lists and messages.
pub fn plain(template: &str, words: &Words, part_number: &str, version: u32) -> Result<String, String> {
    Ok(pieces(template, words)?
        .iter()
        .map(|p| match p {
            Piece::Words(w) => w.clone(),
            Piece::PartNumber => part_number.into(),
            Piece::Version(digits) => format!("{version:0width$}", width = *digits as usize),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words() -> Words {
        Words { name: "bracket".into(), revision: "B".into(), project: "GATE".into(), author: "Marvin".into(), date: "2027-01-01".into() }
    }

    #[test]
    fn default_template_pads_the_version_to_three_digits() {
        assert_eq!(plain(DEFAULT, &words(), "BR-100", 1).unwrap(), "BR-100_v001");
        assert_eq!(plain(DEFAULT, &words(), "BR-100", 1234).unwrap(), "BR-100_v1234");
    }

    #[test]
    fn expression_keeps_part_number_and_version_as_parameters() {
        assert_eq!(
            expression(DEFAULT, &words()).unwrap(),
            "PV_PartNumber + '_v' + number(floor(PV_Version / 100), 0) + number(mod(floor(PV_Version / 10), 10), 0) + number(mod(PV_Version, 10), 0)"
        );
    }

    #[test]
    fn version_without_digits_is_not_padded() {
        assert_eq!(expression("V{version}", &words()).unwrap(), "'V' + number(PV_Version, 0)");
        assert_eq!(plain("V{version}", &words(), "", 7).unwrap(), "V7");
    }

    #[test]
    fn a_template_of_the_part_number_alone_is_still_an_expression() {
        // A bare parameter name would stay the words "PV_PartNumber".
        assert_eq!(expression("{part_number}", &words()).unwrap(), "PV_PartNumber + ''");
    }

    #[test]
    fn a_template_without_parameters_is_quoted_words() {
        assert_eq!(expression("{project} {name} {revision} {date} {author}", &words()).unwrap(), "'GATE bracket B 2027-01-01 Marvin'");
    }

    #[test]
    fn quotes_in_words_are_kept() {
        assert_eq!(expression("it's {version}", &words()).unwrap(), "\"it's \" + number(PV_Version, 0)");
        assert_eq!(expression("a'b\"c{version}", &words()).unwrap(), "\"a'b\" + '\"c' + number(PV_Version, 0)");
    }

    #[test]
    fn mistakes_in_a_template_say_what_is_wrong() {
        assert!(expression("{partnumber}", &words()).unwrap_err().contains("{part_number}"));
        assert!(expression("{version", &words()).unwrap_err().contains("}"));
        assert!(expression("a}b", &words()).unwrap_err().contains("{"));
        assert!(expression("{version:0}", &words()).unwrap_err().contains("1 to 6"));
        assert!(expression("{version:9}", &words()).unwrap_err().contains("1 to 6"));
        assert!(expression("{name:3}", &words()).unwrap_err().contains("version"));
        assert!(expression("   ", &words()).unwrap_err().contains("empty"));
    }
}
