use std::path::Path;
use typeless_engine::{Recognizer, Tiny};

#[test]
#[ignore = "requires verified en and hi packs plus VAD"]
fn switch_languages_and_release() -> anyhow::Result<()> {
    let path = std::env::var_os("TYPELESS_MODELS").unwrap_or_else(|| "../../models".into());
    let root = Path::new(&path);
    let mut engine = Tiny::default();
    engine.load(root, "en")?;
    assert!(engine.start("hi", &[]).is_err());
    assert!(engine.start("en", &[])?.push(&[f32::NAN]).is_err());
    assert!(engine.load(Path::new("missing"), "hi").is_err());
    assert!(engine.start("en", &["PostgreSQL"]).is_ok());
    engine.load(root, "hi")?;
    engine.load(Path::new("missing"), "mr")?;
    std::thread::scope(|scope| {
        for lang in ["hi", "mr"] {
            let engine = &engine;
            scope.spawn(move || {
                let mut session = engine.start(lang, &[]).unwrap();
                for _ in 0..50 {
                    session.push(&[0.; 640]).unwrap();
                }
                assert!(session.finish().is_empty());
            });
        }
    });
    engine.unload();
    assert!(engine.languages().is_empty());
    Ok(())
}
