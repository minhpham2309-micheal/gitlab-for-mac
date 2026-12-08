use std::borrow::Cow;

pub const GITLAB_SANS_FONT: &str = "GitLab Sans";
pub const GITLAB_MONO_FONT: &str = "GitLab Mono";
pub const SYSTEM_UI_FONT: &str = ".SystemUIFont";
pub const JETBRAINS_MONO_FONT: &str = "JetBrains Mono";

/// UI font options always surfaced in Preferences alongside macOS installed fonts.
pub const BUNDLED_UI_FONTS: &[&str] = &[GITLAB_SANS_FONT, SYSTEM_UI_FONT];
/// Bundled monospace font options always surfaced in Preferences alongside system fonts.
pub const BUNDLED_MONO_FONTS: &[&str] = &[GITLAB_MONO_FONT, JETBRAINS_MONO_FONT];

const BUNDLED_FONT_FILES: &[(&str, &[u8])] = &[
    ("JetBrainsMono-Regular.ttf", include_bytes!("../../fonts/JetBrainsMono-Regular.ttf")),
    ("JetBrainsMono-Bold.ttf", include_bytes!("../../fonts/JetBrainsMono-Bold.ttf")),
    ("gitlab-sans/GitLabSans-Regular.ttf", include_bytes!("../../fonts/gitlab-sans/GitLabSans-Regular.ttf")),
    ("gitlab-sans/GitLabSans-Medium.ttf", include_bytes!("../../fonts/gitlab-sans/GitLabSans-Medium.ttf")),
    ("gitlab-sans/GitLabSans-SemiBold.ttf", include_bytes!("../../fonts/gitlab-sans/GitLabSans-SemiBold.ttf")),
    ("gitlab-sans/GitLabSans-Bold.ttf", include_bytes!("../../fonts/gitlab-sans/GitLabSans-Bold.ttf")),
    ("gitlab-sans/GitLabSans-Italic.ttf", include_bytes!("../../fonts/gitlab-sans/GitLabSans-Italic.ttf")),
    ("gitlab-mono/GitLabMono-Regular.ttf", include_bytes!("../../fonts/gitlab-mono/GitLabMono-Regular.ttf")),
    ("gitlab-mono/GitLabMono-Medium.ttf", include_bytes!("../../fonts/gitlab-mono/GitLabMono-Medium.ttf")),
    ("gitlab-mono/GitLabMono-SemiBold.ttf", include_bytes!("../../fonts/gitlab-mono/GitLabMono-SemiBold.ttf")),
    ("gitlab-mono/GitLabMono-Bold.ttf", include_bytes!("../../fonts/gitlab-mono/GitLabMono-Bold.ttf")),
    ("gitlab-mono/GitLabMono-Italic.ttf", include_bytes!("../../fonts/gitlab-mono/GitLabMono-Italic.ttf")),
];

pub fn register_bundled_fonts(cx: &gpui_kit::App) {
    let fonts = BUNDLED_FONT_FILES
        .iter()
        .map(|(_, bytes)| Cow::Borrowed(*bytes))
        .collect();
    let _ = cx.text_system().add_fonts(fonts);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_font_files_are_valid_sfnt_ttf_payloads() {
        assert_eq!(BUNDLED_FONT_FILES.len(), 12);
        for (name, bytes) in BUNDLED_FONT_FILES {
            assert!(bytes.len() > 1024, "{name} unexpectedly small");
            let sig = &bytes[..4];
            assert!(
                sig == b"\x00\x01\x00\x00" || sig == b"OTTO" || sig == b"true",
                "{name} must be uncompressed TrueType/OpenType sfnt for CoreGraphics, got {sig:?}"
            );
        }
    }
}
