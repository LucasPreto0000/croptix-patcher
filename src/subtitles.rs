const OFFSET: &str = include_str!("../assets/subtitle-offset.js");
const SYNC: &str = include_str!("../assets/subtitle-sync.js");
const RENDERER: &str = "aOctopusRenderer = () => {";
const NEXT: &str = "aStatsFormatTime = ";
const STATE: &str = "pToken = (0, h.useRef)(0),";
const RESIZE: &str = "(0, h.useEffect)(() => {\n    let t = () => {\n        r.current && 'function' == typeof r.current.resize";
const OPTIONS: &str = "r.current = new SubtitlesOctopus({\n    video: c,";
const VIDEO_OFFSET: &str = "timeOffset: subtitleOffset.current,";

fn line_indent(source: &str, index: usize) -> &str {
    let start = source[..index].rfind('\n').map_or(0, |at| at + 1);
    &source[start..index]
}

fn indented(text: &str, indent: &str, newline: &str) -> String {
    text.trim_end().replace('\n', &format!("{newline}{indent}"))
}

fn unique(haystack: &str, anchor: &str) -> Option<usize> {
    let mut matches = haystack.match_indices(anchor);
    let index = matches.next()?.0;
    matches.next().is_none().then_some(index)
}

fn patch(source: &str) -> Option<String> {
    let start = unique(source, RENDERER)?;
    let end = start + source[start..].find(NEXT)?;
    let renderer = &source[start..end];
    let newline = if renderer.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let state = start + unique(renderer, STATE)?;
    let resize = start
        + unique(
            renderer,
            "r.current && 'function' == typeof r.current.resize",
        )?;
    let effect = source[start..resize].rfind("(0, h.useEffect)(() => {")? + start;
    let instance = start + unique(renderer, "r.current = new SubtitlesOctopus({")?;
    let (resize_indent, instance_indent) =
        (line_indent(source, effect), line_indent(source, instance));
    if ![
        line_indent(source, start),
        line_indent(source, state),
        resize_indent,
        instance_indent,
    ]
    .iter()
    .all(|indent| indent.bytes().all(|b| b == b' ' || b == b'\t'))
    {
        return None;
    }
    if !source[effect..].starts_with(&indented(RESIZE, resize_indent, newline))
        || !source[instance..].starts_with(&indented(OPTIONS, instance_indent, newline))
        || !(state < effect && effect < instance)
    {
        return None;
    }
    let video_end = instance + indented(OPTIONS, instance_indent, newline).len();
    let state_indent = line_indent(source, state);
    let outer_indent = line_indent(source, start);
    let mut result = source.to_owned();
    result.insert_str(
        video_end,
        &format!("{newline}{instance_indent}    {VIDEO_OFFSET}"),
    );
    result.insert_str(
        effect,
        &format!(
            "{}{newline}{resize_indent}",
            indented(SYNC, resize_indent, newline)
        ),
    );
    result.insert_str(
        state,
        &format!("subtitleOffset = (0, h.useRef)(0),{newline}{state_indent}"),
    );
    result.insert_str(
        start,
        &format!(
            "{}{newline}{outer_indent}",
            indented(OFFSET, outer_indent, newline)
        ),
    );
    Some(result)
}

pub fn apply(source: String) -> (String, &'static str) {
    if source.contains("const timeOffset = -(i.contentStart || 0)") {
        return (source, "[OK] Sincronização nativa do CrOptix preservada");
    }
    if source.contains("aEpisodeSubtitleOffset = ") {
        if source.contains(VIDEO_OFFSET)
            && source.contains("updateOffset(aEpisodeSubtitleOffset(")
            && source.contains("subtitleOffset = (0, h.useRef)(0),")
        {
            return (
                source,
                "[JÁ APLICADO] Sincronização das legendas após promo",
            );
        }
    } else if let Some(patched) = patch(&source) {
        return (patched, "[APLICADO] Sincronização das legendas após promo");
    }
    (
        source,
        "[IGNORADO] Renderizador incompatível com o ajuste de legendas após promo",
    )
}
