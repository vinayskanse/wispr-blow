//! The Fn (globe) key: tap it to start dictating and tap again to stop,
//! or hold Fn + Space to talk. Fn + Control is command mode and Fn + 1 to 5 run
//! transforms. Esc throws a dictation away. macOS has no normal shortcut API for Fn,
//! so this watches the keyboard with an event tap (needs the same permission
//! as pasting).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::sync::mpsc::Sender;
use std::time::Duration;

use core_foundation::runloop::{CFRunLoop, kCFRunLoopCommonModes, kCFRunLoopDefaultMode};
use core_graphics::event::{
    CGEvent, CGEventFlags, CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement,
    CGEventType, CallbackResult, EventField,
};

const KEY_FN: i64 = 63;
const KEY_SPACE: i64 = 49;
const KEY_M: i64 = 46;
const KEY_ESC: i64 = 53;
const KEY_CONTROL: [i64; 2] = [59, 62];
/// The keys 1 to 5 above the letters.
const KEY_DIGITS: [i64; 5] = [18, 19, 20, 21, 23];

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Action {
    /// Fn was tapped on its own.
    Toggle,
    /// Fn + Space went down.
    HoldStart,
    /// Fn + Space was let go.
    HoldEnd,
    /// The bar was clicked to start: it then shows buttons to cancel and finish.
    Click,
    /// Throw away what is being recorded.
    Cancel,
    /// Fn+M: open the meeting notes panel and start or stop a meeting.
    Notes,
    /// Fn + Control went down: what is said next is an instruction.
    CommandStart,
    CommandEnd,
    /// Fn + a number: run that transform, counted from 0.
    Transform(u8),
}

#[derive(Debug, Clone, Copy)]
pub enum Input {
    Fn(bool),
    Space(bool),
    /// The M key, down or up.
    M(bool),
    /// The Esc key, down or up.
    Esc(bool),
    Control(bool),
    /// A number key from 1 to 5, counted from 0, down or up.
    Digit(u8, bool),
    /// Any other key or modifier.
    Other,
}

#[derive(Default)]
pub struct Keys {
    fn_down: bool,
    /// Nothing else was pressed since Fn went down.
    tap: bool,
    holding: bool,
    /// Space belongs to us until it is released.
    space_taken: bool,
    /// The same for M.
    notes_taken: bool,
    /// And for Esc.
    esc_taken: bool,
    /// Number keys hidden until released, one bit each.
    digits_taken: u8,
    control_down: bool,
    commanding: bool,
    /// A dictation is being recorded, so Esc means cancel.
    pub recording: bool,
}

impl Keys {
    /// Returns what to do, and whether to hide this key from other apps.
    pub fn handle(&mut self, input: Input) -> (Option<Action>, bool) {
        match input {
            Input::Fn(true) => {
                self.fn_down = true;
                self.tap = !self.control_down;
                self.commanding = self.control_down;
                (self.commanding.then_some(Action::CommandStart), false)
            }
            Input::Fn(false) => {
                self.fn_down = false;
                let action = if std::mem::take(&mut self.commanding) {
                    Some(Action::CommandEnd)
                } else if std::mem::take(&mut self.holding) {
                    Some(Action::HoldEnd)
                } else if self.tap {
                    Some(Action::Toggle)
                } else {
                    None
                };
                self.tap = false;
                (action, false)
            }
            Input::Control(down) => {
                self.control_down = down;
                if down {
                    self.tap = false;
                }
                let action = if down && self.fn_down && !self.holding && !self.commanding {
                    self.commanding = true;
                    Some(Action::CommandStart)
                } else if !down && std::mem::take(&mut self.commanding) {
                    Some(Action::CommandEnd)
                } else {
                    None
                };
                (action, false)
            }
            Input::Digit(n, true) if self.digits_taken & (1 << n) != 0 => (None, true),
            Input::Digit(n, true) if self.fn_down => {
                self.digits_taken |= 1 << n;
                self.tap = false;
                (Some(Action::Transform(n)), true)
            }
            Input::Digit(n, false) => {
                let taken = self.digits_taken & (1 << n) != 0;
                self.digits_taken &= !(1 << n);
                (None, taken)
            }
            Input::Digit(_, true) => {
                self.tap = false;
                (None, false)
            }
            Input::M(true) if self.notes_taken => (None, true),
            Input::M(true) if self.fn_down => {
                self.notes_taken = true;
                self.tap = false;
                (Some(Action::Notes), true)
            }
            Input::M(false) => (None, std::mem::take(&mut self.notes_taken)),
            Input::M(true) => {
                self.tap = false;
                (None, false)
            }
            Input::Esc(true) if self.esc_taken => (None, true),
            // Only while recording: otherwise Esc belongs to the app in front.
            Input::Esc(true) if self.recording => {
                self.esc_taken = true;
                self.tap = false;
                self.holding = false;
                self.commanding = false;
                (Some(Action::Cancel), true)
            }
            Input::Esc(false) => (None, std::mem::take(&mut self.esc_taken)),
            Input::Esc(true) => {
                self.tap = false;
                (None, false)
            }
            // Key repeat while Space stays down.
            Input::Space(true) if self.space_taken => (None, true),
            Input::Space(true) if self.fn_down => {
                self.tap = false;
                self.holding = true;
                self.space_taken = true;
                (Some(Action::HoldStart), true)
            }
            Input::Space(false) if self.space_taken => {
                self.space_taken = false;
                let action = std::mem::take(&mut self.holding).then_some(Action::HoldEnd);
                (action, true)
            }
            Input::Space(_) | Input::Other => {
                self.tap = false;
                (None, false)
            }
        }
    }
}

