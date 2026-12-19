//! Deklarative Zähler-App für die laufende Demo. Der Name ist das einzige
//! frei wählbare Feld. Die Vorlage kann nur eine Zahl anzeigen und erhöhen.

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
enum Phase {
    Empty = 0,
    Draft = 1,
    Preview = 2,
    Installed = 3,
    Open = 4,
}

pub struct Studio {
    phase: Phase,
    name: String,
    count: u32,
}

impl Studio {
    pub fn new() -> Self {
        Self {
            phase: Phase::Empty,
            name: String::new(),
            count: 0,
        }
    }

    pub fn state(&self) -> u32 {
        self.phase as u32
    }

    fn status(&self) -> String {
        match self.phase {
            Phase::Empty => "Keine App. Mit app new <Name> beginnen.".into(),
            Phase::Draft => format!("{} · Entwurf · app preview", self.name),
            Phase::Preview => format!(
                "{} · Vorschau · Zähler {} · app add oder app install",
                self.name, self.count
            ),
            Phase::Installed => format!(
                "{} · Installiert · Zähler {} · app open",
                self.name, self.count
            ),
            Phase::Open => format!(
                "{} · Geöffnet · Zähler {} · app add oder app close",
                self.name, self.count
            ),
        }
    }

    pub fn summary(&self) -> String {
        format!("{}\n{}\n{}", self.name, self.count, self.status())
    }

    pub fn execute(&mut self, words: &[&str]) -> String {
        use self::Phase::*;
        match (self.phase, words) {
            (_, ["app", "status"]) => return self.status(),
            (Empty, ["app", "new", name]) => {
                if !(1..=24).contains(&name.len())
                    || !name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
                {
                    return "Name ungültig. Erlaubt sind 1–24 Zeichen aus A–Z, a–z, 0–9, - und _."
                        .into();
                }
                self.name = (*name).to_owned();
                self.phase = Draft;
            }
            (Draft, ["app", "preview"]) => self.phase = Preview,
            (Preview | Open, ["app", "add"]) => {
                let Some(next) = self.count.checked_add(1) else {
                    return "Höchster Zählerstand erreicht.".into();
                };
                self.count = next;
            }
            (Preview, ["app", "install"]) => {
                self.count = 0;
                self.phase = Installed;
            }
            (Installed, ["app", "open"]) => self.phase = Open,
            (Open, ["app", "close"]) => self.phase = Installed,
            (Draft | Preview | Installed | Open, ["app", "remove"]) => {
                *self = Self::new();
                return "App und Zählerstand entfernt.".into();
            }
            _ => return format!("Befehl nicht verfügbar. {}", self.status()),
        }
        self.status()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_is_discarded_on_install() {
        let mut s = Studio::new();
        assert_eq!(s.state(), 0);
        assert!(s.summary().starts_with("\n0\n"));
        for (command, state, count) in [
            ("app new Test_2-a", 1, 0),
            ("app preview", 2, 0),
            ("app add", 2, 1),
            ("app install", 3, 0),
            ("app open", 4, 0),
            ("app add", 4, 1),
            ("app add", 4, 2),
            ("app close", 3, 2),
            ("app open", 4, 2),
        ] {
            s.execute(&command.split_whitespace().collect::<Vec<_>>());
            assert_eq!(s.state(), state);
            let status = s.execute(&["app", "status"]);
            assert_eq!(s.summary(), format!("Test_2-a\n{count}\n{status}"));
        }
    }

    #[test]
    fn validates_names_and_command_length() {
        let mut s = Studio::new();
        for name in ["", "a b", "a\nb", "Ä", "../b", "1234567890123456789012345"] {
            s.execute(&["app", "new", name]);
            assert_eq!(s.state(), 0);
        }
        s.execute(&["app", "new", "A", "B"]);
        assert_eq!(s.state(), 0);
        s.execute(&["app", "new", "123456789012345678901234"]);
        assert_eq!(s.state(), 1);
    }

    #[test]
    fn invalid_commands_leave_state_unchanged_and_remove_resets_every_phase() {
        for step in 1..=4 {
            let mut s = Studio::new();
            s.execute(&["app", "new", "A"]);
            for action in ["preview", "install", "open"].iter().take(step - 1) {
                s.execute(&["app", action]);
            }
            let before = s.summary();
            s.execute(&["app", "new", "B"]);
            s.execute(&["app", "remove", "A"]);
            s.execute(&["app", "add", "1"]);
            if step == 1 || step == 3 {
                s.execute(&["app", "add"]);
            }
            assert_eq!(s.summary(), before);
            s.execute(&["app", "remove"]);
            assert_eq!(s.state(), 0);
            assert_eq!(s.summary(), Studio::new().summary());
        }
    }
}
