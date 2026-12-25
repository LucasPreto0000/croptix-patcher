const REMOVE: &[&str] = &[
    "                                    blockPreRollAds: 'Block Pre-Roll Ads',
",
    "                                            (this._contentId = void 0),
                                            (this._lastContentTime = void 0),
",
    "                                            this._lastContentTime = t.playheadData.contentTime
",
    "                                            this._lastContentTime = void 0
",
    "                                    reloadWithoutPreRoll() {
                                        const main = this._stitchedElements.find((t) => t.type === l.C.MAIN)
                                        if (!this._contentId || !main || main.start <= 0) return
                                        this._player.load(this._contentId, this._lastContentTime ?? -1)
                                    }
",
    "                                        this._contentId = t.id
",
    "                                        [blockPreRollAds, setBlockPreRollAds] = (0, h.useState)(() => localStorage.getItem('croptix.blockPreRollAds') !== 'false'),
",
    "                                                            (0, d.jsx)(iq, {
                                                                label: r('blockPreRollAds'),
                                                                checked: blockPreRollAds,
                                                                onChange: (t) => {
                                                                    localStorage.setItem('croptix.blockPreRollAds', String(t))
                                                                    setBlockPreRollAds(t)
                                                                    if (t) skipEventVM?.reloadWithoutPreRoll()
                                                                }
                                                            }),
",
];
const VM: &str = "viewModelContainer: { trackSelectionVM: g, skipEventVM }";
const GATE: &str = "this.featureFlags?.useStitchedElementsFromPlayAPI === true && localStorage.getItem('croptix.blockPreRollAds') === 'false'";
const ERROR: &str = "Bloqueador de pré-roll não reconhecido. Nenhum arquivo alterado.";

pub fn apply(mut source: String) -> Result<(String, &'static str), String> {
    if !source.contains("blockPreRollAds") && !source.contains("reloadWithoutPreRoll") {
        return Ok((source, "[OK] Sem bloqueador de anúncios pré-roll"));
    }
    let newline = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    for part in REMOVE {
        let block = part.replace('\n', newline);
        let mut matches = source.match_indices(&block);
        let (start, _) = matches.next().ok_or(ERROR)?;
        if matches.next().is_some() || !source[..start].ends_with('\n') {
            return Err(ERROR.into());
        }
        source.replace_range(start..start + block.len(), "");
    }
    for (old, new) in [
        (VM, "viewModelContainer: { trackSelectionVM: g }"),
        (
            GATE,
            "this.featureFlags?.useStitchedElementsFromPlayAPI === true",
        ),
    ] {
        if source.matches(old).count() != 1 {
            return Err(ERROR.into());
        }
        source = source.replacen(old, new, 1);
    }
    Ok((
        source,
        "[APLICADO] Bloqueador removido. Pré-roll controlado pela Crunchyroll.",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restores_service_choice_and_preserves_timing() {
        for nl in ["\n", "\r\n"] {
            let input = format!(
                "\n{}{VM}\nconst stitched = {GATE}\ntrack.contentStart = s.start",
                REMOVE.concat()
            )
            .replace('\n', nl);
            let (out, _) = apply(input).unwrap();
            assert!(!out.contains("PreRoll"));
            assert!(out.contains(
                "const stitched = this.featureFlags?.useStitchedElementsFromPlayAPI === true"
            ));
            assert!(out.contains("track.contentStart = s.start"));
            assert_eq!(apply(out.clone()).unwrap().0, out);
        }
        assert!(apply(GATE.to_string()).is_err());
    }
}
