//! Real presses on the region toolbar's Copy button, with the pointer moving while it is down.

use nsh_core::element::{ImageSrc, MouseButton, Root};
use nsh_core::geometry::{Points, Size, point};
use nsh_core::prelude::*;
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use sharex_l10n::{image_editor as ed, tr};
use sharex_nsh_region::{RegionBackdrop, RegionOverlayOptions, region_overlay_window_with_options};
use sharex_nsh_ui::ShareXTheme;

#[component]
fn Harness() -> impl IntoElement {
    let backdrop = signal(Some(RegionBackdrop {
        image: ImageSrc::rgba(1280, 820, vec![0u8; 1280 * 820 * 4]),
        pixel_width: 1280,
        pixel_height: 820,
        scale: 1.0,
        snap_rects: Vec::new(),
        monitors: Vec::new(),
        initial_pointer: None,
        raw_rgba: std::sync::Arc::new(vec![255; 1280 * 820 * 4]),
    }));
    let options = signal(RegionOverlayOptions {
        quick_capture: false,
        detect_windows: false,
        ..RegionOverlayOptions::default()
    });
    view().size_full().child(region_overlay_window_with_options(
        ShareXTheme::new(true),
        signal(true),
        backdrop,
        options,
        |_| {},
        || {},
    ))
}

fn start() -> Headless {
    // Copy must stay off the real clipboard.
    sharex_nsh_editor::set_headless_for_tests(true);
    let mut caps = nsh_core::access::Capabilities::all();
    let mut windows = nsh_core::access::WindowsGrant::default();
    windows.overlay = true;
    caps.windows = Some(windows);
    let mut config = EngineConfig::new(Root::of::<Harness>().capabilities(caps));
    config.viewport = Size::new(Points(1280.0), Points(820.0));
    config.environment.os = nsh_core::platform::Os::Linux;
    let mut app = Headless::start(config).unwrap();
    app.wait_for("id:region-copy").unwrap();
    app
}

/// Presses the middle of the overlay, moves to the Cancel button with the mouse down (the overlay
/// hears the move from there) and releases, leaving a shape or a held selection behind.
fn drag_on_overlay(app: &mut Headless) {
    app.drag_and_hold("id:region-overlay", point(Points(0.0), Points(0.0)), Default::default())
        .unwrap();
    app.hover("role:button[Cancel]").unwrap();
    release(app, "role:button[Cancel]");
    app.drop_held().unwrap();
}

/// The left button coming up over `selector`: it and the views around it hear `onMouseUp`, which
/// the headless `press` and `drag` steps do not send but Windows does, before the press.
fn release(app: &mut Headless, selector: &str) {
    app.press_button(selector, None, MouseButton::Left).unwrap();
}

/// A mouse click on Copy as Windows delivers it: down, a small move, up.
fn click_copy_with_a_small_move(app: &mut Headless) {
    app.drag_and_hold("id:region-copy", point(Points(2.0), Points(0.0)), Default::default())
        .unwrap();
    app.hover("id:region-copy").unwrap();
    release(app, "id:region-copy");
    app.drop_held().unwrap();
}

fn select_ellipse_tool(app: &mut Headless) {
    app.press("role:button[Ellipse (E, NumPad2)]").unwrap();
}

#[test]
fn copy_button_copies_an_annotation() {
    let mut app = start();
    select_ellipse_tool(&mut app);
    drag_on_overlay(&mut app);
    assert!(!app.shows(tr(ed::MainViewModel_ImageCopiedToClipboard)));
    click_copy_with_a_small_move(&mut app);
    // Read at once: the toast leaves after three seconds.
    assert!(app.shows(tr(ed::MainViewModel_ImageCopiedToClipboard)));
}

#[test]
fn copy_button_copies_a_held_selection_with_a_drawing_tool_active() {
    let mut app = start();
    drag_on_overlay(&mut app);
    select_ellipse_tool(&mut app);
    assert!(!app.shows(tr(ed::MainViewModel_ImageCopiedToClipboard)));
    click_copy_with_a_small_move(&mut app);
    // Read at once: the toast leaves after three seconds.
    assert!(app.shows(tr(ed::MainViewModel_ImageCopiedToClipboard)));
}
