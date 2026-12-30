use rustps::ui::toolbar::{angle_from_fraction, format_angle, fraction_from_angle};

#[test]
fn angle_fraction_roundtrip_and_landmarks() {
    let fraction_cases = [
        (0.0_f32, 0.5_f32),
        (90.0, 0.75),
        (180.0, 1.0),
        (270.0, 0.25),
        (-90.0, 0.25),
        (360.0, 0.5),
        (450.0, 0.75),
    ];
    for (degrees, expected) in fraction_cases {
        let actual = fraction_from_angle(degrees);
        assert!(
            (actual - expected).abs() < 1e-6,
            "fraction_from_angle({degrees}) = {actual}, expected {expected}"
        );
    }

    let angle_cases = [
        (0.5_f32, 0.0_f32),
        (0.75, 90.0),
        (0.25, 270.0),
        (0.0, 180.0),
        (1.0, 180.0),
        (0.125, 225.0),
        (0.375, 315.0),
    ];
    for (fraction, expected) in angle_cases {
        let actual = angle_from_fraction(fraction);
        assert!(
            (actual - expected).abs() < 1e-6,
            "angle_from_fraction({fraction}) = {actual}, expected {expected}"
        );
    }

    for k in 0..=359_u32 {
        let roundtrip = angle_from_fraction(fraction_from_angle(k as f32));
        assert_eq!(roundtrip, k as f32, "angle roundtrip for {k}");
    }
}

#[test]
fn format_angle_formats_signed_degrees() {
    let cases = [
        (0.0_f32, "0°"),
        (90.0, "+90°"),
        (-90.0, "-90°"),
        (180.0, "+180°"),
        (270.0, "-90°"),
        (360.0, "0°"),
        (15.4, "+15°"),
        (-15.6, "-16°"),
        (185.0, "-175°"),
    ];
    for (degrees, expected) in cases {
        assert_eq!(format_angle(degrees), expected, "format_angle({degrees})");
    }
}
