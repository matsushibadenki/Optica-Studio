import { useState } from "react";
import {
  Plus,
  GripVertical,
  Infinity as InfinityIcon,
  ChevronRight,
  Trash2,
  Info,
  Play,
  Sparkles,
  PenLine,
} from "lucide-react";
import { CameraTabs, CameraControls } from "./camera";
import {
  Button,
  Detach,
  NumberField,
  Section,
  Select,
  useStudio,
  colors,
  waves,
  fmt,
  pad,
} from "./ui";
function LensIcon({ lens }) {
  const a = lens.front.radius,
    b = lens.rear.radius;
  return (
    <svg className="lens-icon" viewBox="0 0 24 36" width="23" height="32">
      <path
        d={`M${a > 0 ? 10 : 4} 2 Q${!a ? 4 : a > 0 ? -2 : 14} 18 ${a > 0 ? 10 : 4} 34 H${b < 0 ? 14 : 20} Q${!b ? 20 : b < 0 ? 26 : 10} 18 ${b < 0 ? 14 : 20} 2Z`}
        fill="url(#lens)"
        stroke="currentColor"
        strokeWidth="1.15"
      />
    </svg>
  );
}
export function System() {
  const { s, t, send, setting } = useStudio(),
    d = s.doc;
  const [rename, setRename] = useState(false);
  const namedSnippet = s.snippets.find((snippet) => snippet.name === d.name);
  return (
    <aside>
      <h3>
        {t("system")}
        <i />
        <Button
          label={t("add")}
          icon={Plus}
          disabled={d.lenses.length >= 12}
          onClick={() => send("add")}
        />
        <Detach name="system" />
      </h3>
      <div className="inset row">
        {rename ? (
          <input
            className="name"
            autoFocus
            defaultValue={d.name}
            onBlur={(e) => {
              setting("name", e.target.value);
              setRename(false);
            }}
            onKeyDown={(e) => {
              if (e.key === "Enter") e.target.blur();
              if (e.key === "Escape") {
                e.target.value = d.name;
                e.target.blur();
              }
            }}
          />
        ) : (
          <Select
            label={t("presets")}
            value=""
            onChange={(value) =>
              s.snippets.some((snippet) => snippet.id === value)
                ? send("load_snippet", { id: value })
                : send("preset", { count: +value })
            }
          >
            <option disabled value="" title={d.name}>
              {namedSnippet ? t(namedSnippet.id) : d.name}
            </option>
            <optgroup label={t("basicPresets")}>
              {["Classic Singlet", "Air Doublet", "Studio Triplet"].map(
                (v, i) => (
                  <option value={i + 1} key={v}>
                    {v}
                  </option>
                ),
              )}
            </optgroup>
            <optgroup label={t("historicSnippets")}>
              {s.snippets.map(({ id, patent }) => (
                <option value={id} key={id} title={patent}>
                  {t(id)}
                </option>
              ))}
            </optgroup>
          </Select>
        )}
        <Button
          label={t("rename")}
          icon={PenLine}
          size={14}
          onClick={() => setRename(true)}
        />
      </div>
      <div
        className="panel-body"
        tabIndex={0}
        role="region"
        aria-label={t("system")}
      >
        <div className="tree">
          <div className="fixed">
            <InfinityIcon size={18} />
            {t("object")}
          </div>
          {d.lenses.map((l, i) => (
            <button
              key={l.id}
              draggable
              onDragStart={(e) => e.dataTransfer.setData("text/plain", i)}
              onDragOver={(e) => e.preventDefault()}
              onDrop={(e) => {
                e.preventDefault();
                send("move", {
                  index: +e.dataTransfer.getData("text/plain"),
                  to: i,
                });
              }}
              className={!s.camera_panel && s.selected === i ? "chosen" : ""}
              onClick={() => send("select", { index: i })}
            >
              <GripVertical size={14} aria-label={t("move")} />
              <LensIcon lens={l} />
              <b>
                {t("lens")} {pad(i)}
                <span>{l.glass}</span>
              </b>
              <i />
              {!s.camera_panel && s.selected === i && (
                <ChevronRight size={15} />
              )}
            </button>
          ))}
          <button
            className={`image-link ${s.camera_panel === "image" ? "chosen" : ""}`}
            onClick={() => send("inspect_camera", { panel: "image" })}
          >
            <span className="sensor" />
            {t("image")}
          </button>
        </div>
        <div className="inset">
          <Section title={t("waves")}>
            {waves.map((w, i) => (
              <label className="wave" key={w}>
                <input
                  type="checkbox"
                  checked={d.enabled[i]}
                  onChange={() =>
                    setting(
                      "enabled",
                      d.enabled.map((v, j) => (j === i ? !v : v)),
                    )
                  }
                />
                {w} nm
                <i />
                <span style={{ background: colors[i] }} />
              </label>
            ))}
          </Section>
          <NumberField
            label={t("angle")}
            value={d.field_deg}
            unit="°"
            onChange={(v) => setting("field_deg", v)}
          />
          <NumberField
            label={t("pupil")}
            value={d.pupil_mm}
            precision={2}
            onChange={(v) => setting("pupil_mm", v)}
          />
        </div>
      </div>
    </aside>
  );
}
export function Inspector() {
  const { s, t, send } = useStudio(),
    d = s.doc,
    l = d.lenses[s.selected],
    material = s.catalog.find((g) => g.name === l.glass);
  const edit = (field, value) => send("edit", { id: l.id, field, value });
  return (
    <aside>
      <h3>
        {t("inspector")}
        <i />
        {!s.camera_panel && (
          <Button
            icon={Trash2}
            label={t("remove")}
            size={15}
            disabled={d.lenses.length < 2}
            onClick={() => send("remove")}
          />
        )}
        <Detach name="inspector" />
      </h3>
      <div className="inset">
        <CameraTabs />
      </div>
      <div
        className="inset panel-body"
        tabIndex={0}
        role="region"
        aria-label={t("inspector")}
      >
        {s.camera_panel ? (
          <CameraControls key={s.camera_panel} panel={s.camera_panel} />
        ) : (
          <>
            <div className="selectLens">
              <LensIcon lens={l} />
              <Select
                label={t("lens")}
                value={s.selected}
                onChange={(index) => send("select", { index: +index })}
              >
                {d.lenses.map((v, i) => (
                  <option key={v.id} value={i}>
                    {t("lens")} {pad(i)}
                  </option>
                ))}
              </Select>
            </div>
            <Section
              title={t("geometry")}
              extra={
                <Info size={14} aria-label={t("info")}>
                  <title>{t("info")}</title>
                </Info>
              }
            >
              {["front", "rear", "thickness", "diameter", "gap"].map(
                (field) => {
                  const radius = ["front", "rear"].includes(field);
                  if (field === "gap" && s.selected === d.lenses.length - 1)
                    return null;
                  return (
                    <NumberField
                      key={l.id + field}
                      label={t(field)}
                      value={radius ? l[field].radius : l[field]}
                      onChange={(n) =>
                        edit(field + (radius ? "/radius" : ""), n)
                      }
                    />
                  );
                },
              )}
            </Section>
            <Section title={t("glass")}>
              <div className="field">
                {t("glass")}
                <Select
                  label={t("glass")}
                  value={l.glass}
                  onChange={(v) => edit("glass", v)}
                >
                  {s.catalog.map((g) => (
                    <option key={g.name}>{g.name}</option>
                  ))}
                </Select>
              </div>
              <NumberField
                label={t("nd")}
                value={material.nd}
                unit=""
                precision={6}
                disabled
              />
              <NumberField
                label={t("vd")}
                value={material.vd}
                unit=""
                precision={3}
                disabled
              />
            </Section>
            <Section title={t("asphere")} closed>
              {["front", "rear"].flatMap((f, i) =>
                ["conic", "a4"].map((k, j) => (
                  <NumberField
                    key={l.id + f + k}
                    label={t(i ? "second" : "first") + " " + (j ? "A₄" : "k")}
                    value={l[f][k]}
                    unit={j ? "mm⁻³" : ""}
                    step={j ? 1e-7 : 0.1}
                    precision={j ? 9 : 4}
                    onChange={(v) => edit(f + "/" + k, v)}
                  />
                )),
              )}
            </Section>
          </>
        )}
      </div>
    </aside>
  );
}
export function Explore() {
  const { s, t, send, busy } = useStudio(),
    isAI = s.mode === "ai";
  const [target, set] = useState(s.doc.target),
    [prompt, write] = useState(t("example"));
  return (
    <aside className="explore">
      <h3>
        {t(isAI ? "local" : "target")}
        <i />
        <span title={t(isAI ? "promptInfo" : "purpose")}>
          <Info size={16} />
        </span>
      </h3>
      <div
        className="inset panel-body"
        tabIndex={0}
        role="region"
        aria-label={t(s.mode)}
      >
        {isAI ? (
          <textarea
            aria-label={t("ai")}
            value={prompt}
            onChange={(e) => write(e.target.value)}
          />
        ) : (
          <>
            <NumberField
              label={t("efl")}
              precision={2}
              value={target.focal_length}
              onChange={(v) => set({ ...target, focal_length: v })}
            />
            <NumberField
              label={t("fn")}
              precision={2}
              value={target.f_number}
              unit=""
              onChange={(v) => set({ ...target, f_number: v })}
            />
          </>
        )}
        <button
          className="primary"
          disabled={busy}
          onClick={() =>
            isAI ? send("explore", { prompt }) : send("optimize", { target })
          }
        >
          {isAI ? <Sparkles size={15} /> : <Play size={14} />}
          {t(busy ? "computing" : isAI ? "search" : "run")}
        </button>
        {s.candidates.length > 0 && (
          <Section title={t("results")}>
            {s.candidates.map(({ doc, metrics: m }, i) => (
              <article key={i}>
                <b>{doc.name}</b>
                <div>
                  EFL {fmt(m.efl)} mm　ƒ/{fmt(m.f_number)}
                </div>
                <div>RMS {fmt(m.rms)} µm</div>
                <button onClick={() => send("apply", { index: i })}>
                  {t("apply")}
                </button>
              </article>
            ))}
          </Section>
        )}
      </div>
    </aside>
  );
}
