import { useEffect, useRef, useState, type PointerEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Mic,
  Square,
  NotebookPen,
  Check,
  LoaderCircle,
  X,
  ArrowUpRight,
  CircleAlert,
} from "lucide-react";
import "./widget.css";

type Bindings = {
  shortcut: string;
  hold: boolean;
  enabled: boolean;
  note_key: string;
};
type Placement = { left: boolean; above: boolean };
type Shape =
  | "handle"
  | "controls"
  | "hint"
  | "live"
  | "problem"
  | "drag"
  | "snap"
  | "reset";
const outcomes: Record<string, string> = {
  inserted: "Text sent",
  note: "Note ready",
  draft: "Draft ready",
  review: "Review draft",
  cancelled: "Cancelled",
  tested: "Mic tested",
};
function advice(error: string) {
  if (/terminal selection/i.test(error))
    return "Clear the terminal selection and try again.";
  if (/protected|password/i.test(error))
    return "Protected field. Choose a public text box.";
  if (/read.only/i.test(error))
    return "Read-only field. Choose an editable one.";
  if (/accessibility/i.test(error))
    return "Allow Accessibility in System Settings.";
  if (/focus|editable/i.test(error))
    return "Click an editable field or use Voice note.";
  if (/pack|model/i.test(error))
    return "Check the installed pack in Languages.";
  if (/no speech/i.test(error)) return "No speech. Check mic and language.";
  if (/capture|input|permission|mic/i.test(error))
    return "Check mic access and input device.";
  return "Open Typeless for details and try again.";
}

export function Waveform({ active }: { active: boolean }) {
  const [levels, set] = useState<number[]>([]);
  useEffect(() => {
    set([]);
    if (!active) return;
    const off = listen<number>("level", ({ payload }) =>
      set((prev) => [...prev.slice(-14), payload]),
    );
    return () => {
      void off.then((f) => f());
    };
  }, [active]);
  return (
    <div className="sound" aria-hidden>
      {Array.from({ length: 15 }, (_, i) => {
        const peak = levels[i + levels.length - 15] ?? 0;
        return (
          <i
            key={i}
            style={{ height: 3 + Math.min(1, Math.sqrt(peak) * 2.7) * 23 }}
          />
        );
      })}
    </div>
  );
}

function Timer() {
  const [seconds, set] = useState(0);
  useEffect(() => {
    const start = performance.now();
    const clock = setInterval(
      () => set(Math.floor((performance.now() - start) / 1000)),
      250,
    );
    return () => clearInterval(clock);
  }, []);
  return (
    <time>
      {Math.floor(seconds / 60)}:{String(seconds % 60).padStart(2, "0")}
    </time>
  );
}

