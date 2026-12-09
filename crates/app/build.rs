#[path = "../../empacotamento/recursos_windows.rs"]
mod recursos_windows;

fn main() {
    recursos_windows::embutir("pii-veil", "pii-veil-app.exe");
}
