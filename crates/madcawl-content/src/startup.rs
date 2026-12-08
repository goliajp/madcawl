//! Whether this system's engine can run a content process at all,
//! checked once as the executable starts.

use madcawl_js_jsc::Missing;

/// `Err` naming the missing entry points the engine needs; otherwise
/// the lines to log, one for each missing optional entry point with
/// what goes without it.
pub fn entry_points(m: &Missing) -> Result<Vec<String>, String> {
    if !m.required.is_empty() {
        return Err(format!(
            "the system JavaScriptCore does not export {}, which running script needs",
            m.required.join(", ")
        ));
    }
    Ok(m.optional
        .iter()
        .map(|n| format!("the system JavaScriptCore does not export {n}; {}", madcawl_js_jsc::without_entry_point(n)))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_required_entry_point_refuses_by_name() {
        let m = Missing { required: vec!["JSObjectSetPrivateProperty"], optional: vec!["JSObjectGetProxyTarget"] };
        let e = entry_points(&m).unwrap_err();
        assert!(e.contains("JSObjectSetPrivateProperty"), "{e}");
    }

    #[test]
    fn a_missing_optional_entry_point_is_only_logged() {
        let m = Missing { required: vec![], optional: vec!["JSObjectGetProxyTarget"] };
        let lines = entry_points(&m).unwrap();
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("JSObjectGetProxyTarget"), "{}", lines[0]);
        assert_eq!(entry_points(&Missing::default()).unwrap(), Vec::<String>::new());
        let m = Missing { required: vec![], optional: vec!["_ZN7bmalloc3api8scavengeEv"] };
        assert!(entry_points(&m).unwrap()[0].contains("wakes ten times a second"));
    }

    #[test]
    fn this_system_exports_every_required_entry_point() {
        assert!(entry_points(&madcawl_js_jsc::missing_entry_points()).is_ok());
    }
}
