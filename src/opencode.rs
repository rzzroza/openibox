use crate::fsutil::atomic_write;
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpdateResult {
    pub updated: Vec<PathBuf>,
    pub skipped: Vec<PathBuf>,
}

pub fn default_paths() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    vec![
        home.join(".config/opencode/opencode.json"),
        home.join(".config/opencode/opencode.jsonc"),
    ]
}

pub fn opencode_base(paths: &[PathBuf]) -> String {
    for p in paths {
        if !p.exists() {
            continue;
        }
        let Ok(text) = fs::read_to_string(p) else {
            continue;
        };
        if let Some(v) = parse_json_or_jsonc(&text) {
            if let Some(base) = extract_base(&v) {
                return base;
            }
        }
    }
    String::new()
}

fn parse_json_or_jsonc(text: &str) -> Option<Value> {
    if let Ok(v) = serde_json::from_str::<Value>(text) {
        return Some(v);
    }
    serde_json::from_str::<Value>(&strip_jsonc(text)).ok()
}

fn extract_base(v: &Value) -> Option<String> {
    for (prov_key, opt_key) in [
        ("provider", "options"),
        ("providers", "settings"),
        ("provider", "settings"),
        ("providers", "options"),
    ] {
        if let Some(base) = v
            .get(prov_key)
            .and_then(|p| p.get("9router"))
            .and_then(|r| r.get(opt_key))
            .and_then(|o| o.get("baseURL"))
            .and_then(|b| b.as_str())
        {
            return Some(base.to_string());
        }
    }
    None
}

pub fn set_base_url(paths: &[PathBuf], base: &str) -> Result<UpdateResult, String> {
    let mut result = UpdateResult::default();
    for p in paths {
        if !p.exists() {
            continue;
        }
        let text =
            fs::read_to_string(p).map_err(|e| format!("failed to read {}: {}", p.display(), e))?;
        let (new_text, changed) = if let Ok(mut v) = serde_json::from_str::<Value>(&text) {
            let mut changed = false;
            for (prov_key, opt_key) in [("provider", "options"), ("providers", "settings")] {
                if let Some(prov) = v.get_mut(prov_key).and_then(|x| x.as_object_mut()) {
                    if let Some(router) = prov.get_mut("9router").and_then(|x| x.as_object_mut()) {
                        let entry = router
                            .entry(opt_key.to_string())
                            .or_insert_with(|| json!({}));
                        if let Some(map) = entry.as_object_mut() {
                            map.insert("baseURL".to_string(), json!(base));
                            changed = true;
                        }
                    }
                }
            }
            let out = if changed {
                let pretty = serde_json::to_string_pretty(&v)
                    .map_err(|e| format!("failed to serialize {}: {}", p.display(), e))?;
                format!("{}\n", pretty)
            } else {
                text.clone()
            };
            (out, changed)
        } else if parse_json_or_jsonc(&text).is_some() {
            match patch_jsonc_base_url(&text, base) {
                Some(out) => (out, true),
                None => (text.clone(), false),
            }
        } else {
            return Err(format!("invalid opencode config: {}", p.display()));
        };
        if changed {
            let mode = fs::metadata(p)
                .map(|m| m.permissions().mode() & 0o777)
                .unwrap_or(0o600);
            let mut backup_os = p.as_os_str().to_os_string();
            backup_os.push(".bak");
            let backup = PathBuf::from(backup_os);
            atomic_write(&backup, text.as_bytes(), 0o600)
                .map_err(|e| format!("failed to backup {}: {}", backup.display(), e))?;
            atomic_write(p, new_text.as_bytes(), mode)
                .map_err(|e| format!("failed to write {}: {}", p.display(), e))?;
            result.updated.push(p.clone());
        } else {
            result.skipped.push(p.clone());
        }
    }
    if result.updated.is_empty() {
        return Err("opencode config with 9router provider not found".to_string());
    }
    Ok(result)
}

// ---------- minimal JSONC scanner / patcher ----------

