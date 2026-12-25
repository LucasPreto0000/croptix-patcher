#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod patch;
mod preroll;
mod subtitles;
mod ui;

use std::{env, path::Path, process::ExitCode};

enum Action {
    Apply,
    Restore,
    News,
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [] => ui::run(),
        [command, folder]
            if command == "--apply" || command == "--restore" || command == "--news" =>
        {
            let action = if command == "--news" {
                Action::News
            } else if command == "--restore" {
                Action::Restore
            } else {
                Action::Apply
            };
            let result = operate(Path::new(folder), action, &mut |line| {
                println!("{line}");
            });
            match result {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("[ERRO] {error}");
                    ExitCode::FAILURE
                }
            }
        }
        _ => {
            eprintln!("Uso: croptix-patcher [--apply | --restore | --news] <pasta>");
            ExitCode::from(2)
        }
    }
}

fn operate(path: &Path, action: Action, log: &mut dyn FnMut(String)) -> Result<(), String> {
    match action {
        Action::Restore => patch::restore_logged(path, log)?,
        Action::Apply => {
            patch::apply_logged(path, log)?;
        }
        Action::News => patch::restore_news(path, log)?,
    }
    log("[OK] Concluído. Recarregue a extensão e a página.".into());
    Ok(())
}
