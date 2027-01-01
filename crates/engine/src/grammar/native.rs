use super::{FILES, Vocabulary};
use anyhow::{Context, Result, ensure};
use ort::{session::Session, value::Tensor};
use std::{collections::HashMap, path::Path};

pub(super) struct Model {
    session: Session,
    tokens: HashMap<String, i64>,
    labels: Vec<String>,
    verbs: HashMap<String, String>,
}

impl Model {
    pub(super) fn load(dir: &Path) -> Result<Self> {
        let read = |i: usize| FILES[i].checked(&dir.join(FILES[i].file));
        let config: serde_json::Value = serde_json::from_slice(&read(0)?)?;
        let labels = (0..635)
            .map(|i| {
                config["id2label"][i.to_string()]
                    .as_str()
                    .map(str::to_owned)
                    .context("Missing grammar label")
            })
            .collect::<Result<Vec<_>>>()?;
        let tokens = String::from_utf8(read(1)?)?
            .lines()
            .enumerate()
            .map(|(i, t)| (t.to_owned(), i as i64))
            .collect();
        let verbs = String::from_utf8(read(2)?)?
            .lines()
            .filter_map(|row| {
                let (words, tags) = row.split_once(':')?;
                let (from, to) = words.split_once('_')?;
                Some((format!("{from}_{tags}"), to.to_owned()))
            })
            .collect();
        let system = std::env::var_os("SystemRoot").context("Missing Windows system directory")?;
        let runtime = Path::new(&system).join("System32/onnxruntime.dll");
        ensure!(runtime.is_absolute(), "Invalid Windows system directory");
        let env = ort::init_from(runtime)
            .context("Windows ONNX Runtime 1.17+ required")?
            .with_telemetry(false)
            .build()?;
        let session = Session::builder(&env)?
            .with_intra_threads(3)
            .map_err(|e| anyhow::anyhow!("{e}"))?
            .commit_from_memory(&read(3)?)?;
        Ok(Self {
            session,
            tokens,
            labels,
            verbs,
        })
    }

    pub(super) fn correct(&mut self, text: &str, vocabulary: &Vocabulary) -> Result<String> {
        let mut ids = vec![101_i64]; // [CLS] represents the start of the sentence
        let mut words = Vec::new();
        let mut offset = 0;
        // Eligible inputs are ASCII. Keep exact byte spans so punctuation and
        // whitespace outside accepted edits survive byte-for-byte.
        while offset < text.len() {
            let start = offset;
            let letter = text.as_bytes()[offset].is_ascii_alphabetic();
            offset += 1;
            if letter {
                while offset < text.len() && text.as_bytes()[offset].is_ascii_alphabetic() {
                    offset += 1;
                }
                words.push((start, offset, ids.len()));
            }
            let word = &text[start..offset];
            if word != " " {
                encode(&self.tokens, word, &mut ids);
            }
            if ids.len() > 127 {
                return Ok(text.into());
            }
        }
        ids.push(102); // [SEP]
        let n = ids.len();
        let outputs = self.session.run(ort::inputs![
            "input_ids"=>Tensor::from_array(([1,n],ids))?,
            "attention_mask"=>Tensor::from_array(([1,n],vec![1i64;n]))?
        ])?;
        let (_, scores) = outputs["logits_labels"].try_extract_tensor::<f32>()?;
        let (_, errors) = outputs["logits_d"].try_extract_tensor::<f32>()?;
        let width = self.labels.len();
        ensure!(
            scores.len() == n * width && errors.len() == n * 2,
            "Unexpected grammar output"
        );
        let mut result = text.to_owned();
        let mut edits = 0;
        for (start, end, index) in words.into_iter().rev() {
            let word = &text[start..end];
            if !word.bytes().all(|c| c.is_ascii_lowercase())
                || vocabulary.protected(word)
                || text[..start].ends_with('\'')
                || text[end..].starts_with('\'')
            {
                continue;
            }
            let logits = &scores[index * width..(index + 1) * width];
            let Some(best) = confident(logits, &errors[index * 2..index * 2 + 2]) else {
                continue;
            };
            let label = &self.labels[best];
            if let Some(replacement) = edit(word, label, &self.verbs) {
                edits += 1;
                if edits > 3 {
                    return Ok(text.into());
                }
                result.replace_range(start..end, &replacement);
            }
        }
        Ok(result)
    }
}

