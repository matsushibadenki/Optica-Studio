import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { ZoomIn, ZoomOut, Maximize, Focus } from "lucide-react";
import { request, desktop } from "./bridge";
import { Button, useStudio, useSize, Select, fmt, pad } from "./ui";

function handleStyle(layout, kind) {
  const [left, top] = layout[kind];
  if (kind !== "position") return { left, top };
  const xs = layout.outline.map(([x]) => x);
  const ys = layout.outline.map(([, y]) => y);
  const x0 = Math.min(...xs);
  const y0 = Math.min(...ys);
  const width = Math.max(...xs) - x0;
  const height = Math.max(...ys) - y0;
  if (width < 12 || height < 16) return { left, top };
  const path = layout.outline.map(([x, y]) => `${x - x0}px ${y - y0}px`);
  return {
    left: x0,
    top: y0,
    width,
    height,
    transform: "none",
    clipPath: `polygon(${path.join(",")})`,
  };
}

function Viewport({ setNative }) {
  const { s, t, send } = useStudio(),
    [ref, rect] = useSize();
  const [data, set] = useState();
  const [preview, setPreview] = useState(null);
  const drag = useRef(null);
  const frame = useRef(0);
  const viewKey = JSON.stringify(s.view);
  useEffect(() => () => cancelAnimationFrame(frame.current), []);
  useLayoutEffect(() => {
    if (!rect || rect.w < 1 || rect.h < 1) return;
    let stale = false;
    request("draw", {
      spec: { ...rect, viewport: window.innerHeight, preview },
    }).then(({ native, layout }) => {
      if (stale) return;
      const route = navigator.userAgent.includes("Windows")
        ? "http://scene.localhost"
        : "scene://localhost";
      const draftPath = preview
        ? `/${preview.id}/${preview.revision}/${preview.kind}/${preview.delta_mm}`
        : "";
      const query = new URLSearchParams({
        w: rect.w,
        h: rect.h,
        t: Date.now(),
        ...preview,
      });
      const url = desktop
        ? `${route}/${rect.w}/${rect.h}${draftPath}?t=${Date.now()}`
        : "/__studio/scene?" + query;
      setNative(native);
      set({ native, layout, url });
    });
    return () => {
      stale = true;
    };
  }, [rect, s.selected, s.revision, viewKey, setNative, preview]);
  const { centers, origin, scale, handles } = data?.layout ?? {
    centers: [],
    origin: 0,
    scale: 1,
    handles: [],
  };
  function startDrag(event, index, kind) {
    if (event.button !== 0 || drag.current) return;
    event.preventDefault();
    event.currentTarget.focus({ preventScroll: true });
    const edit = {
      id: s.doc.lenses[index].id,
      revision: s.revision,
      kind,
      delta_mm: 0,
    };
    drag.current = {
      edit,
      index,
      scale,
      pointer: event.pointerId,
      x: event.clientX,
      y: event.clientY,
    };
    ref.current.setPointerCapture(event.pointerId);
  }
  function editAt(event) {
    const current = drag.current;
    const delta =
      current.edit.kind === "diameter"
        ? 2 * (current.y - event.clientY)
        : event.clientX - current.x;
    return {
      ...current.edit,
      delta_mm: Math.round((delta / current.scale) * 10000) / 10000,
    };
  }
  function moveDrag(event) {
    if (drag.current?.pointer !== event.pointerId) return;
    const edit = editAt(event);
    drag.current.preview = edit;
    if (!frame.current) {
      frame.current = requestAnimationFrame(() => {
        frame.current = 0;
        setPreview(drag.current?.preview ?? null);
      });
    }
  }
  function finishDrag(event, commit) {
    if (drag.current?.pointer !== event.pointerId) return;
    const { index, x, y } = drag.current;
    const edit = commit && editAt(event);
    drag.current = null;
    cancelAnimationFrame(frame.current);
    frame.current = 0;
    setPreview(null);
    if (!commit) return;
    const moved = Math.abs(
      edit.kind === "diameter" ? event.clientY - y : event.clientX - x,
    );
    if (moved >= 2 && edit.delta_mm !== 0) send("drag_lens", { edit });
    else send("select", { index });
  }
  const step =
    10 ** Math.floor(Math.log10(85 / scale)) *
    ([1, 2, 5, 10].find(
      (v) => v * 10 ** Math.floor(Math.log10(85 / scale)) * scale >= 54,
    ) ?? 10);
  const spacing = scale * step;
  const ids = Array.from(
    { length: Math.ceil((rect?.w ?? 0) / spacing) + 1 },
    (_, i) => i - Math.floor(origin / spacing),
  );
  return (
    <div className="stage">
      <div className="annotations">
        {centers.map((x, i) =>
          i === 0 || x - centers[i - 1] > (rect?.w < 440 ? 38 : 54) ? (
            <button
              key={i}
              className={s.selected === i ? "highlight" : ""}
              style={{ left: x }}
              title={t("lens") + " " + pad(i)}
              onClick={() => send("select", { index: i })}
            >
              {t("lens")} {pad(i)}
            </button>
          ) : null,
        )}
      </div>
      <div
        className="scene"
        ref={ref}
        onPointerMove={moveDrag}
        onPointerUp={(e) => finishDrag(e, true)}
        onPointerCancel={(e) => finishDrag(e, false)}
        onLostPointerCapture={(e) => finishDrag(e, false)}
      >
        {data && !data.native && (
          <img draggable={false} src={data.url} alt={t("system")} />
        )}
        {!s.view.angle &&
          handles.map(
            (layout, index) =>
              s.doc.lenses[index] &&
              (index === (drag.current?.index ?? s.selected)
                ? ["position", "diameter", "thickness"]
                : ["position"]
              ).map((kind) => {
                const [left, top] = layout[kind];
                if (
                  !rect ||
                  left < 0 ||
                  left > rect.w ||
                  top < 0 ||
                  top > rect.h
                )
                  return null;
                const label = `${t("lens")} ${pad(index)} · ${t(kind === "position" ? "dragPosition" : kind)}`;
                return (
                  <button
                    key={s.doc.lenses[index].id + kind}
                    className="lens-handle"
                    data-edit={kind}
                    style={handleStyle(layout, kind)}
                    aria-label={label}
                    title={label}
                    onPointerDown={(event) => startDrag(event, index, kind)}
                    onClick={(event) => {
                      if (event.detail === 0) send("select", { index });
                    }}
                    onKeyDown={(event) => {
                      const directions =
                        kind === "diameter"
                          ? ["ArrowDown", "ArrowUp"]
                          : ["ArrowLeft", "ArrowRight"];
                      const direction = directions.indexOf(event.key);
                      if (direction < 0) return;
                      event.preventDefault();
                      send("drag_lens", {
                        edit: {
                          id: s.doc.lenses[index].id,
                          revision: s.revision,
                          kind,
                          delta_mm:
                            (direction ? 1 : -1) * (event.shiftKey ? 1 : 0.1),
                        },
                      });
                    }}
                  />
                );
              }),
          )}
      </div>
      <div className="ruler">
        {ids.map((i) => (
          <div
            key={i}
            style={{
              left: origin + spacing * i,
              width: spacing,
              backgroundSize: spacing / 10 + "px 5px",
            }}
          >
            <span>{+(i * step).toPrecision(4)}</span>
          </div>
        ))}
        <b>mm</b>
      </div>
    </div>
  );
}
export function Editor({ setNative }) {
  const { s, t, send } = useStudio(),
    v = s.view,
    m = s.analysis.metrics;
  const change = (patch) => send("view", { view: { ...v, ...patch } });
  return (
    <main>
      <div className="tools row">
        <div className="segment">
          <button
            className={!v.angle ? "on" : ""}
            onClick={() => change({ angle: 0 })}
          >
            2D
          </button>
          <button
            className={v.angle ? "on" : ""}
            onClick={() => change({ angle: 32 })}
          >
            3D
          </button>
        </div>
        <em />
        {["grid", "rays"].map((k) => (
          <label key={k}>
            <input
              type="checkbox"
              checked={v[k]}
              onChange={() => change({ [k]: !v[k] })}
            />
            {t(k)}
          </label>
        ))}
        {!!v.angle && (
          <input
            aria-label={t("rotate")}
            type="range"
            min="5"
            max="65"
            value={v.angle}
            onChange={(e) => change({ angle: +e.target.value })}
          />
        )}
        <em />
        <Button
          icon={ZoomOut}
          label={t("zoomOut")}
          disabled={v.zoom <= 0.5}
          onClick={() => change({ zoom: v.zoom - 0.25 })}
        />
        <Select
          value={v.zoom}
          label="Zoom"
          onChange={(zoom) => change({ zoom: +zoom })}
        >
          {[0.5, 0.75, 1, 1.25, 1.5, 1.75, 2].map((z) => (
            <option value={z} key={z}>
              {z * 100}%
            </option>
          ))}
        </Select>
        <Button
          icon={ZoomIn}
          label={t("zoomIn")}
          disabled={v.zoom >= 2}
          onClick={() => change({ zoom: v.zoom + 0.25 })}
        />
        <Button
          icon={Maximize}
          label={t("fit")}
          onClick={() => change({ zoom: 1 })}
        />
        <i />
        <Button icon={Focus} label={t("focus")} onClick={() => send("focus")} />
      </div>
      <Viewport setNative={setNative} />
      <div className="metrics">
        {[
          ["EFL", "efl", m.efl, "mm"],
          ["BFL", "bfl", m.bfl, "mm"],
          ["F/#", "fn", m.f_number, ""],
          ["RMS", "rms", m.rms, "µm"],
        ].map(([k, l, n, u]) => (
          <div key={k} title={t(l)}>
            {k}
            <strong>
              {fmt(n)} {u}
            </strong>
          </div>
        ))}
      </div>
    </main>
  );
}
