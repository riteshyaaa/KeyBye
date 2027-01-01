//! Offline dictation. Model downloads and hardware access live outside this crate.
mod cleanup;
mod correction;
mod dictation;
pub mod grammar;
pub use dictation::Vocabulary;
mod packs;
use anyhow::{Result, ensure};
pub use cleanup::clean_dictation;
pub use packs::*;
use std::{path::Path, time::Instant};
use tinyasr::{Event, Models, Options, Session, Word};

pub const RATE: u32 = tinyasr::SAMPLE_RATE;

pub trait Recognizer: Send + Sync {
    fn start(&self, language: &str, terms: &[&str]) -> Result<Box<dyn Stream + '_>>;
}

pub trait Stream {
    /// An updated preview, including already committed words. Never insert a preview.
    fn push(&mut self, pcm: &[f32]) -> Result<Option<String>>;
    fn finish(self: Box<Self>) -> String;
}

#[derive(Default)]
pub struct Tiny {
    loaded: Option<(&'static str, Models)>,
}

impl Tiny {
    /// Retain exactly one pack. A failed replacement leaves the previous pack usable.
    pub fn load(&mut self, root: &Path, language: &str) -> Result<()> {
        let pack = for_language(language)?;
        if self
            .loaded
            .as_ref()
            .is_some_and(|(name, _)| *name == pack.file)
        {
            return Ok(());
        }
        let vad = vad().decode(root)?;
        let asr = pack.decode(root)?;
        let mut model = Models::load(tinyasr::Files {
            asr: &asr,
            vad: &vad,
        })
        .map_err(anyhow::Error::msg)?;
        model.set_threads(std::thread::available_parallelism().map_or(1, |n| n.get().min(4)));
        self.loaded = Some((pack.file, model));
        Ok(())
    }

    pub fn unload(&mut self) {
        self.loaded = None;
    }
    pub fn languages(&self) -> Vec<&str> {
        self.loaded
            .as_ref()
            .map_or_else(Vec::new, |(_, m)| m.langs())
    }
}

impl Recognizer for Tiny {
    fn start(&self, language: &str, terms: &[&str]) -> Result<Box<dyn Stream + '_>> {
        let (_, model) = self
            .loaded
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Load a language pack first"))?;
        ensure!(
            terms.len() <= 512 && terms.iter().all(|s| s.len() <= 256),
            "Use at most 512 phrases, each at most 256 UTF-8 bytes"
        );
        let now = Instant::now();
        let mut session = Session::new(
            model,
            language,
            Options {
                clock: Some(Box::new(move || now.elapsed().as_secs_f64())),
                ..Default::default()
            },
        )
        .map_err(anyhow::Error::msg)?;
        session.set_context_phrases(terms, tinyasr::DEFAULT_CONTEXT_SCORE);
        Ok(Box::new(Live {
            session,
            text: String::new(),
        }))
    }
}

struct Live<'a> {
    session: Session<'a>,
    text: String,
}

fn append(text: &mut String, words: Vec<Word>) {
    for w in words {
        if !w.join
            && !text.is_empty()
            && !text.ends_with(char::is_whitespace)
            && !w.text.starts_with(char::is_whitespace)
        {
            text.push(' ')
        }
        text.push_str(&w.text)
    }
}

fn apply(text: &mut String, events: Vec<Event>) -> Option<String> {
    let mut preview = None;
    for event in events {
        match event {
            Event::Commit(words) => {
                append(text, words);
                preview = Some(text.clone())
            }
            Event::Replace(words) => {
                text.clear();
                append(text, words);
                preview = Some(text.clone())
            }
            Event::Partial { open, tail } => {
                let mut tmp = text.clone();
                append(&mut tmp, open);
                append(&mut tmp, tail);
                preview = Some(tmp)
            }
            Event::Eou { .. } => {}
        }
    }
    preview
}

impl Stream for Live<'_> {
    fn push(&mut self, pcm: &[f32]) -> Result<Option<String>> {
        ensure!(
            pcm.iter().all(|s| (-1.0..=1.0).contains(s)),
            "Invalid float PCM"
        );
        Ok(apply(&mut self.text, self.session.push(pcm)))
    }
    fn finish(mut self: Box<Self>) -> String {
        apply(&mut self.text, self.session.finish());
        self.text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn word(text: &str, join: bool) -> Word {
        Word {
            text: text.into(),
            start: 0.,
            end: 1.,
            join,
        }
    }
    #[test]
    fn partial_is_replaceable_and_never_committed() {
        let mut s = String::new();
        assert_eq!(
            apply(
                &mut s,
                vec![
                    Event::Commit(vec![word("Hello", false)]),
                    Event::Partial {
                        open: vec![],
                        tail: vec![word("world", false)]
                    }
                ]
            )
            .unwrap(),
            "Hello world"
        );
        assert_eq!(s, "Hello");
        apply(&mut s, vec![Event::Commit(vec![word("!", true)])]);
        assert_eq!(s, "Hello!");
        apply(
            &mut s,
            vec![Event::Replace(vec![
                word("Ã¥Â¥Â½", false),
                word("Ã§Å¡â€ž", true),
            ])],
        );
        assert_eq!(s, "Ã¥Â¥Â½Ã§Å¡â€ž");
    }
    #[test]
    fn requires_model() {
        assert!(Tiny::default().start("hi", &[]).is_err());
    }
}
