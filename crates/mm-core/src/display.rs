//! How the whole app looks (T1.14): text size, dark mode and language.

use serde::{Deserialize, Serialize};

/// Text sizes on offer, in percent.
pub const TEXT_SIZES: [u16; 3] = [100, 125, 150];

/// The language of the app's own words.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    /// English.
    #[default]
    English,
    /// Filipino.
    Filipino,
}

/// Text size, colours and language for every screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DisplaySettings {
    /// Text size in percent, one of [`TEXT_SIZES`].
    pub text_percent: u16,
    /// Light text on a dark background.
    pub dark: bool,
    /// Language of the app's own words.
    pub language: Language,
}

impl Default for DisplaySettings {
    fn default() -> DisplaySettings {
        DisplaySettings {
            text_percent: 100,
            dark: false,
            language: Language::English,
        }
    }
}

impl DisplaySettings {
    /// As saved text.
    pub fn to_toml(&self) -> String {
        toml::to_string(self).unwrap_or_default()
    }

    /// Saved settings, or the defaults if the text is missing or broken.
    /// A text size not on offer becomes 100%.
    ///
    /// ```
    /// let s = mm_core::DisplaySettings::from_toml("text_percent = 125\ndark = true");
    /// assert_eq!((s.text_percent, s.dark), (125, true));
    /// assert_eq!(mm_core::DisplaySettings::from_toml("text_percent = 900").text_percent, 100);
    /// ```
    pub fn from_toml(text: &str) -> DisplaySettings {
        let mut s: DisplaySettings = toml::from_str(text).unwrap_or_default();
        if !TEXT_SIZES.contains(&s.text_percent) {
            s.text_percent = 100;
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_saved_before_languages_stay_english() {
        let s = DisplaySettings::from_toml("text_percent = 125\ndark = true");
        assert_eq!((s.dark, s.language), (true, Language::English));
    }

    #[test]
    fn saved_settings_come_back_the_same() {
        for &text_percent in &TEXT_SIZES {
            for dark in [false, true] {
                for language in [Language::English, Language::Filipino] {
                    let s = DisplaySettings {
                        text_percent,
                        dark,
                        language,
                    };
                    assert_eq!(DisplaySettings::from_toml(&s.to_toml()), s);
                }
            }
        }
        assert_eq!(
            DisplaySettings::from_toml("not toml"),
            DisplaySettings::default()
        );
    }
}
