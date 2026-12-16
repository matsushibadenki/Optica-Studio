use optica::{
    studio::{Action, Studio},
    ImagePlane, LENS_SNIPPETS,
};

#[test]
fn every_snippet_is_a_focused_traceable_starting_point() {
    for (snippet, count) in LENS_SNIPPETS.iter().zip([3, 4, 4]) {
        let document = snippet.document().unwrap();
        assert_eq!(document.name, snippet.name);
        assert_eq!(document.lenses.len(), count);
        assert_eq!(document.aperture.as_ref().unwrap().after_lens, Some(2));
        let analysis = document.analyze();
        let metrics = analysis.metrics;
        assert!(metrics.focused, "{}", snippet.id);
        assert!((metrics.efl - document.target.focal_length).abs() < 0.01);
        assert!((metrics.f_number - document.target.f_number).abs() < 0.01);
        assert!(metrics.captured * 10 >= metrics.launched * 9);
        assert!(metrics.rms.is_some_and(|rms| rms.is_finite()));
    }
}

#[test]
fn loading_a_snippet_preserves_the_camera_and_can_be_undone() {
    let mut studio = Studio::default();
    let mut original = studio.doc.clone();
    original.image_plane = ImagePlane::ApsC;
    original.shutter.exposure_s = 1. / 250.;
    studio.commit(original.clone()).unwrap();
    studio
        .dispatch(Action::LoadSnippet {
            id: "tessar".into(),
        })
        .unwrap();
    assert_eq!(studio.doc.image_plane, original.image_plane);
    assert_eq!(studio.doc.shutter, original.shutter);
    assert_eq!(studio.selected, 0);
    let loaded = studio.doc.clone();
    assert!(studio
        .dispatch(Action::LoadSnippet {
            id: "missing".into()
        })
        .is_err());
    assert_eq!(studio.doc, loaded);
    studio.dispatch(Action::Undo).unwrap();
    assert_eq!(studio.doc, original);
}
