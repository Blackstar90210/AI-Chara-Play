#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let _instance_guard = match ai_chara_play_lib::single_instance::acquire_or_focus_existing(
        ai_chara_play_lib::MAIN_WINDOW_TITLE,
    ) {
        Some(guard) => guard,
        None => std::process::exit(0),
    };

    ai_chara_play_lib::run();
}
