use crate::policy::{Action, Phase, ResultCode, Session, ROOMS};
use std::collections::VecDeque;
use std::fmt::Write as _;

pub const TITLE: &str = "LumaOS   /   Agentenkonsole   /   Projekt Nord   /   Simulation";
pub const DIFF: &str = "src/cache.rs  ·  Basis v12  ·  Änderung D7\n- const CACHE_MIB: usize = 512;\n+ const CACHE_MIB: usize = 256;";
pub const HELP: &str = "app new NAME  Zähler entwerfen (Beispielvorlage)\napp preview   Vorschau starten\napp install   In dieser Demo installieren\napp open      App starten\napp add       Zähler in Vorschau oder App erhöhen\napp close     App schließen\napp status    Aktuelle App anzeigen\napp remove    Demo-App und Zähler entfernen\ndiagnose     Beispieldaten lokal auswerten\nsystem       Lokalen Befund zeigen\npreview      Vorschau für Diagnose 23\nsend 23      Einmalige Übertragung simulieren\ndeny 23      Übertragung ablehnen\nstop system  Systemagent stoppen\nstatus       Schutzräume und offener Schritt\ninspect 17   Übergabe an Iris prüfen\ninspect 18   Schreibvorgang prüfen\nallow 17     Übergabe einmal erlauben\nallow 18     Änderung einmal anwenden\ndeny 17      Übergabe ablehnen (analog für 18)\nstop atlas   Raum stoppen und offenen Auftrag abbrechen\naudit        Letzte 64 Ereignisse\nhelp         Befehle anzeigen";
const ROLENAMES: [&str; 5] = ["Agent", "Modell", "Agent", "Modell", "Werkzeug"];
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
        c.log("LumaOS · Fünf Projekträume bereit. Netzwerk gesperrt.");
        c.log("Atlas hat Änderung D7 für src/cache.rs vorgeschlagen.");
        c.log("Offen · 17 · Atlas → Iris + Reviewer · nur D7 lesen");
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
        let mut s = format!("{}\n\nProjektagenten\n", self.assistant.report());
        for (i, name) in ROOMS.iter().enumerate() {
            let state = if self.state.stopped & (1 << i) != 0 {
                "gestoppt"
            } else {
                "bereit"
            };
            let _ = writeln!(s, "{name:12}  {:10}  {state}", ROLENAMES[i]);
        }
        let phase = match self.state.phase {
            Phase::Review => "Offen · 17 · Atlas → Iris + Reviewer · nur D7 lesen",
            Phase::Write => "Offen · 18 · Atlas → patch.apply · D7 auf v12 anwenden",
            Phase::Applied => "D7 angewendet. Nur der simulierte Stand wurde geändert.",
            Phase::NoReview => "17 abgelehnt. Keine Übergabe an Iris.",
            Phase::NoWrite => "18 abgelehnt. D7 bleibt bei Iris, v12 unverändert.",
            Phase::Cancelled => "Auftrag abgebrochen. Keine weitere Freigabe möglich.",
        };
        s.push_str(phase);
        s
    }
    fn decide(&mut self, action: Action) -> String {
        let prefix = match action {
            Action::Stop(i) => format!("Stopp · {}", ROOMS[i]),
            Action::Decide { id, .. } => format!("{id}"),
        };
        let res = self.state.apply(action);
        let info = match res {
            ResultCode::Shared => "Einmal übergeben. Iris hat D7 in der Simulation geprüft.",
            ResultCode::Applied => "Einmal angewendet. Simulierter Stand v13 mit 256 MiB.",
            ResultCode::Denied => "Abgelehnt. Auftrag beendet.",
            ResultCode::Stopped => {
                "Gestoppt. Zugeordnete Modelle stoppen mit. Offene Freigaben erlöschen."
            }
            ResultCode::NotPending => "Gesperrt. Keine offene Anfrage mit dieser Nummer.",
            ResultCode::AlreadyStopped => "Bereits gestoppt.",
            ResultCode::Unknown => "Unbekannter Schutzraum.",
        };
        let mut reply = format!("{prefix} · {info}");
        self.log(&reply);
        if res == ResultCode::Shared {
            let next = "Offen · 18 · Atlas → patch.apply · D7 auf v12 anwenden";
            self.log(next);
            reply.push('\n');
            reply.push_str(next);
        }
        reply
    }
    pub fn execute(&mut self, input: &str) -> String {
        if input.len() > 96 || !input.bytes().all(|b| (32..=126).contains(&b)) {
            return "Ungültige Eingabe.".to_string();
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
                        1 => "App-Entwurf erstellt.",
                        2 => "Vorschau mit eigenen Testdaten gestartet.",
                        3 if old == 2 => "App in dieser Sitzung installiert.",
                        3 => "App geschlossen.",
                        4 => "App aus der lokalen Liste gestartet.",
                        _ => "App aus der Sitzung entfernt.",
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
            ["inspect", "17"] => {
                format!("17 · Atlas → Iris · einmalige Übergabe an Iris und ihr Prüfmodell\n{DIFF}")
            }
            ["inspect", "18"] => {
                format!("18 · Atlas → patch.apply · exakt D7 auf v12, einmalig\n{DIFF}")
            }
            [op @ ("allow" | "deny"), n] if n.bytes().all(|b| b.is_ascii_digit()) => {
                match n.parse::<u32>() {
                    Ok(id) => self.decide(Action::Decide {
                        id,
                        allow: *op == "allow",
                    }),
                    Err(_) => "Ungültige Nummer.".into(),
                }
            }
            ["stop", name] => match ROOMS.iter().position(|v| v == name) {
                Some(i) => self.decide(Action::Stop(i)),
                None => "Unbekannter Schutzraum. Siehe status.".into(),
            },
            _ => "Unbekannter Befehl. Mit help die Befehle anzeigen.".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
        assert!(c.execute("audit").contains("18 · Abgelehnt"));
        assert!(c.execute("status").contains("v12 unverändert"));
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
