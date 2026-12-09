//! Feature-request assembly: turn what the user typed into a paste-ready
//! GitHub issue, without anything leaving the device.
//!
//! A feature request is not a crash report. There is no log, no crash block
//! and no text built from the machine, so [`crate::crash_report`] would only
//! get in the way. What the two paths share are the two things that matter:
//! the redaction of stream URLs and home paths — a user describing a problem
//! pastes logs and paths, and a title is free text too — and the prefilled
//! issue, so the user reviews and submits every word themselves.
//!
//! Nothing here sends anything. [`FeatureRequest::build`] returns strings and
//! [`issue_url`] percent-encodes them into a GitHub composer URL; opening the
//! browser and submitting the issue are the user's actions.
//!
//! The disclosure rule from [`crate::crash_report`] applies here as well:
//! every replacement is counted and named in the body, because silent
//! redaction teaches users that the tool already cleaned everything.

use std::path::Path;

/// Longest issue title kept, in characters.
///
/// The Settings field is shorter; this caps the API so a pasted log cannot
/// become a title.
pub const MAX_TITLE_CHARS: usize = 120;

/// Longest description kept, in characters.
///
/// The description is percent-encoded into a query component, so a character
/// can cost up to three bytes in the URL. 4 000 characters keep the composer
/// URL inside the roughly 8 KiB that browsers and proxies accept, while being
/// far more than a feature request needs.
pub const MAX_BODY_CHARS: usize = 4_000;

/// What a [`FeatureRequest`] is built from. Explicit, so a caller cannot
/// forget the version or hand over the wrong directory.
#[derive(Debug, Clone, Copy)]
pub struct FeatureRequestInput<'a> {
    /// What the user typed as the issue title.
    pub title: &'a str,
    /// What the user typed as the description.
    pub body: &'a str,
    /// `CARGO_PKG_VERSION` of the running build.
    pub app_version: &'a str,
    /// Resolved platform code (`windows`, `linux`, `macos`, `other`).
    pub platform: &'a str,
    /// The user's home directory, replaced with a placeholder in output.
    pub home_dir: Option<&'a Path>,
}

/// A rendered feature request plus the counts of what was redacted.
///
/// `body` is the finished markdown, not the raw description: it carries the
/// environment footer and the redaction counts, so the issue reads like the
/// crash report does without pretending it was generated from a log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeatureRequest {
    /// Issue title, trimmed and redacted.
    pub title: String,
    /// Markdown body, trimmed, redacted and annotated.
    pub body: String,
    /// Number of stream URLs replaced in title and description.
    pub redacted_stream_urls: usize,
    /// Number of home-directory paths replaced in title and description.
    pub redacted_home_paths: usize,
}

impl FeatureRequest {
    /// Build a request, or `None` when either field is empty once trimmed.
    ///
    /// Text is trimmed and capped **before** redaction, so the counts
    /// describe exactly what the issue body shows. Redaction itself is the
    /// same helper the crash records use, so a stream URL with an SRT
    /// passphrase cannot survive here either.
    pub fn build(input: &FeatureRequestInput<'_>) -> Option<Self> {
        let title = truncate(input.title.trim(), MAX_TITLE_CHARS);
        let body = truncate(input.body.trim(), MAX_BODY_CHARS);
        if title.is_empty() || body.is_empty() {
            return None;
        }
        let (title, title_streams, title_paths) =
            crate::crash_report::redact_counted(&title, input.home_dir);
        let (body, body_streams, body_paths) =
            crate::crash_report::redact_counted(&body, input.home_dir);
        let redacted_stream_urls = title_streams + body_streams;
        let redacted_home_paths = title_paths + body_paths;
        let body = render(
            &body,
            input.app_version,
            input.platform,
            redacted_stream_urls,
            redacted_home_paths,
        );
        Some(Self {
            title,
            body,
            redacted_stream_urls,
            redacted_home_paths,
        })
    }
}

/// Build the prefilled GitHub issue URL for `request`.
///
/// `labels=enhancement`, unlike [`crate::crash_report::issue_url`]'s `bug`;
/// the encoding and the URL shape come from the same helper, so the two
/// prefilled issues cannot drift apart.
pub fn issue_url(repository: &str, request: &FeatureRequest) -> String {
    crate::crash_report::issue_url_for(repository, "enhancement", &request.title, &request.body)
}

/// Render the finished issue body around the user's own words.
fn render(body: &str, app_version: &str, platform: &str, streams: usize, paths: usize) -> String {
    format!(
        "## Feature request\n\n{body}\n\n## Environment\n\n\
         - Rivulet version: `{app_version}`\n\
         - platform: `{platform}`\n\
         - stream URLs redacted: {streams}\n\
         - home paths redacted: {paths}\n\n\
         _Prefilled on-device by Rivulet. Nothing was transmitted; review the text and submit the issue yourself._\n"
    )
}