export function Widget() {
  const [prefs, setPrefs] = useState<Bindings>();
  const [manual, setManual] = useState(false);
  const [place, setPlace] = useState<Placement>({ left: false, above: false });
  const [open, expand] = useState(false);
  const [closing, fade] = useState(false);
  const [hint, tip] = useState("");
  const [phase, update] = useState("idle");
  const [origin, source] = useState("");
  const [done, finish] = useState("");
  const [problem, warn] = useState("");
  const [terminal, confirmTerminal] = useState<number>();
  const [dragging, drag] = useState(false);
  const grip = useRef<{ x: number; y: number; moving: boolean } | null>(null);
  const held = useRef<number | null>(null);
  const dock = useRef<HTMLDivElement>(null);
  const busy = useRef(false);
  const leave = useRef<number>(0),
    hover = useRef<number>(0);
  const active = phase !== "idle";
  const review = ["note", "review", "draft"].includes(done);
  const shape: Shape = active
    ? terminal
      ? "problem"
      : "live"
    : problem
      ? "problem"
      : done
        ? "live"
        : dragging
          ? "drag"
          : open
            ? hint
              ? "hint"
              : "controls"
            : "handle";
  const current = useRef<Shape>("handle");
  function layout(next: Shape) {
    current.current = next;
    return invoke<Placement>("widget_layout", { shape: next })
      .then((p) => {
        if (current.current === next) setPlace(p);
      })
      .catch((e) => warn(String(e)));
  }
  function clearHint() {
    clearTimeout(hover.current);
    tip("");
  }
  function collapse() {
    clearTimeout(leave.current);
    clearHint();
    expand(false);
    fade(false);
    finish("");
    warn("");
    confirmTerminal(undefined);
  }
  useEffect(() => {
    const refresh = () =>
      invoke<Bindings>("preferences")
        .then(setPrefs)
        .catch((e) => warn(String(e)));
    void refresh();
    void invoke<string>("desktop_env").then((env) =>
      setManual(env === "wayland"),
    );
    const events = [
      listen("bindings-changed", refresh),
      listen("reset-dock", () => {
        const next = current.current;
        void layout("reset").then(() => layout(next));
      }),
      listen<string>("origin", (e) => source(e.payload)),
      listen<number>("terminal-confirm", (e) => confirmTerminal(e.payload)),
      listen<string>("phase", (e) => {
        if (e.payload === "idle") return;
        collapse();
        update(e.payload);
      }),
      listen<string>("complete", (e) => {
        collapse();
        update("idle");
        finish(e.payload);
      }),
      listen<string>("problem", (e) => {
        collapse();
        update("idle");
        warn(e.payload);
      }),
    ];
    return () => {
      events.forEach((p) => void p.then((off) => off()));
      clearTimeout(hover.current);
      clearTimeout(leave.current);
    };
  }, []);
  useEffect(() => {
    void layout(shape);
  }, [shape]);
  useEffect(() => {
    if (!done && !problem) return;
    const id = setTimeout(collapse, problem || review ? 8500 : 950);
    return () => clearTimeout(id);
  }, [done, problem, review]);
  const stop = () => invoke("stop").catch((e) => warn(String(e)));
  const answer = (insert: boolean) =>
    invoke("terminal_response", { id: terminal, insert }).catch((e) =>
      warn(String(e)),
    );
  function start(note: boolean) {
    clearHint();
    void invoke("widget_start", { note }).catch((e) => warn(String(e)));
  }
  function pointerMove(e: PointerEvent) {
    const p = grip.current;
    if (!p || busy.current) return;
    if (!p.moving) {
      if (Math.hypot(e.screenX - p.x, e.screenY - p.y) < 4) return;
      p.moving = true;
      clearHint();
      drag(true);
      return;
    }
    if (manual) return;
    busy.current = true;
    requestAnimationFrame(() => {
      if (!grip.current?.moving) {
        busy.current = false;
        return;
      }
      void layout("drag").finally(() => {
        busy.current = false;
      });
    });
  }
  function release(e: PointerEvent) {
    if (held.current === e.pointerId) {
      held.current = null;
      void stop();
    }
    if (!grip.current) return;
    const moved = grip.current.moving;
    grip.current = null;
    if (moved)
      void layout("snap").then(() => {
        drag(false);
        expand(false);
      });
    else expand(true);
  }
  function enter() {
    clearTimeout(leave.current);
    fade(false);
    if (!active && !done && !problem && !dragging) expand(true);
  }
  function exit() {
    if (grip.current || active || done || problem) return;
    clearHint();
    clearTimeout(leave.current);
    leave.current = window.setTimeout(() => {
      fade(true);
      leave.current = window.setTimeout(() => {
        expand(false);
        fade(false);
      }, 145);
    }, 170);
  }
  function showHint(which: string) {
    clearHint();
    hover.current = window.setTimeout(() => tip(which), 300);
  }
  const hold = !!prefs?.hold;
  const key =
    hint === "note" ? prefs?.note_key : prefs?.enabled ? prefs.shortcut : "";
  const show = () => {
    collapse();
    void invoke("widget_open");
  };
  return (
    <div
      ref={dock}
      className={[
        "dock",
        place.left ? "west" : "east",
        place.above ? "above" : "",
        closing ? "leaving" : "",
        shape,
      ].join(" ")}
      onPointerEnter={enter}
      onPointerLeave={exit}
      onPointerMove={pointerMove}
      onPointerUp={release}
      onLostPointerCapture={release}
      onPointerCancel={release}
      onMouseDown={(e) => e.preventDefault()}
      onContextMenu={(e) => e.preventDefault()}
    >
      <div className="rail">
        <div className="puck">
          {terminal ? (
            <div className="dock-error" role="status">
              <CircleAlert size={16} />
              <div>
                <strong>Insert into terminal?</strong>
                <div>
                  Check it isn’t a password prompt. Enter stays untouched.
                </div>
                <button onClick={() => answer(true)}>Insert</button>
                <button onClick={() => answer(false)}>Keep draft</button>
              </div>
            </div>
          ) : active ? (
            <div className="dock-live">
              {phase === "listening" ? (
                <>
                  {origin === "note" ? (
                    <NotebookPen size={16} />
                  ) : (
                    <span className="rec-dot" />
                  )}
                  <Waveform active />
                  <Timer />
                </>
              ) : (
                <span role="status" className="progress">
                  <LoaderCircle size={18} />
                  {phase === "finishing"
                    ? "Transcribing"
                    : phase === "opening"
                      ? "Opening mic"
                      : "Preparing"}
                </span>
              )}
              {phase !== "finishing" && (
                <button
                  aria-label="Stop recording"
                  className="end"
                  onClick={stop}
                >
                  <Square size={13} fill="currentColor" />
                </button>
              )}
            </div>
          ) : problem ? (
            <div className="dock-error" role="alert">
              <CircleAlert size={16} />
              <div>
                <strong>Couldn’t dictate</strong>
                <div>{advice(problem)}</div>
                <button onClick={show}>
                  Open Typeless <ArrowUpRight size={13} />
                </button>
              </div>
              <button aria-label="Dismiss" onClick={collapse}>
                <X size={15} />
              </button>
            </div>
          ) : done ? (
            <div className="dock-live" role="status">
              <Check size={18} />
              {outcomes[done]}
              {review && (
                <button onClick={show}>
                  Open <ArrowUpRight size={14} />
                </button>
              )}
            </div>
          ) : (
            <>
              {open && !dragging && (
                <div className="actions">
                  <button
                    className="dictate"
                    aria-label={hold ? "Hold to dictate" : "Dictate"}
                    onPointerEnter={() => showHint("mic")}
                    onPointerLeave={clearHint}
                    onPointerDown={(e) => {
                      if (hold && e.button === 0) {
                        held.current = e.pointerId;
                        dock.current?.setPointerCapture(e.pointerId);
                        start(false);
                      }
                    }}
                    onClick={() => {
                      if (!hold) start(false);
                    }}
                  >
                    <Mic size={20} />
                  </button>
                  <button
                    aria-label="Voice note"
                    onPointerEnter={() => showHint("note")}
                    onPointerLeave={clearHint}
                    onClick={() => start(true)}
                  >
                    <NotebookPen size={19} />
                  </button>
                </div>
              )}
              <div
                className="grip"
                aria-label="Drag to dock on either edge"
                onPointerDown={(e) => {
                  if (e.button !== 0) return;
                  clearTimeout(leave.current);
                  grip.current = { x: e.screenX, y: e.screenY, moving: false };
                  dock.current?.setPointerCapture(e.pointerId);
                }}
              >
                <i />
                <i />
                <i />
              </div>
            </>
          )}
        </div>
      </div>
      {shape === "hint" && (
        <div role="tooltip">
          {hint === "note"
            ? "Voice note"
            : manual
              ? "Local draft"
              : hold
                ? "Hold to dictate"
                : "Dictate"}
          <span>
            {key ||
              (hint === "note"
                ? "Click to record"
                : hold
                  ? "Hold mic"
                  : "Click to start")}
          </span>
        </div>
      )}
    </div>
  );
}
