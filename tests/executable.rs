use std::{fs, process::Command};

#[test]
fn executable_applies_and_reapplies_to_a_fixture() {
    let directory = tempfile::tempdir().unwrap();
    let source = "const controls = 'player-controls-root', nextEpisodeVM = {};";
    let manifest = r#"{"content_scripts":[{"js":["katamari.js"],"world":"MAIN"}]}"#;
    let player_path = directory.path().join("katamari.js");
    let manifest_path = directory.path().join("manifest.json");
    fs::write(&player_path, source).unwrap();
    fs::write(&manifest_path, manifest).unwrap();

    let run = || {
        let result = Command::new(env!("CARGO_BIN_EXE_croptix-patcher"))
            .arg("--apply")
            .arg(directory.path())
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
    };
    run();
    let patched = fs::read_to_string(&player_path).unwrap();
    assert!(!patched.contains("installDubCaptionPolicy"));
    assert!(patched.contains("requestPictureInPicture"));
    assert!(patched.ends_with(source));
    run();
    assert_eq!(fs::read_to_string(player_path).unwrap(), patched);
    assert_eq!(fs::read_to_string(manifest_path).unwrap(), manifest);
    assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 2);
}

#[test]
fn executable_installs_promo_sync_once() {
    let directory = tempfile::tempdir().unwrap();
    let player = directory.path().join("katamari.js");
    let source = r#"const controls = 'player-controls-root', nextEpisodeVM = {};
const aDummy = null,
aOctopusRenderer = () => {
    const r = (0, h.useRef)(null),
        pToken = (0, h.useRef)(0),
        c = document.querySelector('video');
    (0, h.useEffect)(() => {
        let t = () => {
            r.current && 'function' == typeof r.current.resize && r.current.resize()
        }
    }, []);
    r.current = new SubtitlesOctopus({
        video: c,
    });
},
aStatsFormatTime = () => {};
"#
    .replace('\n', "\r\n");
    fs::write(&player, source).unwrap();
    fs::write(
        directory.path().join("manifest.json"),
        r#"{"content_scripts":[{"js":["katamari.js"],"world":"MAIN"}]}"#,
    )
    .unwrap();
    let run = || {
        let result = Command::new(env!("CARGO_BIN_EXE_croptix-patcher"))
            .arg("--apply")
            .arg(directory.path())
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        String::from_utf8(result.stdout).unwrap()
    };
    assert!(run().contains("[APLICADO] Sincronização das legendas após promo"));
    let patched = fs::read_to_string(&player).unwrap();
    assert!(patched.contains("video: c,\r\n        timeOffset: subtitleOffset.current,"));
    assert_eq!(patched.matches("aEpisodeSubtitleOffset = ").count(), 1);
    assert!(run().contains("[JÁ APLICADO] Sincronização das legendas após promo"));
    assert_eq!(fs::read_to_string(&player).unwrap(), patched);
}
