use crate::policy::{Action, Phase, ResultCode, Session, ROOMS};
use std::collections::VecDeque;
use std::fmt::Write as _;

pub const TITLE: &str = text!(console_title);
pub const DIFF: &str = text!(project_diff);
pub const HELP: &str = text!(command_help);
const ROLENAMES: [&str; 5] = [
    text!(role_agent),
    text!(role_model),
    text!(role_agent),
    text!(role_model),
    text!(role_tool),
];
const AUDIT_LIMIT: usize = 64;
pub struct Console {
    pub state: Session,
    pub studio: crate::studio::Studio,
    pub assistant: crate::system::Assistant,
    events: VecDeque<String>,
    number: u64,
}

impl Console {
    pub fn new() -> Self {
        let mut c = Self {
            state: Session::new(),
            studio: crate::studio::Studio::new(),
            assistant: crate::system::Assistant::new(),
            events: VecDeque::new(),
            number: 0,
        };
        c.log(text!(rooms_ready));
        c.log(text!(change_proposed));
        c.log(text!(review_pending));
        c
    }
    fn log(&mut self, text: &str) {
        self.number += 1;
        if self.events.len() == AUDIT_LIMIT {
            self.events.pop_front();
        }
        self.events
            .push_back(format!("{:03}  {}", self.number, text));
    }
    pub fn audit(&self) -> String {
        self.events.iter().cloned().collect::<Vec<_>>().join("\n")
    }
    pub fn status(&self) -> String {
        let mut s = format!("{}\n\n{}\n", self.assistant.report(), text!(project_agents));
        for (i, name) in ROOMS.iter().enumerate() {
            let state = if self.state.stopped & (1 << i) != 0 {
                text!(room_stopped)
            } else {
                text!(room_ready)
            };
            let _ = writeln!(s, "{name:12}  {:10}  {state}", ROLENAMES[i]);
        }
        let phase = match self.state.phase {
            Phase::Review => text!(review_pending),
            Phase::Write => text!(write_pending),
            Phase::Applied => text!(write_applied),
            Phase::NoReview => text!(review_denied),
            Phase::NoWrite => text!(write_denied),
            Phase::Cancelled => text!(request_cancelled),
        };
        s.push_str(phase);
        s
    }
    fn decide(&mut self, action: Action) -> String {
        let prefix = match action {
            Action::Stop(i) => format!(text!(stop_label), room = ROOMS[i]),
            Action::Decide { id, .. } => format!("{id}"),
        };
        let res = self.state.apply(action);
        let info = match res {
            ResultCode::Shared => text!(review_completed),
            ResultCode::Applied => text!(write_completed),
            ResultCode::Denied => text!(request_denied),
            ResultCode::Stopped => text!(stop_completed),
            ResultCode::NotPending => text!(request_not_pending),
            ResultCode::AlreadyStopped => text!(already_stopped),
            ResultCode::Unknown => text!(unknown_room),
        };
        let mut reply = format!("{prefix} · {info}");
        self.log(&reply);
        if res == ResultCode::Shared {
            let next = text!(write_pending);
            self.log(next);
            reply.push('\n');
            reply.push_str(next);
        }
        reply
    }
    pub fn execute(&mut self, input: &str) -> String {
        if input.len() > 96 || !input.bytes().all(|b| (32..=126).contains(&b)) {
            return text!(invalid_input).to_string();
        }
        let words: Vec<&str> = input.split_ascii_whitespace().collect();
        match words.as_slice() {
            ["help"] => HELP.into(),
            ["app", "status"] => self.studio.summary(),
            ["app", ..] => {
                let old = self.studio.state();
                let result = self.studio.execute(&words);
                if old != self.studio.state() {
                    let event = match self.studio.state() {
                        1 => text!(draft_created),
                        2 => text!(preview_started),
                        3 if old == 2 => text!(app_installed),
                        3 => text!(app_closed),
                        4 => text!(app_launched),
                        _ => text!(app_removed),
                    };
                    self.log(event);
                }
                result
            }
            ["system"] => self.assistant.report(),
            ["diagnose"] | ["preview"] | ["send", "23"] | ["deny", "23"] | ["stop", "system"] => {
                let info = self.assistant.operate(&words.join(" "));
                self.log(info);
                format!("{info}\n{}", self.assistant.report())
            }
            ["status"] => self.status(),
            ["audit"] => self.audit(),
            ["inspect", "17"] => format!(text!(inspect_review), diff = DIFF),
            ["inspect", "18"] => format!(text!(inspect_write), diff = DIFF),
            [op @ ("allow" | "deny"), n] if n.bytes().all(|b| b.is_ascii_digit()) => {
                match n.parse::<u32>() {
                    Ok(id) => self.decide(Action::Decide {
                        id,
                        allow: *op == "allow",
                    }),
                    Err(_) => text!(invalid_number).into(),
                }
            }
            ["stop", name] => match ROOMS.iter().position(|v| v == name) {
                Some(i) => self.decide(Action::Stop(i)),
                None => text!(unknown_stop_target).into(),
            },
            _ => text!(unknown_command).into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expected;
    #[test]
    fn private_fields_not_logged() {
        let mut c = Console::new();
        for cmd in ["diagnose", "preview", "send 23"] {
            c.execute(cmd);
        }
        assert!(!c.audit().contains("Lea Winter"));
        assert!(!c.audit().contains("[P23]"));
        assert_eq!(c.state.pending(), Some(17));
    }
    #[test]
    fn commands_are_not_shell_input() {
        let mut c = Console::new();
        for line in [
            "allow 17; ls",
            "allow 17\nallow 18",
            "\x1b]52;",
            "allow 17 path",
            "stop xyz",
            "allow 4294967296",
        ] {
            c.execute(line);
            assert_eq!(c.state.pending(), Some(17));
            assert!(!c.audit().contains(line));
        }
    }
    #[test]
    fn same_state_in_status_and_audit() {
        let mut c = Console::new();
        c.execute("allow 17");
        c.execute("deny 18");
        assert!(c.execute("audit").contains(expected::WRITE_DENIED));
        assert!(c.execute("status").contains(expected::STATUS_UNCHANGED));
    }
    #[test]
    fn bounded_events() {
        let mut c = Console::new();
        for _ in 0..200 {
            c.execute("allow 18");
        }
        assert_eq!(c.audit().lines().count(), AUDIT_LIMIT);
    }
    #[test]
    fn inspect_is_read_only() {
        let mut c = Console::new();
        let before = c.status();
        assert!(c.execute("inspect 17").contains(DIFF));
        c.execute("inspect 18");
        assert_eq!(c.status(), before);
    }
}
