//! `TileGrid::single_row`: every photograph in one row at one height and its own width, which the grid scrolls along x
//! itself; the wheel, the keys, the click and a reveal reach every tile of a large batch, and a grid that does not ask for
//! the row is unchanged.

use craft_behavior::{DisplayOrder, ItemSource, Selection, SizeHint};
use craft_ui::contract::{ActivateOn, Bind, CollectionEvent, Scroll, SelectMode, ShowCollection as _, ShowContainer as _};
use craft_ui::layout_components::Stack;
use craft_ui::list::{ThumbAspect, ThumbSize};
use craft_ui::testing::{Fixture, trial};
use craft_ui::tile_grid::{CaptionPlace, Tile, TileGrid};
use egui::{Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, Pos2, Rect, TouchPhase, Vec2};
use std::cell::Cell;
use std::rc::Rc;

/// The room of the strip: a wide window and a short row.
const ROOM: Vec2 = Vec2::new(600.0, 160.0);
/// Landscape 3:2, portrait 2:3, square and 16:9, one after another.
const ASPECTS: [f32; 4] = [1.5, 2.0 / 3.0, 1.0, 16.0 / 9.0];
const EPS: f32 = 0.5;
/// The room a page leaves above its strip and below it.
const PAGE_ABOVE: f32 = 40.0;
const PAGE_BELOW: f32 = 900.0;

/// Photographs whose shapes cycle through `ASPECTS`, or all one given shape.
struct Photos {
    count: usize,
    aspect: Option<f32>,
}

impl DisplayOrder<usize> for Photos {
    fn len(&self) -> usize {
        self.count
    }

    fn key(&self, at: usize) -> usize {
        at
    }

    fn index_of(&self, key: &usize) -> Option<usize> {
        (*key < self.count).then_some(*key)
    }
}

impl ItemSource<usize> for Photos {
    fn size_hint(&self, at: usize) -> SizeHint {
        SizeHint::Aspect(self.aspect.unwrap_or_else(|| ASPECTS[at % ASPECTS.len()]))
    }
}

/// What the host reads back from the strip.
#[derive(Clone, Default)]
struct Seen {
    /// The tile the last click or Enter picked.
    picked: Rc<Cell<Option<usize>>>,
    /// The tile to scroll into view, set by the test.
    reveal: Rc<Cell<Option<usize>>>,
    /// The aspect every tile has, instead of the cycle.
    aspect: Rc<Cell<Option<f32>>>,
}

