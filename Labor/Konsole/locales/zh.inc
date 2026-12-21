// Shared by the terminal and WebAssembly. Keep command spellings intact.
macro_rules! text {
    // Terminal
    (terminal_prompt) => { "nord › " };
    (terminal_welcome) => { "{title}\n此演示使用示例数据，不访问文件、模型或网络。\n{status}\n\n输入 help 查看命令，输入 exit 退出。" };

    // Console and help
    (console_title) => { "LumaOS   /   智能体控制台   /   Nord 项目   /   模拟" };
    (project_diff) => { "src/cache.rs  ·  基准版本 v12  ·  更改 D7
- const CACHE_MIB: usize = 512;
+ const CACHE_MIB: usize = 256;" };
    (command_help) => { "app new NAME  用模板创建计数器应用草稿
app preview   开始预览
app install   在演示中安装应用
app open      打开应用
app add       将预览或应用中的计数加一
app close     关闭应用
app status    查看当前应用
app remove    移除演示应用和计数器
diagnose      在本机分析示例数据
system        查看本地诊断结果
preview       预览诊断请求 23
send 23       模拟传输一次
deny 23       拒绝传输
stop system   停止系统智能体
status        查看隔离空间和待处理请求
inspect 17    查看拟共享给 Iris 的内容
inspect 18    查看拟写入的内容
allow 17      允许共享一次
allow 18      允许应用一次更改
deny 17       拒绝共享（用 deny 18 拒绝写入）
stop atlas    停止隔离空间并取消待处理任务
audit         查看最近 64 条事件
lang zh       切换语言（en、de、zh、fr、it、fi）
help          显示命令" };
    (language_changed) => { "已切换为简体中文。" };

    // Project sandboxes and approvals
    (project_agents) => { "项目智能体" };
    (stop_label) => { "停止 · {room}" };
    (inspect_review) => { "17 · Atlas → Iris · 仅向 Iris 及其审核模型共享一次
{diff}" };
    (inspect_write) => { "18 · Atlas → patch.apply · 仅向 v12 应用一次更改 D7
{diff}" };
    (role_agent) => { "智能体" };
    (role_model) => { "模型" };
    (role_tool) => { "工具" };
    (rooms_ready) => { "LumaOS · 5 个项目隔离空间已就绪。已阻止网络访问。" };
    (change_proposed) => { "Atlas 提议对 src/cache.rs 进行更改 D7。" };
    (room_stopped) => { "已停止" };
    (room_ready) => { "已就绪" };
    (review_pending) => { "待批准 · 17 · Atlas → Iris + Reviewer · 仅读取 D7" };
    (write_pending) => { "待批准 · 18 · Atlas → patch.apply · 将 D7 应用到 v12" };
    (write_applied) => { "仅在模拟环境中应用了 D7。" };
    (review_denied) => { "已拒绝请求 17。未向 Iris 共享任何内容。" };
    (write_denied) => { "已拒绝请求 18。Iris 仍保留 D7，v12 未更改。" };
    (request_cancelled) => { "任务已取消，无法再批准请求。" };
    (review_completed) => { "已共享一次。Iris 已在模拟环境中审核 D7。" };
    (write_completed) => { "已应用一次。模拟版本 v13 使用 256 MiB。" };
    (request_denied) => { "已拒绝。任务已结束。" };
    (stop_completed) => { "已连同关联模型一起停止，待处理的授权已撤销。" };
    (request_not_pending) => { "已阻止。没有对应编号的待处理请求。" };
    (already_stopped) => { "已停止。" };
    (unknown_room) => { "未知的隔离空间。" };
    (invalid_input) => { "输入无效。" };
    (invalid_number) => { "编号无效。" };
    (unknown_stop_target) => { "找不到隔离空间。输入 status 查看列表。" };
    (unknown_command) => { "无法识别命令。输入 help 查看命令。" };

    // App events
    (draft_created) => { "已创建应用草稿。" };
    (preview_started) => { "已用独立的测试数据开始预览。" };
    (app_installed) => { "已为本次会话安装应用。" };
    (app_closed) => { "应用已关闭。" };
    (app_launched) => { "已从本地列表打开应用。" };
    (app_removed) => { "已从本次会话中移除应用。" };

    // App studio
    (studio_draft) => { "{name} · 草稿 · app preview" };
    (studio_preview) => { "{name} · 预览 · 计数 {count} · app add 或 app install" };
    (studio_installed) => { "{name} · 已安装 · 计数 {count} · app open" };
    (studio_open) => { "{name} · 已打开 · 计数 {count} · app add 或 app close" };
    (studio_unavailable) => { "命令不可用。{status}" };
    (studio_empty) => { "尚无应用。输入 app new <Name> 开始创建。" };
    (studio_invalid_name) => { "名称无效。请输入 1 至 24 个字符，仅限 A–Z、a–z、0–9、- 和 _。" };
    (studio_counter_limit) => { "计数已达上限。" };
    (studio_removed) => { "应用和计数器已移除。" };

    // System agent
    (build_advice) => { "{person}，请减少 {project} 项目中并行执行的构建任务数。" };
    (local_findings) => { "本地诊断结果" };
    (next_step) => { "下一步" };
    (build_recommendation) => { "请减少并行执行的构建任务数。诊断结果仅保留在本机。" };
    (local_only) => { "仅限本机" };
    (service_preview) => { "诊断服务预览 · 23" };
    (simulated_outbound) => { "模拟请求" };
    (simulated_response) => { "模拟响应" };
    (restored_response) => { "在本机还原名称后的响应" };
    (sample_issue) => { "构建时内存用量达到上限" };
    (system_ready) => { "本地系统智能体已就绪。输入 diagnose 分析示例数据。" };
    (system_denied) => { "已拒绝传输并清除名称映射，仍可查看本地诊断结果。" };
    (system_stopped) => { "系统智能体及其模型已停止，待处理的传输已被阻止。" };
    (diagnosis_complete) => { "本地分析完成。未发送数据。" };
    (preview_ready) => { "预览 23 已就绪。未发送数据。" };
    (simulation_complete) => { "模拟 23 已完成。名称已在本机还原。" };
    (reply_mismatch) => { "响应与请求不匹配，已丢弃。" };
    (transfer_denied) => { "已拒绝传输 23。" };
    (system_locked) => { "已阻止。系统智能体已停止。" };
    (system_stop_confirmed) => { "系统智能体已停止。" };
    (action_unavailable) => { "已阻止。没有对应的待处理操作。" };
}

// Independent expected fragments for the native tests.
#[cfg(test)]
pub(crate) mod expected {
    pub const WRITE_DENIED: &str = "18 · 已拒绝";
    pub const STATUS_UNCHANGED: &str = "v12 未更改";
    pub const TRANSFER_BLOCKED: &str = "已阻止";
    pub const RESTORED_REPLY: &str = "Lea Winter，请减少 Nord 项目中并行执行的构建任务数";
}
