#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    SuperDown,
    SuperUp,
    OtherDown,
    Timeout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::enum_variant_names)]
pub enum Output {
    StartTalk,
    StopTalk,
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
