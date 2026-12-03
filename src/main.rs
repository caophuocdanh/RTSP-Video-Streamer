#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod probe;
mod streamer;
mod ui;

fn main() {
    if let Err(e) = ui::run() {
        ui::show_error_box("RTSP Video Streamer", &e);
    }
}
