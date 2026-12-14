//! The small bar at an edge of the screen. It is a panel that never takes
//! focus, so a click on it leaves the cursor where the user is typing.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use core_graphics::event::CGEvent;
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, State, WebviewUrl};
use tauri_nspanel::{CollectionBehavior, ManagerExt, PanelBuilder, PanelLevel, StyleMask, tauri_panel};

const LABEL: &str = "bar";
// Room for the largest state and the hint above it. bar.css draws inside this.
const WIDTH: f64 = 360.0;
const HEIGHT: f64 = 84.0;
/// Space between the window and the top or bottom of the usable screen.
const GAP: f64 = 4.0;
/// The closest the middle of the pill gets to the left or right of the screen.
const SIDE: f64 = 32.0;
/// How far down the window the middle of the pill is, with the hint above it
/// or below it. bar.css draws it there.
const PILL_LOW: f64 = 63.0;
const PILL_HIGH: f64 = 21.0;
/// From the middle of the pill to the far side of the Notetaker button.
const NOTES_REACH: f64 = 62.0;
/// Between the middle of the pill and a card above or below it.
const CARD_CLEAR: f64 = 27.0;

tauri_panel! {
    panel!(BarPanel {
        config: {
            can_become_key_window: false,
            is_floating_panel: true
        }
    })
}

/// A screen area in points, from the top left of the main screen.
#[derive(Clone, Copy)]
struct Area {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl Area {
    fn contains(&self, (x, y): (f64, f64)) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
enum Edge {
    Bottom,
    Top,
    Left,
    Right,
}

/// Where the person put the bar: an edge, and how far along it (0 to 1, from
/// the left or the top). Not pixels, so it holds on screens of any size.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
struct Placement {
    edge: Edge,
    at: f64,
}

impl Default for Placement {
    fn default() -> Self {
        Placement { edge: Edge::Bottom, at: 0.5 }
    }
}

/// Where the window goes on one screen, and how the page draws inside it.
#[derive(Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Layout {
    #[serde(skip)]
    x: f64,
    #[serde(skip)]
    y: f64,
    /// The middle of the pill, from the left of the window.
    pill_x: f64,
    /// The pill is at the top of the window and the hint below it.
    down: bool,
    /// The Notetaker button goes left of the pill, as there is no room on the right.
    notes_left: bool,
}

impl Layout {
    fn pill_y(&self) -> f64 {
        if self.down { PILL_HIGH } else { PILL_LOW }
    }
}

/// Like `clamp`, but does not panic on a screen too small for the range.
fn keep(value: f64, low: f64, high: f64) -> f64 {
    value.min(high).max(low)
}

/// The window stays wholly on the screen; the pill moves inside it near the sides.
fn layout(area: Area, place: Placement) -> Layout {
    let (right, bottom) = (area.x + area.width, area.y + area.height);
    let along_x = || keep(area.x + place.at * area.width, area.x + SIDE, right - SIDE);
    let along_y = || keep(area.y + place.at * area.height, area.y + GAP + PILL_HIGH, bottom - GAP - PILL_HIGH);
    // The middle of the pill on the screen.
    let (cx, cy) = match place.edge {
        Edge::Bottom => (along_x(), bottom - GAP - PILL_HIGH),
        Edge::Top => (along_x(), area.y + GAP + PILL_HIGH),
        Edge::Left => (area.x + SIDE, along_y()),
        Edge::Right => (right - SIDE, along_y()),
    };
    // The hint goes above the pill unless the window would leave the screen.
    let down = cy - PILL_LOW < area.y;
    let x = keep(cx - WIDTH / 2.0, area.x, right - WIDTH);
    let y = cy - if down { PILL_HIGH } else { PILL_LOW };
    Layout { x, y, pill_x: cx - x, down, notes_left: cx + NOTES_REACH > right }
}

/// The placement for a bar dropped at this point: the nearest edge, at the
/// same spot along it. A point past an edge, such as on the Dock, picks it.
fn snap(area: Area, (x, y): (f64, f64)) -> Placement {
    let edge = [
        (Edge::Bottom, area.y + area.height - y),
        (Edge::Top, y - area.y),
        (Edge::Left, x - area.x),
        (Edge::Right, area.x + area.width - x),
    ]
    .into_iter()
    .min_by(|a, b| a.1.total_cmp(&b.1))
    .map_or(Edge::Bottom, |nearest| nearest.0);
    let at = match edge {
        Edge::Bottom | Edge::Top => (x - area.x) / area.width,
        Edge::Left | Edge::Right => (y - area.y) / area.height,
    };
    Placement { edge, at: keep(at, 0.0, 1.0) }
}

/// The part of the window that reacts to the mouse. It is small at rest, so
/// clicks around the bar still reach the app underneath.
fn hot_area(at: Layout, open: bool) -> Area {
    let (width, height) = if open { (140.0, 46.0) } else { (72.0, 24.0) };
    Area {
        x: at.x + keep(at.pill_x - width / 2.0, 0.0, WIDTH - width),
        y: if at.down { at.y } else { at.y + HEIGHT - height },
        width,
        height,
    }
}

/// Where a card goes to sit next to the bar, and whether that is below it.
fn card_origin(area: Area, bar: Layout, width: f64, height: f64) -> (f64, f64, bool) {
    let pill = bar.y + bar.pill_y();
    let below = pill - CARD_CLEAR - height < area.y;
    let y = if below { pill + CARD_CLEAR } else { pill - CARD_CLEAR - height };
    (
        keep(bar.x + bar.pill_x - width / 2.0, area.x, area.x + area.width - width),
        keep(y, area.y, area.y + area.height - height),
        below,
    )
}

/// The chosen place, and what the thread that moves the window needs.
pub struct Place {
    file: PathBuf,
    saved: Mutex<Placement>,
    /// What the window shows now.
    shown: Mutex<Option<Layout>>,
    dragging: AtomicBool,
}

impl Place {
    fn load(file: PathBuf) -> Self {
        let saved = std::fs::read_to_string(&file).ok().and_then(|json| serde_json::from_str(&json).ok());
        Place { file, saved: Mutex::new(saved.unwrap_or_default()), shown: Mutex::default(), dragging: AtomicBool::new(false) }
    }

