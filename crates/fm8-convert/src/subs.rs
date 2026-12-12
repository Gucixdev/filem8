//! Subtitles: srt, vtt, ass and lrc (lyrics, one start time per line) through one list of cues. Text is UTF-8 only (a legacy
//! code page is refused, not guessed). ass styling is dropped on the way out.
pub struct Cue { pub start: u64, pub end: u64, pub text: String }

pub fn convert(text: &str, from: &str, to: &str) -> Result<String, String> {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n").replace('\r', "\n");
    let cues = match from {
        "srt" | "vtt" => parse_timed(&text),
        "ass" | "ssa" => parse_ass(&text),
        "lrc" => parse_lrc(&text),
        _ => return Err(format!("cannot read .{from}")),
    };
    if cues.is_empty() { return Err("no subtitles found in the file".into()); }
    Ok(match to {
        "srt" => write_srt(&cues),
        "vtt" => write_vtt(&cues),
        "ass" => write_ass(&cues),
        "lrc" => write_lrc(&cues),
        _ => return Err(format!("cannot write .{to}")),
    })
}

/// `[hh:]mm:ss[,.]fraction` to milliseconds (the fraction may have 1-3 digits).
fn clock(s: &str) -> Option<u64> {
    let (hms, frac) = s.trim().split_once([',', '.'])?;
    let f: Vec<u64> = hms.split(':').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let secs = match f.as_slice() { [m, s] => m * 60 + s, [h, m, s] => h * 3600 + m * 60 + s, _ => return None };
    let digits: String = frac.chars().take(3).collect();
    let ms: u64 = digits.parse().ok()?;
    Some(secs * 1000 + ms * 10u64.pow(3 - digits.len() as u32))
}

fn parse_timed(t: &str) -> Vec<Cue> {
    let mut cues = Vec::new();
    for block in t.split("\n\n") {
        let lines: Vec<&str> = block.lines().collect();
        let Some(i) = lines.iter().position(|l| l.contains("-->")) else { continue };
        let (a, b) = lines[i].split_once("-->").unwrap();
        // vtt may add cue settings after the end time
        let b = b.trim().split_whitespace().next().unwrap_or("");
        let (Some(start), Some(end)) = (clock(a), clock(b)) else { continue };
        cues.push(Cue { start, end, text: lines[i + 1..].join("\n") });
    }
    cues
}

fn ass_clock(s: &str) -> Option<u64> {
    let (hms, cs) = s.trim().split_once('.')?;
    let f: Vec<u64> = hms.split(':').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let [h, m, s] = f.as_slice() else { return None };
    Some((h * 3600 + m * 60 + s) * 1000 + cs.parse::<u64>().ok()? * 10)
}

fn parse_ass(t: &str) -> Vec<Cue> {
    let (mut start, mut end, mut text, mut n) = (1, 2, 9, 10);
    let mut cues = Vec::new();
    for line in t.lines() {
        if let Some(f) = line.strip_prefix("Format:") {
            let names: Vec<&str> = f.split(',').map(str::trim).collect();
            if names.contains(&"Text") {
                let at = |k: &str| names.iter().position(|x| *x == k);
                (start, end, text, n) = (at("Start").unwrap_or(1), at("End").unwrap_or(2), at("Text").unwrap(), names.len());
            }
        } else if let Some(d) = line.strip_prefix("Dialogue:") {
            let f: Vec<&str> = d.splitn(n, ',').collect();
            if f.len() < n { continue; }
            let (Some(s), Some(e)) = (ass_clock(f[start]), ass_clock(f[end])) else { continue };
            cues.push(Cue { start: s, end: e, text: clean_ass(f[text]) });
        }
    }
    cues.sort_by_key(|c| c.start);
    cues
}

/// `{\an8}` override blocks go, `\N` is a line break, `\h` a space.
fn clean_ass(s: &str) -> String {
    let (mut out, mut depth) = (String::new(), 0);
    for c in s.chars() {
        match c { '{' => depth += 1, '}' if depth > 0 => depth -= 1, c if depth == 0 => out.push(c), _ => {} }
    }
    out.replace("\\N", "\n").replace("\\n", "\n").replace("\\h", " ")
}

