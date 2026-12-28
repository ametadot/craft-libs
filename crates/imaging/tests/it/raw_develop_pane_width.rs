//! The settings pane of RAW Develop is dragged wider by its inner edge (photocraft#21406).

use craft_imaging::ui::raw_develop::RawFilmItem;
use craft_ui::runtime::access::Role;
use craft_ui::testing::access::focused_key;
use craft_ui::testing::{Fixture, pointer, trial};
use egui::{Key, Modifiers, Pos2, Vec2};

use super::raw_develop_sync::{Harness, NAMES, open_with, settings};

fn open() -> Harness {
    let mut harness = Harness::new(open_with(settings(0.0, 0.0), NAMES.map(RawFilmItem::new)));
    harness.fixture.room(Vec2::new(2200.0, 1000.0)).idle(6);
    harness
}

/// The settings pane's edge, and the width of the picture's canvas.
fn edge(harness: &Harness) -> (Pos2, f32) {
    let edge = harness.named(Role::SPLITTER, "Resize Settings").expect("the pane has an edge").center();
    let canvas = harness.fixture.by_role(Role::CANVAS).into_iter().next().expect("the workspace shows a canvas");
    (edge, canvas.rect.width())
}

fn drag(fixture: &mut Fixture, from: Pos2, by: f32) {
    let to = from + Vec2::new(by, 0.0);
    fixture.frame(vec![pointer::moved(from)]).frame(vec![pointer::press(from)]);
    fixture.frame(vec![pointer::moved(from + Vec2::new(by / 2.0, 0.0))]).frame(vec![pointer::moved(to)]);
    // Held still, the edge stays under the pointer.
    fixture.idle(6);
    fixture.frame(vec![pointer::release(to)]).idle(4);
}

#[trial]
fn a_drag_makes_the_settings_pane_wider_and_a_double_click_takes_it_back() {
    let mut harness = open();
    let (start, picture) = edge(&harness);
    drag(&mut harness.fixture, start, -200.0);
    let (moved, narrower) = edge(&harness);
    assert!((start.x - moved.x - 200.0).abs() < 4.0, "the edge is where the pointer left it: {start:?} to {moved:?}");
    assert!((picture - narrower - 200.0).abs() < 4.0, "the picture gives the pane its room: {picture} to {narrower}");

    // Past the pane's most, the picture keeps its share of the window.
    drag(&mut harness.fixture, moved, -5000.0);
    let (_, least) = edge(&harness);
    assert!(least > 100.0 && least < narrower, "the picture still shows: {least}");

    harness.fixture.idle(60);
    let (at, _) = edge(&harness);
    harness.fixture.click_at(at).click_at(at).idle(4);
    let (back, whole) = edge(&harness);
    assert!((back.x - start.x).abs() < 1.0 && (whole - picture).abs() < 1.0, "a double click gives the width of the content again");
}

#[trial]
fn the_arrow_keys_move_the_edge() {
    let mut harness = open();
    let (start, _) = edge(&harness);
    for _ in 0..60 {
        harness.fixture.key(Key::Tab, Modifiers::NONE).idle(1);
        let splitter = harness.named(Role::SPLITTER, "Resize Settings").expect("the edge").node;
        if focused_key(harness.fixture.tree()) == splitter {
            break;
        }
    }
    harness.fixture.key(Key::ArrowLeft, Modifiers::NONE).idle(4);
    let (moved, _) = edge(&harness);
    assert!(moved.x < start.x, "the left arrow makes the pane wider: {start:?} to {moved:?}");
}
