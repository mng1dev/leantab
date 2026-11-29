use serde::{Deserialize, Deserializer};
use std::fmt;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub const DEFAULT_THEME: &str = include_str!("../themes/default.toml");

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub alpha: f64,
}

impl Color {
    pub const fn rgb(hex_red: u8, hex_green: u8, hex_blue: u8) -> Self {
        Self {
            red: hex_red as f64 / 255.0,
            green: hex_green as f64 / 255.0,
            blue: hex_blue as f64 / 255.0,
            alpha: 1.0,
        }
    }

    pub fn parse(value: &str) -> Result<Self, String> {
        let hex = value
            .strip_prefix('#')
            .ok_or_else(|| "colors must start with '#'".to_string())?;
        let expand = |digit: char| -> Result<u8, String> {
            let value = digit
                .to_digit(16)
                .ok_or_else(|| format!("invalid hexadecimal color: {value}"))?;
            Ok((value * 17) as u8)
        };

        let (red, green, blue, alpha) = match hex.len() {
            3 | 4 => {
                let mut chars = hex.chars();
                let red = expand(chars.next().unwrap())?;
                let green = expand(chars.next().unwrap())?;
                let blue = expand(chars.next().unwrap())?;
                let alpha = chars.next().map(expand).transpose()?.unwrap_or(255);
                (red, green, blue, alpha)
            }
            6 | 8 => {
                let component = |start: usize| -> Result<u8, String> {
                    u8::from_str_radix(&hex[start..start + 2], 16)
                        .map_err(|_| format!("invalid hexadecimal color: {value}"))
                };
                let red = component(0)?;
                let green = component(2)?;
                let blue = component(4)?;
                let alpha = if hex.len() == 8 { component(6)? } else { 255 };
                (red, green, blue, alpha)
            }
            _ => {
                return Err(format!(
                    "invalid color {value:?}; expected #RGB, #RGBA, #RRGGBB, or #RRGGBBAA"
                ));
            }
        };

        Ok(Self {
            red: red as f64 / 255.0,
            green: green as f64 / 255.0,
            blue: blue as f64 / 255.0,
            alpha: alpha as f64 / 255.0,
        })
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        Color::parse(&value).map_err(serde::de::Error::custom)
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum FontWeight {
    Light,
    #[default]
    Regular,
    Medium,
    Semibold,
    Bold,
    Heavy,
}

impl FontWeight {
    pub fn appkit_weight(self) -> isize {
        match self {
            Self::Light => 3,
            Self::Regular => 5,
            Self::Medium => 6,
            Self::Semibold => 7,
            Self::Bold => 9,
            Self::Heavy => 11,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WindowTheme {
    pub background: Color,
    pub border_color: Color,
    pub border_width: f64,
    pub corner_radius: f64,
    pub padding: f64,
    pub width: f64,
    pub header_height: f64,
}

impl Default for WindowTheme {
    fn default() -> Self {
        Self {
            background: Color::rgb(0x18, 0x19, 0x20),
            border_color: Color::rgb(0x7A, 0xA2, 0xF7),
            border_width: 2.0,
            corner_radius: 0.0,
            padding: 12.0,
            width: 520.0,
            header_height: 28.0,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FontTheme {
    pub family: String,
    pub size: f64,
    pub weight: FontWeight,
}

impl Default for FontTheme {
    fn default() -> Self {
        Self {
            family: "JetBrains Mono".to_string(),
            size: 13.0,
            weight: FontWeight::Medium,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    #[default]
    List,
    Grid,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum IconStyle {
    Native,
    #[default]
    Grayscale,
    Monogram,
    None,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SelectedItemTheme {
    pub background: Color,
    pub border_color: Color,
    pub border_width: f64,
    pub label_color: Color,
    pub glyph_color: Color,
}

impl Default for SelectedItemTheme {
    fn default() -> Self {
        Self {
            background: Color::rgb(0x29, 0x2E, 0x42),
            border_color: Color::rgb(0x7A, 0xA2, 0xF7),
            border_width: 1.0,
            label_color: Color::rgb(0xFF, 0xFF, 0xFF),
            glyph_color: Color::rgb(0x7A, 0xA2, 0xF7),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ItemTheme {
    pub layout: Layout,
    pub icon_style: IconStyle,
    pub width: f64,
    pub height: f64,
    pub spacing: f64,
    pub icon_size: f64,
    pub icon_opacity: f64,
    pub label_height: f64,
    pub background: Color,
    pub border_color: Color,
    pub border_width: f64,
    pub corner_radius: f64,
    pub label_color: Color,
    pub glyph_color: Color,
    pub glyph_size: f64,
    pub hidden_opacity: f64,
    pub max_columns: usize,
    pub max_rows: usize,
    pub selected: SelectedItemTheme,
}

impl Default for ItemTheme {
    fn default() -> Self {
        Self {
            layout: Layout::List,
            icon_style: IconStyle::Grayscale,
            width: 112.0,
            height: 30.0,
            spacing: 2.0,
            icon_size: 16.0,
            icon_opacity: 0.6,
            label_height: 18.0,
            background: Color::rgb(0x18, 0x19, 0x20),
            border_color: Color::rgb(0x18, 0x19, 0x20),
            border_width: 0.0,
            corner_radius: 0.0,
            label_color: Color::rgb(0xC0, 0xCA, 0xF5),
            glyph_color: Color::rgb(0xC0, 0xCA, 0xF5),
            glyph_size: 12.0,
            hidden_opacity: 0.5,
            max_columns: 5,
            max_rows: 10,
            selected: SelectedItemTheme::default(),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HeaderTheme {
    pub text_color: Color,
    pub accent_color: Color,
    pub empty_color: Color,
}

impl Default for HeaderTheme {
    fn default() -> Self {
        Self {
            text_color: Color::rgb(0x56, 0x5F, 0x89),
            accent_color: Color::rgb(0x7A, 0xA2, 0xF7),
            empty_color: Color::rgb(0xF7, 0x76, 0x8E),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Theme {
    pub window: WindowTheme,
    pub font: FontTheme,
    pub item: ItemTheme,
    pub header: HeaderTheme,
}

impl Theme {
    pub fn load(path: &Path) -> Result<Self, String> {
        let source = fs::read_to_string(path)
            .map_err(|error| format!("could not read {}: {error}", path.display()))?;
        let is_json = path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("json"));
        let theme: Self = if is_json {
            serde_json::from_str(&source).map_err(|error| error.to_string())?
        } else {
            toml::from_str(&source).map_err(|error| error.to_string())?
        };
        theme.validate()?;
        Ok(theme)
    }

    pub fn validate(&self) -> Result<(), String> {
        let positive = [
            ("window.padding", self.window.padding),
            ("window.width", self.window.width),
            ("window.header_height", self.window.header_height),
            ("font.size", self.font.size),
            ("item.width", self.item.width),
            ("item.height", self.item.height),
            ("item.icon_size", self.item.icon_size),
            ("item.label_height", self.item.label_height),
            ("item.glyph_size", self.item.glyph_size),
        ];
        for (name, value) in positive {
            if !value.is_finite() || value <= 0.0 {
                return Err(format!("{name} must be a finite number greater than zero"));
            }
        }
        let non_negative = [
            ("window.border_width", self.window.border_width),
            ("window.corner_radius", self.window.corner_radius),
            ("item.spacing", self.item.spacing),
            ("item.border_width", self.item.border_width),
            ("item.corner_radius", self.item.corner_radius),
            (
                "item.selected.border_width",
                self.item.selected.border_width,
            ),
        ];
        for (name, value) in non_negative {
            if !value.is_finite() || value < 0.0 {
                return Err(format!("{name} must be a finite, non-negative number"));
            }
        }
        for (name, value) in [
            ("item.hidden_opacity", self.item.hidden_opacity),
            ("item.icon_opacity", self.item.icon_opacity),
        ] {
            if !value.is_finite() || !(0.0..=1.0).contains(&value) {
                return Err(format!("{name} must be between zero and one"));
            }
        }
        if self.item.max_columns == 0 || self.item.max_columns > 32 {
            return Err("item.max_columns must be between 1 and 32".to_string());
        }
        if self.item.max_rows == 0 || self.item.max_rows > 100 {
            return Err("item.max_rows must be between 1 and 100".to_string());
        }
        if self.font.family.trim().is_empty() {
            return Err("font.family cannot be empty".to_string());
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FileStamp {
    modified: Option<SystemTime>,
    length: u64,
}

pub struct ThemeStore {
    path: PathBuf,
    theme: Theme,
    stamp: Option<FileStamp>,
}

impl ThemeStore {
    pub fn load(path: PathBuf) -> Self {
        let stamp = file_stamp(&path);
        let theme = if stamp.is_some() {
            match Theme::load(&path) {
                Ok(theme) => theme,
                Err(error) => {
                    eprintln!("leantab: {error}; using the built-in theme");
                    Theme::default()
                }
            }
        } else {
            Theme::default()
        };
        Self { path, theme, stamp }
    }

    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// Reloads after a file change. Invalid edits leave the last valid theme active.
    pub fn reload_if_changed(&mut self) -> bool {
        let current = file_stamp(&self.path);
        if current == self.stamp {
            return false;
        }
        self.stamp = current;

        if current.is_none() {
            self.theme = Theme::default();
            return true;
        }

        match Theme::load(&self.path) {
            Ok(theme) => {
                self.theme = theme;
                true
            }
            Err(error) => {
                eprintln!(
                    "leantab: {error}; keeping the last valid theme while you fix {}",
                    self.path.display()
                );
                false
            }
        }
    }
}

fn file_stamp(path: &Path) -> Option<FileStamp> {
    fs::metadata(path).ok().map(|metadata| FileStamp {
        modified: metadata.modified().ok(),
        length: metadata.len(),
    })
}

pub fn default_theme_path() -> PathBuf {
    if let Some(path) = std::env::var_os("LEANTAB_THEME")
        && !path.is_empty()
    {
        return PathBuf::from(path);
    }
    // Legacy environment variable retained for existing launch scripts.
    if let Some(path) = std::env::var_os("MACTAB_THEME")
        && !path.is_empty()
    {
        return PathBuf::from(path);
    }
    if let Some(config_home) = std::env::var_os("XDG_CONFIG_HOME")
        && !config_home.is_empty()
    {
        return PathBuf::from(config_home).join("leantab/theme.toml");
    }
    let home = std::env::var_os("HOME").unwrap_or_else(|| ".".into());
    PathBuf::from(home).join(".config/leantab/theme.toml")
}

pub fn initialize_theme(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("could not create {}: {error}", parent.display()))?;
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| format!("could not create {}: {error}", path.display()))?;
    file.write_all(DEFAULT_THEME.as_bytes())
        .map_err(|error| format!("could not write {}: {error}", path.display()))?;
    Ok(())
}

impl fmt::Display for Color {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "rgba({:.3}, {:.3}, {:.3}, {:.3})",
            self.red, self.green, self.blue, self.alpha
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_theme_is_valid() {
        let theme: Theme = toml::from_str(DEFAULT_THEME).unwrap();
        theme.validate().unwrap();
        assert_eq!(theme.item.layout, Layout::List);
        assert_eq!(theme.item.icon_style, IconStyle::Grayscale);
        assert_eq!(theme.item.icon_size, 16.0);
    }

    #[test]
    fn partial_toml_keeps_defaults() {
        let theme: Theme =
            toml::from_str("[window]\nbackground = '#010203'\n[font]\nsize = 17.0\n").unwrap();
        assert_eq!(theme.window.background, Color::rgb(1, 2, 3));
        assert_eq!(theme.window.width, 520.0);
        assert_eq!(theme.font.size, 17.0);
        assert_eq!(theme.font.family, "JetBrains Mono");
    }

    #[test]
    fn parses_short_and_alpha_colors() {
        assert_eq!(Color::parse("#fff").unwrap(), Color::rgb(255, 255, 255));
        assert_eq!(Color::parse("#0000").unwrap().alpha, 0.0);
        assert_eq!(Color::parse("#11223380").unwrap().alpha, 128.0 / 255.0);
        assert!(Color::parse("red").is_err());
        assert!(Color::parse("#12").is_err());
    }

    #[test]
    fn parses_json() {
        let theme: Theme =
            serde_json::from_str(r#"{"window":{"corner_radius":4},"item":{"max_columns":3}}"#)
                .unwrap();
        assert_eq!(theme.window.corner_radius, 4.0);
        assert_eq!(theme.item.max_columns, 3);
    }

    #[test]
    fn rejects_unknown_keys_and_bad_dimensions() {
        assert!(toml::from_str::<Theme>("[window]\nrounded = true").is_err());
        let theme: Theme = toml::from_str("[window]\nwidth = -2").unwrap();
        assert!(theme.validate().is_err());
    }

    #[test]
    fn invalid_reload_keeps_last_valid_theme() {
        let path =
            std::env::temp_dir().join(format!("leantab-theme-test-{}.toml", std::process::id()));
        fs::write(&path, "[window]\nwidth = 700").unwrap();
        let mut store = ThemeStore::load(path.clone());
        assert_eq!(store.theme().window.width, 700.0);

        fs::write(&path, "[window]\nwidth = -2").unwrap();
        assert!(!store.reload_if_changed());
        assert_eq!(store.theme().window.width, 700.0);

        fs::write(&path, "[window]\nwidth = 7200").unwrap();
        assert!(store.reload_if_changed());
        assert_eq!(store.theme().window.width, 7200.0);
        fs::remove_file(path).unwrap();
    }
}
