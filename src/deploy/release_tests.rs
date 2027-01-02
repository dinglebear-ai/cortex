use super::*;

const VALID: &str = "https://github.com/dinglebear-ai/cortex/releases/tag/v4.2.1";

#[test]
fn stable_resolver_reads_the_version_from_the_release_redirect() {
    assert_eq!(parse_release_location(VALID).unwrap(), "4.2.1");
}

#[test]
fn stable_resolver_rejects_other_repositories_and_unusable_targets() {
    for location in [
        VALID.replace("dinglebear-ai", "other-owner"),
        VALID.replace("https://github.com", "https://github.com.example.net"),
        VALID.replace("https://", "http://"),
        VALID.replace("v4.2.1", "v4.2.1;bad"),
        VALID.replace("v4.2.1", "v4.2.1-rc.1"),
        VALID.replace("v4.2.1", "v4.2.1/../v1.0.0"),
        VALID.replace("v4.2.1", "v4.2"),
        // GitHub sends a repository without any release back to its list.
        "https://github.com/dinglebear-ai/cortex/releases".to_string(),
        "/login".to_string(),
        String::new(),
    ] {
        assert!(
            parse_release_location(&location).is_err(),
            "accepted {location:?}"
        );
    }
}

#[test]
fn stable_resolver_does_not_use_the_rate_limited_api() {
    assert!(!LATEST_RELEASE.contains("api.github.com"));
}
