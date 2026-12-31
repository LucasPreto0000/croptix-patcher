#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod patch;
mod preroll;
mod subtitles;
mod ui;

use std::{env, path::Path, process::ExitCode};

enum Action {
    Apply { news: bool, ranking: bool },
    Restore,
    News,
    Ranking,
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [] => ui::run(),
        [command, folder] => {
            let action = match command.to_str() {
                Some("--apply") => Action::Apply {
                    news: false,
                    ranking: false,
                },
                Some("--restore") => Action::Restore,
                Some("--news") => Action::News,
                Some("--ranking") => Action::Ranking,
                _ => return usage(),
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
        _ => usage(),
    }
}

fn usage() -> ExitCode {
    eprintln!("Uso: croptix-patcher [--apply | --restore | --news | --ranking] <pasta>");
    ExitCode::from(2)
}

fn operate(path: &Path, action: Action, log: &mut dyn FnMut(String)) -> Result<(), String> {
    match action {
        Action::Restore => patch::restore_logged(path, log)?,
        Action::Apply { news, ranking } => {
            patch::apply_logged(path, log)?;
            let mut errors = Vec::new();
            if news {
                if let Err(error) = patch::restore_news(path, log) {
                    errors.push(format!("Notícias: {error}"));
                }
            }
            if ranking {
                if let Err(error) = patch::restore_ranking(path, log) {
                    errors.push(format!("Ranking: {error}"));
                }
            }
            if !errors.is_empty() {
                return Err(format!(
                    "Patch principal concluído. Falha nos opcionais: {}. Recarregue a extensão e a página.",
                    errors.join(" / ")
                ));
            }
        }
        Action::News => patch::restore_news(path, log)?,
        Action::Ranking => patch::restore_ranking(path, log)?,
    }
    log("[OK] Concluído. Recarregue a extensão e a página.".into());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn apply_only_runs_selected_extras_even_if_player_is_already_patched() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::write(
            root.join("katamari.js"),
            "const controls = 'player-controls-root', nextEpisodeVM = {};",
        )
        .unwrap();
        fs::write(
            root.join("manifest.json"),
            r#"{"content_scripts":[{"js":["katamari.js"],"world":"MAIN"}]}"#,
        )
        .unwrap();
        fs::create_dir(root.join("css")).unwrap();
        let css = root.join("css/croptix.css");
        let marker = "/* CrOptix Patcher: Crunchyroll Noticias */";
        // Missing crunchyroll.js makes an attempted ranking change observable.
        for news in [false, true] {
            for ranking in [false, true] {
                fs::write(&css, marker).unwrap();
                let result = operate(root, Action::Apply { news, ranking }, &mut |_| {});
                assert_eq!(result.is_err(), ranking);
                if ranking {
                    assert!(result.unwrap_err().contains("crunchyroll.js"));
                }
                assert_eq!(fs::read_to_string(&css).unwrap() != marker, news);
            }
        }
    }
}