fn strip_jsonc(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    let mut in_str = false;
    let mut esc = false;
    while i < chars.len() {
        let c = chars[i];
        if in_str {
            out.push(c);
            if esc {
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if c == '"' {
            in_str = true;
            out.push(c);
            i += 1;
            continue;
        }
        if c == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            i += 2;
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '/' && i + 1 < chars.len() && chars[i + 1] == '*' {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(chars.len());
            continue;
        }
        out.push(c);
        i += 1;
    }
    // remove trailing commas before } or ] outside strings
    let cs: Vec<char> = out.chars().collect();
    let mut res = String::new();
    let mut in_s = false;
    let mut es = false;
    for (idx, &ch) in cs.iter().enumerate() {
        if in_s {
            res.push(ch);
            if es {
                es = false;
            } else if ch == '\\' {
                es = true;
            } else if ch == '"' {
                in_s = false;
            }
            continue;
        }
        if ch == '"' {
            in_s = true;
            res.push(ch);
            continue;
        }
        if ch == ',' {
            let mut j = idx + 1;
            while j < cs.len() && cs[j].is_whitespace() {
                j += 1;
            }
            if j < cs.len() && (cs[j] == '}' || cs[j] == ']') {
                continue;
            }
        }
        res.push(ch);
    }
    res
}

fn skip_ws_comments(text: &str, mut i: usize) -> usize {
    let b = text.as_bytes();
    while i < b.len() {
        if b[i].is_ascii_whitespace() {
            i += 1;
        } else if i + 1 < b.len() && b[i] == b'/' && b[i + 1] == b'/' {
            i += 2;
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else if i + 1 < b.len() && b[i] == b'/' && b[i + 1] == b'*' {
            i += 2;
            while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(b.len());
        } else {
            break;
        }
    }
    i
}

fn scan_string(text: &str, i: usize) -> Option<usize> {
    let b = text.as_bytes();
    if i >= b.len() || b[i] != b'"' {
        return None;
    }
    let mut j = i + 1;
    while j < b.len() {
        if b[j] == b'\\' {
            j += 2;
            continue;
        }
        if b[j] == b'"' {
            return Some(j + 1);
        }
        j += 1;
    }
    None
}

fn find_matching(text: &str, open_idx: usize) -> Option<usize> {
    let b = text.as_bytes();
    if open_idx >= b.len() {
        return None;
    }
    let (open, close) = match b[open_idx] {
        b'{' => (b'{', b'}'),
        b'[' => (b'[', b']'),
        _ => return None,
    };
    let mut depth = 0i32;
    let mut i = open_idx;
    while i < b.len() {
        let c = b[i];
        if c == b'"' {
            i = scan_string(text, i)?;
            continue;
        }
        if i + 1 < b.len() && c == b'/' && b[i + 1] == b'/' {
            i += 2;
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if i + 1 < b.len() && c == b'/' && b[i + 1] == b'*' {
            i += 2;
            while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(b.len());
            continue;
        }
        if c == open {
            depth += 1;
        } else if c == close {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

fn skip_value(text: &str, i: usize) -> Option<usize> {
    let b = text.as_bytes();
    let i = skip_ws_comments(text, i);
    if i >= b.len() {
        return None;
    }
    match b[i] {
        b'"' => scan_string(text, i),
        b'{' | b'[' => find_matching(text, i).map(|e| e + 1),
        _ => {
            let mut j = i;
            while j < b.len() && b[j] != b',' && b[j] != b'}' && b[j] != b']' {
                j += 1;
            }
            while j > i && b[j - 1].is_ascii_whitespace() {
                j -= 1;
            }
            Some(j)
        }
    }
}

fn find_member(text: &str, obj_open: usize, obj_close: usize, key: &str) -> Option<(usize, usize)> {
    let b = text.as_bytes();
    let mut i = skip_ws_comments(text, obj_open + 1);
    while i < obj_close && i < b.len() {
        if b[i] == b'}' {
            break;
        }
        if b[i] != b'"' {
            return None;
        }
        let ke = scan_string(text, i)?;
        let k: String = serde_json::from_str(&text[i..ke]).ok()?;
        let mut j = skip_ws_comments(text, ke);
        if j >= b.len() || b[j] != b':' {
            return None;
        }
        j += 1;
        let vs = skip_ws_comments(text, j);
        let ve = skip_value(text, vs)?;
        if k == key {
            return Some((vs, ve));
        }
        i = skip_ws_comments(text, ve);
        if i < b.len() && b[i] == b',' {
            i = skip_ws_comments(text, i + 1);
        } else {
            break;
        }
    }
    None
}

fn find_object_member(
    text: &str,
    obj_open: usize,
    obj_close: usize,
    key: &str,
) -> Option<(usize, usize)> {
    let (vs, _ve) = find_member(text, obj_open, obj_close, key)?;
    let vs = skip_ws_comments(text, vs);
    if text.as_bytes().get(vs) == Some(&b'{') {
        let close = find_matching(text, vs)?;
        Some((vs, close))
    } else {
        None
    }
}

fn find_router_object(text: &str) -> Option<(usize, usize)> {
    let root = skip_ws_comments(text, 0);
    if text.as_bytes().get(root) != Some(&b'{') {
        return None;
    }
    let root_end = find_matching(text, root)?;
    if let Some(r) = find_object_member(text, root, root_end, "9router") {
        return Some(r);
    }
    for container in ["provider", "providers"] {
        if let Some((c_open, c_close)) = find_object_member(text, root, root_end, container) {
            if let Some(r) = find_object_member(text, c_open, c_close, "9router") {
                return Some(r);
            }
        }
    }
    None
}

fn insert_member(text: &str, obj_open: usize, obj_close: usize, member: &str) -> String {
    let content = skip_ws_comments(text, obj_open + 1);
    let empty = content >= obj_close;
    let sep = if empty { "" } else { "," };
    let mut out = String::with_capacity(text.len() + member.len() + 4);
    out.push_str(&text[..obj_close]);
    out.push_str(sep);
    out.push(' ');
    out.push_str(member);
    out.push_str(&text[obj_close..]);
    out
}

fn replace_member_string(
    text: &str,
    obj_open: usize,
    obj_close: usize,
    key: &str,
    quoted: &str,
) -> Option<String> {
    let (vs, ve) = find_member(text, obj_open, obj_close, key)?;
    let vs = skip_ws_comments(text, vs);
    if text.as_bytes().get(vs) != Some(&b'"') {
        return None;
    }
    let mut out = String::with_capacity(text.len() + quoted.len());
    out.push_str(&text[..vs]);
    out.push_str(quoted);
    out.push_str(&text[ve..]);
    Some(out)
}

fn patch_jsonc_base_url(text: &str, base: &str) -> Option<String> {
    let (r_open, r_close) = find_router_object(text)?;
    let quoted = serde_json::to_string(base).ok()?;
    let member = format!("\"baseURL\": {}", quoted);
    for key in ["options", "settings"] {
        if let Some((o_open, o_close)) = find_object_member(text, r_open, r_close, key) {
            if let Some(out) = replace_member_string(text, o_open, o_close, "baseURL", &quoted) {
                return Some(out);
            }
            return Some(insert_member(text, o_open, o_close, &member));
        }
    }
    if let Some(out) = replace_member_string(text, r_open, r_close, "baseURL", &quoted) {
        return Some(out);
    }
    let wrapped = format!("\"options\": {{\"baseURL\": {}}}", quoted);
    Some(insert_member(text, r_open, r_close, &wrapped))
}
