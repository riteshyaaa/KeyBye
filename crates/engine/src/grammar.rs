//! Optional local English grammatical error correction after recognition.
//! Files are pinned independently of TinyASR. No network access here.
use crate::{Pack, Vocabulary};
use anyhow::Result;
use std::path::Path;

pub const REVISION: &str = "2afde13759fb56bdb2b3d72ccd94dc16a2adbe10";

const fn asset(file: &'static str, size: u64, sha256: &'static str) -> Pack {
    Pack {
        file,
        size,
        sha256,
        name: "English grammar",
        codes: "",
    }
}

pub const FILES: [Pack; 4] = [
    asset(
        "config.json",
        19450,
        "ddd9e3b56a65c26ee49340ca866585a378f1396823ba6918870668d2e40683ed",
    ),
    asset(
        "vocab.txt",
        213450,
        "eeaa9875b23b04b4c54ef759d03db9d1ba1554838f8fb26c5d96fa551df93d02",
    ),
    asset(
        "verb-form-vocab.txt",
        4759710,
        "54cd9ac4cb6357f92e0be88279626e7914d08d2f227ba2b681387081398e34a3",
    ),
    asset(
        "model.onnx",
        433118060,
        "fe80ee10aa344b9aa3ffd8a11e1c8b7bc5fefca79df0e03d1599629b7cb47af3",
    ),
];

pub fn installed(root: &Path) -> bool {
    FILES.iter().all(|p| {
        root.join("grammar")
            .join(p.file)
            .metadata()
            .is_ok_and(|m| m.len() == p.size)
    })
}

#[derive(Default)]
pub struct Grammar {
    #[cfg(windows)]
    model: Option<native::Model>,
}

impl Grammar {
    pub fn load(&mut self, root: &Path) -> Result<()> {
        #[cfg(windows)]
        {
            if self.model.is_none() {
                self.model = Some(native::Model::load(&root.join("grammar"))?);
            }
            Ok(())
        }
        #[cfg(not(windows))]
        {
            let _ = root;
            anyhow::bail!("Neural grammar currently requires Windows")
        }
    }

    pub fn correct(&mut self, text: &str, vocabulary: &Vocabulary) -> Result<String> {
        #[cfg(windows)]
        {
            use anyhow::Context;
            let model = self.model.as_mut().context("Load the grammar pack first")?;
            if text.len() > 4096 {
                return Ok(text.into());
            }
            let mut result = String::with_capacity(text.len());
            for line in text.split_inclusive('\n') {
                let content = line.trim_end();
                if eligible(content) {
                    result.push_str(&model.correct(content, vocabulary)?);
                    result.push_str(&line[content.len()..]);
                } else {
                    result.push_str(line);
                }
            }
            Ok(result)
        }
        #[cfg(not(windows))]
        {
            let _ = (text, vocabulary);
            anyhow::bail!("Neural grammar currently requires Windows")
        }
    }
}

// Abstain on technical syntax, mixed scripts, and commands. Never introduce
// new lines, arbitrary model-generated words, deletions or paraphrases.
#[cfg(any(windows, test))]
fn eligible(line: &str) -> bool {
    let mut words = line.split_whitespace();
    let Some(first) = words.next() else {
        return false;
    };
    line.len() <= 768
        && words.take(2).count() == 2
        && line
            .bytes()
            .all(|c| c.is_ascii_alphabetic() || b" .,?!'".contains(&c))
        && !line.contains("..")
        && !line
            .as_bytes()
            .windows(2)
            .any(|pair| pair[0] == b'.' && pair[1] != b' ')
        && !matches!(
            first.to_ascii_lowercase().as_str(),
            "git"
                | "cargo"
                | "npm"
                | "npx"
                | "pip"
                | "python"
                | "sudo"
                | "docker"
                | "powershell"
                | "curl"
                | "node"
                | "cmd"
        )
}

#[cfg(windows)]
mod native;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn technical_and_mixed_lines_are_excluded() {
        for input in [
            "git add file",
            "use app.ts now",
            "use --all flag",
            "send 20 dollars",
            "keep \u{92e}\u{947}\u{930}\u{93e} name",
            "say \"no\" today",
            "a.b@example.com",
        ] {
            assert!(!eligible(input), "{input}");
        }
        assert!(eligible("She have a question."));
    }
}
