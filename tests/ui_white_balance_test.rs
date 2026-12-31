use rustps::ui::white_balance_bar::{
    format_temperature, format_tint, fraction_from_temperature, fraction_from_tint,
    temperature_from_fraction, tint_from_fraction,
};

use rustps::ui::control_row::{
    PANEL_INNER_WIDTH, ROW_GAP, ROW_HEIGHT, ROW_LABEL_WIDTH, ROW_TRACK_WIDTH, ROW_VALUE_WIDTH,
    panel_height, row_total_width,
};

fn assert_close(actual: f32, expected: f32, message: &str) {
    assert!(
        (actual - expected).abs() < 1e-6,
        "{message}: actual {actual}, expected {expected}"
    );
}

#[test]
fn temperature_fraction_landmarks() {
    assert_close(fraction_from_temperature(2000.0), 0.0, "2000K fraction");
    assert_close(fraction_from_temperature(4250.0), 0.25, "4250K fraction");
    assert_close(fraction_from_temperature(6500.0), 0.5, "6500K fraction");
    assert_close(fraction_from_temperature(28250.0), 0.75, "28250K fraction");
    assert_close(fraction_from_temperature(50000.0), 1.0, "50000K fraction");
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
    // 单列面板：标签 + 滑块 + 数值恰好铺满内容宽度
    assert_eq!(row_total_width(), PANEL_INNER_WIDTH);
    assert_eq!(
        ROW_LABEL_WIDTH + ROW_GAP * 2.0 + ROW_TRACK_WIDTH + ROW_VALUE_WIDTH,
        PANEL_INNER_WIDTH
    );
    // 2 行参数各占一行，高度由行数推导
    assert_eq!(panel_height(2), 2.0 * ROW_HEIGHT + 1.0 * ROW_GAP);
    assert!(panel_height(2) < 644.0, "panel height must fit window");
}
