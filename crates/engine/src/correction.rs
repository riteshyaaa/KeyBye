//! Small English word-choice model. Fit a categorical naive Bayes classifier
//! once per process using the words immediately before and after each example.
use std::collections::HashMap;
use std::sync::LazyLock;

const GROUPS: &[&[&str]] = &[
    &["send", "sender"],
    &["their", "there", "they're"],
    &["your", "you're"],
    &["its", "it's"],
    &["write", "right"],
    &["too", "to", "two"],
    &["then", "than"],
    &["accept", "except"],
    &["hear", "here"],
    &["weather", "whether"],
    &["effect", "affect"],
];

#[derive(Default)]
struct Evidence {
    left: HashMap<&'static str, usize>,
    right: HashMap<&'static str, usize>,
    count: usize,
}

static MODEL: LazyLock<HashMap<&str, Evidence>> = LazyLock::new(|| {
    let mut model = HashMap::<_, Evidence>::new();
    for line in include_str!("examples.txt").lines() {
        let words: Vec<_> = line.split_whitespace().collect();
        for triple in words.windows(3) {
            let entry = model.entry(triple[1]).or_default();
            *entry.left.entry(triple[0]).or_default() += 1;
            *entry.right.entry(triple[2]).or_default() += 1;
            entry.count += 1;
        }
    }
    model
});

impl Evidence {
    fn score(&self, left: &str, right: &str) -> (f64, usize, usize) {
        let a = self.left.get(left).copied().unwrap_or_default();
        let b = self.right.get(right).copied().unwrap_or_default();
        // Uniform class prior, symmetric smoothing for unseen contexts.
        let denominator = self.count as f64 + 4.;
        let score = (a as f64 + 0.1) * (b as f64 + 0.1) / denominator.powi(2);
        (score, a, b)
    }
}

pub(super) fn predict(left: &str, word: &str, right: &str) -> Option<&'static str> {
    let group = GROUPS.iter().find(|group| group.contains(&word))?;
    let mut best = None;
    let mut runner_up = 0_f64;
    for &candidate in *group {
        let (score, a, b) = MODEL.get(candidate)?.score(left, right);
        if best.is_none_or(|(_, high, _, _)| score > high) {
            if let Some((_, high, _, _)) = best {
                runner_up = high;
            }
            best = Some((candidate, score, a, b));
        } else {
            runner_up = runner_up.max(score);
        }
    }
    let (candidate, score, a, b) = best?;
    // Abstain on one-sided guesses or a close second choice.
    (candidate != word && a > 0 && b > 0 && a + b >= 3 && score >= 8. * runner_up)
        .then_some(candidate)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_classes_have_training_data() {
        for &group in GROUPS {
            for &word in group {
                assert!(MODEL[word].count >= 3, "{word}");
            }
        }
    }
    #[test]
    fn generalizes_to_unseen_pairs_and_abstains_without_context() {
        assert_eq!(predict("please", "sender", "my"), Some("send"));
        assert_eq!(predict("the", "sender", "address"), None);
        assert_eq!(predict("unknown", "sender", "the"), None);
        assert_eq!(predict("please", "send", "my"), None);
    }
}