// Cased WordPiece greedy longest prefix. Unknown pieces invalidate the word.
fn encode(tokens: &HashMap<String, i64>, word: &str, ids: &mut Vec<i64>) {
    let initial = ids.len();
    let mut pos = 0;
    while pos < word.len() {
        let found = (pos + 1..=word.len()).rev().find_map(|end| {
            let part = &word[pos..end];
            let id = if pos == 0 {
                tokens.get(part)
            } else {
                tokens.get(&format!("##{part}"))
            };
            id.map(|&id| (id, end))
        });
        let Some((id, end)) = found else {
            ids.truncate(initial);
            ids.push(100);
            return;
        };
        ids.push(id);
        pos = end;
    }
}

fn confident(logits: &[f32], errors: &[f32]) -> Option<usize> {
    // Require both heads to agree on this word. 2.2 log odds is over 90%.
    if errors[1] - errors[0] < 2.2 {
        return None;
    }
    let (index, &max) = logits
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))?;
    if index == 0 {
        return None;
    }
    let confidence = 1. / logits.iter().map(|x| (x - max).exp()).sum::<f32>();
    (confidence >= 0.92).then_some(index)
}

fn edit(word: &str, label: &str, verbs: &HashMap<String, String>) -> Option<String> {
    match (word, label) {
        ("has", "$TRANSFORM_SUF_s_ve") => return Some("have".into()),
        ("have", "$TRANSFORM_SUF_ve_s") => return Some("has".into()),
        _ => {}
    }
    if let Some(tags) = label.strip_prefix("$TRANSFORM_VERB_") {
        return verbs
            .get(&format!("{word}_{tags}"))
            .filter(|s| s.bytes().all(|b| b.is_ascii_lowercase()))
            .cloned();
    }
    if let Some(to) = label.strip_prefix("$REPLACE_") {
        // Do not let a vocabulary-sized tag set substitute arbitrary content.
        for family in [
            &["am", "is", "are", "be", "been", "was", "were"][..],
            &["has", "have", "had"],
            &["do", "does", "did"],
            &["a", "an"],
            &["this", "these"],
            &["that", "those"],
            &["much", "many"],
            &["than", "then"],
            &["their", "there"],
            &["child", "children"],
            &["man", "men"],
            &["woman", "women"],
            &["foot", "feet"],
            &["person", "people"],
        ] {
            if family.contains(&word) && family.contains(&to) {
                return Some(to.into());
            }
        }
    }
    match label {
        "$TRANSFORM_AGREEMENT_PLURAL"
            if word.len() > 2
                && !word.ends_with(['s', 'x', 'y', 'z', 'f', 'o'])
                && !word.ends_with("ch")
                && !word.ends_with("sh") =>
        {
            Some(format!("{word}s"))
        }
        "$TRANSFORM_AGREEMENT_SINGULAR"
            if word.len() > 3
                && !["ss", "us", "is", "ies", "ses", "ches", "shes", "xes"]
                    .iter()
                    .any(|s| word.ends_with(s)) =>
        {
            word.strip_suffix('s').map(str::to_owned)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires verified grammar files and Windows ONNX Runtime"]
    fn actual_neural_edits() {
        let mut model =
            Model::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../models/grammar"))
                .unwrap();
        let empty = Vocabulary::default();
        for (before, after) in [
            (
                "I has completed the implementation.",
                "I have completed the implementation.",
            ),
            ("She have a question.", "She has a question."),
            ("They is ready to leave.", "They are ready to leave."),
            ("This is a apple.", "This is an apple."),
            ("I have three books.", "I have three books."),
            (
                "She go to school every day.",
                "She goes to school every day.",
            ),
        ] {
            assert_eq!(model.correct(before, &empty).unwrap(), after);
        }
        let protected = Vocabulary::new("go", "", false, false).unwrap();
        assert_eq!(
            model
                .correct("She go to school every day.", &protected)
                .unwrap(),
            "She go to school every day."
        );
    }

    #[test]
    fn wordpiece_and_guardrails() {
        let vocab = HashMap::from([("run".to_string(), 1), ("##ning".to_string(), 2)]);
        let mut ids = vec![];
        encode(&vocab, "running", &mut ids);
        encode(&vocab, "runxyz", &mut ids);
        assert_eq!(ids, [1, 2, 100]);
        for label in [
            "$DELETE",
            "$REPLACE_not",
            "$APPEND_a",
            "$TRANSFORM_AGREEMENT_PLURAL",
        ] {
            assert_eq!(edit("city", label, &HashMap::new()), None);
        }
        assert_eq!(confident(&[0., 8.], &[0., 0.]), None);
        assert_eq!(confident(&[0., 1.], &[0., 9.]), None);
        assert_eq!(confident(&[0., 9.], &[0., 9.]), Some(1));
    }
}