/// A strip of `count` photographs, with `build` choosing the grid's own options, in the room of a host that gives it
/// a width and a height; `page` has the strip sit in a page that scrolls down, after some room above it.
fn strip_in(count: usize, seen: &Seen, page: bool, build: impl Fn(TileGrid<'static, usize>) -> TileGrid<'static, usize> + 'static) -> Fixture {
    let seen = seen.clone();
    let mut fixture = Fixture::new(move |ui| {
        let order = Photos { count, aspect: seen.aspect.get() };
        let mut selection = Selection::single(seen.picked.get().unwrap_or(0));
        let mut show = |ui: &mut egui::Ui| {
            let grid =
                build(TileGrid::new("Photographs")).select(SelectMode::Single).activate(ActivateOn::Click).selection(Bind::bound(&mut selection));
            let grid = if let Some(key) = seen.reveal.get() { grid.reveal(key) } else { grid };
            let out = grid.show_items(ui, &order, &mut |key, _| Tile::new(format!("Photo {key}")).thumb(ThumbAspect::SQUARE, |_, _| {}));
            for event in out.response.events {
                if let CollectionEvent::Activate(key) = event {
                    seen.picked.set(Some(key));
                }
            }
        };
        if page {
            Stack::new().fill().scroll(Scroll::vertical()).show(ui, |ui, _| {
                ui.add_space(PAGE_ABOVE);
                show(ui);
                ui.add_space(PAGE_BELOW);
            });
        } else {
            show(ui);
        }
    });
    fixture.room(ROOM);
    fixture.window(ROOM);
    fixture.settle();
    fixture
}

fn strip_with(count: usize, seen: &Seen, build: impl Fn(TileGrid<'static, usize>) -> TileGrid<'static, usize> + 'static) -> Fixture {
    strip_in(count, seen, false, build)
}

/// The strip the way a host builds it: the single row, large thumbnails, tiles with no caption around the picture.
fn strip(count: usize, seen: &Seen) -> Fixture {
    strip_with(count, seen, |grid| grid.single_row().thumb_size(ThumbSize::Large).caption(CaptionPlace::None))
}

fn rect(fixture: &Fixture, key: usize) -> Option<Rect> {
    fixture.by_label(&format!("Photo {key}")).map(|tile| tile.rect)
}

/// Every tile node in the tree, in key order, with its rect.
fn built(fixture: &Fixture, count: usize) -> Vec<(usize, Rect)> {
    (0..count).filter_map(|key| rect(fixture, key).map(|rect| (key, rect))).collect()
}

/// A tile is as high as its row and as wide as its photograph is: landscape, portrait, square and 16:9 sit side by side
/// at one height, in order, without overlapping, and the row does not wrap even when the photographs are wider than the room.
#[trial]
fn a_single_row_keeps_each_photographs_proportions_at_one_height() {
    let fixture = strip(12, &Seen::default());
    let first = rect(&fixture, 0).expect("the first photograph is in view");
    let at = |key: usize| rect(&fixture, key).expect("a tile in the first screenful");
    for key in 0..4 {
        let tile = at(key);
        assert!((tile.top() - first.top()).abs() < EPS && (tile.height() - first.height()).abs() < EPS, "tile {key} shares the row: {tile:?}");
    }
    // The tile adds a little around its picture, so the pictures' own height comes from two tiles' width difference, and
    // every width must then follow the photograph's aspect from the square one.
    let picture = (at(0).width() - at(1).width()) / (ASPECTS[0] - ASPECTS[1]);
    assert!(picture > 32.0 && picture <= first.height() + EPS, "the row has the height of a large thumbnail, not a sliver: {picture} in {first:?}");
    for key in [0, 1, 3] {
        let expected = at(2).width() + (ASPECTS[key] - 1.0) * picture;
        assert!((at(key).width() - expected).abs() < 1.0, "tile {key} is {} wide, a {}:1 photograph is {expected}", at(key).width(), ASPECTS[key]);
    }
    let mut tiles = built(&fixture, 12);
    tiles.sort_by(|a, b| a.1.left().total_cmp(&b.1.left()));
    assert!(tiles.windows(2).all(|pair| pair[0].1.right() <= pair[1].1.left() + EPS), "no tile overlaps the next: {tiles:?}");
    assert!(tiles.iter().all(|(_, tile)| (tile.top() - first.top()).abs() < EPS), "every built tile is in the one row");
}

/// A photograph's shape follows its aspect from a very wide panorama to a tall sliver, and an absurd or missing one counts
/// as square: the row never breaks, none of them stops the row, and no tile is wider than a component may measure.
#[trial]
fn a_single_row_survives_extreme_and_missing_aspects() {
    for aspect in [0.001, 1000.0, 0.0, -2.0, f32::NAN, f32::INFINITY] {
        let seen = Seen::default();
        seen.aspect.set(Some(aspect));
        let fixture = strip(6, &seen);
        let tiles = built(&fixture, 6);
        assert!(!tiles.is_empty(), "aspect {aspect}: a photograph shows");
        assert!(tiles.iter().all(|(_, tile)| tile.is_finite() && (tile.top() - tiles[0].1.top()).abs() < EPS), "aspect {aspect}: one finite row");
        assert!(tiles.iter().all(|(_, tile)| tile.width() <= craft_ui::contract::MAX_EXTENT), "aspect {aspect}: no tile is too wide to show");
    }
    for count in [0, 1] {
        let fixture = strip(count, &Seen::default());
        assert_eq!(built(&fixture, count).len(), count, "{count} photographs build {count} tiles");
    }
}

fn wheel_over(fixture: &mut Fixture, at: Pos2, delta: Vec2, modifiers: Modifiers) {
    let wheel = Event::MouseWheel { unit: MouseWheelUnit::Point, delta, phase: TouchPhase::Move, modifiers, source: MouseWheelSource::Wheel };
    fixture.frame(vec![craft_ui::testing::pointer::moved(at), wheel]).idle(3);
}

/// One gesture's worth of wheel, `times` over, at `at`: a tick is a notch of a wheel that reports lines.
fn wheel_notches(fixture: &mut Fixture, at: Pos2, delta: Vec2, modifiers: Modifiers, times: usize) {
    for _ in 0..times {
        wheel_over(fixture, at, delta, modifiers);
        fixture.advance(1.0);
    }
}

/// The wheel moves the row left, and its tiles with it, whichever way it turns: a sideways wheel, an ordinary vertical
/// wheel over the strip (which has nothing to scroll down) and Shift with it. The first tile goes out of view and later
/// ones come in; the row does not move up or down.
#[trial]
fn the_wheel_pans_the_row_whichever_way_it_turns() {
    for (name, delta, modifiers) in [
        ("sideways", Vec2::new(-120.0, 0.0), Modifiers::NONE),
        ("vertical", Vec2::new(0.0, -120.0), Modifiers::NONE),
        ("shift and vertical", Vec2::new(0.0, -120.0), Modifiers::SHIFT),
    ] {
        let mut fixture = strip(40, &Seen::default());
        let before = rect(&fixture, 0).expect("the first photograph");
        wheel_notches(&mut fixture, before.center(), delta, modifiers, 3);
        let after = rect(&fixture, 0).expect("the first photograph is still in the tree");
        assert!(after.left() < before.left() - 60.0, "{name}: the row moved left: {before:?} -> {after:?}");
        assert!((after.top() - before.top()).abs() < EPS, "{name}: the wheel does not move the row up or down");
        wheel_notches(&mut fixture, before.center(), -delta, modifiers, 3);
        let back = rect(&fixture, 0).expect("the first photograph came back");
        assert!(back.left() > after.left() + 60.0, "{name}: the opposite wheel moves it back: {after:?} -> {back:?}");
    }
}

/// A page that scrolls down has the strip in it: the wheel over the strip pans the strip and leaves the page where it is, and
/// the wheel over the page beside it scrolls the page and leaves the strip.
#[trial]
fn the_wheel_over_the_strip_pans_it_and_elsewhere_scrolls_the_page() {
    let mut fixture = strip_in(40, &Seen::default(), true, |grid| grid.single_row().thumb_size(ThumbSize::Large).caption(CaptionPlace::None));
    let start = rect(&fixture, 0).expect("the first photograph is in the page's first screenful");
    let wheel = Vec2::new(0.0, -120.0);
    wheel_notches(&mut fixture, start.center(), wheel, Modifiers::NONE, 3);
    let panned = rect(&fixture, 0).expect("the first photograph");
    assert!(panned.left() < start.left() - 60.0, "the strip panned: {start:?} -> {panned:?}");
    assert!((panned.top() - start.top()).abs() < EPS, "the page did not scroll: {start:?} -> {panned:?}");
    let beside = Pos2::new(ROOM.x - 4.0, ROOM.y - 4.0);
    assert!(!panned.contains(beside) && start.bottom() < beside.y, "the pointer is over the page below the strip");
    wheel_notches(&mut fixture, beside, wheel, Modifiers::NONE, 3);
    let scrolled = rect(&fixture, 0).expect("the first photograph");
    assert!(scrolled.top() < panned.top() - 20.0, "the page scrolled: {panned:?} -> {scrolled:?}");
    assert!((scrolled.left() - panned.left()).abs() < EPS, "the strip did not pan: {panned:?} -> {scrolled:?}");
}

/// A strip whose photographs all fit the room has nothing to pan, so it does not take the wheel: the page around it scrolls.
#[trial]
fn a_strip_that_fits_leaves_the_wheel_to_the_page() {
    let mut fixture = strip_in(3, &Seen::default(), true, |grid| grid.single_row().thumb_size(ThumbSize::Large).caption(CaptionPlace::None));
    let start = rect(&fixture, 0).expect("the first photograph");
    assert!(rect(&fixture, 2).is_some_and(|last| last.right() < ROOM.x), "all three photographs fit the room");
    wheel_notches(&mut fixture, start.center(), Vec2::new(0.0, -120.0), Modifiers::NONE, 3);
    let scrolled = rect(&fixture, 0).expect("the first photograph");
    assert!(scrolled.top() < start.top() - 20.0, "the page scrolled: {start:?} -> {scrolled:?}");
    assert!((scrolled.left() - start.left()).abs() < EPS, "the strip had nothing to pan: {start:?} -> {scrolled:?}");
}

/// The arrow keys step along the row, End reaches the last photograph and scrolls it into view, Home comes back, and the
/// keys up and down leave the choice where it is.
#[trial]
fn the_keys_step_along_the_row_and_reveal_the_last_photograph() {
    let seen = Seen::default();
    let mut fixture = strip(40, &seen);
    let first = rect(&fixture, 0).expect("first");
    let tile = fixture.by_label("Photo 0").expect("first tile");
    fixture.click(&tile).idle(3);
    assert_eq!(seen.picked.get(), Some(0), "a click picks the photograph");
    for _ in 0..3 {
        fixture.key(Key::ArrowRight, Modifiers::NONE).idle(2);
    }
    fixture.key(Key::Enter, Modifiers::NONE).idle(3);
    assert_eq!(seen.picked.get(), Some(3), "Right three times and Enter pick the fourth photograph");
    for key in [Key::ArrowDown, Key::ArrowUp] {
        fixture.key(key, Modifiers::NONE).idle(2);
    }
    fixture.key(Key::Enter, Modifiers::NONE).idle(3);
    assert_eq!(seen.picked.get(), Some(3), "Up and Down have nowhere to go in one row");
    fixture.key(Key::End, Modifiers::NONE).idle(2);
    fixture.key(Key::Enter, Modifiers::NONE).settle();
    assert_eq!(seen.picked.get(), Some(39), "End and Enter pick the last photograph");
    let last = rect(&fixture, 39).expect("the last photograph is built");
    assert!(last.left() >= -EPS && last.right() <= ROOM.x + EPS, "the last photograph is wholly in view: {last:?} in {ROOM:?}");
    fixture.key(Key::Home, Modifiers::NONE).idle(2);
    fixture.key(Key::Enter, Modifiers::NONE).settle();
    assert_eq!(seen.picked.get(), Some(0), "Home and Enter pick the first photograph");
    let again = rect(&fixture, 0).expect("first again");
    assert!(again.left() >= -EPS && again.left() <= first.left() + EPS, "the row is back at its start: {again:?}");
}

/// A click on a tile that is only half in view picks that photograph, after the row has scrolled.
#[trial]
fn a_click_after_scrolling_picks_the_photograph_under_the_pointer() {
    let seen = Seen::default();
    let mut fixture = strip(40, &seen);
    let start = rect(&fixture, 0).expect("first").center();
    wheel_notches(&mut fixture, start, Vec2::new(0.0, -120.0), Modifiers::NONE, 6);
    let in_view: Vec<(usize, Rect)> = built(&fixture, 40).into_iter().filter(|(_, tile)| tile.left() > 0.0 && tile.right() < ROOM.x).collect();
    let (key, tile) = in_view.get(1).copied().expect("two tiles are wholly in view");
    fixture.click_at(tile.center()).idle(3);
    assert_eq!(seen.picked.get(), Some(key), "the click picked the tile under it");
}

/// A programmatic reveal of the last photograph scrolls the row to it, and one of the first scrolls back.
#[trial]
fn a_reveal_scrolls_the_row_to_the_photograph() {
    let seen = Seen::default();
    let mut fixture = strip(40, &seen);
    assert!(rect(&fixture, 39).is_none(), "the last photograph starts out of view");
    seen.reveal.set(Some(39));
    fixture.settle();
    let last = rect(&fixture, 39).expect("the revealed photograph is built");
    assert!(last.left() >= -EPS && last.right() <= ROOM.x + EPS, "the revealed photograph is wholly in view: {last:?}");
    seen.reveal.set(Some(0));
    fixture.settle();
    let first = rect(&fixture, 0).expect("the first photograph is built");
    assert!(first.left() >= -EPS && first.right() <= ROOM.x + EPS, "a reveal of the first scrolls back: {first:?}");
}

/// However many photographs the strip holds, a photograph keeps the size the photographer chose (a strip of 40 shows the
/// same tiles), every shape keeps its proportions, and every photograph can be reached: End shows the last one, a reveal
/// brings any one into view, the wheel walks the row, Home returns, and the choice shows its ring. Only the tiles in
/// view are built, so a strip of 5,000 builds as many as one of 1,000.
#[trial]
fn a_large_batch_keeps_the_chosen_size_and_every_photograph_reachable() {
    let normal = strip(40, &Seen::default());
    let reference: Vec<Rect> = (0..4).map(|key| rect(&normal, key).expect("a tile of a short strip")).collect();
    let mut built_in_view = Vec::new();
    for count in [1000, 5000] {
        let seen = Seen::default();
        let mut fixture = strip(count, &seen);
        for (key, wanted) in reference.iter().enumerate() {
            let tile = rect(&fixture, key).expect("the first photographs are in view");
            assert!(
                (tile.size() - wanted.size()).abs().max_elem() < EPS,
                "{count} photographs: tile {key} is the size it is in a strip of 40: {tile:?} {wanted:?}"
            );
        }
        let in_view = built(&fixture, count);
        assert!(in_view.len() < 40, "{count} photographs: only the tiles in view are built, not {}", in_view.len());
        built_in_view.push(in_view.len());

        let start = rect(&fixture, 0).expect("first").center();
        wheel_notches(&mut fixture, start, Vec2::new(0.0, -120.0), Modifiers::NONE, 12);
        // The photograph that holds the keyboard lead stays built out of view; the ones in view are the ones that count.
        let walked: Vec<(usize, Rect)> = built(&fixture, count).into_iter().filter(|(_, tile)| tile.right() > 0.0 && tile.left() < ROOM.x).collect();
        assert!(walked.first().is_some_and(|(key, _)| *key > 10), "{count} photographs: the wheel walked the row on: {walked:?}");

        fixture.click_at(walked[walked.len() / 2].1.center()).idle(3);
        fixture.key(Key::End, Modifiers::NONE).idle(2);
        fixture.key(Key::Enter, Modifiers::NONE).settle();
        assert_eq!(seen.picked.get(), Some(count - 1), "{count} photographs: End picks the last one");
        let last = fixture.by_label(&format!("Photo {}", count - 1)).expect("the last photograph is built");
        assert!(last.rect.left() >= -EPS && last.rect.right() <= ROOM.x + EPS, "{count} photographs: the last is wholly in view: {:?}", last.rect);
        assert_eq!(fixture.tree().selected_of(last.node), Some(true), "{count} photographs: the last one shows as chosen");
        assert!((1..4).all(|key| rect(&fixture, key).is_none()), "{count} photographs: the first ones left the build");

        fixture.key(Key::Home, Modifiers::NONE).idle(2);
        fixture.key(Key::Enter, Modifiers::NONE).settle();
        assert_eq!(seen.picked.get(), Some(0), "{count} photographs: Home picks the first one");
        let first = rect(&fixture, 0).expect("the first photograph is built again");
        assert!(first.left() >= -EPS && first.right() <= ROOM.x + EPS, "{count} photographs: the first is in view: {first:?}");

        for key in [count / 2, count - 2, 1] {
            seen.reveal.set(Some(key));
            fixture.settle();
            let shown = rect(&fixture, key).expect("a revealed photograph is built");
            assert!(shown.left() >= -EPS && shown.right() <= ROOM.x + EPS, "{count} photographs: photograph {key} is in view: {shown:?}");
        }
    }
    assert_eq!(built_in_view[0], built_in_view[1], "five times the photographs build the same tiles: {built_in_view:?}");
}

/// Without `single_row` a justified grid in a body that scrolls sideways wraps into rows, as it always did.
#[trial]
fn a_grid_that_does_not_ask_for_the_row_is_unchanged() {
    let seen = Seen::default();
    let mut fixture = Fixture::new(move |ui| {
        let order = Photos { count: 40, aspect: seen.aspect.get() };
        Stack::new().fill().scroll(Scroll::horizontal()).show(ui, |ui, _| {
            let grid = TileGrid::new("Photographs").justified().thumb_size(ThumbSize::Large).caption(CaptionPlace::None).natural_height(true);
            let _ = grid.show_items(ui, &order, &mut |key, _| Tile::new(format!("Photo {key}")).thumb(ThumbAspect::SQUARE, |_, _| {}));
        });
    });
    fixture.room(ROOM);
    fixture.window(ROOM);
    fixture.settle();
    let tiles = built(&fixture, 40);
    let mut tops: Vec<i32> = tiles.iter().map(|(_, tile)| tile.top().round() as i32).collect();
    tops.sort_unstable();
    tops.dedup();
    assert!(tops.len() >= 2, "a justified grid still wraps into rows: {tops:?}");
}
