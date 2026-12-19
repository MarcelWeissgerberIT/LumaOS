//! Rein lokales Beispiel. Strukturierte Felder aus erfundenen Testdaten.
//! Kein Netzwerk, keine Erkennung von Geheimnissen in Freitext, kein LLM.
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
    issue: &'static str,
}
impl Case {
    pub fn example() -> Self {
        Self {
            user: "Lea Winter",
            project: "Nord",
            issue: "Speicherlimit beim Build erreicht",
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
    // Lesbare, deterministische Platzhalter für die Demo. Kein Produktivformat.
    fn packet(&self, c: &Case) -> Packet {
        Packet {
            request: self.request,
            person: format!("[P{}]", self.request),
            project: format!("[R{}]", self.request),
            issue: c.issue,
        }
    }
    fn restore(&self, reply: &Reply) -> Option<String> {
        if reply.request != self.request
            || reply.person != format!("[P{}]", self.request)
            || reply.project != format!("[R{}]", self.request)
        {
            return None;
        }
        Some(format!(
            "{}, reduziere für {} die Zahl paralleler Build-Aufträge.",
            self.user, self.project
        ))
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
    result: String,
}
impl Assistant {
    pub fn new() -> Self {
        Self {
            stage: Stage::Ready,
            case: Case::example(),
            binding: None,
            result: String::new(),
        }
    }
    pub fn report(&self) -> String {
        let local = format!(
            "{} · {} · {}",
            self.case.user, self.case.project, self.case.issue
        );
        match self.stage {
            Stage::Ready=>"Lokaler Systemagent bereit. Mit diagnose die Beispieldaten auswerten.".into(),
            Stage::Local=>format!("Lokaler Befund\n{local}\n\nNächster Schritt\nParallele Build-Aufträge reduzieren. Die Diagnose bleibt auf diesem Gerät."),
            Stage::Preview=>format!("Nur lokal\n{local}\n\nVorschau für den Diagnosedienst · 23\n{}",self.binding.as_ref().unwrap().packet(&self.case).render()),
            Stage::Returned=>self.result.clone(),
            Stage::Denied=>"Übertragung abgelehnt. Die Zuordnung wurde verworfen. Die lokale Diagnose bleibt verfügbar.".into(),
            Stage::Stopped=>"Systemagent und eigenes Modell gestoppt. Offene Übertragungen sind gesperrt.".into(),
        }
    }
    pub fn operate(&mut self, cmd: &str) -> &'static str {
        match (self.stage, cmd) {
            (Stage::Ready, "diagnose") => {
                self.stage = Stage::Local;
                "Lokale Diagnose abgeschlossen. Keine Daten übermittelt."
            }
            (Stage::Local, "preview") => {
                self.binding = Some(Binding {
                    request: 23,
                    user: self.case.user,
                    project: self.case.project,
                });
                self.stage = Stage::Preview;
                "Vorschau 23 bereit. Noch keine Übertragung."
            }
            (Stage::Preview, "send 23") => {
                let binding = self.binding.take().unwrap();
                let packet = binding.packet(&self.case);
                let preview = packet.render();
                let reply = simulated_service(packet);
                if let Some(text) = binding.restore(&reply) {
                    self.result=format!("Simulierter Ausgang\n{preview}\n\nSimulierte Antwort\n{}, reduziere für {} die Zahl paralleler Build-Aufträge.\n\nLokal aufgelöste Antwort\n{text}",reply.person,reply.project);
                    self.stage = Stage::Returned;
                    "Simulation 23 abgeschlossen. Nur lokal zugeordnet."
                } else {
                    self.stage = Stage::Denied;
                    "Antwort verworfen. Falsche Zuordnung."
                }
            }
            (Stage::Preview, "deny 23") => {
                self.binding = None;
                self.stage = Stage::Denied;
                "Übertragung 23 abgelehnt."
            }
            (Stage::Stopped, _) => "Gesperrt. Systemagent gestoppt.",
            (_, "stop system") => {
                self.binding = None;
                self.stage = Stage::Stopped;
                "Systemagent gestoppt."
            }
            _ => "Gesperrt. Keine passende offene Aktion.",
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_export_without_preview() {
        let mut a = Assistant::new();
        assert!(a.operate("send 23").starts_with("Gesperrt"));
        a.operate("diagnose");
        assert!(a.operate("send 23").starts_with("Gesperrt"));
        assert!(a.binding.is_none());
    }
    #[test]
    fn no_raw_names_in_packet() {
        let mut a = Assistant::new();
        a.operate("diagnose");
        a.operate("preview");
        let p = a.binding.as_ref().unwrap().packet(&a.case).render();
        assert!(!p.contains(a.case.user) && !p.contains(a.case.project));
        a.operate("send 23");
        assert!(a.report().contains("Lea Winter, reduziere für Nord"));
        assert!(a.binding.is_none());
        assert!(a.operate("send 23").starts_with("Gesperrt"));
    }
    #[test]
    fn no_transfer_after_stop_or_rejection() {
        for cmd in ["stop system", "deny 23"] {
            let mut a = Assistant::new();
            a.operate("diagnose");
            a.operate("preview");
            a.operate(cmd);
            assert!(a.binding.is_none());
            assert!(a.operate("send 23").starts_with("Gesperrt"));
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
