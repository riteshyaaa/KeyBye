//! Conservative cleanup of finalized dictation, without language model downloads.

/// Only English has tested filler and repetition rules. Leave identifiers,
/// numbers, emphatic repeats, punctuation and line breaks alone.
pub fn clean_dictation(text: &str, language: &str) -> String {
    if !language.eq_ignore_ascii_case("en") {
        return text.to_owned();
    }
    text.split_inclusive('\n').map(clean_line).collect()
}

fn clean_line(line: &str) -> String {
    // Avoid editing quoted text, paths, URLs and shell fragments.
    if line.contains(['`', '"', '/', '\\', '=', '$', '|', '<', '>', '{', '}']) {
        return line.to_owned();
    }
    let mut out = String::new();
    let mut previous = String::new();
    let mut first = true;
    let mut removed_prefix = false;
    let mut changed = false;
    for token in line.split_inclusive(char::is_whitespace) {
        let word = token.trim_end();
        if word.is_empty() {
            out.push_str(token);
            continue;
        }
        let key = word.strip_suffix(',').unwrap_or(word).to_ascii_lowercase();
        let filler = matches!(key.as_str(), "um" | "umm" | "uh" | "uhh")
            && !word.chars().all(|c| c.is_ascii_uppercase() || c == ',');
        let duplicate = previous == key
            && matches!(
                key.as_str(),
                "i" | "we" | "the" | "a" | "an" | "my" | "our" | "your"
            )
            && !word.ends_with(',');
        if filler || duplicate {
            changed = true;
            removed_prefix |= first;
            let space = &token[word.len()..];
            if space.contains(['\r', '\n']) {
                out.truncate(out.trim_end().len());
                out.push_str(space);
            }
            continue;
        }
        if first && removed_prefix && word.bytes().all(|b| b.is_ascii_lowercase()) {
            out.push(token.as_bytes()[0].to_ascii_uppercase() as char);
            out.push_str(&token[1..]);
        } else {
            out.push_str(token);
        }
        first = false;
        previous = word.to_ascii_lowercase();
    }
    if changed && !out.trim().is_empty() {
        out
    } else {
        line.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_only_known_hesitations_and_accidental_repeats() {
        assert_eq!(
            clean_dictation("Um, send the the file to uh my team.", "en"),
            "Send the file to my team."
        );
        assert_eq!(
            clean_dictation("I I agree.\nUh, we we can.", "en"),
            "I agree.\nWe can."
        );
        assert_eq!(
            clean_dictation("Um, iOS and GitHub", "en"),
            "iOS and GitHub"
        );
    }

    #[test]
    fn keeps_emphasis_commands_and_other_languages_intact() {
        for text in [
            "Very very good.",
            "I had had enough.",
            "No, no.",
            "UM 5 5",
            "git push --force",
            "echo \"um the the\"",
            "https://example.com/um",
            "Um",
            "the. The next thing",
            "we\nwe",
        ] {
            assert_eq!(clean_dictation(text, "en"), text);
        }
        assert_eq!(clean_dictation("um dia", "pt"), "um dia");
        assert_eq!(clean_dictation("माझे नाव", "mr"), "माझे नाव");
    }
}
