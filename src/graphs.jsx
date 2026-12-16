import { memo, useState } from "react";
import {
  Activity,
  ScatterChart,
  ChartSpline,
  Expand,
  Shrink,
  Info,
} from "lucide-react";
import { Button, Detach, useStudio, useSize, waves, colors, fmt } from "./ui";
const ticks = (n) => Array.from({ length: n + 1 }, (_, i) => i / n);
const pretty = (n) => +n.toPrecision(3);
function Grid({ x, y, w, h, n = 5, m = 5, xt, yt }) {
  return (
    <g className="ticks">
      {ticks(n).map((f) => (
        <g key={f}>
          <path d={`M${x + w * f},${y}v${h}`} />
          <text x={x + w * f} y={y + h + 14}>
            {xt(f)}
          </text>
        </g>
      ))}
      {ticks(m).map((f) => (
        <g key={f}>
          <path d={`M${x},${y + h * f}h${w}`} />
          <text x={x - 6} textAnchor="end" y={y + h * f + 3}>
            {yt(f)}
          </text>
        </g>
      ))}
      <rect x={x} y={y} width={w} height={h} />
    </g>
  );
}
function Plot({ type, W, H, a, enabled, t, psf }) {
  const x = type === "color" ? 51 : 44,
    y = 14,
    w = W - x - 23,
    h = H - y - 40;
  const axis = (xLabel, yLabel) => (
    <>
      <text x={x + w / 2} y={H - 6}>
        {xLabel}
      </text>
      <text transform={`translate(12 ${y + h / 2}) rotate(-90)`}>{yLabel}</text>
    </>
  );
  if (type === "psf") {
    const max = Math.max(1e-10, ...psf.map((p) => p[1]));
    return (
      <>
        <Grid
          {...{ x, y, w, h }}
          xt={(f) => pretty(f * psf.at(-1)[0])}
          yt={(f) => pretty((1 - f) * max)}
        />
        {axis("r (µm)", "I / I₀")}
        <polyline
          stroke={colors[1]}
          strokeWidth="1.75"
          fill="none"
          points={psf
            .map(([, v], j) =>
              [x + (w * j) / (psf.length - 1), y + h * (1 - v / max)].join(","),
            )
            .join(" ")}
        />
      </>
    );
  }
  if (type === "mtf")
    return (
      <>
        <Grid
          {...{ x, y, w, h }}
          xt={(f) => pretty(f * a.limit)}
          yt={(f) => fmt(1 - f, 1)}
        />
        {axis(t("frequency") + " (lp/mm)", "MTF")}
        {a.mtf.map((line, j) => (
          <polyline
            key={j}
            points={line
              .map((v, i) =>
                [x + (w * i) / (line.length - 1), y + h * (1 - v)].join(","),
              )
              .join(" ")}
            stroke={colors[j]}
            fill="none"
            strokeWidth="1.65"
          />
        ))}
        {waves.map(
          (v, j) =>
            enabled[j] && (
              <g
                key={j}
                transform={`translate(${x + w - 80} ${y + 12 + j * 14})`}
              >
                <path d="M0 -3h16" stroke={colors[j]} strokeWidth={2} />
                <text x={21} textAnchor="start">
                  {v} nm
                </text>
              </g>
            ),
        )}
      </>
    );
  if (type === "color") {
    const extent =
      Math.max(0.0001, ...a.chromatic.map((v) => Math.abs(v[0]))) * 1.04;
    return (
      <>
        <defs>
          <linearGradient id="spectrum" x1="0" x2="0" y1="1" y2="0">
            <stop stopColor="#406bff" />
            <stop offset=".27" stopColor="#22cdfc" />
            <stop offset=".46" stopColor="#5bea56" />
            <stop offset=".66" stopColor="#ffdb25" />
            <stop offset="1" stopColor="#ff3849" />
          </linearGradient>
        </defs>
        <Grid
          {...{ x, y, w, h }}
          n={4}
          m={6}
          xt={(f) => pretty((2 * f - 1) * extent)}
          yt={(f) => Math.round(660 - 180 * f)}
        />
        {axis("Δz (mm)", t("wave") + " (nm)")}
        <path
          d={`M${x + w / 2} ${y}v${h}`}
          stroke="currentColor"
          strokeDasharray="6 5"
        />
        <polyline
          stroke="url(#spectrum)"
          strokeWidth={2.2}
          fill="none"
          points={a.chromatic
            .map(([dz, nm]) =>
              [
                x + w / 2 + (w * dz) / (2 * extent),
                y + (h * (660 - nm)) / 180,
              ].join(","),
            )
            .join(" ")}
        />
      </>
    );
  }
  const extent = Math.max(
    1,
    ...a.spots.flatMap((s) =>
      s.dots.flatMap(([, x, y]) => [Math.abs(x), Math.abs(y)]),
    ),
  );
  const scale =
    Math.ceil(extent / Math.pow(10, Math.floor(Math.log10(extent)))) *
    Math.pow(10, Math.floor(Math.log10(extent)));
  const size = Math.min((W - 15) / 3 - 33, H - 75),
    top = (H - size) / 2 - 7;
  return (
    <>
      {a.spots.map((spot, i) => {
        const cx = ((W - 12) * (i + 0.5)) / 3 + 14,
          cy = top + size / 2;
        return (
          <g key={i}>
            <text x={cx} y={top - 10}>
              {fmt(spot.angle, 2)}°
            </text>
            <Grid
              x={cx - size / 2}
              y={top}
              w={size}
              h={size}
              n={2}
              m={2}
              xt={(f) => pretty((2 * f - 1) * scale)}
              yt={(f) => pretty((1 - 2 * f) * scale)}
            />
            {spot.dots.map(([j, x, y], k) => (
              <circle
                key={k}
                cx={cx + (size * x) / (2 * scale)}
                cy={cy - (size * y) / (2 * scale)}
                r={Math.max(0.78, size / 130)}
                fill={colors[j]}
                opacity=".82"
              />
            ))}
            <text x={cx} y={top + size + 28}>
              x (µm)
            </text>
          </g>
        );
      })}
      <text transform={`translate(11 ${top + size / 2}) rotate(-90)`}>
        y (µm)
      </text>
      {waves.map(
        (v, j) =>
          enabled[j] && (
            <g
              key={j}
              transform={`translate(${W / 2 + (j - 1) * Math.min(W / 3, 96)} ${H - 7})`}
            >
              <circle cx={-28} cy={-3} r={4} fill={colors[j]} />
              <text x={7}>{v} nm</text>
            </g>
          ),
      )}
    </>
  );
}
const Graph = memo(function Graph({ type, expanded, expand }) {
  const { t, s } = useStudio(),
    [ref, r] = useSize(),
    Icon = { mtf: Activity, spot: ScatterChart, color: ChartSpline }[type];
  const [wave, toggle] = useState(false);
  const canSwitch = s.mode === "analysis" && type === "mtf" && s.psf;
  const current = canSwitch && wave ? "psf" : type;
  return (
    <div className="graph">
      <h3>
        <Icon size={18} />
        {t(current)}
        <span title={t(current + "Info")}>
          <Info size={13} />
        </span>
        <i />
        {canSwitch && (
          <button className="mini" onClick={() => toggle(!wave)}>
            {wave ? "MTF" : "PSF"}
          </button>
        )}
        <Button
          label={t(expanded ? "close" : "expand")}
          icon={expanded ? Shrink : Expand}
          size={14}
          onClick={expand}
        />
        {(type === "color" || expanded) && <Detach name="analysis" />}
      </h3>
      <div ref={ref} className="plot">
        {r && r.h > 85 && (
          <svg
            width="100%"
            height="100%"
            viewBox={`0 0 ${Math.max(305, r.w)} ${Math.max(168, r.h)}`}
          >
            <Plot
              type={current}
              psf={s.psf}
              W={Math.max(305, r.w)}
              H={Math.max(168, r.h)}
              a={s.analysis}
              enabled={s.doc.enabled}
              t={t}
            />
          </svg>
        )}
      </div>
    </div>
  );
});
export function Graphs() {
  const [full, show] = useState("");
  const { t } = useStudio();
  return (
    <div
      className="graphs"
      tabIndex={0}
      role="region"
      aria-label={t("analysis")}
    >
      {["mtf", "spot", "color"]
        .filter((k) => !full || k === full)
        .map((type) => (
          <Graph
            key={type}
            type={type}
            expanded={!!full}
            expand={() => show(full ? "" : type)}
          />
        ))}
    </div>
  );
}
