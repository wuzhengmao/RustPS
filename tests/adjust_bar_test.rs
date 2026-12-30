use rustps::ui::adjust_bar::{
    EXPOSURE_MAX_EV, EXPOSURE_MIN_EV, EXPOSURE_STEP, ev_from_fraction, format_ev, fraction_from_ev,
};

#[test]
fn adjust_bar_ev_fraction_roundtrip() {
    for ev in [-5.0_f32, -2.5, 0.0, 0.05, 2.5, 5.0] {
        let fraction = fraction_from_ev(ev);
        let roundtrip = ev_from_fraction(fraction);
        assert!(
            (roundtrip - ev).abs() <= 0.051,
            "ev {ev} -> fraction {fraction} -> {roundtrip}"
        );
    }

    assert_eq!(fraction_from_ev(-10.0), 0.0);
    assert_eq!(fraction_from_ev(10.0), 1.0);
    assert_eq!(ev_from_fraction(-0.5), -5.0);
    assert_eq!(ev_from_fraction(1.5), 5.0);
    assert!((fraction_from_ev(0.0) - 0.5).abs() < 1e-6);

    assert_eq!(EXPOSURE_MIN_EV, -5.0);
    assert_eq!(EXPOSURE_MAX_EV, 5.0);
    assert_eq!(EXPOSURE_STEP, 0.05);
}

#[test]
fn adjust_bar_ev_is_stepped_to_0_05() {
    for index in 0..=1000 {
        let fraction = index as f32 / 1000.0;
        let ev = ev_from_fraction(fraction);
        assert!((-5.0..=5.0).contains(&ev), "fraction {fraction} -> ev {ev}");
        let stepped = (ev / 0.05).round() * 0.05;
        assert!(
            (stepped - ev).abs() < 1e-4,
            "fraction {fraction} -> ev {ev}, stepped {stepped}"
        );
    }

    let mut seed = 0x1234_5678_u32;
    for _ in 0..200 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let fraction = (seed >> 8) as f32 / 0x00FF_FFFF_u32 as f32;
        let ev = ev_from_fraction(fraction);
        assert!((-5.0..=5.0).contains(&ev), "fraction {fraction} -> ev {ev}");
        assert!(
            ((ev / 0.05).round() * 0.05 - ev).abs() < 1e-4,
            "fraction {fraction} -> ev {ev}"
        );
    }
}

#[test]
fn adjust_bar_format_ev() {
    assert_eq!(format_ev(0.0), "0.00 EV");
    assert_eq!(format_ev(0.5), "+0.50 EV");
    assert_eq!(format_ev(-0.25), "-0.25 EV");
    assert_eq!(format_ev(1.0), "+1.00 EV");
    assert_eq!(format_ev(-5.0), "-5.00 EV");
    assert_eq!(format_ev(0.004), "0.00 EV");
}
