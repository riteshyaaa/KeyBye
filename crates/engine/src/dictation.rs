use crate::{clean_dictation, correction};
use anyhow::{Result, ensure};
use std::collections::{HashMap, HashSet};

const DEVELOPER: &[(&str, &str)] = &[
    ("git hub", "GitHub"),
    ("github", "GitHub"),
    ("git lab", "GitLab"),
    ("type script", "TypeScript"),
    ("typescript", "TypeScript"),
    ("java script", "JavaScript"),
    ("javascript", "JavaScript"),
    ("node js", "Node.js"),
    ("react js", "React.js"),
    ("next js", "Next.js"),
    ("vs code", "VS Code"),
    ("visual studio code", "Visual Studio Code"),
    ("post gre sql", "PostgreSQL"),
    ("postgresql", "PostgreSQL"),
    ("docker", "Docker"),
    ("kubernetes", "Kubernetes"),
    ("python", "Python"),
    ("codex", "Codex"),
    ("claude code", "Claude Code"),
    ("key bye", "KeyBye"),
    ("api", "API"),
    ("json", "JSON"),
    ("html", "HTML"),
    ("css", "CSS"),
    ("sql", "SQL"),
    ("http", "HTTP"),
    ("https", "HTTPS"),
    ("npm install", "npm install"),
    ("git commit", "git commit"),
    ("git push", "git push"),
    ("git status", "git status"),
    ("cargo test", "cargo test"),
    ("cargo build", "cargo build"),
];

struct Rule {
    words: Vec<String>,
    output: String,
}

#[derive(Default)]
pub struct Vocabulary {
    rules: HashMap<String, Vec<Rule>>,
    hints: Vec<String>,
    developer: bool,
    protected: HashSet<String>,
}

// Identifier commands occupy a whole utterance. Never consume a trailing sentence.
fn identifier(text: &str) -> Option<String> {
    let text = text.strip_suffix('.').unwrap_or(text);
    let mut words = text.split_ascii_whitespace();
    let style = words.next()?.to_ascii_lowercase();
    if !matches!(style.as_str(), "camel" | "pascal" | "snake" | "kebab")
        || !words.next()?.eq_ignore_ascii_case("case")
    {
        return None;
    }
    let mut result = String::new();
    for (index, word) in words.enumerate() {
        if index >= 8
            || !word.bytes().all(|b| b.is_ascii_alphanumeric())
            || (index == 0 && !word.as_bytes()[0].is_ascii_alphabetic())
        {
            return None;
        }
        let mut part = word.to_ascii_lowercase();
        match style.as_str() {
            "snake" if index > 0 => result.push('_'),
            "kebab" if index > 0 => result.push('-'),
            "pascal" | "camel" if index > 0 || style == "pascal" => {
                part[..1].make_ascii_uppercase()
            }
            _ => {}
        }
        result.push_str(&part);
    }
    (!result.is_empty()).then_some(result)
}

