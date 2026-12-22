//! Exercise the real workspace with no tray, HID, audio worker or profile writes.
use super::*;
use egui::{pos2, vec2, Event, Modifiers, PointerButton, Rect};

fn isolated() -> (VirgoProApp, egui::Context, Receiver<WorkerCmd>) {
    let ctx = egui::Context::default();
    apply_theme(&ctx);
    let (tx, rx) = mpsc::channel();
    let app = VirgoProApp::with_state(AppConfig::default(), None, tx, mpsc::channel().1);
    (app, ctx, rx)
}

fn draw(app: &mut VirgoProApp, ctx: &egui::Context, size: egui::Vec2, events: Vec<Event>) {
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            events,
            ..Default::default()
        },
        |ctx| app.workspace(ctx),
    );
    assert!(!output.shapes.is_empty());
}

#[test]
fn all_views_render_without_devices_or_commands() {
    let (mut app, ctx, rx) = isolated();
    for size in [vec2(1080., 680.), vec2(1340., 860.)] {
        for tab in [
            ActiveTab::Magnetic,
            ActiveTab::AdvancedKeys,
            ActiveTab::InputLab,
            ActiveTab::Lighting,
            ActiveTab::Mouse,
            ActiveTab::Audio,
            ActiveTab::Profiles,
            ActiveTab::System,
        ] {
            app.active_tab = tab;
            draw(&mut app, &ctx, size, vec![]);
            if tab == ActiveTab::Audio {
                app.studio.show_mic = !app.studio.show_mic;
                draw(&mut app, &ctx, size, vec![]);
            }
        }
    }
    assert!(rx.try_recv().is_err());
}

#[test]
fn click_drag_and_orbit_keep_selection_and_camera_independent() {
    let (mut app, ctx, rx) = isolated();
    let size = vec2(1340., 860.);
    let a = pos2(435., 304.);
    let d = pos2(550., 300.);
    let button = |pos, pressed| Event::PointerButton {
        pos,
        pressed,
        button: PointerButton::Primary,
        modifiers: Modifiers::default(),
    };
    for _ in 0..2 {
        draw(&mut app, &ctx, size, vec![]);
    }
    draw(
        &mut app,
        &ctx,
        size,
        vec![Event::PointerMoved(a), button(a, true), button(a, false)],
    );
    assert_eq!(app.selected_keys, HashSet::from([31]));
    for orbit in [false, true] {
        app.studio.orbit = orbit;
        draw(
            &mut app,
            &ctx,
            size,
            vec![Event::PointerMoved(a), button(a, true)],
        );
        draw(&mut app, &ctx, size, vec![Event::PointerMoved(d)]);
        draw(&mut app, &ctx, size, vec![button(d, false)]);
        assert_eq!(app.selected_keys, HashSet::from([31, 32, 33]));
        assert_eq!(app.studio.keyboard != egui::Vec2::ZERO, orbit);
    }
    assert!(rx.try_recv().is_err());
}
