// Shared by the terminal and WebAssembly. Keep command spellings intact.
macro_rules! text {
    // Terminal
    (terminal_prompt) => { "nord › " };
    (terminal_welcome) => { "{title}\nTämä demo käyttää esimerkkitietoja. Sillä ei ole pääsyä tiedostoihin, malleihin eikä verkkoon.\n{status}\n\nNäet komennot kirjoittamalla help. Lopeta kirjoittamalla exit." };

    // Console and help
    (console_title) => { "LumaOS   /   Agenttikonsoli   /   Nord-projekti   /   Simulaatio" };
    (project_diff) => { "src/cache.rs  ·  Pohjaversio v12  ·  Muutos D7
- const CACHE_MIB: usize = 512;
+ const CACHE_MIB: usize = 256;" };
    (command_help) => { "app new NAME  Luo laskurisovelluksen luonnos mallipohjasta
app preview   Käynnistä esikatselu
app install   Asenna sovellus tähän demoon
app open      Avaa sovellus
app add       Kasvata esikatselun tai sovelluksen laskuria yhdellä
app close     Sulje sovellus
app status    Näytä nykyinen sovellus
app remove    Poista demosovellus ja laskuri
diagnose      Analysoi esimerkkitiedot paikallisesti
system        Näytä paikalliset havainnot
preview       Esikatsele diagnostiikkapyyntöä 23
send 23       Simuloi yhtä tiedonsiirtoa
deny 23       Estä tiedonsiirto
stop system   Pysäytä järjestelmäagentti
status        Näytä eristetyt tilat ja avoimet pyynnöt
inspect 17    Tarkista Irikselle jaettavat tiedot
inspect 18    Tarkista kirjoitusehdotus
allow 17      Salli jakaminen kerran
allow 18      Toteuta muutos kerran
deny 17       Estä jakaminen (deny 18 estää kirjoittamisen)
stop atlas    Pysäytä eristetty tila ja peru odottava tehtävä
audit         Näytä viimeiset 64 tapahtumaa
lang fi       Vaihda kieltä (en, de, zh, fr, it, fi)
help          Näytä komennot" };
    (language_changed) => { "Kieleksi valittiin suomi." };

    // Project sandboxes and approvals
    (project_agents) => { "Projektiagentit" };
    (stop_label) => { "Pysäytä · {room}" };
    (inspect_review) => { "17 · Atlas → Iris · jaa kerran Irikselle ja sen arviointimallille
{diff}" };
    (inspect_write) => { "18 · Atlas → patch.apply · toteuta versioon v12 vain muutos D7 ja vain kerran
{diff}" };
    (role_agent) => { "Agentti" };
    (role_model) => { "Malli" };
    (role_tool) => { "Työkalu" };
    (rooms_ready) => { "LumaOS · Projektin viisi eristettyä tilaa ovat valmiina. Verkkoyhteys on estetty." };
    (change_proposed) => { "Atlas ehdotti muutosta D7 tiedostoon src/cache.rs." };
    (room_stopped) => { "pysäytetty" };
    (room_ready) => { "valmis" };
    (review_pending) => { "Odottaa lupaa · 17 · Atlas → Iris + Reviewer · lue vain D7" };
    (write_pending) => { "Odottaa lupaa · 18 · Atlas → patch.apply · toteuta D7 versioon v12" };
    (write_applied) => { "Muutos D7 toteutettiin vain simulaatiossa." };
    (review_denied) => { "Pyyntö 17 hylättiin. Irikselle ei jaettu mitään." };
    (write_denied) => { "Pyyntö 18 hylättiin. Iris säilyttää muutoksen D7. Versio v12 säilyi ennallaan." };
    (request_cancelled) => { "Tehtävä peruttiin. Uusia lupia ei voi enää myöntää." };
    (review_completed) => { "Jaettu kerran. Iris arvioi muutoksen D7 simulaatiossa." };
    (write_completed) => { "Toteutettu kerran. Simuloidussa versiossa v13 raja on 256 MiB." };
    (request_denied) => { "Hylätty. Tehtävä suljettiin." };
    (stop_completed) => { "Tila ja siihen liittyvät mallit pysäytettiin. Avoimet lupapyynnöt peruttiin." };
    (request_not_pending) => { "Estetty. Tällä numerolla ei ole avointa pyyntöä." };
    (already_stopped) => { "Jo pysäytetty." };
    (unknown_room) => { "Tuntematon eristetty tila." };
    (invalid_input) => { "Virheellinen syöte." };
    (invalid_number) => { "Virheellinen numero." };
    (unknown_stop_target) => { "Tuntematon eristetty tila. Näet luettelon kirjoittamalla status." };
    (unknown_command) => { "Tuntematon komento. Näet komennot kirjoittamalla help." };

    // App events
    (draft_created) => { "Sovellusluonnos luotiin." };
    (preview_started) => { "Esikatselu käynnistyi omilla testitiedoillaan." };
    (app_installed) => { "Sovellus asennettiin tämän istunnon ajaksi." };
    (app_closed) => { "Sovellus suljettiin." };
    (app_launched) => { "Sovellus avattiin paikallisesta luettelosta." };
    (app_removed) => { "Sovellus poistettiin tästä istunnosta." };

    // App studio
    (studio_draft) => { "{name} · Luonnos · app preview" };
    (studio_preview) => { "{name} · Esikatselu · Laskuri {count} · app add tai app install" };
    (studio_installed) => { "{name} · Asennettu · Laskuri {count} · app open" };
    (studio_open) => { "{name} · Avoinna · Laskuri {count} · app add tai app close" };
    (studio_unavailable) => { "Komento ei ole käytettävissä. {status}" };
    (studio_empty) => { "Ei sovellusta. Aloita komennolla app new <Name>." };
    (studio_invalid_name) => { "Virheellinen nimi. Käytä 1–24 merkkiä joukosta A–Z, a–z, 0–9, - ja _." };
    (studio_counter_limit) => { "Laskurin enimmäisarvo saavutettiin." };
    (studio_removed) => { "Sovellus ja laskuri poistettiin." };

    // System agent
    (build_advice) => { "{person}, vähennä rinnakkaisia käännöstehtäviä projektissa {project}." };
    (local_findings) => { "Paikalliset havainnot" };
    (next_step) => { "Seuraava vaihe" };
    (build_recommendation) => { "Vähennä rinnakkaisten käännöstehtävien määrää. Diagnoosi säilyy tällä laitteella." };
    (local_only) => { "Vain tällä laitteella" };
    (service_preview) => { "Diagnostiikkapalvelun esikatselu · 23" };
    (simulated_outbound) => { "Simuloitu pyyntö" };
    (simulated_response) => { "Simuloitu vastaus" };
    (restored_response) => { "Vastaus nimien paikallisen palautuksen jälkeen" };
    (sample_issue) => { "Muistin käyttö saavutti ylärajan käännöksen aikana" };
    (system_ready) => { "Paikallinen järjestelmäagentti on valmis. Analysoi esimerkkitiedot komennolla diagnose." };
    (system_denied) => { "Tiedonsiirto estettiin. Nimien vastaavuudet poistettiin. Paikalliset havainnot ovat yhä käytettävissä." };
    (system_stopped) => { "Järjestelmäagentti ja sen malli pysäytettiin. Odottavat siirrot estettiin." };
    (diagnosis_complete) => { "Paikallinen analyysi valmistui. Tietoja ei lähetetty." };
    (preview_ready) => { "Esikatselu 23 on valmis. Tietoja ei lähetetty." };
    (simulation_complete) => { "Simulaatio 23 valmistui. Nimet palautettiin paikallisesti." };
    (reply_mismatch) => { "Vastaus hylättiin, koska se ei vastannut pyyntöä." };
    (transfer_denied) => { "Tiedonsiirto 23 estettiin." };
    (system_locked) => { "Estetty. Järjestelmäagentti on pysäytetty." };
    (system_stop_confirmed) => { "Järjestelmäagentti pysäytettiin." };
    (action_unavailable) => { "Estetty. Vastaavaa odottavaa toimintoa ei ole." };
}

// Independent expected fragments for the native tests.
#[cfg(test)]
pub(crate) mod expected {
    pub const WRITE_DENIED: &str = "18 · Hylätty";
    pub const STATUS_UNCHANGED: &str = "v12 säilyi ennallaan";
    pub const TRANSFER_BLOCKED: &str = "Estetty";
    pub const RESTORED_REPLY: &str = "Lea Winter, vähennä rinnakkaisia käännöstehtäviä projektissa Nord";
}