impl Vocabulary {
    pub fn new(terms: &str, replacements: &str, developer: bool, spelling: bool) -> Result<Self> {
        let mut vocab = Self {
            developer,
            ..Self::default()
        };
        ensure!(
            terms.len() <= 32768 && terms.lines().count() <= 512,
            "Use up to 512 phrases and 32 KiB total"
        );
        ensure!(
            replacements.len() <= 32768 && replacements.lines().count() <= 256,
            "Use up to 256 replacements and 32 KiB total"
        );
        for (index, line) in replacements.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let (from, to) = line.split_once("=>").unwrap_or_default();
            let (from, to) = (from.trim(), to.trim());
            ensure!(
                !from.is_empty()
                    && !to.is_empty()
                    && !to.contains("=>")
                    && from.len() <= 256
                    && to.len() <= 256
                    && !line.chars().any(char::is_control),
                "Replacement line {} needs a phrase => spelling (up to 256 bytes each)",
                index + 1
            );
            ensure!(
                vocab.add(from, to),
                "Duplicate replacement on line {}",
                index + 1
            );
        }
        for term in terms.lines().map(str::trim).filter(|t| !t.is_empty()) {
            ensure!(term.len() <= 256, "Vocabulary entry too long");
            if spelling && !term.chars().any(char::is_control) {
                vocab.add(term, term);
            } else {
                vocab.hint(term);
            }
        }
        if developer {
            for &(from, to) in DEVELOPER {
                vocab.add(from, to);
            }
        }
        for rules in vocab.rules.values_mut() {
            rules.sort_by_key(|rule| std::cmp::Reverse(rule.words.len()));
        }
        Ok(vocab)
    }

    fn add(&mut self, from: &str, to: &str) -> bool {
        let words: Vec<_> = from.split_whitespace().map(str::to_lowercase).collect();
        let rules = self.rules.entry(words[0].clone()).or_default();
        if rules.iter().any(|r| r.words == words) {
            return false;
        }
        rules.push(Rule {
            words,
            output: to.to_owned(),
        });
        self.hint(to);
        true
    }

    fn hint(&mut self, to: &str) {
        self.protected
            .extend(to.split_whitespace().map(str::to_lowercase));
        if self.hints.len() < 512 && !self.hints.iter().any(|s| s == to) {
            self.hints.push(to.to_owned());
        }
    }

    #[cfg(windows)]
    pub(crate) fn protected(&self, word: &str) -> bool {
        self.protected.contains(&word.to_lowercase())
    }

    pub fn hints(&self) -> Vec<&str> {
        self.hints.iter().map(String::as_str).collect()
    }

    pub fn format(&self, text: &str, language: &str, clean: bool, contextual: bool) -> String {
        if self.rules.is_empty() && !contextual {
            return if clean {
                clean_dictation(text, language)
            } else {
                text.to_owned()
            };
        }
        let english = language.eq_ignore_ascii_case("en");
        if self.developer
            && english
            && !text.contains(['\r', '\n', '\t'])
            && let Some(id) = identifier(text.trim())
        {
            let key = text.trim().trim_end_matches('.').to_ascii_lowercase();
            let words: Vec<_> = key.split_whitespace().collect();
            if !self
                .rules
                .get(words[0])
                .is_some_and(|rules| rules.iter().any(|r| r.words == words))
            {
                return id;
            }
        }
        let mut output = String::with_capacity(text.len());
        for line in text.split_inclusive('\n') {
            // Avoid rewriting literal commands, paths, links and code.
            if line.contains(['`', '/', '\\', '=', '$', '|', '<', '>', '{', '}', '_'])
                || line.split_whitespace().any(|word| word.starts_with("--"))
            {
                output.push_str(line);
                continue;
            }
            let cleaned;
            let line = if clean {
                cleaned = clean_dictation(line, language);
                &cleaned
            } else {
                line
            };
            self.format_line(line, english && contextual, &mut output);
        }
        output
    }

    fn format_line(&self, line: &str, contextual: bool, output: &mut String) {
        let tokens: Vec<_> = line.split_inclusive(char::is_whitespace).collect();
        let keys: Vec<_> = tokens
            .iter()
            .map(|token| {
                token
                    .trim_end()
                    .trim_start_matches(['“', '"', '('])
                    .trim_end_matches(['.', ',', '!', '?', ':', ';', '”', '"', ')', '।'])
                    .to_lowercase()
            })
            .collect();
        let mut i = 0;
        while i < tokens.len() {
            let token = tokens[i];
            let key = &keys[i];
            let matching = self.rules.get(key).and_then(|rules| {
                rules.iter().find(|rule| {
                    let end = i + rule.words.len();
                    end <= keys.len()
                        && keys[i..end] == rule.words
                        && tokens[i..end - 1]
                            .iter()
                            .all(|t| t.trim_end().ends_with(char::is_alphanumeric))
                        && tokens[i + 1..end]
                            .iter()
                            .all(|t| !t.starts_with(['“', '"', '(']))
                })
            });
            let prediction = if contextual
                && matching.is_none()
                && i > 0
                && i + 1 < tokens.len()
                && tokens[i - 1].trim_end().ends_with(char::is_alphanumeric)
                && token.trim_end() == key
            {
                correction::predict(&keys[i - 1], key, &keys[i + 1])
            } else {
                None
            };
            if let Some(rule) = matching {
                let last = i + rule.words.len() - 1;
                let prefix = token.len() - token.trim_start_matches(['“', '"', '(']).len();
                let suffix = tokens[last]
                    .trim_end_matches(char::is_whitespace)
                    .trim_end_matches(['.', ',', '!', '?', ':', ';', '”', '"', ')', '।'])
                    .len();
                output.push_str(&token[..prefix]);
                output.push_str(&rule.output);
                output.push_str(&tokens[last][suffix..]);
                i = last + 1;
            } else {
                if let Some(word) = prediction {
                    output.push_str(word);
                    output.push_str(&token[token.trim_end().len()..]);
                } else {
                    output.push_str(token);
                }
                i += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn longest_phrase_is_applied_once_with_user_priority() {
        let v = Vocabulary::new(
            "KeyBye\nGraphQL",
            "git hub => Hub\ngit hub actions => CI\nCI => other",
            true,
            true,
        )
        .unwrap();
        assert_eq!(
            v.format("Git hub actions, git hub. graphql!", "en", false, false),
            "CI, Hub. GraphQL!"
        );
        assert!(v.hints().contains(&"GraphQL"));
        assert_eq!(
            v.format("Git. Hub actions\nयादव", "en", false, false),
            "Git. Hub actions\nयादव"
        );
        assert!(Vocabulary::new("", "key bye => K\nKey Bye => B", false, false).is_err());
        assert!(Vocabulary::new("", "=> incomplete", false, false).is_err());
    }

    #[test]
    fn identifiers_require_an_explicit_command() {
        let dev = Vocabulary::new("", "", true, false).unwrap();
        for (prefix, expected) in [
            ("Camel", "userId"),
            ("Pascal", "UserId"),
            ("Snake", "user_id"),
            ("Kebab", "user-id"),
        ] {
            let input = format!("{prefix} case user ID.");
            assert_eq!(dev.format(&input, "en", false, false), expected);
            assert_eq!(dev.format(&input, "hi", false, false), input);
            assert_eq!(
                Vocabulary::default().format(&input, "en", false, false),
                input
            );
        }
        for line in [
            "use snake case here",
            "camel case 123",
            "snake case a. More",
            "camel case",
        ] {
            assert_eq!(dev.format(line, "en", false, false), line);
        }
    }

    #[test]
    fn personal_rules_are_explicit_and_bounded() {
        let hints = Vocabulary::new("KeyBye", "", false, false).unwrap();
        assert_eq!(hints.format("keybye", "en", false, false), "keybye");
        assert_eq!(hints.hints(), ["KeyBye"]);
        let v = Vocabulary::new("", "key buy => KeyBye\nsender => Sender", false, false).unwrap();
        assert_eq!(
            v.format("Please sender the key buy.", "en", false, true),
            "Please Sender the KeyBye."
        );
        assert_eq!(v.format("key buyout", "en", false, false), "key buyout");
        for input in ["a => b\tc", "a => b\rc", "a => b\nc", "a => b => c"] {
            assert!(Vocabulary::new("", input, false, false).is_err());
        }
        assert!(Vocabulary::new(&"a\n".repeat(513), "", false, false).is_err());
    }

    #[test]
    fn developer_terms_and_context_are_independent() {
        let v = Vocabulary::new("", "", true, false).unwrap();
        assert_eq!(
            v.format("Um, please sender the git hub link.", "en", true, true),
            "Please send the GitHub link."
        );
        assert_eq!(
            v.format("Please sender the link.", "en", false, false),
            "Please sender the link."
        );
        assert_eq!(
            v.format("Please sender the link.", "mr", false, true),
            "Please sender the link."
        );
        assert_eq!(
            v.format("Use (type script), node js and api.", "en", false, false),
            "Use (TypeScript), Node.js and API."
        );
        for line in [
            "git push --force",
            "https://github.com/api",
            "api_key",
            "src/api.ts",
        ] {
            assert_eq!(v.format(line, "en", true, true), line);
        }
    }
}
