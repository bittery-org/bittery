const COMMANDS: &[&str] = &[
    "authenticate",
    "status",
    "has_data",
    "get_data",
    "set_data",
    "remove_data",
];

fn main() {
    tauri_plugin::Builder::new(COMMANDS).build();
}
