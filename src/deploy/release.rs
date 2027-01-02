use std::io;
use std::time::Duration;

/// GitHub answers this page with a redirect to the newest published stable
/// release; it skips drafts and prereleases. Unlike the REST API, it does not
/// count against the small hourly allowance for anonymous callers, which
/// machines behind one shared address use up together.
const LATEST_RELEASE: &str = "https://github.com/dinglebear-ai/cortex/releases/latest";
const RELEASE_TAG_PREFIX: &str = "https://github.com/dinglebear-ai/cortex/releases/tag/";

/// Resolve a stable release on the authoritative repository. A separate runtime
/// makes this synchronous CLI helper safe when called from an async command.
pub(super) fn latest_stable_version() -> io::Result<String> {
    std::thread::spawn(|| {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        runtime.block_on(async {
            let client = reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(Duration::from_secs(5))
                .timeout(Duration::from_secs(15))
                .user_agent(concat!("cortex-update/", env!("CARGO_PKG_VERSION")))
                .build()
                .map_err(io::Error::other)?;
            let response = client
                .head(LATEST_RELEASE)
                .send()
                .await
                .map_err(io::Error::other)?
                .error_for_status()
                .map_err(io::Error::other)?;
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|value| value.to_str().ok())
                .ok_or_else(|| {
                    io::Error::other(format!(
                        "{LATEST_RELEASE} answered {} without naming a release",
                        response.status()
                    ))
                })?;
            parse_release_location(location)
        })
    })
    .join()
    .map_err(|_| io::Error::other("latest release resolver panicked"))?
}

fn parse_release_location(location: &str) -> io::Result<String> {
    let tag = location.strip_prefix(RELEASE_TAG_PREFIX).ok_or_else(|| {
        io::Error::other("latest release identity is outside the authoritative repository")
    })?;
    let version = tag.strip_prefix('v').unwrap_or(tag);
    let components = version.split('.').collect::<Vec<_>>();
    if components.len() != 3
        || components
            .iter()
            .any(|value| value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()))
    {
        return Err(io::Error::other(
            "latest stable release tag must be a numeric semantic version",
        ));
    }
    Ok(version.to_string())
}

#[cfg(test)]
#[path = "release_tests.rs"]
mod tests;
