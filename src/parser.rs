#[derive(Debug, Clone)]
pub struct Pipeline {
    pub commands: Vec<CommandSpec>,
}

#[derive(Debug, Clone)]
pub struct CommandSpec {
    pub argv: Vec<String>,
    pub stdin: Option<Redirect>,
    pub stdout: Option<Redirect>,
    pub stderr: Option<Redirect>,
}

#[derive(Debug, Clone)]
pub struct Redirect {
    pub path: String,
    pub append: bool,
}

#[derive(Debug, Clone)]
pub enum SequenceItem {
    Pipeline(Pipeline),
    And,
    Or,
    Semi,
    Background,
}

pub fn parse_line(line: &str) -> Result<Vec<SequenceItem>, String> {
    let tokens = tokenize(line)?;
    if tokens.is_empty() {
        return Ok(vec![]);
    }
    let mut items = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let (pipeline, next) = parse_pipeline(&tokens, i)?;
        if pipeline.commands.is_empty() {
            return Err("empty command".into());
        }
        items.push(SequenceItem::Pipeline(pipeline));
        i = next;
        if i < tokens.len() {
            match tokens[i].as_str() {
                "&&" => { items.push(SequenceItem::And); i += 1; }
                "||" => { items.push(SequenceItem::Or); i += 1; }
                ";" => { items.push(SequenceItem::Semi); i += 1; }
                "&" => { items.push(SequenceItem::Background); i += 1; }
                t => return Err(format!("unexpected token: {t}")),
            }
        }
    }
    Ok(items)
}

fn parse_pipeline(tokens: &[String], mut i: usize) -> Result<(Pipeline, usize), String> {
    let mut commands = Vec::new();
    loop {
        let (cmd, next) = parse_command(tokens, i)?;
        commands.push(cmd);
        i = next;
        if i < tokens.len() && tokens[i] == "|" {
            i += 1;
            if i >= tokens.len() {
                return Err("pipe to nowhere (missing command after |)".into());
            }
            continue;
        }
        break;
    }
    Ok((Pipeline { commands }, i))
}

fn parse_command(tokens: &[String], mut i: usize) -> Result<(CommandSpec, usize), String> {
    let mut argv = Vec::new();
    let mut stdin = None;
    let mut stdout = None;
    let mut stderr = None;
    while i < tokens.len() {
        match tokens[i].as_str() {
            "|" | "&&" | "||" | ";" | "&" => break,
            ">" => {
                i += 1;
                let path = tokens.get(i).ok_or("missing file after >")?.clone();
                stdout = Some(Redirect { path, append: false });
                i += 1;
            }
            ">>" => {
                i += 1;
                let path = tokens.get(i).ok_or("missing file after >>")?.clone();
                stdout = Some(Redirect { path, append: true });
                i += 1;
            }
            "<" => {
                i += 1;
                let path = tokens.get(i).ok_or("missing file after <")?.clone();
                stdin = Some(Redirect { path, append: false });
                i += 1;
            }
            "2>" => {
                i += 1;
                let path = tokens.get(i).ok_or("missing file after 2>")?.clone();
                stderr = Some(Redirect { path, append: false });
                i += 1;
            }
            "2>>" => {
                i += 1;
                let path = tokens.get(i).ok_or("missing file after 2>>")?.clone();
                stderr = Some(Redirect { path, append: true });
                i += 1;
            }
            t => {
                argv.push(t.to_string());
                i += 1;
            }
        }
    }
    if argv.is_empty() {
        return Err("expected a command".into());
    }
    Ok((CommandSpec { argv, stdin, stdout, stderr }, i))
}

