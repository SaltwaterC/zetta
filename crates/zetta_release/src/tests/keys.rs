use super::*;

fn key(id: &str, ed25519: u8, ml_dsa_87: u8) -> TrustedKey {
    TrustedKey {
        id: id.to_owned(),
        ed25519: [ed25519; ED25519_PUBLIC_KEY_BYTES],
        ml_dsa_87: vec![ml_dsa_87; ML_DSA_87_PUBLIC_KEY_BYTES],
    }
}

fn encoded(ed25519_len: usize, ml_dsa_87_len: usize) -> String {
    BASE64.encode(vec![7u8; ed25519_len + ml_dsa_87_len])
}

#[test]
fn trusted_keys_round_trip_through_their_list_entries() {
    let first = key("release-1", 1, 2);
    let second = key("release-2", 3, 4);
    let spec = format!(" {} , {},", first.to_spec(), second.to_spec());
    assert_eq!(parse_trusted_keys(&spec).unwrap(), [first, second]);
    assert!(parse_trusted_keys("").unwrap().is_empty());
    assert!(parse_trusted_keys(" , ").unwrap().is_empty());
}

#[test]
fn an_entry_names_its_scheme() {
    let spec = key("release-1", 1, 2).to_spec();
    assert!(spec.starts_with("release-1=ed25519+ml-dsa-87:"), "{spec}");
}

#[test]
fn an_entry_of_another_scheme_or_none_is_refused() {
    let ed25519_only = BASE64.encode([7u8; ED25519_PUBLIC_KEY_BYTES]);
    for (spec, expected) in [
        (format!("release-1={ed25519_only}"), "is not KEY_ID="),
        (
            format!("release-1=ed25519:{ed25519_only}"),
            "\"ed25519\" key",
        ),
        (
            format!(
                "release-1=ml-dsa-87:{}",
                encoded(0, ML_DSA_87_PUBLIC_KEY_BYTES)
            ),
            "\"ml-dsa-87\" key",
        ),
    ] {
        let error = parse_trusted_keys(&spec).unwrap_err().to_string();
        assert!(error.contains(expected), "{spec}: {error}");
    }
}

#[test]
fn a_malformed_entry_is_refused() {
    let good = encoded(ED25519_PUBLIC_KEY_BYTES, ML_DSA_87_PUBLIC_KEY_BYTES);
    for spec in [
        "release-1".to_owned(),
        format!("={SCHEME}:{good}"),
        format!("release 1={SCHEME}:{good}"),
        format!("release,1={SCHEME}:{good}"),
        format!("{}={SCHEME}:{good}", "k".repeat(65)),
        format!("release-1={SCHEME}:not base64!"),
        format!(
            "release-1={SCHEME}:{}",
            encoded(ED25519_PUBLIC_KEY_BYTES, ML_DSA_87_PUBLIC_KEY_BYTES - 1)
        ),
        format!(
            "release-1={SCHEME}:{}",
            encoded(ED25519_PUBLIC_KEY_BYTES, ML_DSA_87_PUBLIC_KEY_BYTES + 1)
        ),
    ] {
        assert!(parse_trusted_keys(&spec).is_err(), "{spec}");
    }
}

#[test]
fn a_key_id_or_either_half_given_twice_is_refused() {
    let first = key("release-1", 1, 2);
    for (second, expected) in [
        (key("release-1", 3, 4), "twice"),
        (key("release-2", 1, 4), "share a key"),
        (key("release-2", 3, 2), "share a key"),
    ] {
        let spec = format!("{},{}", first.to_spec(), second.to_spec());
        let error = parse_trusted_keys(&spec).unwrap_err().to_string();
        assert!(error.contains(expected), "{error}");
    }
}

#[test]
fn a_release_build_trusts_no_keys_or_at_least_two() {
    let first = key("release-1", 1, 2).to_spec();
    let second = key("release-2", 3, 4).to_spec();
    assert!(parse_release_keys("").unwrap().is_empty());
    let error = parse_release_keys(&first).unwrap_err().to_string();
    assert!(error.contains("at least two"), "{error}");
    assert_eq!(
        parse_release_keys(&format!("{first},{second}"))
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn a_key_is_debugged_by_its_id_alone() {
    let debug = format!("{:?}", key("release-1", 1, 2));
    assert_eq!(debug, r#"TrustedKey { id: "release-1", .. }"#);
}
