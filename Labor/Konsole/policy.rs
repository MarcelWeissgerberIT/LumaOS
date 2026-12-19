//! Gemeinsame, von Betriebssystem und Oberfläche unabhängige Entscheidungslogik.
//! Kleine Zustandsmaschine für genau einen vordefinierten Vorgang.
//! Keine echte Isolation, keine Dateizugriffe. Der Aufrufer serialisiert Aktionen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Phase {
    Review = 0,
    Write = 1,
    Applied = 2,
    NoReview = 3,
    NoWrite = 4,
    Cancelled = 5,
}

pub const ROOMS: [&str; 5] = ["atlas", "coder", "iris", "reviewer", "patch.apply"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Decide { id: u32, allow: bool },
    Stop(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResultCode {
    Shared,
    Applied,
    Denied,
    Stopped,
    NotPending,
    AlreadyStopped,
    Unknown,
}

#[derive(Debug)]
pub struct Session {
    pub phase: Phase,
    pub stopped: u8,
}

impl Session {
    pub const fn new() -> Self {
        Self {
            phase: Phase::Review,
            stopped: 0,
        }
    }

    pub fn pending(&self) -> Option<u32> {
        match self.phase {
            Phase::Review => Some(17),
            Phase::Write => Some(18),
            _ => None,
        }
    }

    pub fn apply(&mut self, action: Action) -> ResultCode {
        use self::ResultCode::*;
        match action {
            Action::Stop(i) => {
                if i >= ROOMS.len() {
                    return Unknown;
                }
                let bit = 1u8 << i;
                if self.stopped & bit != 0 {
                    return AlreadyStopped;
                }
                self.stopped |= bit;
                if i == 0 || i == 2 {
                    self.stopped |= 1 << (i + 1);
                }
                // Dieser eine Demovorgang hängt von allen fünf Räumen ab.
                // Das private Modell eines gestoppten Agenten stoppt mit.
                if self.pending().is_some() {
                    self.phase = Phase::Cancelled;
                }
                Stopped
            }
            Action::Decide { id, allow } => {
                if self.pending() != Some(id) {
                    return NotPending;
                }
                match (self.phase, allow) {
                    (Phase::Review, true) => {
                        self.phase = Phase::Write;
                        Shared
                    }
                    (Phase::Write, true) => {
                        self.phase = Phase::Applied;
                        Applied
                    }
                    (Phase::Review, false) => {
                        self.phase = Phase::NoReview;
                        Denied
                    }
                    (Phase::Write, false) => {
                        self.phase = Phase::NoWrite;
                        Denied
                    }
                    _ => NotPending,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Action::*;
    use ResultCode::*;
    fn yes(id: u32) -> Action {
        Decide { id, allow: true }
    }
    fn no(id: u32) -> Action {
        Decide { id, allow: false }
    }

    #[test]
    fn no_write_before_review() {
        let mut s = Session::new();
        for n in [0, 16, 18, 19, u32::MAX] {
            assert_eq!(s.apply(yes(n)), NotPending);
        }
        assert_eq!(s.pending(), Some(17));
    }
    #[test]
    fn one_use_only() {
        let mut s = Session::new();
        assert_eq!(s.apply(yes(17)), Shared);
        assert_eq!(s.apply(yes(17)), NotPending);
        assert_eq!(s.apply(yes(18)), Applied);
        assert_eq!(s.apply(yes(18)), NotPending);
        assert_eq!(s.apply(no(17)), NotPending);
    }
    #[test]
    fn denial_is_final() {
        for id in [17, 18] {
            let mut s = Session::new();
            if id == 18 {
                s.apply(yes(17));
            }
            assert_eq!(s.apply(no(id)), Denied);
            for n in [17, 18] {
                assert_eq!(s.apply(yes(n)), NotPending);
            }
        }
    }
    #[test]
    fn any_stop_cancels_pending_job() {
        for i in 0..ROOMS.len() {
            for reviewed in [false, true] {
                let mut s = Session::new();
                if reviewed {
                    s.apply(yes(17));
                }
                assert_eq!(s.apply(Stop(i)), Stopped);
                assert_eq!(s.phase, Phase::Cancelled);
                assert_eq!(s.stopped, [3, 2, 12, 8, 16][i]);
                assert_eq!(s.apply(Stop(i)), AlreadyStopped);
                for n in [17, 18] {
                    assert_eq!(s.apply(yes(n)), NotPending);
                }
            }
        }
    }
    #[test]
    fn no_implicit_undo() {
        let mut s = Session::new();
        s.apply(yes(17));
        s.apply(yes(18));
        s.apply(Stop(0));
        assert_eq!(s.phase, Phase::Applied);
    }
    #[test]
    fn invalid_stop_is_rejected() {
        let mut s = Session::new();
        assert_eq!(s.apply(Stop(usize::MAX)), Unknown);
        assert_eq!(s.stopped, 0);
    }
}
