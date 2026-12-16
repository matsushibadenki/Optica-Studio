use optica::{
    studio::{Action, Studio},
    Document, Mount, Opening, ShutterPlane, D, MOUNT_PRESETS,
};
use serde_json::json;

#[test]
fn mount_and_shutter_clip_rays_at_their_own_planes() {
    let mut doc = Document::preset(3);
    let baseline = doc.analyze().metrics;
    let mount = Mount {
        preset: None,
        flange_mm: 20.,
        throat_mm: 2.,
    };
    doc.mount = Some(mount);
    doc.validate().unwrap();
    let mounted = doc.analyze().metrics;
    assert!(mounted.mount_blocked > 0 && mounted.passed < baseline.passed);
    assert_eq!(mounted.shutter_blocked, 0);
    assert!(!mounted.mechanical_clearance.mount_interference);
    assert!(doc.trace(0., 8., 0., D, false).is_none());

    doc.mount = None;
    doc.shutter.plane = Some(ShutterPlane {
        distance_mm: 20.,
        opening: Opening::Rectangle {
            width_mm: 8.,
            height_mm: 2.,
        },
    });
    let shuttered = doc.analyze().metrics;
    assert!(shuttered.shutter_blocked > 0 && shuttered.passed < baseline.passed);
    assert_eq!(shuttered.mount_blocked, 0);
    assert_eq!(doc.psf(D), Err("psf_asymmetric".into()));
}

#[test]
fn mechanical_clearance_checks_glass_at_the_flange_and_shutter() {
    let mut doc = Document::preset(3);
    let plane = doc.image() - (doc.length() - 2.);
    doc.mount = Some(Mount {
        preset: None,
        flange_mm: plane,
        throat_mm: 4.,
    });
    doc.shutter.plane = Some(ShutterPlane {
        distance_mm: plane,
        opening: Opening::Circle { diameter_mm: 100. },
    });
    let clearance = doc.analyze().metrics.mechanical_clearance;
    assert!(clearance.mount_interference);
    assert!(clearance.shutter_interference);
    assert!(clearance.rear_protrusion_mm.unwrap() >= 2. - 1e-10);
    doc.mount.as_mut().unwrap().throat_mm = 100.;
    assert!(
        !doc.analyze()
            .metrics
            .mechanical_clearance
            .mount_interference
    );
}

#[test]
fn mount_presets_validate_and_round_trip_with_previous_files() {
    let legacy: Document =
        serde_json::from_str(include_str!("../../../resources/triplet.json")).unwrap();
    assert!(legacy.mount.is_none() && legacy.shutter.plane.is_none());
    for mount in MOUNT_PRESETS {
        let mut doc = legacy.clone();
        doc.mount = Some(Mount {
            preset: Some(mount.id.into()),
            flange_mm: mount.flange_mm,
            throat_mm: mount.throat_mm,
        });
        doc.validate().unwrap();
        assert_eq!(serde_json::from_value::<Document>(json!(doc)).unwrap(), doc);
    }
}

fn drag(id: u32, revision: u64, kind: &str, delta: f64) -> Action {
    serde_json::from_value(json!({
        "type": "drag_lens",
        "edit": {"id": id, "revision": revision, "kind": kind, "delta_mm": delta}
    }))
    .unwrap()
}

#[test]
fn a_position_drag_updates_both_gaps_in_one_undo_step() {
    let mut studio = Studio::default();
    let original = studio.doc.clone();
    studio.dispatch(drag(2, 0, "position", 1.)).unwrap();
    assert_eq!(studio.doc.lenses[0].gap, original.lenses[0].gap + 1.);
    assert_eq!(studio.doc.lenses[1].gap, original.lenses[1].gap - 1.);
    assert_eq!(studio.doc.length(), original.length());
    assert!(studio.dispatch(drag(2, 0, "position", 1.)).is_err());
    studio.dispatch(Action::Undo).unwrap();
    assert_eq!(studio.doc, original);
}

#[test]
fn preview_stays_uncommitted_and_invalid_drags_preserve_geometry() {
    let mut studio = Studio::default();
    let original = studio.doc.clone();
    let normal = studio.scene(800., 380.);
    let Action::DragLens { edit } = drag(1, 0, "position", 0.5) else {
        unreachable!()
    };
    let preview = studio.scene_preview(800., 380., Some(edit));
    assert!(
        (preview.layout.centers[0] - normal.layout.centers[0] - 0.5 * normal.layout.scale).abs()
            < 1e-8
    );
    assert!((preview.layout.centers[1] - normal.layout.centers[1]).abs() < 1e-8);
    assert_eq!(studio.doc, original);
    studio.dispatch(drag(1, 0, "diameter", -2.)).unwrap();
    assert_eq!(
        studio.doc.lenses[0].diameter,
        original.lenses[0].diameter - 2.
    );
    studio.dispatch(drag(1, 1, "thickness", 1.)).unwrap();
    assert_eq!(
        studio.doc.lenses[0].thickness,
        original.lenses[0].thickness + 1.
    );
    let current = studio.doc.clone();
    assert!(studio.dispatch(drag(1, 2, "thickness", -12.)).is_err());
    assert_eq!(studio.doc, current);
}
