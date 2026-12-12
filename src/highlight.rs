use nu_ansi_term::{Color, Style};
use reedline::{Highlighter, StyledText};
use std::path::Path;

pub struct KissHighlighter;

impl KissHighlighter {
    pub fn new() -> Self { Self }
}

impl Highlighter for KissHighlighter {
    fn highlight(&self, line: &str, _cursor: usize) -> StyledText {
        let mut st = StyledText::new();
        if line.is_empty() { return st; }

        let mut i = 0;
        let bytes = line.as_bytes();
        let mut first_word_done = false;
        while i < bytes.len() {
            let c = bytes[i] as char;
            if c.is_whitespace() {
                let start = i;
                while i < bytes.len() && (bytes[i] as char).is_whitespace() { i += 1; }
                st.push((Style::default(), line[start..i].to_string()));
                continue;
            }
            let start = i;
            while i < bytes.len() && !(bytes[i] as char).is_whitespace() { i += 1; }
            let tok = &line[start..i];
            let style = style_for_token(tok, !first_word_done);
            if !first_word_done { first_word_done = true; }
            st.push((style, tok.to_string()));
        }
        st
    }
}

fn style_for_token(tok: &str, is_command: bool) -> Style {
    // palette inspired by user's starship (monochrome) + eza/LS_COLORS pastels
    let bright = Color::Rgb(240, 240, 240);   // starship bright
    let text   = Color::Rgb(200, 200, 200);   // starship text
    let dim    = Color::Rgb(128, 128, 128);   // starship dim
    let accent = Color::Rgb(255, 255, 255);   // starship accent

    // eza/ls pastels
    let dir_c  = Color::Fixed(146); // lavender dirs
    let exe_c  = Color::Fixed(121); // mint executables
    let link_c = Color::Fixed(116); // cyan/teal links
    let img_c  = Color::Fixed(218); // pink images
    let arc_c  = Color::Fixed(216); // peach archives
    let media_c= Color::Fixed(141); // purple audio
    let doc_c  = Color::Fixed(223); // warm docs

    // strings/quotes
    if (tok.starts_with('"') && tok.ends_with('"')) || (tok.starts_with('\'') && tok.ends_with('\'')) {
        return Style::new().fg(doc_c);
    }
    // operators
    if matches!(tok, "|" | "&&" | "||" | ";" | ">" | ">>" | "<" | "2>" | "2>>" | "&") {
        return Style::new().fg(accent).bold();
    }
    // flags (zsh: cyan)
    if tok.starts_with('-') && tok.len() > 1 {
        return Style::new().fg(link_c);
    }
    // IPv4 (zsh: red bold)
    if is_ipv4(tok) {
        return Style::new().fg(Color::Red).bold();
    }
    // numbers (zsh: magenta bold)
    if is_number(tok) {
        return Style::new().fg(Color::Magenta).bold();
    }
    // env assignment
    if tok.contains('=') && !tok.starts_with('=') {
        let key = tok.split('=').next().unwrap_or("");
        if !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Style::new().fg(Color::Fixed(182)); // soft mauve
        }
    }

    // path-like tokens: color by type/extension like eza
    if looks_like_path(tok) {
        return style_for_path(tok, dir_c, exe_c, link_c, img_c, arc_c, media_c, doc_c);
    }

    // command
    if is_command {
        // if it exists as executable on PATH, tint mint; else bright
        if is_executable(tok) {
            return Style::new().fg(exe_c).bold();
        }
        return Style::new().fg(bright).bold();
    }

    // default args
    Style::new().fg(text)
}

fn looks_like_path(tok: &str) -> bool {
    tok.contains('/') || tok.starts_with('~') || tok.starts_with("./") || tok.starts_with("../") || tok == "." || tok == ".."
        || Path::new(tok).extension().is_some() && Path::new(tok).exists()
}

fn style_for_path(tok: &str, dir_c: Color, exe_c: Color, link_c: Color, img_c: Color, arc_c: Color, media_c: Color, doc_c: Color) -> Style {
    let expanded = if tok.starts_with('~') {
        if let Some(home) = dirs::home_dir() {
            home.join(tok.trim_start_matches("~/")).to_string_lossy().to_string()
        } else { tok.to_string() }
    } else { tok.to_string() };
    let p = Path::new(&expanded);
    if p.is_dir() {
        return Style::new().fg(dir_c).bold();
    }
    if p.is_symlink() {
        return Style::new().fg(link_c);
    }
    if p.is_file() {
        // executable?
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if let Ok(meta) = p.metadata() {
                if meta.permissions().mode() & 0o111 != 0 {
                    return Style::new().fg(exe_c).bold();
                }
            }
        }
        if let Some(ext) = p.extension().and_then(|e| e.to_str()).map(|e| e.to_lowercase()) {
            return match ext.as_str() {
                "jpg"|"jpeg"|"png"|"gif"|"bmp"|"svg"|"webp"|"tif"|"tiff"|"xpm" => Style::new().fg(img_c),
                "tar"|"tgz"|"zip"|"gz"|"bz2"|"xz"|"zst"|"7z"|"rar"|"deb"|"rpm"|"jar" => Style::new().fg(arc_c),
                "mp4"|"mkv"|"mov"|"avi"|"webm"|"mpg"|"mpeg"|"mp3"|"ogg"|"wav"|"flac"|"m4a" => Style::new().fg(media_c),
                "pdf"|"doc"|"docx"|"odt"|"md"|"txt" => Style::new().fg(doc_c),
                _ => Style::new().fg(Color::Rgb(232,232,232)),
            };
        }
    }
    // fallback for path-like that doesn't exist yet
    Style::new().fg(Color::Rgb(232, 232, 232)).underline()
}

fn is_executable(cmd: &str) -> bool {
    if cmd.contains('/') {
        return Path::new(cmd).is_file();
    }
    if let Ok(path) = std::env::var("PATH") {
        for p in path.split(':') {
            let c = Path::new(p).join(cmd);
            if c.is_file() { return true; }
        }
    }
    false
}

fn is_number(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())
}

fn is_ipv4(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    if parts.len() != 4 { return false; }
    parts.iter().all(|p| !p.is_empty() && p.len() <= 3 && p.chars().all(|c| c.is_ascii_digit()) && p.parse::<u16>().ok().map(|n| n <= 255).unwrap_or(false))
}
