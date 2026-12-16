import { createContext, useContext, useState, useEffect, useRef } from "react";
import { ExternalLink, PanelTopClose, ChevronDown } from "lucide-react";
import { panel } from "./bridge";
export const Context = createContext(null);
export const useStudio = () => useContext(Context);
export const waves = [486.13, 587.56, 656.27];
export const colors = ["#3986ff", "#25d977", "#ff535f"];
export const fmt = (n, p = 2) => (Number.isFinite(n) ? n.toFixed(p) : "—");
export const pad = (i) => String(i + 1).padStart(2, "0");
export function Button({
  icon: Icon,
  label,
  size = 17,
  children,
  active = false,
  ...props
}) {
  return (
    <button
      title={label}
      aria-label={label}
      className={active ? "active" : ""}
      {...props}
    >
      {Icon && <Icon size={size} />}
      {children}
    </button>
  );
}
export function Detach({ name }) {
  const { t, detach } = useStudio();
  return (
    <Button
      icon={panel ? PanelTopClose : ExternalLink}
      size={15}
      label={t(panel ? "dock" : "float")}
      onClick={() => detach(name)}
    />
  );
}
export function NumberField({
  label,
  value,
  unit = "mm",
  precision = 4,
  onChange,
  step = 0.1,
  disabled = false,
}) {
  const [draft, set] = useState(null);
  const escape = useRef(false);
  const commit = (e) => {
    const raw = e.target.value;
    set(null);
    if (
      !escape.current &&
      raw !== "" &&
      Number.isFinite(+raw) &&
      +raw !== value &&
      raw !== fmt(value, precision)
    )
      onChange(+raw);
    escape.current = false;
  };
  return (
    <label className="field">
      <span>{label}</span>
      <div className="number">
        <input
          type="number"
          aria-label={label}
          step={step}
          value={draft ?? fmt(value, precision)}
          disabled={disabled}
          onFocus={(e) => e.target.select()}
          onChange={(e) => set(e.target.value)}
          onBlur={commit}
          onKeyDown={(e) => {
            if (e.key === "Escape") {
              escape.current = true;
              e.target.blur();
            }
            if (e.key === "Enter") e.target.blur();
            if (["ArrowUp", "ArrowDown"].includes(e.key)) {
              e.preventDefault();
              const v = +(
                +(draft ?? value) +
                (e.key === "ArrowUp" ? 1 : -1) * step * (e.shiftKey ? 10 : 1)
              ).toFixed(10);
              set(null);
              onChange(v);
            }
          }}
        />
        <small>{unit}</small>
      </div>
    </label>
  );
}
export function Section({ title, children, closed = false, extra }) {
  const [open, toggle] = useState(!closed);
  return (
    <section>
      <div className="section">
        <button onClick={() => toggle(!open)} aria-expanded={open}>
          {title}
          <ChevronDown
            size={15}
            style={{ transform: open ? "" : "rotate(-90deg)" }}
          />
        </button>
        {extra}
      </div>
      {open && children}
    </section>
  );
}
export function Select({ label, children, value, onChange }) {
  return (
    <div className="select">
      <select
        aria-label={label}
        value={value}
        onChange={(e) => onChange(e.target.value)}
      >
        {children}
      </select>
      <ChevronDown size={14} />
    </div>
  );
}
export function useSize() {
  const ref = useRef();
  const [rect, set] = useState(null);
  useEffect(() => {
    const el = ref.current;
    const resize = () => {
      const { x, y, width: w, height: h } = el.getBoundingClientRect();
      set({ x, y, w, h });
    };
    const observer = new ResizeObserver(resize);
    observer.observe(el);
    window.addEventListener("resize", resize);
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", resize);
    };
  }, []);
  return [ref, rect];
}
