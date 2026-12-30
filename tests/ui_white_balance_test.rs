use rustps::ui::white_balance_bar::{
    TEMPERATURE_TRACK_WIDTH, TEMPERATURE_VALUE_WIDTH, TINT_TRACK_WIDTH, TINT_VALUE_WIDTH,
    format_temperature, format_tint, fraction_from_temperature, fraction_from_tint,
    temperature_from_fraction, tint_from_fraction,
};

fn assert_close(actual: f32, expected: f32, message: &str) {
    assert!(
        (actual - expected).abs() < 1e-6,
        "{message}: actual {actual}, expected {expected}"
    );
}

#[test]
fn temperature_fraction_landmarks() {
    assert_close(
        fraction_from_temperature(2000.0),
        0.0,
        "2000K fraction",
    );
    assert_close(
        fraction_from_temperature(4250.0),
        0.25,
        "4250K fraction",
    );
    assert_close(
        fraction_from_temperature(6500.0),
        0.5,
        "6500K fraction",
    );
    assert_close(
        fraction_from_temperature(28250.0),
        0.75,
        "28250K fraction",
    );
    assert_close(
        fraction_from_temperature(50000.0),
        1.0,
        "50000K fraction",
    );
    assert_close(
        fraction_from_temperature(1000.0),
        0.0,
        "1000K clamped fraction",
    );
    assert_close(
        fraction_from_temperature(60000.0),
        1.0,
        "60000K clamped fraction",
    );
}

#[test]
fn temperature_roundtrip_and_stepping() {
    for kelvin in [2000.0_f32, 6500.0, 8000.0, 20000.0, 50000.0] {
        let roundtrip = temperature_from_fraction(fraction_from_temperature(kelvin));
        assert!(
            (roundtrip - kelvin).abs() <= 50.0,
            "kelvin {kelvin} -> roundtrip {roundtrip}"
        );
    }

    assert_eq!(temperature_from_fraction(-1.0), 2000.0);
    assert_eq!(temperature_from_fraction(2.0), 50000.0);

    for index in 0..=1000 {
        let temperature = temperature_from_fraction(index as f32 / 1000.0);
        assert!(
            (2000.0..=50000.0).contains(&temperature),
            "fraction {} -> temperature {temperature}",
            index as f32 / 1000.0
        );
        let stepped = (temperature / 50.0).round() * 50.0;
        assert!(
            (stepped - temperature).abs() < 1e-3,
            "temperature {temperature} is not a 50K multiple"
        );
    }
}

#[test]
fn temperature_format() {
    assert_eq!(format_temperature(6500.0), "6500 K");
    assert_eq!(format_temperature(8000.0), "8000 K");
    assert_eq!(format_temperature(6500.4), "6500 K");
    assert_eq!(format_temperature(6500.6), "6501 K");
    assert_eq!(format_temperature(2000.0), "2000 K");
    assert_eq!(format_temperature(50000.0), "50000 K");
}

#[test]
fn tint_fraction_roundtrip_and_stepping() {
    assert_close(fraction_from_tint(-1.0), 0.0, "-1 tint fraction");
    assert_close(fraction_from_tint(0.0), 0.5, "0 tint fraction");
    assert_close(fraction_from_tint(1.0), 1.0, "1 tint fraction");

    assert_close(tint_from_fraction(0.0), -1.0, "fraction 0 tint");
    assert_close(tint_from_fraction(0.5), 0.0, "fraction 0.5 tint");
    assert_close(tint_from_fraction(1.0), 1.0, "fraction 1 tint");

    for index in 0..=1000 {
        let tint = tint_from_fraction(index as f32 / 1000.0);
        assert!(
            (-1.0..=1.0).contains(&tint),
            "fraction {} -> tint {tint}",
            index as f32 / 1000.0
        );
        let stepped = (tint / 0.01).round() * 0.01;
        assert!(
            (stepped - tint).abs() < 1e-4,
            "tint {tint} is not a 0.01 multiple"
        );
    }
}

#[test]
fn tint_format() {
    assert_eq!(format_tint(0.0), "0.00");
    assert_eq!(format_tint(0.25), "+0.25");
    assert_eq!(format_tint(-0.3), "-0.30");
    assert_eq!(format_tint(0.004), "0.00");
    assert_eq!(format_tint(-0.004), "0.00");
}

#[test]
fn white_balance_tab_fits_minimum_window() {
    assert!(TEMPERATURE_TRACK_WIDTH <= 100.0);
    assert!(TINT_TRACK_WIDTH <= 72.0);
    assert!(TEMPERATURE_VALUE_WIDTH <= 56.0);
    assert!(TINT_VALUE_WIDTH <= 48.0);

    let tabs = (28.0 + 16.0 + 2.0) + 4.0 + (42.0 + 16.0 + 2.0);
    let content = 28.0
        + TEMPERATURE_TRACK_WIDTH
        + TEMPERATURE_VALUE_WIDTH
        + 28.0
        + TINT_TRACK_WIDTH
        + TINT_VALUE_WIDTH
        + (28.0 + 16.0 + 2.0)
        + (28.0 + 16.0 + 2.0)
        + 7.0 * 4.0;
    let total = 32.0 + tabs + 12.0 + content;
    assert!(
        total <= 644.0,
        "adjust bar width {total} exceeds minimum preview column 644"
    );
}
