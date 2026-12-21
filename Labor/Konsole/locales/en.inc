// Shared by the terminal and WebAssembly. Literal templates let Rust
// check the named arguments of all catalogs at compile time.
macro_rules! text {
    // Terminal
    (terminal_prompt) => { "nord › " };
    (terminal_welcome) => { "{title}\nThis demo uses sample data. It has no file, model or network access.\n{status}\n\nType help for commands or exit to quit." };

    // Console and help
    (console_title) => { "LumaOS   /   Agent console   /   Project Nord   /   Simulation" };
    (project_diff) => { "src/cache.rs  ·  Base v12  ·  Change D7
- const CACHE_MIB: usize = 512;
+ const CACHE_MIB: usize = 256;" };
    (command_help) => { "app new NAME  Draft a counter app from a template
app preview   Start a preview
app install   Install in this demo
app open      Open the app
app add       Increment the preview or app counter
app close     Close the app
app status    Show the current app
app remove    Remove the demo app and counter
diagnose      Analyze sample data locally
system        Show local findings
preview       Preview diagnostic request 23
send 23       Simulate a single transfer
deny 23       Deny the transfer
stop system   Stop the system agent
status        Show sandboxes and pending requests
inspect 17    Inspect the handoff to Iris
inspect 18    Inspect the proposed write
allow 17      Share once
allow 18      Apply the change once
deny 17       Deny sharing (or deny 18 to block the write)
stop atlas    Stop the sandbox and cancel the pending task
audit         Show the last 64 events
lang en       Switch language (en, de, zh, fr, it, fi)
help          Show commands" };
    (language_changed) => { "Language set to English." };

    // Project sandboxes and approvals
    (project_agents) => { "Project agents" };
    (stop_label) => { "Stop · {room}" };
    (inspect_review) => { "17 · Atlas → Iris · share once with Iris and her review model
{diff}" };
    (inspect_write) => { "18 · Atlas → patch.apply · apply only D7 to v12, once
{diff}" };
    (role_agent) => { "Agent" };
    (role_model) => { "Model" };
    (role_tool) => { "Tool" };
    (rooms_ready) => { "LumaOS · Five project sandboxes ready. Network blocked." };
    (change_proposed) => { "Atlas proposed change D7 to src/cache.rs." };
    (room_stopped) => { "stopped" };
    (room_ready) => { "ready" };
    (review_pending) => { "Pending · 17 · Atlas → Iris + Reviewer · read D7 only" };
    (write_pending) => { "Pending · 18 · Atlas → patch.apply · apply D7 to v12" };
    (write_applied) => { "D7 applied to the simulation only." };
    (review_denied) => { "17 denied. Nothing shared with Iris." };
    (write_denied) => { "18 denied. Iris retains D7. Version v12 unchanged." };
    (request_cancelled) => { "Task cancelled. Further approvals are disabled." };
    (review_completed) => { "Shared once. Iris reviewed D7 in the simulation." };
    (write_completed) => { "Applied once. Simulated version v13 uses 256 MiB." };
    (request_denied) => { "Denied. Task closed." };
    (stop_completed) => { "Stopped along with the associated models. Pending approvals revoked." };
    (request_not_pending) => { "Blocked. No pending request with this number." };
    (already_stopped) => { "Already stopped." };
    (unknown_room) => { "Unknown sandbox." };
    (invalid_input) => { "Invalid input." };
    (invalid_number) => { "Invalid number." };
    (unknown_stop_target) => { "Unknown sandbox. Type status for a list." };
    (unknown_command) => { "Unknown command. Type help for commands." };

    // App events
    (draft_created) => { "App draft created." };
    (preview_started) => { "Preview started with its own test data." };
    (app_installed) => { "App installed for this session." };
    (app_closed) => { "App closed." };
    (app_launched) => { "App opened from the local list." };
    (app_removed) => { "App removed from this session." };

    // App studio
    (studio_draft) => { "{name} · Draft · app preview" };
    (studio_preview) => { "{name} · Preview · Count {count} · app add or app install" };
    (studio_installed) => { "{name} · Installed · Count {count} · app open" };
    (studio_open) => { "{name} · Open · Count {count} · app add or app close" };
    (studio_unavailable) => { "Command unavailable. {status}" };
    (studio_empty) => { "No app. Start with app new <Name>." };
    (studio_invalid_name) => { "Invalid name. Use 1–24 characters from A–Z, a–z, 0–9, - and _." };
    (studio_counter_limit) => { "Counter limit reached." };
    (studio_removed) => { "App and counter removed." };

    // System agent
    (build_advice) => { "{person}, reduce the number of parallel build jobs for {project}." };
    (local_findings) => { "Local findings" };
    (next_step) => { "Next step" };
    (build_recommendation) => { "Reduce the number of parallel build jobs. The diagnosis stays on this device." };
    (local_only) => { "Local only" };
    (service_preview) => { "Diagnostic service preview · 23" };
    (simulated_outbound) => { "Simulated request" };
    (simulated_response) => { "Simulated response" };
    (restored_response) => { "Response with names restored locally" };
    (sample_issue) => { "Build reached its memory limit" };
    (system_ready) => { "Local system agent ready. Type diagnose to analyze the sample data." };
    (system_denied) => { "Transfer denied. The mapping was discarded. Local findings remain available." };
    (system_stopped) => { "System agent and its model stopped. Pending transfers blocked." };
    (diagnosis_complete) => { "Local analysis complete. No data sent." };
    (preview_ready) => { "Preview 23 ready. No data sent." };
    (simulation_complete) => { "Simulation 23 complete. Names restored locally." };
    (reply_mismatch) => { "Response discarded due to a mismatched request." };
    (transfer_denied) => { "Transfer 23 denied." };
    (system_locked) => { "Blocked. System agent stopped." };
    (system_stop_confirmed) => { "System agent stopped." };
    (action_unavailable) => { "Blocked. No matching pending action." };
}

// Independent expected fragments for the native tests.
#[cfg(test)]
pub(crate) mod expected {
    pub const WRITE_DENIED: &str = "18 · Denied";
    pub const STATUS_UNCHANGED: &str = "v12 unchanged";
    pub const TRANSFER_BLOCKED: &str = "Blocked";
    pub const RESTORED_REPLY: &str = "Lea Winter, reduce the number of parallel build jobs for Nord";
}
