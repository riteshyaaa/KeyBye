import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import type { Prefs } from "./main";

export function DraftText({ text, learn }: {
  text: string;
  learn: (rule: string) => void;
}) {
  const field = useRef<HTMLTextAreaElement>(null);
  const [phrase, select] = useState("");
  const [target, change] = useState("");
  const invalid = /[\r\n\t]|=>/.test(phrase + " " + target);

  return (
    <>
      <textarea ref={field} readOnly spellCheck={false}
        aria-label="Transcription" value={text} />
      <div className="line">
        <small>Select a phrase to teach KeyBye or press Ctrl+C to copy.</small>
        <button onClick={() => {
          const el = field.current!;
          const source = text.slice(el.selectionStart, el.selectionEnd).trim();
          if (!source) {
            el.focus();
            return;
          }
          select(source);
          change("");
        }}>Teach KeyBye</button>
      </div>
      {phrase && (
        <div className="learn">
          <strong>When I say “{phrase}”</strong>
          <div className="line">
            <input type="text" aria-label="Preferred text" placeholder="Type this instead"
              value={target} onChange={e => change(e.target.value)} spellCheck={false} />
            <button disabled={!target.trim() || invalid}
              onClick={() => learn(phrase + " => " + target.trim())}>Review rule</button>
            <button onClick={() => select("")}>Cancel</button>
          </div>
          <small>{invalid ? "Use a single phrase without tabs or =>." :
            "Save in Vocabulary to remember this correction on this device."}</small>
        </div>
      )}
    </>
  );
}

const options = [
  ["spelling", "Use preferred spellings", "Match the capitalization of names and terms in your vocabulary."],
  ["developer", "Developer dictation", "Format GitHub, TypeScript and more. Say \"snake case user ID\" for user_id. Also supports camel, Pascal and kebab case in English."],
  ["contextual", "Quick word correction · English", "Use nearby words to resolve common mix-ups like send and sender. Experimental. Review important text."],
] as const;

export function Vocabulary({ prefs, update, grammarReady, windows, downloading, download }: {
  grammarReady: boolean;
  windows: boolean;
  downloading: boolean;
  download: () => void;
  prefs: Prefs;
  update: (change: Partial<Prefs>) => void;
}) {
  const [text, type] = useState("");
  const [result, show] = useState("");
  useEffect(() => {
    show("");
    if (!text.trim()) return;
    let current = true;
    const timer = setTimeout(() => {
      if (prefs.grammar && prefs.language === "en") show("Checking locally...");
      invoke<string>("preview_dictation", { prefs, text })
        .then(value => { if (current) show(value); })
        .catch(error => { if (current) show(String(error)); });
    }, 250);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [prefs, text]);

  return (
    <>
      <strong>Recognition hints</strong>
      <small>Add names and technical terms, one per line.</small>
      <textarea aria-label="Custom vocabulary" spellCheck={false}
        placeholder="KeyBye" value={prefs.terms}
        onChange={e => update({ terms: e.target.value })} />
      <h2>Personal replacements</h2>
      <small>One phrase =&gt; replacement per line. Delete a line and save to forget it.</small>
      <textarea aria-label="Personal replacements" spellCheck={false}
        placeholder="key buy => KeyBye" value={prefs.replacements}
        onChange={e => update({ replacements: e.target.value })} />
      {options.map(([key, title, description]) => (
        <label key={key}>
          <span>{title}<small>{description}</small></span>
          <input type="checkbox" checked={prefs[key]}
            onChange={e => update({ [key]: e.target.checked })} />
        </label>
      ))}
      {windows && (
        <>
          <h2>Neural grammar for English</h2>
          <small>
            Proofbird checks grammar locally after dictation. Try "She have a question."
            It can make mistakes. Use Record here to review important text.
          </small>
          <div className="row">
            <span>
              {grammarReady ? "English grammar pack installed" : "Optional download"}
              <small>438 MB on disk. Requires Windows ONNX Runtime 1.17 or newer.</small>
            </span>
            <button disabled={downloading} onClick={download}>
              {grammarReady ? "Verify or repair" : "Download pack"}
            </button>
          </div>
          {(grammarReady || prefs.grammar) && (
            <label>
              Use neural grammar
              <input type="checkbox" checked={prefs.grammar}
                onChange={e => update({ grammar: e.target.checked })} />
            </label>
          )}
        </>
      )}
      <h2>Try your rules</h2>
      <small>Preview formatting before saving. This example stays in memory.</small>
      <input type="text" aria-label="Preview text" value={text} maxLength={1024}
        placeholder="Please sender the git hub link." spellCheck={false}
        onChange={e => type(e.target.value)} />
      <output className="preview">{result}</output>
    </>
  );
}