/// `[mm:ss.xx]` tags in front of the text; `[ar:..]`-style tags and lines without a time are skipped.
/// A line may carry several times (a repeated chorus). A line with a time and no text ends the line before it;
/// the last line, and one with no such end, lasts 3 s or until the next line starts.
fn parse_lrc(t: &str) -> Vec<Cue> {
    let mut marks: Vec<(u64, String)> = Vec::new();
    for line in t.lines() {
        let mut rest = line.trim_start();
        let mut times = Vec::new();
        while let Some(tag) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            let (inner, after) = tag;
            let Some((m, sec)) = inner.split_once(':') else { break };
            let (Ok(m), true) = (m.trim().parse::<u64>(), sec.starts_with(|c: char| c.is_ascii_digit())) else { break };
            let (sec, frac) = sec.split_once(['.', ':']).unwrap_or((sec, "0"));
            let digits: String = frac.chars().take(3).collect();
            let (Ok(sec), Ok(f)) = (sec.parse::<u64>(), digits.parse::<u64>()) else { break };
            times.push((m * 60 + sec) * 1000 + f * 10u64.pow(3 - digits.len() as u32));
            rest = after;
        }
        for ms in times { marks.push((ms, rest.trim().to_string())); }
    }
    marks.sort_by_key(|m| m.0);
    let mut cues = Vec::new();
    for (i, (start, text)) in marks.iter().enumerate() {
        if text.is_empty() { continue; }
        let end = marks.get(i + 1).map_or(start + 3000, |n| n.0);
        cues.push(Cue { start: *start, end, text: text.clone() });
    }
    cues
}

/// One line per cue; where a cue ends before the next one starts, an empty line carries its end time.
fn write_lrc(c: &[Cue]) -> String {
    let tag = |ms: u64| format!("[{:02}:{:02}.{:02}]", ms / 60_000, ms / 1000 % 60, ms % 1000 / 10);
    let mut s = String::new();
    for (i, cue) in c.iter().enumerate() {
        s.push_str(&format!("{}{}\n", tag(cue.start), strip_tags(&cue.text).replace('\n', " ")));
        if c.get(i + 1).map_or(true, |n| n.start / 10 > cue.end / 10) {
            s.push_str(&format!("{}\n", tag(cue.end)));
        }
    }
    s
}

fn stamp(ms: u64, sep: char) -> String {
    format!("{:02}:{:02}:{:02}{sep}{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

fn write_srt(c: &[Cue]) -> String {
    c.iter().enumerate().map(|(i, c)| {
        format!("{}\n{} --> {}\n{}\n\n", i + 1, stamp(c.start, ','), stamp(c.end, ','), c.text)
    }).collect()
}

fn write_vtt(c: &[Cue]) -> String {
    let body: String = c.iter().map(|c| format!("{} --> {}\n{}\n\n", stamp(c.start, '.'), stamp(c.end, '.'), c.text)).collect();
    format!("WEBVTT\n\n{body}")
}

fn write_ass(c: &[Cue]) -> String {
    let mut s = String::from(
        "[Script Info]\nScriptType: v4.00+\n\n[V4+ Styles]\n\
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n\
Style: Default,Arial,20,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,0,2,10,10,10,1\n\n\
[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n",
    );
    for c in c {
        let t = |ms: u64| format!("{}:{:02}:{:02}.{:02}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000 / 10);
        let text = strip_tags(&c.text).replace('\n', "\\N");
        s.push_str(&format!("Dialogue: 0,{},{},Default,,0,0,0,,{text}\n", t(c.start), t(c.end)));
    }
    s
}

fn strip_tags(s: &str) -> String {
    let (mut out, mut inside) = (String::new(), false);
    for c in s.chars() {
        match c { '<' => inside = true, '>' if inside => inside = false, c if !inside => out.push(c), _ => {} }
    }
    out
}

#[cfg(test)]
mod lrc_tests {
    use super::*;

    #[test]
    fn lrc_reads_times_repeats_and_blank_ends() {
        let t = "[ar:Someone]\n[ti:Song]\n[00:01.50]one\n[00:04.00]\n[00:05]two [x]\n[01:02.5][00:20.250]chorus\nno time\n";
        let cues = parse_lrc(t);
        let got: Vec<(u64, u64, &str)> = cues.iter().map(|c| (c.start, c.end, c.text.as_str())).collect();
        assert_eq!(got, [(1500, 4000, "one"), (5000, 20250, "two [x]"), (20250, 62500, "chorus"), (62500, 65500, "chorus")]);
    }

    #[test]
    fn lrc_goes_both_ways_with_the_ends_kept() {
        let srt = "1\n00:00:01,500 --> 00:00:04,000\nHello\nthere\n\n2\n00:00:04,000 --> 00:00:06,250\n<i>Next</i>\n\n";
        let lrc = convert(srt, "srt", "lrc").unwrap();
        assert_eq!(lrc, "[00:01.50]Hello there\n[00:04.00]Next\n[00:06.25]\n");
        let back = convert(&lrc, "lrc", "srt").unwrap();
        assert_eq!(back, "1\n00:00:01,500 --> 00:00:04,000\nHello there\n\n2\n00:00:04,000 --> 00:00:06,250\nNext\n\n");
        assert!(convert("[ar:x]\nplain words\n", "lrc", "srt").is_err(), "a file with no times has no subtitles");
    }
}