/// Keep at most `max` characters, on a character boundary.
fn truncate(input: &str, max: usize) -> String {
    input.chars().take(max).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const VERSION: &str = "0.65.0-alpha.55";
    const HOME: &str = "/home/thouser";

    fn input<'a>(title: &'a str, body: &'a str) -> FeatureRequestInput<'a> {
        FeatureRequestInput {
            title,
            body,
            app_version: VERSION,
            platform: "linux",
            home_dir: Some(Path::new(HOME)),
        }
    }

    #[test]
    fn a_request_needs_a_title_and_a_description() {
        assert!(FeatureRequest::build(&input("", "Add a hotkey")).is_none());
        assert!(FeatureRequest::build(&input("Add a hotkey", "")).is_none());
        assert!(
            FeatureRequest::build(&input("   ", "Add a hotkey")).is_none(),
            "whitespace is not a title"
        );
        assert!(
            FeatureRequest::build(&input("Add a hotkey", "  \n ")).is_none(),
            "whitespace is not a description"
        );
        assert!(FeatureRequest::build(&input("Add a hotkey", "For the mixer.")).is_some());
    }

    #[test]
    fn the_description_is_redacted_and_the_counts_are_disclosed() {
        let request = FeatureRequest::build(&input(
            "Mixer hotkey",
            &format!("I stream at rtmp://live.invalid/app/SUPERSECRET and keep clips in {HOME}/clips.mp4."),
        ))
        .expect("a request");

        assert!(
            !request.body.contains("SUPERSECRET"),
            "the stream key leaked into the request: {}",
            request.body
        );
        assert!(
            !request.body.contains(HOME),
            "the home path leaked: {}",
            request.body
        );
        assert!(request.body.contains("<redacted stream URL>"));
        assert!(request.body.contains("<user>"));
        assert_eq!(request.redacted_stream_urls, 1);
        assert!(
            request.redacted_home_paths >= 1,
            "the home directory must be counted: {}",
            request.body
        );
        assert!(
            request.body.contains("home paths redacted: "),
            "silent redaction would teach the user the text is already clean: {}",
            request.body
        );
    }

    #[test]
    fn the_title_is_free_text_too() {
        let request = FeatureRequest::build(&input(
            &format!("Hotkey for {HOME}/clips.mp4"),
            "It would help with mixing.",
        ))
        .expect("a request");
        assert!(
            !request.title.contains(HOME),
            "a home path in the title leaked: {}",
            request.title
        );
        assert!(request.title.contains("<user>"));
        assert_eq!(request.redacted_home_paths, 1);
    }

    #[test]
    fn a_srt_passphrase_never_survives() {
        let request = FeatureRequest::build(&input(
            "SRT passphrases",
            "srt://host:9000?passphrase=hunter2 stopped working",
        ))
        .expect("a request");
        assert!(
            !request.body.contains("hunter2"),
            "an SRT passphrase leaked: {}",
            request.body
        );
    }

    #[test]
    fn the_text_is_trimmed_and_capped() {
        let long_title = format!("t{}TAIL", "t".repeat(MAX_TITLE_CHARS));
        let long_body = format!("{}TAIL", "b".repeat(MAX_BODY_CHARS));
        let request = FeatureRequest::build(&input(
            &format!("  {long_title}  "),
            &format!("  {long_body}  "),
        ))
        .expect("a request");

        assert_eq!(request.title, "t".repeat(MAX_TITLE_CHARS));
        assert!(!request.title.contains("TAIL"), "the title must be capped");
        assert!(
            !request.body.contains("TAIL"),
            "the description must be capped before it becomes a URL: {}",
            request.body
        );
        assert!(
            request.body.contains(&"b".repeat(MAX_BODY_CHARS)),
            "the cap must keep the text, not drop it"
        );
        assert_eq!(
            request.body.lines().next(),
            Some("## Feature request"),
            "a trimmed description starts under the heading, without blank padding"
        );
    }

    #[test]
    fn the_issue_url_is_labeled_enhancement_and_encoded() {
        let request =
            FeatureRequest::build(&input("Add a mixer hotkey", "It would help with mixing."))
                .expect("a request");
        let url = issue_url("thoser666/Rivulet", &request);
        assert!(url.starts_with("https://github.com/thoser666/Rivulet/issues/new?"));
        assert!(url.contains("labels=enhancement"), "{url}");
        assert!(
            !url.contains("labels=bug"),
            "a feature request is not a bug report: {url}"
        );
        assert!(url.contains("title=Add+a+mixer+hotkey"), "{url}");
        assert!(
            !url.contains('\n') && !url.split("&body=").nth(1).unwrap().contains(' '),
            "the body must be percent-encoded, not raw markdown: {url}"
        );
    }

    #[test]
    fn the_issue_url_tolerates_a_trailing_slash_on_the_repository() {
        let request =
            FeatureRequest::build(&input("Add a hotkey", "For the mixer.")).expect("a request");
        assert!(issue_url("/thoser666/Rivulet/", &request)
            .starts_with("https://github.com/thoser666/Rivulet/issues/new?"));
    }

    #[test]
    fn the_body_carries_the_environment_and_says_nothing_was_transmitted() {
        let request =
            FeatureRequest::build(&input("Add a hotkey", "For the mixer.")).expect("a request");
        assert!(request
            .body
            .starts_with("## Feature request\n\nFor the mixer."));
        assert!(request.body.contains(VERSION));
        assert!(request.body.contains("platform: `linux`"));
        assert!(request.body.contains("Nothing was transmitted"));
    }
}
