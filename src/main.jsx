import { useEffect, useState, useRef } from "react";
import { createRoot } from "react-dom/client";
import {
  Aperture,
  Folder,
  Save,
  Undo2,
  Redo2,
  AudioLines,
  Activity,
  Target,
  Sparkles,
  Sun,
  Moon,
  Columns2,
  Download,
} from "lucide-react";
import { Context, useStudio, Button, Select, fmt } from "./ui";
import { Inspector, Explore, System } from "./panels";
import { Graphs } from "./graphs";
import { Editor } from "./viewport";
import { request, subscribe, panel } from "./bridge";
import { translate } from "./locales";
import "./style.css";
function Toolbar({ sides, toggle }) {
  const { s, t, send, file } = useStudio();
  return (
    <header>
      <div className="brand">
        <Aperture size={26} strokeWidth={2.7} />
        <strong>Optica Studio</strong>
      </div>
      <em />
      <Button label={t("open")} icon={Folder} onClick={() => file("open")} />
      <Button label={t("save")} icon={Save} onClick={() => file("json")} />
      <div className="export">
        <Download size={17} />
        <select
          aria-label={t("export")}
          title={t("export")}
          value=""
          onChange={(e) => file(e.target.value)}
        >
          <option disabled value="">
            {t("export")}
          </option>
          <option value="csv">MTF · CSV</option>
          <option value="svg">{t("system")} · SVG</option>
        </select>
      </div>
      <Button
        label={t("undo")}
        icon={Undo2}
        disabled={!s.undo}
        onClick={() => send("undo")}
      />
      <Button
        label={t("redo")}
        icon={Redo2}
        disabled={!s.redo}
        onClick={() => send("redo")}
      />
      <nav>
        {Object.entries({
          design: AudioLines,
          analysis: Activity,
          optimize: Target,
          ai: Sparkles,
        }).map(([k, icon]) => (
          <Button
            key={k}
            label={t(k)}
            active={s.mode === k}
            icon={icon}
            size={19}
            onClick={() => {
              toggle(true);
              send("workspace", { mode: k });
            }}
          >
            <span>{t(k)}</span>
          </Button>
        ))}
      </nav>
      <Button
        label={t("theme")}
        icon={s.view.light ? Moon : Sun}
        onClick={() =>
          send("view", { view: { ...s.view, light: !s.view.light } })
        }
      />
      <em />
      <Select
        label={t("lang")}
        value={s.lang}
        onChange={(lang) => send("locale", { lang })}
      >
        <option value="ja">日本語</option>
        <option value="en">EN</option>
        <option value="zh">简体中文</option>
      </Select>
      <em />
      <Button
        active={!sides}
        icon={Columns2}
        label={t("layout")}
        onClick={() => toggle(!sides)}
      />
    </header>
  );
}
function App() {
  const [s, set] = useState(),
    [message, notify] = useState(""),
    [busy, working] = useState(false),
    [native, setNative] = useState(false),
    [sides, toggle] = useState(true);
  const timer = useRef(),
    sequence = useRef(0);
  const note = (k) => {
    clearTimeout(timer.current);
    notify(k);
    timer.current = setTimeout(() => notify(""), 4300);
  };
  async function refresh() {
    const id = ++sequence.current;
    try {
      const data = await request("snapshot");
      if (id === sequence.current) set(data);
    } catch {
      note("error");
    }
  }
  useEffect(() => {
    const sub = subscribe(refresh);
    window.addEventListener("refresh", refresh);
    refresh();
    return () => {
      sub.then((f) => f());
      window.removeEventListener("refresh", refresh);
    };
  }, []);
  async function execute(cmd, args, long = false) {
    if (long) working(true);
    try {
      const result = await request(cmd, args);
      if (cmd === "file" && result && args.kind !== "open") note("saved");
      else notify("");
      await refresh();
    } catch (err) {
      note(typeof err === "string" ? err : "document");
    } finally {
      if (long) working(false);
    }
  }
  function send(type, params = {}) {
    return execute(
      "dispatch",
      { action: { type, ...params } },
      ["explore", "optimize"].includes(type),
    );
  }
  const file = (kind) => execute("file", { kind });
  useEffect(() => {
    function key(e) {
      if (!(e.metaKey || e.ctrlKey) || e.target.matches("input,textarea"))
        return;
      const k = e.key.toLowerCase();
      if (!["s", "o", "z"].includes(k)) return;
      e.preventDefault();
      if (k === "z") send(e.shiftKey ? "redo" : "undo");
      else file(k === "s" ? "json" : "open");
    }
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, []);
  useEffect(() => {
    if (s) document.documentElement.lang = s.lang;
  }, [s?.lang]);
  useEffect(() => {
    function lockPanelSwipe(event) {
      if (event.ctrlKey || event.metaKey || !(event.target instanceof Element))
        return;
      const target = event.target;
      if (target.matches("textarea:focus")) return;
      if (target.closest("header, .tools, aside, .graphs")) {
        event.preventDefault();
      }
    }
    // Trackpad swipes are wheel events in the desktop WebView.
    document.addEventListener("wheel", lockPanelSwipe, { passive: false });
    return () => document.removeEventListener("wheel", lockPanelSwipe);
  }, []);
  if (!s)
    return (
      <div className="loading">
        <Aperture />
        {message ? "Optica Studio · Offline" : "Optica Studio"}
      </div>
    );
  const t = (k) => translate(s.lang, k) ?? translate(s.lang, "error");
  const show = (k) => !s.floating.includes(k);
  const analyzing = s.mode === "analysis",
    exploring = ["ai", "optimize"].includes(s.mode),
    m = s.analysis.metrics;
  const status = busy
    ? "computing"
    : message ||
      (!m.focused
        ? "focusError"
        : m.mechanical_clearance.mount_interference ||
            m.mechanical_clearance.shutter_interference
          ? "mountCollision"
          : !m.passed
            ? "blocked"
            : "ready");
  return (
    <Context.Provider
      value={{
        s,
        t,
        send,
        busy,
        file,
        setting: (field, value) => send("setting", { field, value }),
        detach: (name) => execute("panel", { name, open: !panel }),
      }}
    >
      <div
        className={
          "app " +
          (s.view.light ? "light " : "") +
          (panel ? "popup " : "") +
          (analyzing ? "analysis" : "")
        }
      >
        <svg style={{ position: "absolute", width: 0, height: 0 }}>
          <defs>
            <linearGradient id="lens">
              <stop stopColor="#b0e4ff" />
              <stop offset=".48" stopColor="#123563" />
              <stop offset="1" stopColor="#83ccff" />
            </linearGradient>
          </defs>
        </svg>
        {panel ? (
          {
            system: <System />,
            inspector: <Inspector />,
            analysis: <Graphs />,
          }[panel]
        ) : (
          <>
            <Toolbar {...{ sides, toggle }} />
            <div className="workspace">
              {sides && show("system") && <System />}
              <Editor setNative={setNative} />
              {sides &&
                (exploring ? (
                  <Explore key={s.mode} />
                ) : (
                  show("inspector") && <Inspector />
                ))}
            </div>
            {show("analysis") && <Graphs />}
          </>
        )}
        <footer>
          <div
            className={["ready", "saved"].includes(status) ? "good" : "warn"}
          />
          <span role="status">
            {t(status === "focus" ? "focusError" : status)}
          </span>
          <i />
          {!panel && (
            <>
              <span title={t("power")}>{fmt(m.power)} D</span>
              <span title={t("passed")}>
                {m.passed} / {m.launched}
              </span>
              <span title={t("through")}>
                T {fmt(m.transmission * 100, 1)}%
              </span>
              <em />
              mm
              <em />
              <b>{native ? "GPU · Metal" : "CPU"}</b>
            </>
          )}
        </footer>
      </div>
    </Context.Provider>
  );
}
createRoot(document.getElementById("root")).render(<App />);
