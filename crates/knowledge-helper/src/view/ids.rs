pub const SEARCH: &str = "main.tb.search";
pub const TABS: &str = "main.tabs";
pub const BODY: &str = "main.body";
pub const TREE_LIST: &str = "main.body.tree.list";
pub const MODE: &str = "main.body.note.bar.mode";
pub const EDITOR: &str = "main.body.note.editor";
pub const PREVIEW: &str = "main.body.note.view";
pub const HERO_ROOT: &str = "main.body.hero.root";
pub const SWITCH_ROOT: &str = "layer.switch.root";

pub fn encode_key(path: &str) -> String {
    let mut key = String::with_capacity(path.len() + 1);
    key.push('n');
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || byte == b'-' {
            key.push(byte as char);
        } else {
            key.push_str(&format!("_{byte:02x}"));
        }
    }
    key
}

pub fn decode_key(key: &str) -> Option<String> {
    let encoded = key.strip_prefix('n')?.as_bytes();
    let mut bytes = Vec::with_capacity(encoded.len());
    let mut at = 0;
    while at < encoded.len() {
        if encoded[at] == b'_' {
            let hex = std::str::from_utf8(encoded.get(at + 1..at + 3)?).ok()?;
            bytes.push(u8::from_str_radix(hex, 16).ok()?);
            at += 3;
        } else {
            bytes.push(encoded[at]);
            at += 1;
        }
    }
    String::from_utf8(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_round_trip_paths_without_dots_or_spaces() {
        let path = "Projects/Q3 plan.v2/Ünïcode note.md";
        let key = encode_key(path);
        assert!(!key.contains(['.', ' ', '/']));
        assert_eq!(decode_key(&key).as_deref(), Some(path));
        assert_eq!(decode_key("n_zz"), None);
    }
}
