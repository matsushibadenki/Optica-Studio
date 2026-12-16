use optica::{
    studio::{Action, Studio},
    Aperture, Document, ImagePlane, Shutter, D,
};
use serde_json::json;

#[test]
fn stop_clips_rays_and_preserves_the_optical_path_for_surviving_rays() {
    let mut doc = Document::preset(3);
    let clear = doc.trace(0., 1., 0., D, true).unwrap();
    for after_lens in [None, Some(1)] {
        doc.aperture = Some(Aperture {
            diameter_mm: 7.,
            after_lens,
        });
        doc.validate().unwrap();
        assert!(doc.trace(0., 6., 0., D, false).is_none());
        let stopped = doc.trace(0., 1., 0., D, true).unwrap();
        assert_eq!(stopped.points.len(), clear.points.len() + 1);
        assert!((stopped.optical_path - clear.optical_path).abs() < 1e-10);
        assert!(doc.analyze().metrics.f_number > 5.);
    }
    doc.aperture.as_mut().unwrap().after_lens = Some(3);
    assert_eq!(doc.validate(), Err("stop_gap".into()));
}

#[test]
fn image_plane_changes_ray_coverage_at_the_same_field() {
    let mut doc = Document::preset(3);
    doc.field_deg = 12.;
    let full = doc.analyze();
    assert!(full.metrics.captured > 0);
    doc.image_plane = ImagePlane::MicroFourThirds;
    let smaller = doc.analyze();
    assert_eq!(smaller.metrics.passed, full.metrics.passed);
    assert!(smaller.metrics.captured < full.metrics.captured);
    assert_eq!(smaller.mtf, full.mtf);
    assert!(smaller.metrics.image_field_deg.unwrap()[0] < full.metrics.image_field_deg.unwrap()[0]);
    assert_eq!(ImagePlane::ApsC.size(), [23.5, 15.7]);
    assert_eq!(ImagePlane::LargeFormat4x5.size(), [120., 95.]);
}

#[test]
fn shutter_time_updates_ev_by_stops() {
    let mut doc = Document::preset(3);
    let before = doc.analyze();
    doc.shutter.exposure_s *= 0.5;
    let after = doc.analyze();
    assert!(
        (after.metrics.exposure_ev.unwrap() - before.metrics.exposure_ev.unwrap() - 1.).abs()
            < 1e-12
    );
    assert_eq!(before.mtf, after.mtf);
    doc.shutter.exposure_s = 0.;
    assert!(doc.validate().is_err());
}

#[test]
fn camera_settings_round_trip_with_legacy_defaults_and_undo() {
    let legacy: Document =
        serde_json::from_str(include_str!("../../../resources/triplet.json")).unwrap();
    assert_eq!(legacy.image_plane, ImagePlane::FullFrame);
    assert_eq!(legacy.shutter, Shutter::default());
    assert!(legacy.aperture.is_none());
    let mut studio = Studio::default();
    for (field, value) in [
        ("aperture", json!({"diameter_mm":11., "after_lens":1})),
        ("shutter", json!({"exposure_s":0.002})),
        (
            "image_plane",
            json!({"format":"custom", "width_mm":125., "height_mm":100.}),
        ),
    ] {
        studio
            .dispatch(Action::Setting {
                field: field.into(),
                value,
            })
            .unwrap();
    }
    let mut restored = Studio::restore(&studio.session().unwrap()).unwrap();
    assert_eq!(restored.doc, studio.doc);
    restored.dispatch(Action::Undo).unwrap();
    assert_eq!(restored.doc.image_plane, ImagePlane::FullFrame);
    assert_eq!(restored.doc.shutter.exposure_s, 0.002);
    assert_eq!(restored.doc.aperture.unwrap().after_lens, Some(1));
}
