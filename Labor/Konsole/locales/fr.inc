// Shared by the terminal and WebAssembly. Literal templates let Rust
// check named arguments at compile time.
macro_rules! text {
    // Terminal
    (terminal_prompt) => { "nord › " };
    (terminal_welcome) => { "{title}\nCette démo utilise des données fictives, sans accès aux fichiers, aux modèles ni au réseau.\n{status}\n\nTapez help pour afficher les commandes ou exit pour quitter." };

    // Console and help
    (console_title) => { "LumaOS   /   Console des agents   /   Projet Nord   /   Simulation" };
    (project_diff) => { "src/cache.rs  ·  Base v12  ·  Modification D7
- const CACHE_MIB: usize = 512;
+ const CACHE_MIB: usize = 256;" };
    (command_help) => { "app new NOM   Créer un compteur à partir d’un modèle
app preview   Lancer l’aperçu
app install   Installer dans cette démo
app open      Ouvrir l’app
app add       Incrémenter le compteur de l’aperçu ou de l’app
app close     Fermer l’app
app status    Afficher l’app en cours
app remove    Retirer l’app et son compteur
diagnose      Analyser les données fictives sur cet appareil
system        Afficher le diagnostic local
preview       Vérifier la demande de diagnostic 23
send 23       Simuler un transfert unique
deny 23       Refuser le transfert
stop system   Arrêter l’agent système
status        Voir les espaces isolés et les demandes en attente
inspect 17    Vérifier le partage avec Iris
inspect 18    Vérifier l’écriture proposée
allow 17      Partager une fois
allow 18      Appliquer la modification une fois
deny 17       Refuser le partage (deny 18 pour refuser l’écriture)
stop atlas    Arrêter l’espace isolé et annuler la tâche en attente
audit         Voir les 64 derniers événements
lang fr       Changer de langue (en, de, zh, fr, it, fi)
help          Afficher les commandes" };
    (language_changed) => { "Le français est maintenant actif." };

    // Project sandboxes and approvals
    (project_agents) => { "Agents du projet" };
    (stop_label) => { "Arrêt · {room}" };
    (inspect_review) => { "17 · Atlas → Iris · partager une fois avec Iris et son modèle de vérification
{diff}" };
    (inspect_write) => { "18 · Atlas → patch.apply · appliquer uniquement D7 à la v12, une seule fois
{diff}" };
    (role_agent) => { "Agent" };
    (role_model) => { "Modèle" };
    (role_tool) => { "Outil" };
    (rooms_ready) => { "LumaOS · Cinq espaces isolés prêts pour le projet. Réseau bloqué." };
    (change_proposed) => { "Atlas propose la modification D7 dans src/cache.rs." };
    (room_stopped) => { "arrêté" };
    (room_ready) => { "prêt" };
    (review_pending) => { "En attente · 17 · Atlas → Iris + Reviewer · lecture de D7 uniquement" };
    (write_pending) => { "En attente · 18 · Atlas → patch.apply · appliquer D7 à la v12" };
    (write_applied) => { "D7 appliquée uniquement dans la simulation." };
    (review_denied) => { "Demande 17 refusée. Aucun partage avec Iris." };
    (write_denied) => { "Demande 18 refusée. Iris conserve D7. Version v12 inchangée." };
    (request_cancelled) => { "Tâche annulée. Toute nouvelle autorisation est désactivée." };
    (review_completed) => { "Partage unique. Iris a vérifié D7 dans la simulation." };
    (write_completed) => { "Modification appliquée une fois. La v13 simulée utilise 256 Mio." };
    (request_denied) => { "Refus. Tâche terminée." };
    (stop_completed) => { "Arrêt effectué avec les modèles associés. Autorisations en attente révoquées." };
    (request_not_pending) => { "Action bloquée. Aucune demande en attente ne porte ce numéro." };
    (already_stopped) => { "Déjà arrêté." };
    (unknown_room) => { "Espace isolé inconnu." };
    (invalid_input) => { "Saisie invalide." };
    (invalid_number) => { "Numéro invalide." };
    (unknown_stop_target) => { "Espace isolé inconnu. Tapez status pour afficher la liste." };
    (unknown_command) => { "Commande inconnue. Tapez help pour afficher les commandes." };

    // App events
    (draft_created) => { "Ébauche d’app créée." };
    (preview_started) => { "Aperçu lancé avec ses propres données de test." };
    (app_installed) => { "App installée pour cette session." };
    (app_closed) => { "App fermée." };
    (app_launched) => { "App ouverte depuis la liste locale." };
    (app_removed) => { "App retirée de cette session." };

    // App studio
    (studio_draft) => { "{name} · Ébauche · app preview" };
    (studio_preview) => { "{name} · Aperçu · Compteur {count} · app add ou app install" };
    (studio_installed) => { "{name} · Installée · Compteur {count} · app open" };
    (studio_open) => { "{name} · Ouverte · Compteur {count} · app add ou app close" };
    (studio_unavailable) => { "Commande indisponible. {status}" };
    (studio_empty) => { "Aucune app. Commencez par app new <Nom>." };
    (studio_invalid_name) => { "Nom invalide. Utilisez 1 à 24 caractères parmi A–Z, a–z, 0–9, - et _." };
    (studio_counter_limit) => { "Limite du compteur atteinte." };
    (studio_removed) => { "App et compteur supprimés." };

    // System agent
    (build_advice) => { "{person}, réduisez le nombre de tâches de compilation en parallèle pour {project}." };
    (local_findings) => { "Diagnostic local" };
    (next_step) => { "Étape suivante" };
    (build_recommendation) => { "Réduisez le nombre de tâches de compilation en parallèle. Le diagnostic reste sur cet appareil." };
    (local_only) => { "Sur cet appareil uniquement" };
    (service_preview) => { "Aperçu pour le service de diagnostic · 23" };
    (simulated_outbound) => { "Requête simulée" };
    (simulated_response) => { "Réponse simulée" };
    (restored_response) => { "Réponse avec les noms rétablis localement" };
    (sample_issue) => { "La compilation a atteint sa limite de mémoire" };
    (system_ready) => { "Agent système local prêt. Tapez diagnose pour analyser les données fictives." };
    (system_denied) => { "Transfert refusé. La table de correspondance a été supprimée. Le diagnostic local reste disponible." };
    (system_stopped) => { "Agent système et modèle associé arrêtés. Transferts en attente bloqués." };
    (diagnosis_complete) => { "Analyse locale terminée. Aucune donnée envoyée." };
    (preview_ready) => { "Aperçu 23 prêt. Aucune donnée envoyée." };
    (simulation_complete) => { "Simulation 23 terminée. Noms rétablis localement." };
    (reply_mismatch) => { "Réponse ignorée car elle ne correspond pas à la demande." };
    (transfer_denied) => { "Transfert 23 refusé." };
    (system_locked) => { "Action bloquée. Agent système arrêté." };
    (system_stop_confirmed) => { "Agent système arrêté." };
    (action_unavailable) => { "Action bloquée. Aucune action correspondante en attente." };
}

// Independent expected fragments for the native tests.
#[cfg(test)]
pub(crate) mod expected {
    pub const WRITE_DENIED: &str = "18 · Refus";
    pub const STATUS_UNCHANGED: &str = "v12 inchangée";
    pub const TRANSFER_BLOCKED: &str = "Action bloquée";
    pub const RESTORED_REPLY: &str = "Lea Winter, réduisez le nombre de tâches de compilation en parallèle pour Nord";
}
