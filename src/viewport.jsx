import { useLayoutEffect, useState } from "react";
import { ZoomIn, ZoomOut, Maximize, Focus } from "lucide-react";
import { request, desktop } from "./bridge";
import { Button, useStudio, useSize, Select, fmt, pad } from "./ui";
function Viewport({ setNative }) {
  const { s, t, send } = useStudio(),
    [ref, rect] = useSize();
  const [data, set] = useState();
  const viewKey = JSON.stringify(s.view);
  useLayoutEffect(() => {
    if (!rect || rect.w < 1 || rect.h < 1) return;
    let stale = false;
    request("draw", { ...rect, viewport: window.innerHeight }).then(
      ({ native, layout }) => {
        if (stale) return;
        const url = desktop
          ? (navigator.userAgent.includes("Windows")
              ? "http://scene.localhost"
              : "scene://localhost") +
            "/" +
            rect.w +
            "/" +
            rect.h +
            "?t=" +
            Date.now()
          : "/__studio/scene?w=" + rect.w + "&h=" + rect.h + "&t=" + Date.now();
        setNative(native);
        set({ native, layout, url });
      },
    );
    return () => {
      stale = true;
    };
  }, [rect, s.selected, s.revision, viewKey, setNative]);
  const { centers, origin, scale } = data?.layout ?? {
    centers: [],
    origin: 0,
    scale: 1,
  };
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
      <div className="scene" ref={ref}>
        {data && !data.native && (
          <img draggable={false} src={data.url} alt={t("system")} />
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
