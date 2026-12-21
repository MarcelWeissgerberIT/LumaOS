use crate::policy::{Action, Phase, ResultCode, Session, ROOMS};
use std::collections::VecDeque;
use std::fmt::Write as _;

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
            let _ = writeln!(
                s,
                "{name:12}  {:10}  {state}",
                match i {
                    0 | 2 => text!(role_agent),
                    1 | 3 => text!(role_model),
                    _ => text!(role_tool),
                }
            );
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
            Action::Stop(i) => format_text!(stop_label, room = ROOMS[i]),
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
            ["help"] => text!(command_help).into(),
            ["lang", choice] if crate::language::set(choice) => text!(language_changed).into(),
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
            ["inspect", "17"] => format_text!(inspect_review, diff = text!(project_diff)),
            ["inspect", "18"] => format_text!(inspect_write, diff = text!(project_diff)),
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
    use crate::language::{self, en::expected};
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
    fn language_switch_keeps_the_current_session() {
        macro_rules! check_locale {
            ($code:ident) => {{
                use language::$code::{expected as local, text as label};
                let mut c = Console::new();
                assert_eq!(language::current(), "en");
                c.execute("allow 17");
                c.execute("app new Builds");
                c.execute("app preview");
                c.execute("app add");
                c.execute("diagnose");
                let events = c.audit();
                assert_eq!(
                    c.execute(concat!("lang ", stringify!($code))),
                    label!(language_changed)
                );
                assert_eq!(language::current(), stringify!($code));
                assert_eq!(events, c.audit());
                assert!(c.status().contains(label!(sample_issue)));
                assert_eq!(c.state.pending(), Some(18));
                assert!(c.execute("app status").starts_with("Builds\n1\n"));
                assert!(c.execute("send 23").starts_with(local::TRANSFER_BLOCKED));
                c.execute("preview");
                assert!(c.execute("send 23").contains(local::RESTORED_REPLY));
                c.execute("deny 18");
                assert!(c.audit().contains(local::WRITE_DENIED));
                assert!(c.status().contains(local::STATUS_UNCHANGED));
                c.execute("lang unknown");
                assert_eq!(language::current(), stringify!($code));
                c.execute("lang en");
                assert!(c.status().contains(expected::STATUS_UNCHANGED));
                assert!(c.status().contains(expected::RESTORED_REPLY));
                assert!(!c.status().contains(label!(sample_issue)));
            }};
        }
        check_locale!(de);
        check_locale!(zh);
        check_locale!(fr);
        check_locale!(it);
        check_locale!(fi);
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
        assert!(c.execute("inspect 17").contains(text!(project_diff)));
        c.execute("inspect 18");
        assert_eq!(c.status(), before);
    }
}
