import {
  Aperture as ApertureIcon,
  Circle,
  Frame,
  Timer,
  Info,
  Focus,
  Scan,
} from "lucide-react";
import { Button, NumberField, Select, useStudio, fmt, pad } from "./ui";

export function CameraTabs() {
  const { s, t, send } = useStudio();
  return (
    <div className="camera-tabs">
      <Button
        icon={Circle}
        label={t("lens")}
        active={!s.camera_panel}
        aria-pressed={!s.camera_panel}
        onClick={() => send("select", { index: s.selected })}
      />
      {Object.entries({
        aperture: ApertureIcon,
        shutter: Timer,
        mount: Scan,
        image: Frame,
      }).map(([panel, icon]) => (
        <Button
          key={panel}
          icon={icon}
          label={t(panel)}
          active={s.camera_panel === panel}
          aria-pressed={s.camera_panel === panel}
          onClick={() => send("inspect_camera", { panel })}
        />
      ))}
    </div>
  );
}

function Readout({ label, children }) {
  return (
    <div className="field camera-readout">
      <span>{label}</span>
      <output aria-label={label}>{children}</output>
    </div>
  );
}

function Aperture() {
  const { s, t, setting } = useStudio();
  const { aperture, lenses, pupil_mm } = s.doc;
  const metrics = s.analysis.metrics;
  const change = (patch) => setting("aperture", { ...aperture, ...patch });
  return (
    <>
      <label className="camera-toggle">
        <input
          type="checkbox"
          checked={!!aperture}
          onChange={() =>
            setting(
              "aperture",
              aperture ? null : { diameter_mm: pupil_mm, after_lens: null },
            )
          }
        />
        {t("physicalStop")}
      </label>
      {aperture && (
        <>
          <div className="field">
            <span>{t("stopPosition")}</span>
            <Select
              label={t("stopPosition")}
              value={aperture.after_lens ?? ""}
              onChange={(v) => change({ after_lens: v ? +v : null })}
            >
              <option value="">{t("beforeLenses")}</option>
              {lenses.slice(0, -1).map((lens, i) => (
                <option value={lens.id} key={lens.id}>
                  {t("lens")} {pad(i)} → {pad(i + 1)}
                </option>
              ))}
            </Select>
          </div>
          <NumberField
            label={t("opening")}
            value={aperture.diameter_mm}
            precision={2}
            onChange={(v) => change({ diameter_mm: v })}
          />
        </>
      )}
      <Readout label={t("effectivePupil")}>
        {fmt(metrics.effective_pupil_mm)} mm
      </Readout>
      <Readout label={t("fn")}>ƒ/{fmt(metrics.f_number)}</Readout>
    </>
  );
}

const speeds = [
  ...[8000, 4000, 2000, 1000, 500, 250, 125, 60, 30, 15, 8, 4, 2].map((n) => [
    1 / n,
    `1/${n} s`,
  ]),
  ...[1, 2, 4, 8, 15, 30].map((n) => [n, `${n} s`]),
];

function Shutter() {
  const { s, t, setting } = useStudio();
  const shutter = s.doc.shutter;
  const { exposure_s: duration, plane } = shutter;
  const metrics = s.analysis.metrics;
  const [width_mm, height_mm] = metrics.image_size_mm;
  const rectangle = { shape: "rectangle", width_mm, height_mm };
  const change = (patch) => setting("shutter", { ...shutter, ...patch });
  const changePlane = (patch) => change({ plane: { ...plane, ...patch } });
  const changeOpening = (patch) =>
    changePlane({ opening: { ...plane.opening, ...patch } });
  const setDuration = (seconds) => change({ exposure_s: seconds });
  return (
    <>
      <div className="field">
        <span>{t("shutterSpeed")}</span>
        <Select
          label={t("shutterSpeed")}
          value={speeds.some(([v]) => v === duration) ? duration : ""}
          onChange={(v) => setDuration(+v)}
        >
          <option value="" disabled>
            {t("custom")}
          </option>
          {speeds.map(([v, label]) => (
            <option key={v} value={v}>
              {label}
            </option>
          ))}
        </Select>
      </div>
      <NumberField
        label={t("exposureTime")}
        value={duration}
        unit="s"
        step={0.000125}
        precision={8}
        onChange={setDuration}
      />
      <Readout label={t("exposureValue")}>
        {fmt(s.analysis.metrics.exposure_ev, 2)} EV
      </Readout>
      <label className="camera-toggle">
        <input
          type="checkbox"
          checked={!!plane}
          onChange={() =>
            change({
              plane: plane ? null : { distance_mm: 0, opening: rectangle },
            })
          }
        />
        {t("shutterPlane")}
      </label>
      {plane && (
        <>
          <NumberField
            label={t("shutterDistance")}
            value={plane.distance_mm}
            precision={2}
            onChange={(distance_mm) => changePlane({ distance_mm })}
          />
          <div className="field">
            <span>{t("openingShape")}</span>
            <Select
              label={t("openingShape")}
              value={plane.opening.shape}
              onChange={(shape) =>
                changePlane({
                  opening:
                    shape === "rectangle"
                      ? rectangle
                      : { shape, diameter_mm: Math.max(width_mm, height_mm) },
                })
              }
            >
              <option value="rectangle">{t("rectangular")}</option>
              <option value="circle">{t("circular")}</option>
            </Select>
          </div>
          {plane.opening.shape === "circle" ? (
            <NumberField
              label={t("opening")}
              value={plane.opening.diameter_mm}
              precision={2}
              onChange={(diameter_mm) => changeOpening({ diameter_mm })}
            />
          ) : (
            <>
              <NumberField
                label={t("imageWidth")}
                value={plane.opening.width_mm}
                precision={2}
                onChange={(width_mm) => changeOpening({ width_mm })}
              />
              <NumberField
                label={t("imageHeight")}
                value={plane.opening.height_mm}
                precision={2}
                onChange={(height_mm) => changeOpening({ height_mm })}
              />
            </>
          )}
          <Readout label={t("blockedRays")}>{metrics.shutter_blocked}</Readout>
          <Clearance
            collision={metrics.mechanical_clearance.shutter_interference}
          />
        </>
      )}
    </>
  );
}

