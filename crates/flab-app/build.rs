//! Nothing to do. `tauri::generate_context!` wants a package with a build script. `tauri_build` would
//! only write the permissions of commands, and this app has none.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
}
