//! Tap-vs-hold state machine for the Super key.
//!
//! Pure logic with no OS calls, so every case is unit-testable.
//! Times are milliseconds from any monotonic clock.
//!
//! Rules (see architecture.md):
//! - Super down, released before `hold_ms`, no other key/button: TAP. Do nothing;
//!   KDE Plasma opens/closes the app menu itself on release.
//! - Super down + any other key or mouse button before `hold_ms`: COMBO
//!   (e.g. Super+Left). Do nothing; KDE handles the shortcut.
//! - Super held alone for `hold_ms`: HOLD. Cancel KDE's pending menu toggle and
//!   start recording.
//! - Super released after HOLD: stop recording and send.
//! - Another key pressed while recording: cancel and throw the audio away.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    SuperDown,
    SuperUp,
    /// Any other key press, or a mouse/tablet button press.
    OtherDown,
    /// Timer fired: Super has been down for `hold_ms`.
    Timeout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::enum_variant_names)]
pub enum Output {
    /// Hold detected: inject the menu-cancel key, then start the mic.
    StartTalk,
    /// Super released after a hold: stop the mic and send the clip.
    StopTalk,
    /// Another key was pressed while talking: stop the mic and drop the clip.
    CancelTalk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Idle,
    Pressed { since: u64 },
    Combo,
    Talking,
}

#[derive(Debug)]
pub struct TapHold {
    hold_ms: u64,
    state: State,
}

impl TapHold {
    pub fn new(hold_ms: u64) -> Self {
        Self {
            hold_ms,
            state: State::Idle,
        }
    }

    /// Milliseconds until the hold threshold, if Super is down alone.
    pub fn timeout_in(&self, now: u64) -> Option<u64> {
        match self.state {
            State::Pressed { since } => Some((since + self.hold_ms).saturating_sub(now)),
            _ => None,
        }
    }

    pub fn handle(&mut self, input: Input, now: u64) -> Option<Output> {
        use Input::*;
        use State::*;
        match (self.state, input) {
            (Idle, SuperDown) => self.state = Pressed { since: now },
            (Pressed { .. }, Timeout) => {
                self.state = Talking;
                return Some(Output::StartTalk);
            }
            (Pressed { .. }, OtherDown) => self.state = Combo,
            (Pressed { .. }, SuperUp) | (Combo, SuperUp) => self.state = Idle,
            (Talking, SuperUp) => {
                self.state = Idle;
                return Some(Output::StopTalk);
            }
            (Talking, OtherDown) => {
                self.state = Combo;
                return Some(Output::CancelTalk);
            }
            // Super released while talking was already cancelled: just reset.
            (Combo, SuperDown) | (Talking, SuperDown) | (Pressed { .. }, SuperDown) => {}
            _ => {}
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::Input::*;
    use super::Output::*;
    use super::*;

    fn run(events: &[(u64, Input)]) -> Vec<Output> {
        let mut sm = TapHold::new(400);
        events
            .iter()
            .filter_map(|&(t, e)| sm.handle(e, t))
            .collect()
    }

    #[test]
    fn tap_does_nothing() {
        assert!(run(&[(0, SuperDown), (120, SuperUp)]).is_empty());
    }

    #[test]
    fn combo_does_nothing() {
        assert!(run(&[(0, SuperDown), (80, OtherDown), (150, SuperUp)]).is_empty());
        // Super+Left where Left comes after the hold threshold still counts as a combo
        // only if Left arrived first; here Left arrives first.
        assert!(run(&[(0, SuperDown), (900, OtherDown), (950, SuperUp)]).is_empty());
    }

    #[test]
    fn hold_starts_and_stops_talk() {
        assert_eq!(
            run(&[(0, SuperDown), (400, Timeout), (1500, SuperUp)]),
            vec![StartTalk, StopTalk]
        );
    }

    #[test]
    fn key_during_talk_cancels() {
        assert_eq!(
            run(&[
                (0, SuperDown),
                (400, Timeout),
                (700, OtherDown),
                (900, SuperUp)
            ]),
            vec![StartTalk, CancelTalk]
        );
    }

    #[test]
    fn timeout_reports_remaining_time() {
        let mut sm = TapHold::new(400);
        assert_eq!(sm.timeout_in(0), None);
        sm.handle(SuperDown, 1000);
        assert_eq!(sm.timeout_in(1150), Some(250));
        sm.handle(Timeout, 1400);
        assert_eq!(sm.timeout_in(1400), None);
    }
}