fn read(kind: CGEventType, event: &CGEvent) -> Option<Input> {
    let code = event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE);
    match kind {
        CGEventType::FlagsChanged if code == KEY_FN => Some(Input::Fn(
            event.get_flags().contains(CGEventFlags::CGEventFlagSecondaryFn),
        )),
        CGEventType::FlagsChanged if KEY_CONTROL.contains(&code) => {
            Some(Input::Control(event.get_flags().contains(CGEventFlags::CGEventFlagControl)))
        }
        CGEventType::FlagsChanged => Some(Input::Other),
        CGEventType::KeyDown | CGEventType::KeyUp if code == KEY_SPACE => {
            Some(Input::Space(matches!(kind, CGEventType::KeyDown)))
        }
        CGEventType::KeyDown if code == KEY_M => Some(Input::M(true)),
        CGEventType::KeyUp if code == KEY_M => Some(Input::M(false)),
        CGEventType::KeyDown if code == KEY_ESC => Some(Input::Esc(true)),
        CGEventType::KeyUp if code == KEY_ESC => Some(Input::Esc(false)),
        CGEventType::KeyDown | CGEventType::KeyUp if KEY_DIGITS.contains(&code) => {
            let n = KEY_DIGITS.iter().position(|&k| k == code).unwrap_or(0) as u8;
            Some(Input::Digit(n, matches!(kind, CGEventType::KeyDown)))
        }
        CGEventType::KeyDown => Some(Input::Other),
        _ => None,
    }
}

