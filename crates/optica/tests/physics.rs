use optica::{
    studio::{Action, Studio},
    *,
};
use serde_json::json;

#[test]
fn thick_lens_matches_analytic_result() {
    let d = Document::preset(1);
    let n = Glass::Bk7.index(D);
    let p = (n - 1.) / 50.;
    let f = 1. / (2. * p - 7. * p * p / n);
    let (e, b) = d.paraxial(D);
    assert!((e - f).abs() < 1e-10);
    assert!((b - f * (1. - 7. * p / n)).abs() < 1e-10);
}
#[test]
fn dispersion_catalog() {
    for (g, n, v) in [
        (Glass::Bk7, 1.51680, 64.17),
        (Glass::F2, 1.62005, 36.43),
        (Glass::Sf11, 1.78472, 25.68),
    ] {
        assert!((g.index(D) - n).abs() < 0.00002);
        assert!((g.abbe() - v).abs() < 0.03, "{}", g.abbe());
        assert!(g.index(486.) > g.index(656.));
    }
}
#[test]
fn paraxial_limit_and_mirror_symmetry() {
    for i in 1..=3 {
        let d = Document::preset(i);
        d.validate().unwrap();
        for nm in WAVES {
            let ray = d.trace(0., 0.0001, 0., nm, false).unwrap();
            let focus = ray.p.z - ray.p.y / ray.dir.y * ray.dir.z;
            assert!((focus - d.length() - d.paraxial(nm).1).abs() < 1e-6);
            let a = d.trace(0., 7., 0., nm, true).unwrap();
            let b = d.trace(0., -7., 0., nm, true).unwrap();
            assert!((a.dir.y + b.dir.y).abs() < 1e-12);
            assert!((a.dir.norm() - 1.).abs() < 1e-12);
            assert_eq!(a.points.len(), 2 * i);
        }
    }
}
#[test]
fn plane_parallel_slab_snell_and_fresnel() {
    let mut d = Document::preset(1);
    let l = &mut d.lenses[0];
    l.front = Face::new(0.);
    l.rear = Face::new(0.);
    let a = d.trace(0., 0., 18., D, true).unwrap();
    let n = Glass::Bk7.index(D);
    let inside = ((a.points[1].y - a.points[0].y) / 7.).atan();
    assert!((18f64.to_radians().sin() - n * inside.sin()).abs() < 1e-9);
    assert!((a.dir.y - 18f64.to_radians().sin()).abs() < 1e-9);
    let t = d.trace(0., 0., 0., D, false).unwrap().transmission;
    assert!((t - (1. - ((n - 1.) / (n + 1.)).powi(2)).powi(2)).abs() < 1e-12);
    assert!(!d.focused());
}
#[test]
fn clipping_and_invalid_designs() {
    let mut d = Document::preset(3);
    assert!(d.trace(0., 24., 0., D, false).is_none());
    d.lenses[0].thickness = 1.;
    assert!(d.validate().is_err());
    let mut d = Document::preset(1);
    d.enabled = [false; 3];
    assert!(d.validate().is_err());
    d.enabled[0] = true;
    d.lenses[0].front.radius = 4.;
    assert!(d.validate().is_err());
}
#[test]
fn mtf_and_psf() {
    let d = Document::preset(3);
    let a = d.analyze();
    for line in a.mtf {
        assert_eq!(line[0], 1.);
        assert!(line.iter().all(|m| (0.0..=1.0000001).contains(m)))
    }
    assert!(a.metrics.rms.unwrap() < 6.);
    assert_eq!(a.metrics.launched, a.metrics.passed);
    let mut stopped = Document::preset(1);
    stopped.pupil_mm = 1.;
    stopped.refocus().unwrap();
    let psf = stopped.psf(D).unwrap();
    assert!(psf[0][1] > 0.88);
    assert!(psf[24][1] < 0.002); // First Airy zero near 1.22 lambda F.
}
#[test]
fn atomic_edits_and_round_trip() {
    let mut s = Studio::default();
    let d = s.doc.clone();
    let change = |x| Action::Edit {
        id: 1,
        field: "front/radius".into(),
        value: json!(x),
    };
    assert!(s.dispatch(change(2.)).is_err());
    assert_eq!(s.doc, d);
    assert_eq!(s.revision, 0);
    s.dispatch(change(26.)).unwrap();
    let changed = s.doc.clone();
    assert_ne!(d, changed);
    s.dispatch(Action::Undo).unwrap();
    assert_eq!(s.doc, d);
    s.dispatch(Action::Redo).unwrap();
    assert_eq!(s.doc, changed);
    assert_eq!(
        serde_json::from_str::<Document>(&s.export("json").unwrap()).unwrap(),
        changed
    );
    assert!(s.export("csv").unwrap().contains("lp_mm"));
    assert!(s.export("svg").unwrap().contains("<polyline"));
}
#[test]
fn focus_and_optimization() {
    let mut d = Document::preset(1);
    d.defocus_mm = 0.;
    let a = d.analyze();
    d.refocus().unwrap();
    assert!(d.analyze().metrics.rms < a.metrics.rms);
    let c = d.optimize(d.target.clone()).unwrap();
    assert!((c.metrics.efl - 50.).abs() < 0.01);
    assert!(c.metrics.rms < a.metrics.rms);
}
#[test]
fn candidate_search_respects_limit() {
    let choices = explore("50 mm F2.8、2枚以内").unwrap();
    assert!(!choices.is_empty());
    assert!(choices
        .iter()
        .all(|v| v.doc.lenses.len() <= 2 && v.doc.validate().is_ok()));
    assert!(explore("50 mm").is_err());
}
#[test]
fn recovery_includes_history_not_windows() {
    let mut s = Studio::default();
    s.dispatch(Action::Add).unwrap();
    s.floating.push("analysis".into());
    let mut restored = Studio::restore(&s.session().unwrap()).unwrap();
    assert_eq!(restored.doc, s.doc);
    assert!(restored.floating.is_empty());
    restored.dispatch(Action::Undo).unwrap();
    assert_eq!(restored.doc, Document::preset(3));
}
#[test]
fn reproducible_tolerance() {
    let d = Document::preset(3);
    let r = d.tolerance(0.01, 100, 123).unwrap();
    assert_eq!(r, d.tolerance(0.01, 100, 123).unwrap());
    assert!(r["p95_rms_um"].as_f64().unwrap() > r["median_rms_um"].as_f64().unwrap());
}
