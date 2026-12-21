//! Failed-save queue for posts: drafts whose save failed for a network reason stay on the phone
//! and are listed here (by secret-store key) so the Posts tab can offer "send now".

/// Secret-store key holding the JSON array of draft keys.
pub const KEY: &str = "pending.posts";

/// Only connection-type failures are worth retrying; permission/login errors are not.
#[must_use]
pub fn is_retryable(err_key: &str) -> bool {
    matches!(err_key, "err.offline" | "err.timeout" | "err.server")
}

/// Lenient: broken JSON gives an empty list.
#[must_use]
pub fn parse(s: &str) -> Vec<String> {
    serde_json::from_str::<Vec<String>>(s)
        .unwrap_or_default()
        .into_iter()
        .filter(|k| id_from_key(k).is_some())
        .collect()
}

#[must_use]
pub fn to_json(list: &[String]) -> String {
    serde_json::to_string(list).unwrap_or_else(|_| "[]".to_owned())
}

pub fn add(list: &mut Vec<String>, key: &str) {
    if !list.iter().any(|k| k == key) {
        list.push(key.to_owned());
    }
}

pub fn remove(list: &mut Vec<String>, key: &str) {
    list.retain(|k| k != key);
}

/// `draft.post.new` -> 0, `draft.post.12` -> 12, anything else -> None.
#[must_use]
pub fn id_from_key(key: &str) -> Option<u64> {
    match key.strip_prefix("draft.post.")? {
        "new" => Some(0),
        n => n.parse().ok(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retryable_only_for_network_errors() {
        assert!(
            is_retryable("err.offline")
                && is_retryable("err.timeout")
                && is_retryable("err.server")
        );
        assert!(!is_retryable("err.no_permission") && !is_retryable("err.revoked"));
    }

    #[test]
    fn list_add_remove_roundtrip() {
        let mut l = parse("garbage");
        assert!(l.is_empty());
        add(&mut l, "draft.post.new");
        add(&mut l, "draft.post.7");
        add(&mut l, "draft.post.7");
        assert_eq!(l.len(), 2);
        let back = parse(&to_json(&l));
        assert_eq!(back, l);
        remove(&mut l, "draft.post.new");
        assert_eq!(l, ["draft.post.7"]);
        assert_eq!(
            parse(r#"["draft.post.x","other","draft.post.3"]"#),
            ["draft.post.3"]
        );
        assert_eq!(id_from_key("draft.post.new"), Some(0));
    }
}
