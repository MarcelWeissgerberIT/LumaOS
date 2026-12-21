// Testi condivisi dal terminale e da WebAssembly.
// Rust verifica i segnaposto dei modelli durante la compilazione.
macro_rules! text {
    // Terminale
    (terminal_prompt) => { "nord › " };
    (terminal_welcome) => { "{title}\nQuesta demo usa dati di esempio. Non accede a file, modelli o reti.\n{status}\n\nDigita help per vedere i comandi o exit per uscire." };

    // Console e guida
    (console_title) => { "LumaOS   /   Console degli agenti   /   Progetto Nord   /   Simulazione" };
    (project_diff) => { "src/cache.rs  ·  Base v12  ·  Modifica D7
- const CACHE_MIB: usize = 512;
+ const CACHE_MIB: usize = 256;" };
    (command_help) => { "app new NOME  Crea la bozza di un contatore da un modello
app preview   Avvia l’anteprima
app install   Installa l’app nella demo
app open      Apri l’app
app add       Incrementa il contatore nell’anteprima o nell’app
app close     Chiudi l’app
app status    Mostra l’app corrente
app remove    Rimuovi l’app e il contatore dalla demo
diagnose      Analizza i dati di esempio in locale
system        Mostra i risultati locali
preview       Mostra un’anteprima della richiesta di diagnosi 23
send 23       Simula un solo trasferimento
deny 23       Nega il trasferimento
stop system   Arresta l’agente di sistema
status        Mostra gli ambienti isolati e le richieste in sospeso
inspect 17    Esamina i dati da condividere con Iris
inspect 18    Esamina la scrittura proposta
allow 17      Condividi una sola volta
allow 18      Applica la modifica una sola volta
deny 17       Nega la condivisione (deny 18 per negare la scrittura)
stop atlas    Arresta l’ambiente isolato e annulla l’attività in sospeso
audit         Mostra gli ultimi 64 eventi
lang it       Cambia lingua (en, de, zh, fr, it, fi)
help          Mostra i comandi" };
    (language_changed) => { "Lingua impostata su italiano." };

    // Ambienti isolati del progetto e autorizzazioni
    (project_agents) => { "Agenti del progetto" };
    (stop_label) => { "Arresto · {room}" };
    (inspect_review) => { "17 · Atlas → Iris · condividi una sola volta con Iris e il suo modello di revisione
{diff}" };
    (inspect_write) => { "18 · Atlas → patch.apply · applica solo D7 alla v12, una sola volta
{diff}" };
    (role_agent) => { "Agente" };
    (role_model) => { "Modello" };
    (role_tool) => { "Strumento" };
    (rooms_ready) => { "LumaOS · Cinque ambienti isolati pronti per il progetto. Rete bloccata." };
    (change_proposed) => { "Atlas ha proposto la modifica D7 a src/cache.rs." };
    (room_stopped) => { "arrestato" };
    (room_ready) => { "pronto" };
    (review_pending) => { "In sospeso · 17 · Atlas → Iris + Reviewer · sola lettura di D7" };
    (write_pending) => { "In sospeso · 18 · Atlas → patch.apply · applica D7 alla v12" };
    (write_applied) => { "D7 applicata solo nella simulazione." };
    (review_denied) => { "Richiesta 17 negata. Nessun dato condiviso con Iris." };
    (write_denied) => { "Richiesta 18 negata. Iris conserva D7. Versione v12 invariata." };
    (request_cancelled) => { "Attività annullata. Non puoi più concedere autorizzazioni." };
    (review_completed) => { "Condivisione effettuata una sola volta. Iris ha esaminato D7 nella simulazione." };
    (write_completed) => { "Modifica applicata una sola volta. La versione simulata v13 usa 256 MiB." };
    (request_denied) => { "Richiesta negata. Attività conclusa." };
    (stop_completed) => { "Ambiente arrestato insieme ai modelli associati. Autorizzazioni in sospeso revocate." };
    (request_not_pending) => { "Operazione bloccata. Nessuna richiesta in sospeso con questo numero." };
    (already_stopped) => { "Ambiente già arrestato." };
    (unknown_room) => { "Ambiente isolato sconosciuto." };
    (invalid_input) => { "Input non valido." };
    (invalid_number) => { "Numero non valido." };
    (unknown_stop_target) => { "Ambiente isolato sconosciuto. Digita status per vedere l’elenco." };
    (unknown_command) => { "Comando sconosciuto. Digita help per vedere i comandi." };

    // Eventi delle app
    (draft_created) => { "Bozza dell’app creata." };
    (preview_started) => { "Anteprima avviata con dati di prova separati." };
    (app_installed) => { "App installata per questa sessione." };
    (app_closed) => { "App chiusa." };
    (app_launched) => { "App aperta dall’elenco locale." };
    (app_removed) => { "App rimossa da questa sessione." };

    // Studio delle app
    (studio_draft) => { "{name} · Bozza · app preview" };
    (studio_preview) => { "{name} · Anteprima · Conteggio {count} · app add o app install" };
    (studio_installed) => { "{name} · Installata · Conteggio {count} · app open" };
    (studio_open) => { "{name} · Aperta · Conteggio {count} · app add o app close" };
    (studio_unavailable) => { "Comando non disponibile. {status}" };
    (studio_empty) => { "Nessuna app. Inizia con app new <Nome>." };
    (studio_invalid_name) => { "Nome non valido. Usa da 1 a 24 caratteri tra A–Z, a–z, 0–9, - e _." };
    (studio_counter_limit) => { "Limite del contatore raggiunto." };
    (studio_removed) => { "App e contatore rimossi." };

    // Agente di sistema
    (build_advice) => { "{person}, riduci il numero di processi di compilazione in parallelo per {project}." };
    (local_findings) => { "Risultati locali" };
    (next_step) => { "Passaggio successivo" };
    (build_recommendation) => { "Riduci il numero di processi di compilazione in parallelo. La diagnosi resta su questo dispositivo." };
    (local_only) => { "Solo in locale" };
    (service_preview) => { "Anteprima del servizio di diagnosi · 23" };
    (simulated_outbound) => { "Richiesta simulata" };
    (simulated_response) => { "Risposta simulata" };
    (restored_response) => { "Risposta con i nomi ripristinati in locale" };
    (sample_issue) => { "La compilazione ha raggiunto il limite di memoria" };
    (system_ready) => { "Agente di sistema locale pronto. Digita diagnose per analizzare i dati di esempio." };
    (system_denied) => { "Trasferimento negato. La tabella di corrispondenza è stata eliminata. I risultati locali restano disponibili." };
    (system_stopped) => { "Agente di sistema e relativo modello arrestati. Trasferimenti in sospeso bloccati." };
    (diagnosis_complete) => { "Analisi locale completata. Nessun dato inviato." };
    (preview_ready) => { "Anteprima 23 pronta. Nessun dato inviato." };
    (simulation_complete) => { "Simulazione 23 completata. Nomi ripristinati in locale." };
    (reply_mismatch) => { "Risposta scartata perché non corrisponde alla richiesta." };
    (transfer_denied) => { "Trasferimento 23 negato." };
    (system_locked) => { "Operazione bloccata. Agente di sistema arrestato." };
    (system_stop_confirmed) => { "Agente di sistema arrestato." };
    (action_unavailable) => { "Operazione bloccata. Nessuna azione corrispondente in sospeso." };
}

#[cfg(test)]
pub(crate) mod expected {
    pub const WRITE_DENIED: &str = "18 · Richiesta negata";
    pub const STATUS_UNCHANGED: &str = "v12 invariata";
    pub const TRANSFER_BLOCKED: &str = "Operazione bloccata";
    pub const RESTORED_REPLY: &str = "Lea Winter, riduci il numero di processi di compilazione in parallelo per Nord";
}
