//! Local demonstration with structured, fictional sample data.
//! No networking, secret detection in free text or LLM.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Stage {
    Ready,
    Local,
    Preview,
    Returned,
    Denied,
    Stopped,
}

pub struct Case {
    user: &'static str,
    project: &'static str,
}
impl Case {
    pub fn example() -> Self {
        Self {
            user: "Lea Winter",
            project: "Nord",
        }
    }
}
struct Binding {
    request: u32,
    user: &'static str,
    project: &'static str,
}
struct Packet {
    request: u32,
    person: String,
    project: String,
    issue: &'static str,
}
impl Packet {
    fn render(&self) -> String {
        format!("{} · {} · {}", self.person, self.project, self.issue)
    }
}
impl Binding {
    // Readable, deterministic placeholders for demonstration purposes only.
    fn packet(&self) -> Packet {
        Packet {
            request: self.request,
            person: format!("[P{}]", self.request),
            project: format!("[R{}]", self.request),
            issue: text!(sample_issue),
        }
    }
    fn restore(&self, reply: &Reply) -> Option<Case> {
        if reply.request != self.request
            || reply.person != format!("[P{}]", self.request)
            || reply.project != format!("[R{}]", self.request)
        {
            return None;
        }
        Some(Case {
            user: self.user,
            project: self.project,
        })
    }
}
struct Reply {
    request: u32,
    person: String,
    project: String,
}
fn simulated_service(p: Packet) -> Reply {
    Reply {
        request: p.request,
        person: p.person,
        project: p.project,
    }
}

pub struct Assistant {
    pub stage: Stage,
    case: Case,
    binding: Option<Binding>,
    // Keep the validated fields so the active report can change languages.
    result: Option<(Reply, Case)>,
}
impl Assistant {
    pub fn new() -> Self {
        Self {
            stage: Stage::Ready,
            case: Case::example(),
            binding: None,
            result: None,
        }
    }
    pub fn report(&self) -> String {
        let local = format!(
            "{} · {} · {}",
            self.case.user,
            self.case.project,
            text!(sample_issue)
        );
        match self.stage {
            Stage::Ready => text!(system_ready).into(),
            Stage::Local => format!(
                "{}\n{local}\n\n{}\n{}",
                text!(local_findings),
                text!(next_step),
                text!(build_recommendation)
            ),
            Stage::Preview => format!(
                "{}\n{local}\n\n{}\n{}",
                text!(local_only),
                text!(service_preview),
                self.binding.as_ref().unwrap().packet().render()
            ),
            Stage::Returned => {
                let (reply, restored) = self.result.as_ref().unwrap();
                format!(
                    "{}\n{} · {} · {}\n\n{}\n{}\n\n{}\n{}",
                    text!(simulated_outbound),
                    reply.person,
                    reply.project,
                    text!(sample_issue),
                    text!(simulated_response),
                    format_text!(build_advice, person = reply.person, project = reply.project),
                    text!(restored_response),
                    format_text!(
                        build_advice,
                        person = restored.user,
                        project = restored.project
                    ),
                )
            }
            Stage::Denied => text!(system_denied).into(),
            Stage::Stopped => text!(system_stopped).into(),
        }
    }
    pub fn operate(&mut self, cmd: &str) -> &'static str {
        match (self.stage, cmd) {
            (Stage::Ready, "diagnose") => {
                self.stage = Stage::Local;
                text!(diagnosis_complete)
            }
            (Stage::Local, "preview") => {
                self.binding = Some(Binding {
                    request: 23,
                    user: self.case.user,
                    project: self.case.project,
                });
                self.stage = Stage::Preview;
                text!(preview_ready)
            }
            (Stage::Preview, "send 23") => {
                let binding = self.binding.take().unwrap();
                let reply = simulated_service(binding.packet());
                if let Some(restored) = binding.restore(&reply) {
                    self.result = Some((reply, restored));
                    self.stage = Stage::Returned;
                    text!(simulation_complete)
                } else {
                    self.stage = Stage::Denied;
                    text!(reply_mismatch)
                }
            }
            (Stage::Preview, "deny 23") => {
                self.binding = None;
                self.stage = Stage::Denied;
                text!(transfer_denied)
            }
            (Stage::Stopped, _) => text!(system_locked),
            (_, "stop system") => {
                self.binding = None;
                self.result = None;
                self.stage = Stage::Stopped;
                text!(system_stop_confirmed)
            }
            _ => text!(action_unavailable),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::en::expected;
    #[test]
    fn no_export_without_preview() {
        let mut a = Assistant::new();
        assert!(a.operate("send 23").starts_with(expected::TRANSFER_BLOCKED));
        a.operate("diagnose");
        assert!(a.operate("send 23").starts_with(expected::TRANSFER_BLOCKED));
        assert!(a.binding.is_none());
    }
    #[test]
    fn no_raw_names_in_packet() {
        let mut a = Assistant::new();
        a.operate("diagnose");
        a.operate("preview");
        let p = a.binding.as_ref().unwrap().packet().render();
        assert!(!p.contains(a.case.user) && !p.contains(a.case.project));
        a.operate("send 23");
        assert!(a.report().contains(expected::RESTORED_REPLY));
        assert!(a.binding.is_none());
        assert!(a.operate("send 23").starts_with(expected::TRANSFER_BLOCKED));
    }
    #[test]
    fn no_transfer_after_stop_or_rejection() {
        for cmd in ["stop system", "deny 23"] {
            let mut a = Assistant::new();
            a.operate("diagnose");
            a.operate("preview");
            a.operate(cmd);
            assert!(a.binding.is_none());
            assert!(a.operate("send 23").starts_with(expected::TRANSFER_BLOCKED));
        }
    }
    #[test]
    fn foreign_tokens_are_not_resolved() {
        let b = Binding {
            request: 23,
            user: "Lea",
            project: "Nord",
        };
        for (request, person, project) in [
            (7, "[P23]", "[R23]"),
            (23, "[P01]", "[R23]"),
            (23, "[P23]", "[R23] !"),
        ] {
            assert!(b
                .restore(&Reply {
                    request,
                    person: person.into(),
                    project: project.into()
                })
                .is_none())
        }
    }
}
