use serde_json::Value;
use sha2::{Digest, Sha256};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
const NAMES: [&str; 2] = ["katamari.js", "manifest.json"];
const START: &str = "'croptix-rust-fixes:v4';\n";
const END: &str = "'croptix-rust-fixes:end';\n";
fn payload() -> String {
    format!("{START}{}{END}", include_str!("../assets/runtime.js"))
}
fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| format!("Não foi possível ler {}: {e}", path.display()))
}
fn stamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
}
fn root(folder: &Path) -> Result<PathBuf, String> {
    if !folder.is_dir() {
        return Err("A pasta informada não existe.".into());
    }
    let root = fs::canonicalize(folder).map_err(|e| e.to_string())?;
    for name in NAMES {
        let file = root.join(name);
        if !file.is_file() {
            return Err(format!(
                "Arquivo esperado não encontrado: {name}. Se houver dist, selecione essa pasta."
            ));
        }
        not_redirected(&file)?;
    }
    Ok(root)
}
struct Lock {
    _file: fs::File,
}
impl Lock {
    fn acquire(root: &Path) -> Result<Self, String> {
        let file = root.join(".croptix-rust.lock");
        if file.exists() {
            not_redirected(&file)?;
        }
        let handle = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .access_mode(0x40000000 | 0x10000)
            .share_mode(0)
            .custom_flags(0x04000000)
            .open(&file)
            .map_err(|_| {
                "A pasta está em uso por outro patcher ou não permite gravação.".to_string()
            })?;
        Ok(Self { _file: handle })
    }
}
fn not_redirected(path: &Path) -> Result<(), String> {
    if fs::symlink_metadata(path)
        .map_err(|e| e.to_string())?
        .file_attributes()
        & 0x400
        != 0
        || fs::canonicalize(path).map_err(|e| e.to_string())? != path
    {
        return Err(format!(
            "Backup ou arquivo redirecionado por link: {}",
            path.display()
        ));
    }
    Ok(())
}
fn transaction(root: &Path, before: &[Vec<u8>; 2], after: &[Vec<u8>; 2]) -> Result<(), String> {
    let mut staged: Vec<(usize, PathBuf)> = vec![];
    let mut written: Vec<usize> = vec![];
    let result = (|| {
        for i in 0..2 {
            if before[i] == after[i] {
                continue;
            }
            let temporary = root.join(format!(".croptix-{}-{i}.tmp", stamp()));
            let mut file = fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&temporary)
                .map_err(|e| e.to_string())?;
            staged.push((i, temporary));
            file.write_all(&after[i]).map_err(|e| e.to_string())?;
            file.sync_all().map_err(|e| e.to_string())?;
        }
        for (i, temp) in &staged {
            let target = root.join(NAMES[*i]);
            not_redirected(&target)?;
            if read(&target)? != before[*i] {
                return Err(format!("{} foi alterado por outro programa.", NAMES[*i]));
            }
            fs::rename(temp, &target).map_err(|e| e.to_string())?;
            written.push(*i);
        }
        Ok(())
    })();
    let recovery = if result.is_err() {
        rollback(root, before, after, &written)
    } else {
        Ok(())
    };
    for (_, temp) in staged {
        let _ = fs::remove_file(temp);
    }
    recovery?;
    result
}
fn separate(name: &Value) -> bool {
    name.as_str()
        .is_some_and(|s| matches!(s.rsplit(['/', '\\']).next(), Some("pip.js" | "pip1.js")))
}
fn rollback(
    root: &Path,
    before: &[Vec<u8>; 2],
    after: &[Vec<u8>; 2],
    written: &[usize],
) -> Result<(), String> {
    for &i in written.iter().rev() {
        let target = root.join(NAMES[i]);
        not_redirected(&target)?;
        if read(&target)? != after[i] {
            return Err(format!(
                "{} foi atualizado por outro programa; arquivo preservado.",
                NAMES[i]
            ));
        }
        let mut file = tempfile::Builder::new()
            .prefix(".croptix-recovery-")
            .tempfile_in(root)
            .map_err(|e| e.to_string())?;
        (|| {
            file.write_all(&before[i]).map_err(|e| e.to_string())?;
            file.as_file().sync_all().map_err(|e| e.to_string())?;
            not_redirected(&target)?;
            if read(&target)? != after[i] {
                return Err("Arquivo alterado durante a recuperação.".into());
            }
            file.persist(&target)
                .map(|_| ())
                .map_err(|e| format!("Não foi possível recuperar {}: {e}", NAMES[i]))
        })()?;
    }
    Ok(())
}
fn base_source(main: &str, prefix: &str) -> Result<String, String> {
    if main.starts_with(prefix) {
        return Ok(main[prefix.len()..].into());
    }
    let previous = format!(
        "'croptix-rust-fixes:v1';\n{}{END}",
        include_str!("../assets/runtime-v1.js")
    );
    if main.starts_with(&previous) {
        return Ok(main[previous.len()..].into());
    }
    for (marker, expected_hash) in [
        (
            "'croptix-rust-fixes:v2';\n",
            "95a528efcf5cec2295d77f4d54dba4732e6e102469659ae72df78cbc7b2e92a8",
        ),
        (
            "'croptix-rust-fixes:v3';\n",
            "c200ee4aff3613a4bbc7073f024c47fc4230d19f8931ffa288acd5240bc3f5fc",
        ),
    ] {
        if main.starts_with(marker) {
            if let Some(end) = main.find(END) {
                let (old, source) = main.split_at(end + END.len());
                if hash(old.as_bytes()) == expected_hash {
                    return Ok(source.into());
                }
            }
            break;
        }
    }
    if main.starts_with("'croptix-rust-fixes:") {
        return Err(
            "O patch existente foi editado ou é de outra versão. Use o katamari.js original."
                .into(),
        );
    }
    for (start, end) in [
        (
            "// <CROPTIX-INDEPENDENT-FIXES v1>",
            "// </CROPTIX-INDEPENDENT-FIXES>",
        ),
        ("// <CROPTIX-PATCHER-PIP1>", "// </CROPTIX-PATCHER-PIP1>"),
    ] {
        if main.starts_with(start) {
            let at = main.find(end).ok_or("Patch anterior incompleto.")?;
            let head = &main[..at];
            if start.contains("INDEPENDENT") {
                let (_, rest) = head.split_once('\n').ok_or("Patch anterior inválido.")?;
                let (header, code) = rest.split_once('\n').ok_or("Patch anterior inválido.")?;
                let expected = header
                    .trim()
                    .strip_prefix("// SHA256: ")
                    .ok_or("Assinatura anterior ausente.")?;
                if hash(code.as_bytes()) != expected {
                    return Err("O patch anterior foi editado. Nenhum arquivo alterado.".into());
                }
            }
            let tail = &main[at + end.len()..];
            return Ok(tail
                .strip_prefix("\r\n")
                .or_else(|| tail.strip_prefix('\n'))
                .ok_or("Patch anterior inválido.")?
                .into());
        }
    }
    if main.contains("croptix.integrated-fixes.installed")
        || main.contains("croptix.pip1.installed")
    {
        return Err("Correções já incorporadas sem bloco reconhecido.".into());
    }
    Ok(main.into())
}
// Validate both sides of the minified bundle edit, ignoring line endings and BOM.
fn ranking_hash(source: &str) -> String {
    hash(
        source
            .trim_start_matches('\u{feff}')
            .trim()
            .replace("\r\n", "\n")
            .as_bytes(),
    )
}

