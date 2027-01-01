import { useState, useEffect, useRef } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  AudioLines,
  Mic,
  Square,
  Languages,
  SlidersHorizontal,
  BookOpen,
  ShieldCheck,
  Check,
  Download,
  Moon,
  Sun,
  Trash2,
  CircleHelp,
  ArrowUpRight,
} from "lucide-react";
import "./style.css";

import { DraftText, Vocabulary } from "./Vocabulary";

export type Prefs = {
  replacements: string;
  spelling: boolean;
  developer: boolean;
  contextual: boolean;
  grammar: boolean;
  language: string;
  device: string;
  noise_reduction: boolean;
  clean_text: boolean;
  shortcut: string;
  note_key: string;
  hold: boolean;
  terms: string;
  dark: boolean;
  enabled: boolean;
  startup: boolean;
};
type Pack = [string, string, number, boolean];
const menu = [
  ["Dictation", AudioLines],
  ["Languages", Languages],
  ["Vocabulary", BookOpen],
  ["Preferences", SlidersHorizontal],
  ["Privacy", ShieldCheck],
] as const;
const meter = location.hash === "#meter";

import { Widget, Waveform } from "./Widget";
function App() {
  const [page, go] = useState(0),
    [prefs, set] = useState<Prefs>(),
    [saved, save] = useState<Prefs>(),
    [packs, setPacks] = useState<Pack[]>([]),
    [devices, setDevices] = useState<string[]>([]);
  const [message, say] = useState(""),
    [text, write] = useState(""),
    [phase, setPhase] = useState("idle"),
    [latency, time] = useState<number>(),
    [fetching, fetch] = useState(""),
    [saving, busy] = useState(false);
  const [system, setSystem] = useState("");
  const [activeInput, setActiveInput] = useState("");
  const [progress, setProgress] = useState<[number, number]>();
  const [grammarReady, setGrammarReady] = useState(false);
  const [retry, setRetry] = useState("");
  useEffect(() => {
    if (!fetching) return;
    let live = true;
    const poll = () => invoke<[number, number]>("download_progress", { language: fetching })
      .then((result) => { if (live) setProgress(result); })
      .catch(() => {});
    poll();
    const timer = window.setInterval(poll, 400);
    return () => { live = false; clearInterval(timer); };
  }, [fetching]);
  const body = useRef<HTMLDivElement>(null);
  useEffect(() => {
    body.current?.scrollTo(0, 0);
  }, [page, text]);
  const error = (e: unknown) => say(String(e));
  const refresh = () => invoke<Pack[]>("packs").then(setPacks).catch(error);
  useEffect(() => {
    const listeners = [
      listen<string>("active-input", (e) => setActiveInput(e.payload)),
      listen<string>("phase", (e) => {
        setPhase(e.payload);

        if (e.payload === "preparing") {
          setActiveInput("");
          say("");
          time(undefined);
        }
      }),
    ];
    {
      listeners.push(
        listen<string>("notice", (e) => {
          say(e.payload);
          go(0);
        }),
        listen<[string, number, string]>(
          "result",
          ({ payload: [s, ms, msg] }) => {
            if (s) write(s);
            time(ms);
            say(msg);
            go(0);
          },
        ),
      );
      invoke<string>("desktop_env").then(setSystem).catch(error);
      invoke<boolean>("grammar_installed").then(setGrammarReady).catch(error);
      invoke<Prefs>("preferences")
        .then((p) => {
          set(p);
          save(p);
        })
        .catch(error);

      Promise.all([invoke<Pack[]>("packs"), invoke<boolean>("installer_setup")])
        .then(([list, setup]) => {
          setPacks(list);
          if (setup && !list.some((p) => p[3])) void download("en");
        }).catch(error);
    }
    return () => {
      listeners.forEach((p) => p.then((off) => off()));
    };
  }, []);
  useEffect(() => {
    if (page !== 3 && page !== 0) return;
    let current = true;
    const updateDevices = () =>
      invoke<string[]>("devices")
        .then((names) => {
          if (current) setDevices(names);
        })
        .catch(error);
    if (phase === "idle") void updateDevices();
    window.addEventListener("focus", updateDevices);
    return () => {
      current = false;
      window.removeEventListener("focus", updateDevices);
    };
  }, [page, phase]);
  const active = phase !== "idle",
    listening = phase === "listening";
  const label = listening
    ? "Listening"
    : phase === "opening"
      ? "Mic starting…"
      : phase === "finishing"
        ? "Finishing…"
        : phase === "preparing"
          ? "Preparing…"
          : "Ready";
  if (!prefs || !saved)
    return <div role="status">{message || "Opening KeyBye…"}</div>;
  const update = (change: Partial<Prefs>) => {
    set({ ...prefs, ...change });
    say("");
  };
  const dirty = JSON.stringify(prefs) !== JSON.stringify(saved);
  const current = packs.find((p) => p[1].split(",").includes(prefs.language));
  const ready = !!current?.[3];
  const apply = async (p: Prefs) => {
    busy(true);
    try {
      await invoke("configure", { prefs: p });
      set(p);
      save(p);
      say("Preferences saved");
    } catch (e) {
      error(e);
    } finally {
      busy(false);
    }
  };
  async function download(lang: string) {
    setRetry("");
    setProgress(undefined);
    fetch(lang);
    say("");
    try {
      await invoke("download", { language: lang });
      if (lang === "grammar") setGrammarReady(true);
      else await refresh();
      say("Download verified");
    } catch (e) {
      setRetry(lang);
      error(e);
    } finally {
      fetch("");
    }
  }
  const keys = prefs.shortcut.split("+");
  const languages = packs.flatMap(([name, codes, , ok]) =>
    ok
      ? codes.split(",").map((code) => (
          <option value={code} key={code}>
            {code} · {name}
          </option>
        ))
      : [],
  );
  const record = () =>
    invoke(active ? "stop" : "record", { test: false }).catch(error);
  return (
    <main className={prefs.dark ? "dark" : ""}>
      <nav>
        <div className="brand">
          <AudioLines size={30} strokeWidth={2.6} />
          KeyBye
        </div>
        {menu.map(([title, Icon], i) => (
          <button
            key={title}
            aria-current={page === i ? "page" : undefined}
            onClick={() => {
              go(i);
              say("");
            }}
          >
            <Icon size={18} />
            {title}
          </button>
        ))}
        <div className="spacer" />
        <button onClick={() => update({ dark: !prefs.dark })}>
          {prefs.dark ? <Sun size={18} /> : <Moon size={18} />}
          {prefs.dark ? "Light" : "Dark"} theme
        </button>
        <div className="local">
          <ShieldCheck size={15} />
          On-device recognition
        </div>
      </nav>
      <section>
        <header>
          <h1>{menu[page][0]}</h1>
          {active ? (
            <button className="stop" onClick={record}>
              <Square size={14} />
              Stop
            </button>
          ) : (
            <span>
              <i className={ready ? "dot" : "off"} />
              {ready
                ? "Available offline"
                : packs.length
                  ? "Pack required"
                  : "Checking packs…"}
            </span>
          )}
        </header>
        <div className="body" ref={body}>
          {(fetching || retry) && (
            <div className="row" role="status">
              <div>
                <strong>{retry ? "Download interrupted" : "Setting up offline dictation"} · {fetching || retry}</strong>
                <small>{retry ? "Check your connection and available storage."
                  : progress ? progress[0] === progress[1] ? "Verifying files…"
                    : `${(progress[0]/1e6).toFixed(1)} of ${(progress[1]/1e6).toFixed(1)} MB from Hugging Face`
                  : "Connecting to Hugging Face…"}</small>
              </div>
              {retry ? <button onClick={() => download(retry)}>Retry</button>
                : <progress aria-label="Speech files" value={progress?.[0]} max={progress?.[1]} />}
            </div>
          )}
          {page === 0 && (
            <>
              {text && (
                <div className="draft">
                  <div className="line">
                    Local draft
                    <button onClick={() => write("")}>
                      <Trash2 size={15} />
                      Clear
                    </button>
                  </div>
                  <DraftText key={text} text={text} learn={(rule) => {
                    update({ replacements: [prefs.replacements.trimEnd(), rule].filter(Boolean).join("\n") });
                    go(2);
                    say("Review your replacement and save changes");
                  }} />
                </div>
              )}
              {latency !== undefined && (
                <small>Finalization took {latency} ms on this device.</small>
              )}
              <div className="console">
                <div className="line">
                  <span>
                    {active
                      ? label
                      : !ready
                        ? "Set up dictation"
                        : prefs.enabled
                          ? "Ready to dictate"
                          : "Try your microphone"}
                  </span>
                  <Waveform active={listening} />
                </div>
                {system !== "wayland" && (
                  <div className="keys">
                    {keys.map((k, i) => (
                      <kbd key={i}>{k}</kbd>
                    ))}
                  </div>
                )}
                <p>
                  {active
                    ? listening
                      ? "Speak now. Stop when you finish."
                      : phase === "finishing"
                        ? "Finalizing on this device…"
                        : "Wait for Listening before speaking."
                    : !ready
                      ? "Choose a language pack to get started."
                      : prefs.enabled
                        ? prefs.hold
                          ? "Hold in a supported text field. Release to insert."
                          : "Press in a supported text field. Press again to insert."
                        : system === "wayland"
                          ? "Use Record here, then copy your draft into another app."
                          : "Enable the shortcut below to dictate into other apps."}
                </p>
                <button
                  disabled={saving || (!active && dirty)}
                  onClick={!ready && !active ? () => go(1) : record}
                >
                  {active ? (
                    <Square size={16} />
                  ) : ready ? (
                    <Mic size={18} />
                  ) : (
                    <Languages size={18} />
                  )}
                  {active
                    ? "Stop recording"
                    : ready
                      ? "Record here"
                      : "Choose language"}
                </button>
              </div>
              {ready && !prefs.enabled && system !== "wayland" && (
                <div className="row">
                  <div>
                    <strong>Global shortcut</strong>
                    <small>
                      The shortcut starts your microphone in supported text
                      fields.
                    </small>
                  </div>
                  <button
                    className="primary"
                    disabled={saving || active}
                    onClick={() => apply({ ...prefs, enabled: true })}
                  >
                    Enable
                  </button>
                </div>
              )}
              <div className="row">
                <div>
                  <strong>Language</strong>
                  <small>One language per recording</small>
                </div>
                {languages.length ? (
                  <select
                    aria-label="Language"
                    value={ready ? prefs.language : ""}
                    onChange={(e) => update({ language: e.target.value })}
                  >
                    {!ready && (
                      <option value="" disabled>
                        Choose an installed language
                      </option>
                    )}
                    {languages}
                  </select>
                ) : (
                  <button onClick={() => go(1)}>
                    View packs <ArrowUpRight size={16} />
                  </button>
                )}
              </div>
              <div className="row">
                <div>
                  <strong>Microphone</strong>
                  <small>
                    {listening && activeInput
                      ? activeInput
                      : prefs.device && devices.includes(prefs.device)
                        ? prefs.device
                        : "System default"}{" "}
                    · 5-second test
                  </small>
                </div>
                <button
                  disabled={active || dirty}
                  onClick={() => invoke("record", { test: true }).catch(error)}
                >
                  <Mic size={16} />
                  Test input
                </button>
              </div>
            </>
          )}
          {page === 1 && (
            <>
              <p>
                Each pack includes the listed languages. Your first download
                also installs the 1.85 MiB speech detector. Downloads come from
                Hugging Face.
              </p>
              {packs.map(([name, codes, size, ok]) => {
                const lang = codes.split(",")[0];
                return (
                  <div className="row" key={codes}>
                    <div>
                      <strong>{name}</strong>
                      <small>
                        {(size / 1048576).toFixed(1)} MiB ·{" "}
                        {codes.split(",").join(", ")}
                      </small>
                    </div>
                    {ok ? (
                      <button
                        onClick={() => {
                          update({ language: lang });
                          go(0);
                        }}
                      >
                        <Check size={16} />
                        Use pack
                      </button>
                    ) : (
                      <button
                        disabled={!!fetching}
                        onClick={() => download(lang)}
                      >
                        <Download size={16} />
                        {fetching === lang ? "Downloading…" : "Get pack"}
                      </button>
                    )}
                  </div>
                );
              })}
            </>
          )}
          {page === 2 && (
            <Vocabulary prefs={prefs} update={update}
              grammarReady={grammarReady} windows={system === "windows"}
              downloading={!!fetching} download={() => download("grammar")} />
          )}
          {page === 3 && (
            <>
              <label>
                Preferred microphone
                <select
                  value={prefs.device}
                  onChange={(e) => update({ device: e.target.value })}
                >
                  <option value="">System default</option>
                  {prefs.device && !devices.includes(prefs.device) && (
                    <option value={prefs.device} disabled>
                      Disconnected · {prefs.device}
                    </option>
                  )}
                  {devices.map((d) => (
                    <option key={d}>{d}</option>
                  ))}
                </select>
              </label>
              <small>
                If your preferred microphone is unavailable, KeyBye uses the
                system default and checks again on the next recording.
              </small>
              <label>
                Reduce background noise
                <input
                  type="checkbox"
                  checked={prefs.noise_reduction}
                  onChange={(e) => update({ noise_reduction: e.target.checked })}
                />
              </label>
              <small>Reduces rumble and quiet background sounds. Turn off if soft words are missed.</small>
              <label>
                Transcription mode
                <select
                  value={prefs.clean_text ? "clean" : "raw"}
                  onChange={(e) => update({ clean_text: e.target.value === "clean" })}
                >
                  <option value="raw">Raw</option>
                  <option value="clean">Clean</option>
                </select>
              </label>
              <small>
                Clean removes English fillers like “um” and simple repeats like
                “the the”. Vocabulary rules and local correction work independently of Clean.
              </small>
              <label>
                Global shortcut
                <input
                  type="checkbox"
                  disabled={system === "wayland"}
                  checked={prefs.enabled}
                  onChange={(e) => update({ enabled: e.target.checked })}
                />
              </label>
              <div className="row">
                Key combination
                <div>
                  <select
                    aria-label="Modifiers"
                    value={keys.slice(0, 2).join("+")}
                    onChange={(e) =>
                      update({ shortcut: e.target.value + "+" + keys[2] })
                    }
                  >
                    {["Ctrl+Alt", "Ctrl+Shift", "Alt+Shift"].map((k) => (
                      <option key={k}>{k}</option>
                    ))}
                  </select>{" "}
                  <select
                    aria-label="Letter"
                    value={keys[2]}
                    onChange={(e) =>
                      update({
                        shortcut:
                          keys.slice(0, 2).join("+") + "+" + e.target.value,
                      })
                    }
                  >
                    {[..."ABCDEFGHIJKLMNOPQRSTUVWXYZ"].map((k) => (
                      <option key={k}>{k}</option>
                    ))}
                  </select>
                </div>
              </div>
              <label>
                Voice note shortcut
                <select
                  disabled={system === "wayland"}
                  value={prefs.note_key}
                  onChange={(e) => update({ note_key: e.target.value })}
                >
                  <option value="">Off</option>
                  {[..."ABCDEFGHIJKLMNOPQRSTUVWXYZ"].map((k) => (
                    <option key={k}>{"Ctrl+Alt+Shift+" + k}</option>
                  ))}
                </select>
              </label>
              <label>
                Recording mode
                <select
                  value={prefs.hold ? "hold" : "toggle"}
                  onChange={(e) => update({ hold: e.target.value === "hold" })}
                >
                  <option value="toggle">Press to toggle</option>
                  <option value="hold">Push to talk</option>
                </select>
              </label>
              <label>
                Start in tray at sign-in
                <input
                  type="checkbox"
                  checked={prefs.startup}
                  onChange={(e) => update({ startup: e.target.checked })}
                />
              </label>
              <p>
                <CircleHelp size={15} /> Closing this window leaves KeyBye in
                the tray. Drag the edge handle to either side of a screen. The
                mic uses your recording mode. Voice note always toggles and
                replaces the last local draft when ready.
              </p>
            </>
          )}
          {page === 4 && (
            <>
              <h2>Microphone access</h2>
              <p>
                {system === "macos"
                  ? "Allow Microphone and Accessibility in System Settings → Privacy & Security."
                  : system === "windows"
                    ? "In Windows Settings, open Privacy & security → Microphone and allow desktop apps."
                    : system === "wayland"
                      ? "Use manual review on Wayland. Check microphone access in system settings."
                      : "Check the selected audio input. Automatic typing requires X11 and AT-SPI."}{" "}
                Recording starts from a button or enabled shortcut. Stop it from
                the indicator or tray.
              </p>
              <h2>What stays local</h2>
              <p>
                Audio is processed in memory. KeyBye saves preferences,
                vocabulary, saved replacements and downloaded packs. It keeps no transcription
                history. Clear any draft before leaving this computer.
              </p>
              <h2>Where text goes</h2>
              <p>
                Automatic typing checks system accessibility information. Use
                “Record here” for manual review. Apps that receive text may sync
                it independently.
              </p>
            </>
          )}
        </div>
        {(dirty || message) && (
          <footer>
            <span role="status">
              {message || (dirty ? "Unsaved changes" : "")}
            </span>
            {dirty && (
              <>
                <button
                  onClick={() => {
                    set(saved);
                    say("");
                  }}
                >
                  Discard
                </button>
                <button
                  className="primary"
                  disabled={active || saving}
                  onClick={() => apply(prefs)}
                >
                  Save changes
                </button>
              </>
            )}
          </footer>
        )}
      </section>
    </main>
  );
}
createRoot(document.getElementById("root")!).render(
  meter ? <Widget /> : <App />,
);