    fn choose(&self, place: Placement) {
        *self.saved.lock().unwrap() = place;
        let _ = if place == Placement::default() {
            std::fs::remove_file(&self.file)
        } else {
            std::fs::write(&self.file, serde_json::to_string(&place).unwrap_or_default())
        };
    }
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventSourceButtonState(state: i32, button: u32) -> bool;
}

/// Asked of the system, so a release is never missed.
fn button_down() -> bool {
    // The combined session state, and the left button.
    unsafe { CGEventSourceButtonState(0, 0) }
}

fn cursor() -> Option<(f64, f64)> {
    let source = CGEventSource::new(CGEventSourceStateID::CombinedSessionState).ok()?;
    let point = CGEvent::new(source).ok()?.location();
    Some((point.x, point.y))
}

/// The usable part of the screen the cursor is on.
fn screen(app: &AppHandle, cursor: (f64, f64)) -> Option<Area> {
    let monitors = app.available_monitors().ok()?;
    let monitor = monitors.iter().find(|m| {
        let scale = m.scale_factor();
        let (at, size) = (m.position(), m.size());
        Area {
            x: at.x as f64 / scale,
            y: at.y as f64 / scale,
            width: size.width as f64 / scale,
            height: size.height as f64 / scale,
        }
        .contains(cursor)
    })?;
    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    Some(Area {
        x: area.position.x as f64 / scale,
        y: area.position.y as f64 / scale,
        width: area.size.width as f64 / scale,
        height: area.size.height as f64 / scale,
    })
}

/// Where a card of this size goes next to the bar on the screen in use, and
/// whether that is below it.
pub fn beside(app: &AppHandle, width: f64, height: f64) -> Option<(f64, f64, bool)> {
    let area = screen(app, cursor()?)?;
    let place = *app.state::<Place>().saved.lock().unwrap();
    Some(card_origin(area, layout(area, place), width, height))
}

#[tauri::command]
pub fn get_bar_layout(place: State<Place>) -> Option<Layout> {
    *place.shown.lock().unwrap()
}

/// The pill is being dragged; the thread below moves it until the button is let go.
#[tauri::command]
pub fn bar_drag(place: State<Place>) {
    place.dragging.store(true, Ordering::Relaxed);
}

#[tauri::command]
pub fn bar_moved(place: State<Place>) -> bool {
    *place.saved.lock().unwrap() != Placement::default()
}

/// Puts the bar back at the bottom centre.
#[tauri::command]
pub fn reset_bar(app: AppHandle) {
    app.state::<Place>().choose(Placement::default());
    let _ = app.emit("bar-moved", ());
}

/// `file` remembers where the bar was put.
pub fn create(app: &AppHandle, visible: bool, file: PathBuf) -> tauri::Result<()> {
    app.manage(Place::load(file));
    let panel = PanelBuilder::<_, BarPanel>::new(app, LABEL)
        .url(WebviewUrl::App("bar.html".into()))
        .title("Flow bar")
        .size(tauri::Size::Logical(LogicalSize { width: WIDTH, height: HEIGHT }))
        // Above every other window, including ones other apps keep on top.
        .level(PanelLevel::ScreenSaver)
        .has_shadow(false)
        .transparent(true)
        .no_activate(true)
        .hides_on_deactivate(false)
        .style_mask(StyleMask::empty().borderless().nonactivating_panel())
        .with_window(|w| w.decorations(false).transparent(true).focusable(false).accept_first_mouse(true))
        .collection_behavior(CollectionBehavior::new().can_join_all_spaces().full_screen_auxiliary())
        .build()?;
    panel.hide();
    show(app, visible);
    follow(app.clone());
    Ok(())
}

pub fn show(app: &AppHandle, visible: bool) {
    let Ok(panel) = app.get_webview_panel(LABEL) else { return };
    if visible {
        panel.show();
    } else {
        panel.hide();
    }
}

/// Keeps the bar on the screen in use, moves it while it is dragged, and tells
/// it when the mouse is over it.
fn follow(app: AppHandle) {
    std::thread::spawn(move || {
        let place = app.state::<Place>();
        let mut area = None;
        let mut shown: Option<Layout> = None;
        let mut over = None;
        for tick in 0u64.. {
            let dragging = place.dragging.load(Ordering::Relaxed);
            std::thread::sleep(Duration::from_millis(if dragging { 16 } else { 60 }));
            let (Some(window), Some(mouse)) = (app.get_webview_window(LABEL), cursor()) else { continue };
            if dragging {
                if button_down() {
                    if let Some(at) = shown {
                        let _ = window.set_position(LogicalPosition::new(mouse.0 - at.pill_x, mouse.1 - at.pill_y()));
                    }
                    continue;
                }
                // Let go: snap to the nearest edge of the screen it was dropped on.
                if let Some(here) = screen(&app, mouse) {
                    area = Some(here);
                    place.choose(snap(here, mouse));
                    let _ = app.emit("bar-moved", ());
                }
                place.dragging.store(false, Ordering::Relaxed);
                // The window has to be put in place again, even if nothing changed.
                shown = None;
                over = None;
            }
            // Screens change rarely, so they are checked less often.
            if (tick % 10 == 0 || area.is_none())
                && let Some(here) = screen(&app, mouse)
            {
                area = Some(here);
            }
            let Some(area) = area else { continue };
            let now = layout(area, *place.saved.lock().unwrap());
            if shown != Some(now) {
                let _ = window.set_position(LogicalPosition::new(now.x, now.y));
                *place.shown.lock().unwrap() = Some(now);
                let _ = app.emit_to(LABEL, "bar-layout", ());
                shown = Some(now);
                if dragging {
                    crate::prompt::reposition(&app);
                }
            }
            let hover = hot_area(now, over == Some(true)).contains(mouse);
            if over != Some(hover) {
                let _ = window.set_ignore_cursor_events(!hover);
                let _ = app.emit_to(LABEL, "bar-hover", hover);
                over = Some(hover);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Area = Area { x: 0.0, y: 25.0, width: 1440.0, height: 800.0 };

    fn put(edge: Edge, at: f64) -> Layout {
        layout(SCREEN, Placement { edge, at })
    }

    fn on_screen(area: Area, x: f64, y: f64, width: f64, height: f64) -> bool {
        x >= area.x && y >= area.y && x + width <= area.x + area.width && y + height <= area.y + area.height
    }

    #[test]
    fn sits_at_the_bottom_centre_and_only_reacts_near_the_pill() {
        let at = layout(SCREEN, Placement::default());
        assert_eq!((at.x, at.y, at.pill_x, at.down, at.notes_left), (540.0, 737.0, 180.0, false, false));
        let pill = (720.0, 815.0);
        assert!(hot_area(at, false).contains(pill));
        // Just above the resting pill: only the opened bar reaches there.
        let above = (720.0, 785.0);
        assert!(!hot_area(at, false).contains(above) && hot_area(at, true).contains(above));
        assert!(!hot_area(at, true).contains((560.0, 815.0)));
    }

    #[test]
    fn stays_on_screen_at_every_edge_of_any_screen() {
        // The second is a screen left of and above the main one.
        let small = Area { x: -1024.0, y: -300.0, width: 1024.0, height: 640.0 };
        for area in [SCREEN, small] {
            for edge in [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right] {
                for at in [0.0, 0.03, 0.5, 0.97, 1.0] {
                    let bar = layout(area, Placement { edge, at });
                    assert!(on_screen(area, bar.x, bar.y, WIDTH, HEIGHT), "{edge:?} {at}");
                    for open in [false, true] {
                        let hot = hot_area(bar, open);
                        assert!(on_screen(area, hot.x, hot.y, hot.width, hot.height));
                        assert!(hot.contains((bar.x + bar.pill_x, bar.y + bar.pill_y())));
                    }
                    let (x, y, below) = card_origin(area, bar, 340.0, 170.0);
                    assert!(on_screen(area, x, y, 340.0, 170.0), "card {edge:?} {at}");
                    // The card never covers the pill.
                    let pill = bar.y + bar.pill_y();
                    assert!(if below { y >= pill + 15.0 } else { y + 170.0 <= pill - 15.0 });
                }
            }
        }
    }

    #[test]
    fn draws_toward_the_edge_it_is_on() {
        let top = put(Edge::Top, 0.5);
        assert!(top.down && top.y == SCREEN.y + GAP);
        assert!(hot_area(top, false).contains((720.0, 40.0)));
        let left = put(Edge::Left, 0.5);
        assert_eq!((left.x, left.pill_x, left.down, left.notes_left), (0.0, SIDE, false, false));
        let right = put(Edge::Right, 0.5);
        assert_eq!((right.x, right.pill_x, right.notes_left), (1080.0, WIDTH - SIDE, true));
        // High on a side there is no room for the hint above.
        assert!(put(Edge::Left, 0.0).down);
    }

    #[test]
    fn snaps_to_the_nearest_edge_where_it_was_dropped() {
        assert_eq!(snap(SCREEN, (360.0, 790.0)), Placement { edge: Edge::Bottom, at: 0.25 });
        assert_eq!(snap(SCREEN, (1080.0, 60.0)), Placement { edge: Edge::Top, at: 0.75 });
        assert_eq!(snap(SCREEN, (30.0, 425.0)), Placement { edge: Edge::Left, at: 0.5 });
        assert_eq!(snap(SCREEN, (1400.0, 225.0)), Placement { edge: Edge::Right, at: 0.25 });
        // On the Dock or the menu bar, outside the usable screen.
        assert_eq!(snap(SCREEN, (720.0, 880.0)).edge, Edge::Bottom);
        assert_eq!(snap(SCREEN, (720.0, 5.0)).edge, Edge::Top);
    }

    #[test]
    fn remembers_the_place_across_restarts() {
        let file = std::env::temp_dir().join(format!("wisprblow-bar-{}", std::process::id()));
        let chosen = Placement { edge: Edge::Right, at: 0.25 };
        Place::load(file.clone()).choose(chosen);
        assert_eq!(*Place::load(file.clone()).saved.lock().unwrap(), chosen);
        // Back to the default leaves no file behind.
        Place::load(file.clone()).choose(Placement::default());
        assert!(!file.exists());
    }
}