fn remove_ranking(source: &str) -> Option<String> {
    let (start, rest) = source.split_once(",r={ids:")?;
    let (_, rules) = rest.split_once(",E=[")?;
    let (home, browse) = rules.split_once(r#",{hint:"/content/v2/discover/browse""#)?;
    let (_, end) = browse.split_once("],O=")?;
    Some(format!("{start},E=[{home}],O={end}"))
}

pub fn restore_ranking(folder: &Path, log: &mut dyn FnMut(String)) -> Result<(), String> {
    const ORIGINAL: &str = "06dc9a1713f142cc556facd3ba84b5cc46ccdb118e60c43290344207b2eaa03d";
    const RESTORED: &str = "eb36c951bb98710ae3d7b592818301795e1f5d194c1f1964b817def838c39fd7";
    let root = root(folder)?;
    let _lock = Lock::acquire(&root)?;
    let path = root.join("crunchyroll.js");
    if !path.is_file() {
        return Err("A pasta selecionada não contém crunchyroll.js.".into());
    }
    not_redirected(&path)?;
    let before = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let incompatible = "Versão de crunchyroll.js não reconhecida. Nada foi alterado.";
    match ranking_hash(&before).as_str() {
        RESTORED => {
            log("[JÁ APLICADO] Ranking original da Crunchyroll.".into());
            return Ok(());
        }
        ORIGINAL => (),
        _ => return Err(incompatible.into()),
    }
    let after = remove_ranking(&before)
        .filter(|s| ranking_hash(s) == RESTORED)
        .ok_or(incompatible)?;
    let mut temp = tempfile::NamedTempFile::new_in(&root).map_err(|e| e.to_string())?;
    temp.write_all(after.as_bytes())
        .map_err(|e| e.to_string())?;
    temp.as_file().sync_all().map_err(|e| e.to_string())?;
    not_redirected(&path)?;
    if read(&path)? != before.as_bytes() {
        return Err("crunchyroll.js foi alterado por outro programa.".into());
    }
    temp.persist(&path).map_err(|e| e.to_string())?;
    log("[ALTERADO] crunchyroll.js — ranking da Crunchyroll restaurado e consultas ao AniList removidas.".into());
    Ok(())
}

const NEWS_SELECTOR: &str =
    "html.croptix div[data-id]:has(.container--cq5XE.container--is-contained--MuvQK)";
const NEWS_MARKER: &str = "/* CrOptix Patcher: Crunchyroll Noticias */";
// The news panel has a "View all" link to the localized news index.
// Keep hiding other collections, including promos linking to a single article.
const NEWS_EXCEPTION: &str =
    r#":not(:has(a[href$="/news"], a[href$="/news/"], a[href*="/news?"], [class*="erc-news-"]))"#;

pub fn restore_news(folder: &Path, log: &mut dyn FnMut(String)) -> Result<(), String> {
    let root = root(folder)?;
    let _lock = Lock::acquire(&root)?;
    let dir = root.join("css");
    let path = dir.join("croptix.css");
    if !path.is_file() {
        return Err("A extensão não contém css/croptix.css.".into());
    }
    not_redirected(&dir)?;
    not_redirected(&path)?;
    let before = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let incompatible = "Regra de Notícias não reconhecida em css/croptix.css. Nada foi alterado.";
    let selector = format!("{NEWS_SELECTOR}{NEWS_EXCEPTION}");
    let (head, rest) = if let Some((head, rest)) = before.split_once(NEWS_MARKER) {
        if before.contains(NEWS_SELECTOR) || rest.contains(NEWS_MARKER) {
            return Err(incompatible.into());
        }
        (head, rest)
    } else {
        let (head, tail) = before.split_once(NEWS_SELECTOR).ok_or(incompatible)?;
        let (body, rest) = tail
            .strip_prefix(NEWS_EXCEPTION)
            .unwrap_or(tail)
            .trim_start()
            .strip_prefix('{')
            .and_then(|s| s.split_once('}'))
            .ok_or(incompatible)?;
        if body.trim() != "display: none !important;" || rest.contains(NEWS_SELECTOR) {
            return Err(incompatible.into());
        }
        if tail.starts_with(NEWS_EXCEPTION) {
            log("[JÁ APLICADO] Somente Crunchyroll Notícias.".into());
            return Ok(());
        }
        (head, rest)
    };
    if !head
        .rsplit('\n')
        .next()
        .unwrap_or_default()
        .trim()
        .is_empty()
    {
        return Err(incompatible.into());
    }
    let nl = if before.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut temp = tempfile::NamedTempFile::new_in(&dir).map_err(|e| e.to_string())?;
    write!(
        temp,
        "{head}{selector} {{{nl}    display: none !important;{nl}}}{rest}"
    )
    .map_err(|e| e.to_string())?;
    temp.as_file().sync_all().map_err(|e| e.to_string())?;
    not_redirected(&dir)?;
    not_redirected(&path)?;
    if read(&path)? != before.as_bytes() {
        return Err("css/croptix.css foi alterado por outro programa.".into());
    }
    temp.persist(&path).map_err(|e| e.to_string())?;
    log("[ALTERADO] css/croptix.css — somente Crunchyroll Notícias liberado.".into());
    Ok(())
}

pub fn apply_logged(folder: &Path, log: &mut dyn FnMut(String)) -> Result<bool, String> {
    log(format!("[PASTA] {}", folder.display()));
    let root = root(folder)?;
    let before = [read(&root.join(NAMES[0]))?, read(&root.join(NAMES[1]))?];
    let main = std::str::from_utf8(&before[0]).map_err(|_| "katamari.js não é UTF-8.")?;
    let manifest_text = std::str::from_utf8(&before[1])
        .map_err(|_| "manifest.json não é UTF-8.")?
        .trim_start_matches('\u{feff}');
    let mut manifest: Value = serde_json::from_str(manifest_text)
        .map_err(|_| "manifest.json inválido. Nenhum arquivo alterado.")?;
    let scripts = manifest
        .get("content_scripts")
        .and_then(Value::as_array)
        .ok_or("Manifesto sem content_scripts.")?;
    if !scripts.iter().any(|s| {
        s["world"] == "MAIN"
            && s["js"]
                .as_array()
                .is_some_and(|a| a.iter().any(|n| n == "katamari.js"))
    }) {
        return Err("Katamari deve ser carregado no mundo MAIN.".into());
    }
    if !main.contains("player-controls-root") || !main.contains("nextEpisodeVM") {
        return Err("Katamari incompatível com os controles esperados.".into());
    }
    log("[OK] katamari.js e manifest.json validados.".into());
    let prefix = payload();
    let base = base_source(main, &prefix)?;
    let (base, preroll_status) = crate::preroll::apply(base)?;
    let (base, subtitle_status) = crate::subtitles::apply(base);
    let mut changed = false;
    for s in manifest["content_scripts"].as_array_mut().unwrap() {
        if let Some(a) = s.get_mut("js").and_then(Value::as_array_mut) {
            let len = a.len();
            a.retain(|n| !separate(n));
            changed |= len != a.len();
        }
    }
    if let Some(entries) = manifest
        .get_mut("web_accessible_resources")
        .and_then(Value::as_array_mut)
    {
        for e in entries {
            if let Some(a) = e.get_mut("resources").and_then(Value::as_array_mut) {
                let len = a.len();
                a.retain(|n| !separate(n));
                changed |= len != a.len();
            }
        }
    }
    let after = [
        format!("{prefix}{base}").into_bytes(),
        if changed {
            format!("{}\n", serde_json::to_string_pretty(&manifest).unwrap()).into_bytes()
        } else {
            before[1].clone()
        },
    ];
    if before == after {
        for fix in [
            "PiP com legendas",
            "Próximo episódio",
            "Avanço sem espera",
            "Controles discretos",
        ] {
            log(format!("[JÁ APLICADO] {fix}"));
        }
        log("[OK] Nenhum arquivo alterado. Nenhum novo backup criado.".into());
        log(preroll_status.into());
        log(subtitle_status.into());
        return Ok(false);
    }
    let _lock = Lock::acquire(&root)?;
    for i in 0..2 {
        if read(&root.join(NAMES[i]))? != before[i] {
            return Err("Arquivos alterados durante a validação.".into());
        }
    }
    transaction(&root, &before, &after)?;
    log(preroll_status.into());
    log(subtitle_status.into());
    for i in 0..2 {
        log(format!(
            "[{}] {}",
            if before[i] != after[i] {
                "ALTERADO"
            } else {
                "SEM ALTERAÇÃO"
            },
            NAMES[i]
        ));
    }
    for fix in [
        "PiP com legendas",
        "Próximo episódio",
        "Avanço sem espera",
        "Controles discretos",
    ] {
        log(format!(
            "[{}] {fix}",
            if main.starts_with(&prefix) {
                "JÁ APLICADO"
            } else {
                "APLICADO"
            }
        ));
    }
    Ok(true)
}
pub fn restore_logged(folder: &Path, log: &mut dyn FnMut(String)) -> Result<(), String> {
    log(format!("[PASTA] {}", folder.display()));
    let root = root(folder)?;
    let _lock = Lock::acquire(&root)?;
    let backups = root.join(".croptix-rust-backups");
    if !backups.exists() {
        return Err("Nenhum backup deste patcher encontrado.".into());
    }
    not_redirected(&backups)?;
    let mut candidates: Vec<PathBuf> = fs::read_dir(&backups)
        .map_err(|_| "Nenhum backup deste patcher encontrado.")?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.is_dir()
                && p.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("snapshot-")
        })
        .collect();
    let before = [read(&root.join(NAMES[0]))?, read(&root.join(NAMES[1]))?];
    candidates.sort();
    for snapshot in candidates.iter().rev() {
        let validated: Result<[Vec<u8>; 2], String> = (|| {
            not_redirected(snapshot)?;
            for name in ["katamari.js", "manifest.json", "info.json"] {
                not_redirected(&snapshot.join(name))?;
            }
            let info: Value = serde_json::from_slice(&read(&snapshot.join("info.json"))?)
                .map_err(|_| "Backup inválido.".to_string())?;
            if info["folder"] != root.to_string_lossy().as_ref() {
                return Err("Backup de outra pasta.".into());
            }
            let after = [
                read(&snapshot.join(NAMES[0]))?,
                read(&snapshot.join(NAMES[1]))?,
            ];
            for i in 0..2 {
                if info["before"][i] != hash(&after[i]) || info["after"][i] != hash(&before[i]) {
                    return Err("Backup não corresponde aos arquivos atuais.".into());
                }
            }
            Ok(after)
        })();
        if let Ok(after) = validated {
            log(format!("[BACKUP] {}", snapshot.display()));
            transaction(&root, &before, &after)?;
            for i in 0..2 {
                log(format!(
                    "[{}] {}",
                    if before[i] != after[i] {
                        "RESTAURADO"
                    } else {
                        "SEM ALTERAÇÃO"
                    },
                    NAMES[i]
                ));
            }
            return Ok(());
        }
    }
    Err("Nenhum backup válido corresponde aos arquivos atuais. Eles foram editados/atualizados ou o backup está incompleto.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SOURCE: &str =
        "const controls = 'player-controls-root', nextEpisodeVM = {}, quality = '1080p';";
    const MANIFEST: &str = r#"{"name":"Teste","content_scripts":[{"world":"MAIN","js":["pip1.js","katamari.js"]}],"web_accessible_resources":[{"resources":["pip.js","fonts/*"]}]}"#;

    fn fixture() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(NAMES[0]), SOURCE).unwrap();
        fs::write(dir.path().join(NAMES[1]), MANIFEST).unwrap();
        dir
    }

    #[test]
    fn ranking_keeps_home_and_request_handlers() {
        let sample = r#"let h=window.fetch,r={ids:[]},A="AniList",E=[{hint:"/f/v1/home"},{hint:"/content/v2/discover/browse",prepare:T}],O=handlers;"#;
        let patched = remove_ranking(sample).unwrap();
        assert_eq!(
            patched,
            r#"let h=window.fetch,E=[{hint:"/f/v1/home"}],O=handlers;"#
        );
        assert!(remove_ranking(&patched).is_none());
        assert_eq!(ranking_hash("\u{feff}x\r\ny\r\n"), ranking_hash("x\ny"));
    }

    #[test]
    fn ranking_rejects_missing_or_modified_script() {
        let dir = fixture();
        let path = dir.path().join("crunchyroll.js");
        assert!(restore_ranking(dir.path(), &mut |_| {}).is_err());
        fs::write(&path, "custom").unwrap();
        assert!(restore_ranking(dir.path(), &mut |_| {}).is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), "custom");
    }

    #[test]
    fn news_only_changes_the_known_rule_once() {
        let dir = fixture();
        let css = dir.path().join("css");
        fs::create_dir(&css).unwrap();
        let path = css.join("croptix.css");
        let input = format!(
            "a {{}}\r\n{NEWS_SELECTOR} {{\r\n    display: none !important;\r\n}}\r\nb {{}}"
        );
        fs::write(&path, input).unwrap();
        for _ in 0..2 {
            restore_news(dir.path(), &mut |_| {}).unwrap();
            assert_eq!(
                fs::read_to_string(&path).unwrap(),
                format!(
                    "a {{}}\r\n{NEWS_SELECTOR}{NEWS_EXCEPTION} {{\r\n    display: none !important;\r\n}}\r\nb {{}}"
                )
            );
            assert_eq!(fs::read_dir(&css).unwrap().count(), 1);
        }
        assert_eq!(
            fs::read_to_string(dir.path().join(NAMES[0])).unwrap(),
            SOURCE
        );
        assert_eq!(
            fs::read_to_string(dir.path().join(NAMES[1])).unwrap(),
            MANIFEST
        );
    }

    #[test]
    fn news_migrates_legacy_marker_without_unhiding_other_sections() {
        let dir = fixture();
        let css = dir.path().join("css");
        fs::create_dir(&css).unwrap();
        let path = css.join("croptix.css");
        fs::write(&path, format!("/* Utilities */\n{NEWS_MARKER}\n")).unwrap();
        restore_news(dir.path(), &mut |_| {}).unwrap();
        let result = fs::read_to_string(&path).unwrap();
        assert!(result.contains(&format!("{NEWS_SELECTOR}:not(:has(")));
        assert!(result.contains("display: none !important;"));
        assert!(!result.contains(NEWS_MARKER));
        restore_news(dir.path(), &mut |_| {}).unwrap();
        assert_eq!(fs::read_to_string(path).unwrap(), result);
    }

    #[test]
    fn news_rejects_changed_or_duplicate_rules() {
        let dir = fixture();
        let css = dir.path().join("css");
        fs::create_dir(&css).unwrap();
        let path = css.join("croptix.css");
        let rule = format!("{NEWS_SELECTOR} {{ display: none !important; }}");
        for input in [rule.replace("none", "flex"), format!("{rule}\n{rule}")] {
            fs::write(&path, &input).unwrap();
            assert!(restore_news(dir.path(), &mut |_| {}).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), input);
        }
    }

    #[test]
    fn applies_current_payload_and_never_creates_a_backup() {
        let dir = fixture();
        assert!(apply_logged(dir.path(), &mut |_| {}).unwrap());
        let source = fs::read_to_string(dir.path().join(NAMES[0])).unwrap();
        assert_eq!(source, format!("{}{SOURCE}", payload()));
        assert!(!source.contains("installDubCaptionPolicy"));
        let manifest: Value =
            serde_json::from_slice(&fs::read(dir.path().join(NAMES[1])).unwrap()).unwrap();
        assert_eq!(manifest["content_scripts"][0]["js"], json!(["katamari.js"]));
        assert_eq!(
            manifest["web_accessible_resources"][0]["resources"],
            json!(["fonts/*"])
        );
        assert!(!apply_logged(dir.path(), &mut |_| {}).unwrap());
        assert!(restore_logged(dir.path(), &mut |_| {}).is_err());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    }

    #[test]
    fn migrates_known_prefix_and_rejects_tampered_prefix() {
        let dir = fixture();
        let file = dir.path().join(NAMES[0]);
        let legacy = format!(
            "'croptix-rust-fixes:v1';\n{}{END}{SOURCE}",
            include_str!("../assets/runtime-v1.js")
        );
        fs::write(&file, &legacy).unwrap();
        assert!(apply_logged(dir.path(), &mut |_| {}).unwrap());
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            format!("{}{SOURCE}", payload())
        );
        let invalid = legacy.replace("let pipSession = null", "let pipSession = undefined");
        fs::write(&file, &invalid).unwrap();
        assert!(apply_logged(dir.path(), &mut |_| {}).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), invalid);
    }

    #[test]
    fn invalid_manifest_leaves_files_intact() {
        let dir = fixture();
        fs::write(dir.path().join(NAMES[1]), "{broken").unwrap();
        assert!(apply_logged(dir.path(), &mut |_| {}).is_err());
        assert_eq!(
            fs::read_to_string(dir.path().join(NAMES[0])).unwrap(),
            SOURCE
        );
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    }

    #[test]
    fn failed_second_replacement_rolls_back_first() {
        let dir = fixture();
        let root = root(dir.path()).unwrap();
        let manifest = root.join(NAMES[1]);
        // An open handle that allows reads but denies renaming the manifest.
        let _handle = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&manifest)
            .unwrap();
        assert!(apply_logged(dir.path(), &mut |_| {}).is_err());
        assert_eq!(fs::read_to_string(root.join(NAMES[0])).unwrap(), SOURCE);
        assert_eq!(fs::read_to_string(&manifest).unwrap(), MANIFEST);
        assert_eq!(fs::read_dir(root).unwrap().count(), 2);
    }

    #[test]
    fn restores_matching_legacy_snapshot_without_changing_it() {
        let dir = fixture();
        let root = root(dir.path()).unwrap();
        apply_logged(&root, &mut |_| {}).unwrap();
        let snapshot = root.join(".croptix-rust-backups").join("snapshot-1");
        fs::create_dir_all(&snapshot).unwrap();
        for (name, bytes) in NAMES.into_iter().zip([SOURCE, MANIFEST]) {
            fs::write(snapshot.join(name), bytes).unwrap();
        }
        let info = json!({
            "folder": root.to_string_lossy(),
            "before": [hash(SOURCE.as_bytes()), hash(MANIFEST.as_bytes())],
            "after": NAMES.map(|name| hash(&fs::read(root.join(name)).unwrap())),
        });
        fs::write(snapshot.join("info.json"), info.to_string()).unwrap();
        restore_logged(&root, &mut |_| {}).unwrap();
        assert_eq!(fs::read_to_string(root.join(NAMES[0])).unwrap(), SOURCE);
        assert_eq!(fs::read_to_string(root.join(NAMES[1])).unwrap(), MANIFEST);
        assert_eq!(
            fs::read_to_string(snapshot.join("info.json")).unwrap(),
            info.to_string()
        );
        assert!(restore_logged(&root, &mut |_| {}).is_err());
    }
}