function Clearance({ collision }) {
  const { t } = useStudio();
  return (
    <Readout label={t("glassClearance")}>
      <span className={collision ? "collision-text" : undefined}>
        {t(collision ? "collision" : "clear")}
      </span>
    </Readout>
  );
}

function Mount() {
  const { s, t, setting } = useStudio();
  const { mount } = s.doc;
  const metrics = s.analysis.metrics;
  const select = (id) => {
    const preset = s.mount_presets.find((p) => p.id === id);
    setting(
      "mount",
      id === "none"
        ? null
        : preset
          ? {
              preset: id,
              flange_mm: preset.flange_mm,
              throat_mm: preset.throat_mm,
            }
          : {
              flange_mm: mount?.flange_mm ?? 20,
              throat_mm: mount?.throat_mm ?? 50,
            },
    );
  };
  const edit = (patch) =>
    setting("mount", { ...mount, ...patch, preset: null });
  return (
    <>
      <div className="field camera-format">
        <span>{t("mountPreset")}</span>
        <Select
          label={t("mountPreset")}
          value={mount ? (mount.preset ?? "custom") : "none"}
          onChange={select}
        >
          <option value="none">{t("noMount")}</option>
          {s.mount_presets.map(({ id, name }) => (
            <option value={id} key={id}>
              {name}
            </option>
          ))}
          <option value="custom">{t("custom")}</option>
        </Select>
      </div>
      {mount && (
        <>
          <NumberField
            label={t("flangeDistance")}
            value={mount.flange_mm}
            precision={2}
            onChange={(flange_mm) => edit({ flange_mm })}
          />
          <NumberField
            label={t("throat")}
            value={mount.throat_mm}
            precision={2}
            onChange={(throat_mm) => edit({ throat_mm })}
          />
          <Readout label={t("rearProtrusion")}>
            {fmt(metrics.mechanical_clearance.rear_protrusion_mm)} mm
          </Readout>
          <Readout label={t("blockedRays")}>{metrics.mount_blocked}</Readout>
          <Clearance
            collision={metrics.mechanical_clearance.mount_interference}
          />
        </>
      )}
    </>
  );
}

function ImagePlane() {
  const { s, t, send, setting } = useStudio();
  const { image_plane, defocus_mm } = s.doc;
  const {
    image_size_mm: [width, height],
    image_field_deg: field,
    captured,
    passed,
  } = s.analysis.metrics;
  const change = (value) => setting("image_plane", value);
  return (
    <>
      <div className="field camera-format">
        <span>{t("imageFormat")}</span>
        <Select
          label={t("imageFormat")}
          value={image_plane.format}
          onChange={(format) =>
            change(
              format === "custom"
                ? { format, width_mm: width, height_mm: height }
                : { format },
            )
          }
        >
          {[
            "full_frame",
            "micro_four_thirds",
            "aps_c",
            "large_format4x5",
            "custom",
          ].map((key) => (
            <option key={key} value={key}>
              {t(key)}
            </option>
          ))}
        </Select>
      </div>
      {image_plane.format === "custom" ? (
        <>
          <NumberField
            label={t("imageWidth")}
            value={width}
            precision={2}
            onChange={(v) => change({ ...image_plane, width_mm: v })}
          />
          <NumberField
            label={t("imageHeight")}
            value={height}
            precision={2}
            onChange={(v) => change({ ...image_plane, height_mm: v })}
          />
        </>
      ) : (
        <Readout label={t("imageSize")}>
          {width} × {height} mm
        </Readout>
      )}
      <Readout label={t("imageDiagonal")}>
        {fmt(Math.hypot(width, height), 1)} mm
      </Readout>
      <Readout label={t("imageFov")}>
        {field ? field.map((angle) => fmt(angle, 1) + "°").join(" × ") : "—"}
      </Readout>
      <Readout label={t("imageRays")}>
        {captured} / {passed}
      </Readout>
      <div className="image-focus">
        <NumberField
          label={t("defocus")}
          step={0.01}
          value={defocus_mm}
          onChange={(n) => setting("defocus_mm", n)}
        />
        <Button icon={Focus} label={t("focus")} onClick={() => send("focus")} />
      </div>
    </>
  );
}

export function CameraControls({ panel }) {
  const { t } = useStudio();
  const Controls = {
    aperture: Aperture,
    shutter: Shutter,
    image: ImagePlane,
    mount: Mount,
  }[panel];
  return (
    <section className="capture-controls" aria-label={t(panel)}>
      <div className="capture-heading">
        <strong>{t(panel)}</strong>
        <span
          tabIndex={0}
          aria-label={t(panel + "Help")}
          title={t(panel + "Help")}
        >
          <Info size={14} />
        </span>
      </div>
      <Controls />
    </section>
  );
}