fn tokenize(line: &str) -> Result<Vec<String>, String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut chars = line.chars().peekable();
    let mut in_single = false;
    let mut in_double = false;

    while let Some(&c) = chars.peek() {
        if in_single {
            chars.next();
            if c == '\'' { in_single = false; }
            else { cur.push(c); }
            continue;
        }
        if in_double {
            chars.next();
            match c {
                '"' => in_double = false,
                '\\' => {
                    if let Some(&n) = chars.peek() {
                        // allow escaping " and \ in double quotes
                        if n == '"' || n == '\\' || n == '$' {
                            cur.push(n);
                            chars.next();
                        } else {
                            cur.push('\\');
                        }
                    } else {
                        cur.push('\\');
                    }
                }
                _ => cur.push(c),
            }
            continue;
        }

        match c {
            ' ' | '\t' | '\n' => {
                chars.next();
                if !cur.is_empty() { tokens.push(std::mem::take(&mut cur)); }
            }
            '\'' => { chars.next(); in_single = true; }
            '"' => { chars.next(); in_double = true; }
            '\\' => {
                chars.next();
                if let Some(n) = chars.next() { cur.push(n); }
            }
            '|' => {
                chars.next();
                if !cur.is_empty() { tokens.push(std::mem::take(&mut cur)); }
                if chars.peek() == Some(&'|') { chars.next(); tokens.push("||".into()); }
                else { tokens.push("|".into()); }
            }
            '&' => {
                chars.next();
                if !cur.is_empty() { tokens.push(std::mem::take(&mut cur)); }
                if chars.peek() == Some(&'&') { chars.next(); tokens.push("&&".into()); }
                else { tokens.push("&".into()); }
            }
            ';' => {
                chars.next();
                if !cur.is_empty() { tokens.push(std::mem::take(&mut cur)); }
                tokens.push(";".into());
            }
            '>' => {
                chars.next();
                if !cur.is_empty() { tokens.push(std::mem::take(&mut cur)); }
                if chars.peek() == Some(&'>') { chars.next(); tokens.push(">>".into()); }
                else { tokens.push(">".into()); }
            }
            '<' => {
                chars.next();
                if !cur.is_empty() { tokens.push(std::mem::take(&mut cur)); }
                tokens.push("<".into());
            }
            '2' if chars.clone().nth(1) == Some('>') => {
                // 2> or 2>>
                chars.next(); // '2'
                chars.next(); // '>'
                if !cur.is_empty() { tokens.push(std::mem::take(&mut cur)); }
                if chars.peek() == Some(&'>') { chars.next(); tokens.push("2>>".into()); }
                else { tokens.push("2>".into()); }
            }
            '#' => {
                // comment start if at word boundary
                if cur.is_empty() {
                    break; // ignore rest of line
                } else {
                    cur.push('#');
                    chars.next();
                }
            }
            _ => { cur.push(c); chars.next(); }
        }
    }

    if in_single || in_double {
        return Err("unterminated quote (kiss got confused)".into());
    }
    if !cur.is_empty() { tokens.push(cur); }
    Ok(tokens)
}

/// Quick check: if the line contains syntax we don't handle natively, fall back.
pub fn needs_fallback(line: &str) -> bool {
    // backticks, $(), complex substitutions, here-docs, for/if/while/case, function defs
    let t = line.trim();
    if t.contains("<<") || t.contains("*)") || t.contains("<(") || t.contains(">(") {
        return true;
    }
        // $(...) and backticks are handled by expander for simple cases; keep fallback for complex nesting and backticks are handled by expander for simple cases; keep fallback for complex nesting

    if t.contains("[[") || t.contains("]]") || t.contains("((") || t.contains("))") {
        return true;
    }
    let words: Vec<&str> = t.split_whitespace().collect();
    let starts = ["if", "for", "while", "case", "until", "select", "function", "then", "do"];
    if let Some(w) = words.first() {
        if starts.contains(w) { return true; }
    }
    // block closers/keywords as standalone tokens
    for w in &words {
        if matches!(*w, "then"|"do"|"done"|"fi"|"esac"|"elif"|"else"|"in"|"{"|"}") {
            return true;
        }
    }
    // function def pattern: name() {
    if t.contains("()") { return true; }
    false
}
