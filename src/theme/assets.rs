//! Assets compiled into the binary.

/// Layout, typography and components shared by every theme.
pub const BASE_CSS: &str = include_str!("../../themes/base/base.css");
/// Navigation, search, scroll tracking and copy buttons.
pub const BASE_JS: &str = include_str!("../../themes/base/base.js");

pub struct BuiltinTheme {
    pub name: &'static str,
    pub description: &'static str,
    pub css: &'static str,
    pub js: &'static str,
}

pub const BUILTIN: &[BuiltinTheme] = &[
    BuiltinTheme {
        name: "midnight",
        description: "Deep navy with warm gold accents (default)",
        css: include_str!("../../themes/midnight/theme.css"),
        js: include_str!("../../themes/midnight/theme.js"),
    },
    BuiltinTheme {
        name: "daylight",
        description: "Crisp, bright and neutral",
        css: include_str!("../../themes/daylight/theme.css"),
        js: "",
    },
    BuiltinTheme {
        name: "paper",
        description: "Warm paper tones with serif body text",
        css: include_str!("../../themes/paper/theme.css"),
        js: "",
    },
    BuiltinTheme {
        name: "nord",
        description: "Cool arctic blues",
        css: include_str!("../../themes/nord/theme.css"),
        js: "",
    },
];

pub fn find(name: &str) -> Option<&'static BuiltinTheme> {
    BUILTIN.iter().find(|theme| theme.name.eq_ignore_ascii_case(name))
}
