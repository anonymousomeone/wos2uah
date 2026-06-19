use imgui::{ColorStackToken, StyleStackToken, Ui, StyleColor, StyleVar};
use std::convert::TryFrom;
use strum_macros::Display;

pub struct ImGuiStyleScope<'ui> {
    style_vars: Vec<StyleStackToken<'ui>>,
    style_colors: Vec<ColorStackToken<'ui>>,
}

pub const ALL_THEMES: &[Theme] = &[
    Theme::Midnight,
    Theme::Daylight,
    Theme::Dracula,
    Theme::Nord,
    Theme::SolarizedLight,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Display)]
#[repr(i32)]
pub enum Theme {
    Midnight = 0,
    Daylight = 1,
    Dracula = 2,
    Nord = 3,
    SolarizedLight = 4,
}

impl From<Theme> for i32 {
    fn from(theme: Theme) -> Self {
        theme as i32
    }
}

impl TryFrom<i32> for Theme {
    type Error = ();

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Theme::Midnight),
            1 => Ok(Theme::Daylight),
            2 => Ok(Theme::Dracula),
            3 => Ok(Theme::Nord),
            4 => Ok(Theme::SolarizedLight),
            _ => Err(()),
        }
    }
}

impl<'ui> ImGuiStyleScope<'ui> {
    pub fn new(ui: &'ui Ui, theme: Theme) -> Self {
        let style_vars = vec![
            ui.push_style_var(StyleVar::WindowRounding(6.0)),
            ui.push_style_var(StyleVar::FrameRounding(4.0)),
            ui.push_style_var(StyleVar::GrabRounding(2.0)),
            ui.push_style_var(StyleVar::ScrollbarSize(12.0)),
            ui.push_style_var(StyleVar::FrameBorderSize(1.0)),
            ui.push_style_var(StyleVar::WindowBorderSize(1.0)),
        ];

        let style_colors = theme_colors(ui, theme);

        ImGuiStyleScope {
            style_vars,
            style_colors,
        }
    }
}
// TODO: make it so that its not one huge function (maybe a macro?)
fn theme_colors<'ui>(ui: &'ui Ui, theme: Theme) -> Vec<ColorStackToken<'ui>> {
    let colors = match theme {
        Theme::Midnight => vec![
            (StyleColor::WindowBg, [0.0, 0.0, 0.0, 1.0]),
            (StyleColor::ChildBg, [0.01, 0.01, 0.01, 1.0]),
            (StyleColor::PopupBg, [0.02, 0.02, 0.02, 1.0]),
            (StyleColor::Border, [0.12, 0.12, 0.12, 1.0]),
            (StyleColor::BorderShadow, [0.0, 0.0, 0.0, 0.0]),
            (StyleColor::FrameBg, [0.02, 0.02, 0.02, 1.0]),
            (StyleColor::FrameBgHovered, [0.05, 0.05, 0.05, 1.0]),
            (StyleColor::FrameBgActive, [0.08, 0.08, 0.08, 1.0]),
            (StyleColor::TitleBg, [0.01, 0.01, 0.01, 1.0]),
            (StyleColor::TitleBgActive, [0.03, 0.03, 0.03, 1.0]),
            (StyleColor::TitleBgCollapsed, [0.0, 0.0, 0.0, 1.0]),
            (StyleColor::Text, [0.88, 0.88, 0.88, 1.0]),
            (StyleColor::TextDisabled, [0.38, 0.38, 0.38, 1.0]),
            (StyleColor::Button, [0.03, 0.03, 0.03, 1.0]),
            (StyleColor::ButtonHovered, [0.07, 0.07, 0.07, 1.0]),
            (StyleColor::ButtonActive, [0.10, 0.10, 0.10, 1.0]),
            (StyleColor::Header, [0.02, 0.02, 0.02, 1.0]),
            (StyleColor::HeaderHovered, [0.05, 0.05, 0.05, 1.0]),
            (StyleColor::HeaderActive, [0.08, 0.08, 0.08, 1.0]),
            (StyleColor::Separator, [0.15, 0.15, 0.15, 1.0]),
            (StyleColor::ResizeGrip, [0.05, 0.05, 0.05, 1.0]),
            (StyleColor::ResizeGripHovered, [0.10, 0.10, 0.10, 1.0]),
            (StyleColor::ResizeGripActive, [0.15, 0.15, 0.15, 1.0]),
            (StyleColor::ScrollbarBg, [0.01, 0.01, 0.01, 1.0]),
            (StyleColor::ScrollbarGrab, [0.10, 0.10, 0.10, 1.0]),
            (StyleColor::ScrollbarGrabHovered, [0.15, 0.15, 0.15, 1.0]),
            (StyleColor::ScrollbarGrabActive, [0.20, 0.20, 0.20, 1.0]),
            (StyleColor::CheckMark, [0.88, 0.88, 0.88, 1.0]),
            (StyleColor::SliderGrab, [0.12, 0.12, 0.12, 1.0]),
            (StyleColor::SliderGrabActive, [0.18, 0.18, 0.18, 1.0]),
        ],
        Theme::Daylight => vec![
            (StyleColor::WindowBg, [0.95, 0.95, 0.95, 1.0]),
            (StyleColor::ChildBg, [0.98, 0.98, 0.98, 1.0]),
            (StyleColor::PopupBg, [1.0, 1.0, 1.0, 1.0]),
            (StyleColor::Border, [0.7, 0.7, 0.7, 1.0]),
            (StyleColor::BorderShadow, [0.0, 0.0, 0.0, 0.0]),
            (StyleColor::FrameBg, [0.92, 0.92, 0.92, 1.0]),
            (StyleColor::FrameBgHovered, [0.85, 0.85, 0.85, 1.0]),
            (StyleColor::FrameBgActive, [0.78, 0.78, 0.78, 1.0]),
            (StyleColor::TitleBg, [0.88, 0.88, 0.88, 1.0]),
            (StyleColor::TitleBgActive, [0.75, 0.75, 0.75, 1.0]),
            (StyleColor::TitleBgCollapsed, [0.95, 0.95, 0.95, 1.0]),
            (StyleColor::Text, [0.10, 0.10, 0.10, 1.0]),
            (StyleColor::TextDisabled, [0.50, 0.50, 0.50, 1.0]),
            (StyleColor::Button, [0.90, 0.90, 0.90, 1.0]),
            (StyleColor::ButtonHovered, [0.80, 0.80, 0.80, 1.0]),
            (StyleColor::ButtonActive, [0.70, 0.70, 0.70, 1.0]),
            (StyleColor::Header, [0.88, 0.88, 0.88, 1.0]),
            (StyleColor::HeaderHovered, [0.80, 0.80, 0.80, 1.0]),
            (StyleColor::HeaderActive, [0.75, 0.75, 0.75, 1.0]),
            (StyleColor::Separator, [0.60, 0.60, 0.60, 1.0]),
            (StyleColor::ResizeGrip, [0.85, 0.85, 0.85, 1.0]),
            (StyleColor::ResizeGripHovered, [0.70, 0.70, 0.70, 1.0]),
            (StyleColor::ResizeGripActive, [0.55, 0.55, 0.55, 1.0]),
            (StyleColor::ScrollbarBg, [0.95, 0.95, 0.95, 1.0]),
            (StyleColor::ScrollbarGrab, [0.80, 0.80, 0.80, 1.0]),
            (StyleColor::ScrollbarGrabHovered, [0.70, 0.70, 0.70, 1.0]),
            (StyleColor::ScrollbarGrabActive, [0.60, 0.60, 0.60, 1.0]),
            (StyleColor::CheckMark, [0.10, 0.10, 0.10, 1.0]),
            (StyleColor::SliderGrab, [0.75, 0.75, 0.75, 1.0]),
            (StyleColor::SliderGrabActive, [0.60, 0.60, 0.60, 1.0]),
        ],
        Theme::Dracula => vec![
            (StyleColor::WindowBg, [0.16, 0.17, 0.21, 1.0]),
            (StyleColor::ChildBg, [0.16, 0.17, 0.21, 1.0]),
            (StyleColor::PopupBg, [0.16, 0.17, 0.21, 1.0]),
            (StyleColor::Border, [0.27, 0.28, 0.35, 1.0]),
            (StyleColor::BorderShadow, [0.0, 0.0, 0.0, 0.0]),
            (StyleColor::FrameBg, [0.27, 0.28, 0.35, 1.0]),
            (StyleColor::FrameBgHovered, [0.27, 0.28, 0.35, 1.0]),
            (StyleColor::FrameBgActive, [0.27, 0.28, 0.35, 1.0]),
            (StyleColor::TitleBg, [0.16, 0.17, 0.21, 1.0]),
            (StyleColor::TitleBgActive, [0.27, 0.28, 0.35, 1.0]),
            (StyleColor::TitleBgCollapsed, [0.16, 0.17, 0.21, 1.0]),
            (StyleColor::Text, [0.97, 0.97, 0.95, 1.0]),
            (StyleColor::TextDisabled, [0.38, 0.44, 0.64, 1.0]),
            (StyleColor::Button, [0.48, 0.24, 0.98, 1.0]),
            (StyleColor::ButtonHovered, [1.0, 0.48, 0.77, 1.0]),
            (StyleColor::ButtonActive, [1.0, 0.33, 0.33, 1.0]),
            (StyleColor::Header, [0.27, 0.28, 0.35, 1.0]),
            (StyleColor::HeaderHovered, [1.0, 0.48, 0.77, 1.0]),
            (StyleColor::HeaderActive, [1.0, 0.72, 0.42, 1.0]),
            (StyleColor::Separator, [0.27, 0.28, 0.35, 1.0]),
            (StyleColor::ResizeGrip, [0.27, 0.28, 0.35, 1.0]),
            (StyleColor::ResizeGripHovered, [0.54, 0.91, 0.99, 1.0]),
            (StyleColor::ResizeGripActive, [0.31, 0.98, 0.48, 1.0]),
            (StyleColor::ScrollbarBg, [0.16, 0.17, 0.21, 1.0]),
            (StyleColor::ScrollbarGrab, [0.27, 0.28, 0.35, 1.0]),
            (StyleColor::ScrollbarGrabHovered, [0.44, 0.47, 0.64, 1.0]),
            (StyleColor::ScrollbarGrabActive, [0.27, 0.28, 0.35, 1.0]),
            (StyleColor::CheckMark, [0.31, 0.98, 0.48, 1.0]),
            (StyleColor::SliderGrab, [0.27, 0.28, 0.35, 1.0]),
            (StyleColor::SliderGrabActive, [0.74, 0.58, 0.98, 1.0]),
        ],
        Theme::Nord => vec![
            (StyleColor::WindowBg, [0.18, 0.20, 0.25, 1.0]),
            (StyleColor::ChildBg, [0.18, 0.20, 0.25, 1.0]),
            (StyleColor::PopupBg, [0.18, 0.20, 0.25, 1.0]),
            (StyleColor::Border, [0.23, 0.26, 0.32, 1.0]),
            (StyleColor::BorderShadow, [0.0, 0.0, 0.0, 0.0]),
            (StyleColor::FrameBg, [0.23, 0.26, 0.32, 1.0]),
            (StyleColor::FrameBgHovered, [0.26, 0.30, 0.37, 1.0]),
            (StyleColor::FrameBgActive, [0.30, 0.34, 0.42, 1.0]),
            (StyleColor::TitleBg, [0.18, 0.20, 0.25, 1.0]),
            (StyleColor::TitleBgActive, [0.23, 0.26, 0.32, 1.0]),
            (StyleColor::TitleBgCollapsed, [0.18, 0.20, 0.25, 1.0]),
            (StyleColor::Text, [0.85, 0.87, 0.91, 1.0]),
            (StyleColor::TextDisabled, [0.30, 0.34, 0.42, 1.0]),
            (StyleColor::Button, [0.30, 0.34, 0.42, 1.0]),
            (StyleColor::ButtonHovered, [0.37, 0.51, 0.67, 1.0]),
            (StyleColor::ButtonActive, [0.51, 0.63, 0.76, 1.0]),
            (StyleColor::Header, [0.23, 0.26, 0.32, 1.0]),
            (StyleColor::HeaderHovered, [0.37, 0.51, 0.67, 1.0]),
            (StyleColor::HeaderActive, [0.51, 0.63, 0.76, 1.0]),
            (StyleColor::Separator, [0.23, 0.26, 0.32, 1.0]),
            (StyleColor::ResizeGrip, [0.23, 0.26, 0.32, 1.0]),
            (StyleColor::ResizeGripHovered, [0.53, 0.75, 0.82, 1.0]),
            (StyleColor::ResizeGripActive, [0.56, 0.74, 0.73, 1.0]),
            (StyleColor::ScrollbarBg, [0.18, 0.20, 0.25, 1.0]),
            (StyleColor::ScrollbarGrab, [0.26, 0.30, 0.37, 1.0]),
            (StyleColor::ScrollbarGrabHovered, [0.30, 0.34, 0.42, 1.0]),
            (StyleColor::ScrollbarGrabActive, [0.37, 0.51, 0.67, 1.0]),
            (StyleColor::CheckMark, [0.51, 0.63, 0.76, 1.0]),
            (StyleColor::SliderGrab, [0.30, 0.34, 0.42, 1.0]),
            (StyleColor::SliderGrabActive, [0.53, 0.75, 0.82, 1.0]),
        ],
        Theme::SolarizedLight => vec![
            (StyleColor::WindowBg, [0.99, 0.96, 0.89, 1.0]),
            (StyleColor::ChildBg, [0.99, 0.96, 0.89, 1.0]),
            (StyleColor::PopupBg, [0.93, 0.91, 0.84, 1.0]),
            (StyleColor::Border, [0.93, 0.91, 0.84, 1.0]),
            (StyleColor::BorderShadow, [0.0, 0.0, 0.0, 0.0]),
            (StyleColor::FrameBg, [0.93, 0.91, 0.84, 1.0]),
            (StyleColor::FrameBgHovered, [0.58, 0.63, 0.63, 1.0]),
            (StyleColor::FrameBgActive, [0.51, 0.58, 0.59, 1.0]),
            (StyleColor::TitleBg, [0.93, 0.91, 0.84, 1.0]),
            (StyleColor::TitleBgActive, [0.58, 0.63, 0.63, 1.0]),
            (StyleColor::TitleBgCollapsed, [0.99, 0.96, 0.89, 1.0]),
            (StyleColor::Text, [0.40, 0.48, 0.51, 1.0]),
            (StyleColor::TextDisabled, [0.58, 0.63, 0.63, 1.0]),
            (StyleColor::Button, [0.93, 0.91, 0.84, 1.0]),
            (StyleColor::ButtonHovered, [0.58, 0.63, 0.63, 1.0]),
            (StyleColor::ButtonActive, [0.51, 0.58, 0.59, 1.0]),
            (StyleColor::Header, [0.93, 0.91, 0.84, 1.0]),
            (StyleColor::HeaderHovered, [0.58, 0.63, 0.63, 1.0]),
            (StyleColor::HeaderActive, [0.51, 0.58, 0.59, 1.0]),
            (StyleColor::Separator, [0.93, 0.91, 0.84, 1.0]),
            (StyleColor::ResizeGrip, [0.93, 0.91, 0.84, 1.0]),
            (StyleColor::ResizeGripHovered, [0.15, 0.55, 0.82, 1.0]),
            (StyleColor::ResizeGripActive, [0.17, 0.63, 0.59, 1.0]),
            (StyleColor::ScrollbarBg, [0.99, 0.96, 0.89, 1.0]),
            (StyleColor::ScrollbarGrab, [0.93, 0.91, 0.84, 1.0]),
            (StyleColor::ScrollbarGrabHovered, [0.58, 0.63, 0.63, 1.0]),
            (StyleColor::ScrollbarGrabActive, [0.51, 0.58, 0.59, 1.0]),
            (StyleColor::CheckMark, [0.52, 0.60, 0.00, 1.0]),
            (StyleColor::SliderGrab, [0.93, 0.91, 0.84, 1.0]),
            (StyleColor::SliderGrabActive, [0.71, 0.54, 0.00, 1.0]),
        ],
    };

    colors
        .into_iter()
        .map(|(style_color, color)| ui.push_style_color(style_color, color))
        .collect()
}

impl<'ui> Drop for ImGuiStyleScope<'ui> {
    fn drop(&mut self) {
        while let Some(token) = self.style_colors.pop() {
            token.pop();
        }
        while let Some(token) = self.style_vars.pop() {
            token.pop();
        }
    }
}
