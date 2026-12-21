// Gemeinsame Texte für die native Konsole und WebAssembly.
// Die Schlüssel liefern Literale, damit Rust auch Formatangaben prüfen kann.
macro_rules! text {
    // Terminal
    (terminal_prompt) => { "nord › " };
    (terminal_welcome) => { "{title}\nKeine realen Datei-, Modell- oder Netzwerkaktionen.\n{status}\n\nhelp zeigt Befehle, exit beendet die Demo." };

    // Konsole und Hilfe
    (console_title) => { "LumaOS   /   Agentenkonsole   /   Projekt Nord   /   Simulation" };
    (project_diff) => { "src/cache.rs  ·  Basis v12  ·  Änderung D7
- const CACHE_MIB: usize = 512;
+ const CACHE_MIB: usize = 256;" };
    (command_help) => { "app new NAME  Zähler entwerfen (Beispielvorlage)
app preview   Vorschau starten
app install   In dieser Demo installieren
app open      App starten
app add       Zähler in Vorschau oder App erhöhen
app close     App schließen
app status    Aktuelle App anzeigen
app remove    Demo-App und Zähler entfernen
diagnose     Beispieldaten lokal auswerten
system       Lokalen Befund zeigen
preview      Vorschau für Diagnose 23
send 23      Einmalige Übertragung simulieren
deny 23      Übertragung ablehnen
stop system  Systemagent stoppen
status       Schutzräume und offener Schritt
inspect 17   Übergabe an Iris prüfen
inspect 18   Schreibvorgang prüfen
allow 17     Übergabe einmal erlauben
allow 18     Änderung einmal anwenden
deny 17      Übergabe ablehnen (analog für 18)
stop atlas   Raum stoppen und offenen Auftrag abbrechen
audit        Letzte 64 Ereignisse
lang de      Sprache wechseln (en, de, zh, fr, it, fi)
help         Befehle anzeigen" };
    (language_changed) => { "Sprache auf Deutsch gestellt." };

    // Projekträume und Freigaben
    (project_agents) => { "Projektagenten" };
    (stop_label) => { "Stopp · {room}" };
    (inspect_review) => { "17 · Atlas → Iris · einmalige Übergabe an Iris und ihr Prüfmodell
{diff}" };
    (inspect_write) => { "18 · Atlas → patch.apply · exakt D7 auf v12, einmalig
{diff}" };
    (role_agent) => { "Agent" };
    (role_model) => { "Modell" };
    (role_tool) => { "Werkzeug" };
    (rooms_ready) => { "LumaOS · Fünf Projekträume bereit. Netzwerk gesperrt." };
    (change_proposed) => { "Atlas hat Änderung D7 für src/cache.rs vorgeschlagen." };
    (room_stopped) => { "gestoppt" };
    (room_ready) => { "bereit" };
    (review_pending) => { "Offen · 17 · Atlas → Iris + Reviewer · nur D7 lesen" };
    (write_pending) => { "Offen · 18 · Atlas → patch.apply · D7 auf v12 anwenden" };
    (write_applied) => { "D7 angewendet. Nur der simulierte Stand wurde geändert." };
    (review_denied) => { "17 abgelehnt. Keine Übergabe an Iris." };
    (write_denied) => { "18 abgelehnt. D7 bleibt bei Iris, v12 unverändert." };
    (request_cancelled) => { "Auftrag abgebrochen. Keine weitere Freigabe möglich." };
    (review_completed) => { "Einmal übergeben. Iris hat D7 in der Simulation geprüft." };
    (write_completed) => { "Einmal angewendet. Simulierter Stand v13 mit 256 MiB." };
    (request_denied) => { "Abgelehnt. Auftrag beendet." };
    (stop_completed) => { "Gestoppt. Zugeordnete Modelle stoppen mit. Offene Freigaben erlöschen." };
    (request_not_pending) => { "Gesperrt. Keine offene Anfrage mit dieser Nummer." };
    (already_stopped) => { "Bereits gestoppt." };
    (unknown_room) => { "Unbekannter Schutzraum." };
    (invalid_input) => { "Ungültige Eingabe." };
    (invalid_number) => { "Ungültige Nummer." };
    (unknown_stop_target) => { "Unbekannter Schutzraum. Siehe status." };
    (unknown_command) => { "Unbekannter Befehl. Mit help die Befehle anzeigen." };

    // App-Protokoll
    (draft_created) => { "App-Entwurf erstellt." };
    (preview_started) => { "Vorschau mit eigenen Testdaten gestartet." };
    (app_installed) => { "App in dieser Sitzung installiert." };
    (app_closed) => { "App geschlossen." };
    (app_launched) => { "App aus der lokalen Liste gestartet." };
    (app_removed) => { "App aus der Sitzung entfernt." };

    // App-Werkstatt
    (studio_draft) => { "{name} · Entwurf · app preview" };
    (studio_preview) => { "{name} · Vorschau · Zähler {count} · app add oder app install" };
    (studio_installed) => { "{name} · Installiert · Zähler {count} · app open" };
    (studio_open) => { "{name} · Geöffnet · Zähler {count} · app add oder app close" };
    (studio_unavailable) => { "Befehl nicht verfügbar. {status}" };
    (studio_empty) => { "Keine App. Mit app new <Name> beginnen." };
    (studio_invalid_name) => { "Name ungültig. Erlaubt sind 1–24 Zeichen aus A–Z, a–z, 0–9, - und _." };
    (studio_counter_limit) => { "Höchster Zählerstand erreicht." };
    (studio_removed) => { "App und Zählerstand entfernt." };

    // Systemagent
    (build_advice) => { "{person}, reduziere für {project} die Zahl paralleler Build-Aufträge." };
    (local_findings) => { "Lokaler Befund" };
    (next_step) => { "Nächster Schritt" };
    (build_recommendation) => { "Parallele Build-Aufträge reduzieren. Die Diagnose bleibt auf diesem Gerät." };
    (local_only) => { "Nur lokal" };
    (service_preview) => { "Vorschau für den Diagnosedienst · 23" };
    (simulated_outbound) => { "Simulierter Ausgang" };
    (simulated_response) => { "Simulierte Antwort" };
    (restored_response) => { "Lokal aufgelöste Antwort" };
    (sample_issue) => { "Speicherlimit beim Build erreicht" };
    (system_ready) => { "Lokaler Systemagent bereit. Mit diagnose die Beispieldaten auswerten." };
    (system_denied) => { "Übertragung abgelehnt. Die Zuordnung wurde verworfen. Die lokale Diagnose bleibt verfügbar." };
    (system_stopped) => { "Systemagent und eigenes Modell gestoppt. Offene Übertragungen sind gesperrt." };
    (diagnosis_complete) => { "Lokale Diagnose abgeschlossen. Keine Daten übermittelt." };
    (preview_ready) => { "Vorschau 23 bereit. Noch keine Übertragung." };
    (simulation_complete) => { "Simulation 23 abgeschlossen. Nur lokal zugeordnet." };
    (reply_mismatch) => { "Antwort verworfen. Falsche Zuordnung." };
    (transfer_denied) => { "Übertragung 23 abgelehnt." };
    (system_locked) => { "Gesperrt. Systemagent gestoppt." };
    (system_stop_confirmed) => { "Systemagent gestoppt." };
    (action_unavailable) => { "Gesperrt. Keine passende offene Aktion." };
}

// Independent expected fragments for the native tests.
#[cfg(test)]
pub(crate) mod expected {
    pub const WRITE_DENIED: &str = "18 · Abgelehnt";
    pub const STATUS_UNCHANGED: &str = "v12 unverändert";
    pub const TRANSFER_BLOCKED: &str = "Gesperrt";
    pub const RESTORED_REPLY: &str = "Lea Winter, reduziere für Nord";
}