/// Watches the keyboard on its own thread, waiting for permission if needed.
pub fn listen(actions: Sender<Action>, enabled: Arc<AtomicBool>, recording: impl Fn() -> bool + Clone + Send + 'static) {
    std::thread::spawn(move || {
        let tap = loop {
            let keys = Mutex::new(Keys::default());
            let actions = actions.clone();
            let enabled = enabled.clone();
            let recording = recording.clone();
            let tap = CGEventTap::new(
                CGEventTapLocation::Session,
                CGEventTapPlacement::HeadInsertEventTap,
                CGEventTapOptions::Default,
                vec![CGEventType::KeyDown, CGEventType::KeyUp, CGEventType::FlagsChanged],
                move |_, kind, event| {
                    let Some(input) = read(kind, event) else {
                        return CallbackResult::Keep;
                    };
                    let mut keys = keys.lock().unwrap();
                    // Switched off in the menu: every key goes to other apps.
                    if !enabled.load(Ordering::Relaxed) {
                        *keys = Keys::default();
                        return CallbackResult::Keep;
                    }
                    if let Input::Esc(true) = input {
                        keys.recording = recording();
                    }
                    let (action, hide) = keys.handle(input);
                    if let Some(action) = action {
                        let _ = actions.send(action);
                    }
                    if hide { CallbackResult::Drop } else { CallbackResult::Keep }
                },
            );
            match tap {
                Ok(tap) => break tap,
                // Not allowed yet. Try again once the user has granted it.
                Err(()) => std::thread::sleep(Duration::from_secs(2)),
            }
        };
        let source = tap
            .mach_port()
            .create_runloop_source(0)
            .expect("event tap run loop source");
        CFRunLoop::get_current().add_source(&source, unsafe { kCFRunLoopCommonModes });
        loop {
            // macOS switches a slow tap off; switch it back on.
            tap.enable();
            CFRunLoop::run_in_mode(unsafe { kCFRunLoopDefaultMode }, Duration::from_secs(1), false);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use Action::*;
    use Input::*;

    fn run(inputs: &[Input]) -> Vec<Action> {
        let mut keys = Keys::default();
        inputs.iter().filter_map(|&i| keys.handle(i).0).collect()
    }

    #[test]
    fn tapping_fn_toggles_each_time() {
        assert_eq!(run(&[Fn(true), Fn(false), Fn(true), Fn(false)]), [Toggle, Toggle]);
    }

    #[test]
    fn fn_space_is_hold_to_talk_in_either_release_order() {
        assert_eq!(run(&[Fn(true), Space(true), Space(false), Fn(false)]), [HoldStart, HoldEnd]);
        assert_eq!(run(&[Fn(true), Space(true), Fn(false), Space(false)]), [HoldStart, HoldEnd]);
    }

    #[test]
    fn fn_m_opens_notes_once_and_hides_the_key() {
        let mut keys = Keys::default();
        keys.handle(Fn(true));
        assert_eq!(keys.handle(M(true)), (Some(Action::Notes), true));
        assert_eq!(keys.handle(M(true)), (None, true), "key repeat");
        assert_eq!(keys.handle(M(false)), (None, true));
        assert_eq!(keys.handle(Fn(false)), (None, false), "no dictation toggle after fn+M");
        assert_eq!(keys.handle(M(true)), (None, false), "plain M is untouched");
        assert_eq!(keys.handle(M(false)), (None, false));
    }

    #[test]
    fn esc_cancels_only_while_recording() {
        let mut keys = Keys::default();
        assert_eq!(keys.handle(Esc(true)), (None, false), "Esc is left alone when not recording");
        assert_eq!(keys.handle(Esc(false)), (None, false));
        keys.recording = true;
        assert_eq!(keys.handle(Esc(true)), (Some(Cancel), true));
        assert_eq!(keys.handle(Esc(true)), (None, true), "key repeat");
        assert_eq!(keys.handle(Esc(false)), (None, true));
    }

    #[test]
    fn fn_control_is_command_mode_in_either_order() {
        assert_eq!(run(&[Fn(true), Control(true), Control(false), Fn(false)]), [CommandStart, CommandEnd]);
        assert_eq!(run(&[Control(true), Fn(true), Fn(false), Control(false)]), [CommandStart, CommandEnd]);
        assert_eq!(run(&[Control(true), Control(false)]), [], "Control alone is left alone");
    }

    #[test]
    fn fn_number_runs_a_transform_and_hides_the_key() {
        let mut keys = Keys::default();
        assert_eq!(keys.handle(Digit(0, true)), (None, false), "plain numbers are untouched");
        keys.handle(Digit(0, false));
        keys.handle(Fn(true));
        assert_eq!(keys.handle(Digit(1, true)), (Some(Transform(1)), true));
        assert_eq!(keys.handle(Digit(1, true)), (None, true), "key repeat");
        assert_eq!(keys.handle(Digit(1, false)), (None, true));
        assert_eq!(keys.handle(Fn(false)), (None, false), "no dictation toggle");
    }

    #[test]
    fn fn_with_another_key_does_nothing() {
        assert_eq!(run(&[Fn(true), Other, Fn(false)]), []);
    }

    #[test]
    fn space_is_hidden_only_while_used_for_dictation() {
        let mut keys = Keys::default();
        assert!(!keys.handle(Space(true)).1);
        assert!(!keys.handle(Space(false)).1);
        keys.handle(Fn(true));
        assert!(keys.handle(Space(true)).1);
        assert!(keys.handle(Space(true)).1, "key repeat");
        keys.handle(Fn(false));
        assert!(keys.handle(Space(false)).1);
        assert!(!keys.handle(Space(true)).1);
    }
}
