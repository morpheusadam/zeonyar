const COMMANDS: &[&str] = &["configure", "status", "ask", "settings", "poll", "launch"];
fn main() {
    tauri_plugin::Builder::new(COMMANDS)
        .android_path("android")
        .build();
}
