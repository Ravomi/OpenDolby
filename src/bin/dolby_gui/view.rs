//! Application-owned native presentation. No webview or DSP implementation here.
use super::{assets, palette::*, DolbyGui, Page};
use gpui_kit::base::StyledExt;
use gpui_kit::component::{
    button::{Button, ButtonVariants},
    h_flex,
    slider::Slider,
    switch::Switch,
    v_flex, Disableable, Sizable,
};
use gpui_kit::{div, prelude::*, px, rgb, AnyElement, Context, Div, SharedString};

pub(super) struct Profile {
    pub id: &'static str,
    pub title: &'static str,
    icon: &'static str,
    description: &'static str,
}

const PROFILES: &[Profile] = &[
    Profile {
        id: "dynamic",
        title: "Dynamic",
        icon: "sparkles",
        description: "Balanced OEM speaker tuning for everyday listening.",
    },
    Profile {
        id: "game",
        title: "Game",
        icon: "gamepad-2",
        description: "Spatial clarity and voice tuning for gaming.",
    },
    Profile {
        id: "movie",
        title: "Movie",
        icon: "clapperboard",
        description: "Enhanced dialog and wide soundstage for cinema.",
    },
    Profile {
        id: "music",
        title: "Music",
        icon: "music",
        description: "Clean OEM acoustic calibration for music playback.",
    },
    Profile {
        id: "voice",
        title: "Voice",
        icon: "mic",
        description: "Vocal focus for podcasts, calls, and meetings.",
    },
    Profile {
        id: "personalize_user1",
        title: "Custom 1",
        icon: "sliders-horizontal",
        description: "OEM baseline preset for personalized listening.",
    },
    Profile {
        id: "personalize_user2",
        title: "Custom 2",
        icon: "sliders-horizontal",
        description: "Independent OEM baseline preset; original XML is never modified.",
    },
    Profile {
        id: "personalize_user3",
        title: "Custom 3",
        icon: "sliders-horizontal",
        description: "Independent OEM baseline preset; original XML is never modified.",
    },
    Profile {
        id: "off",
        title: "Off",
        icon: "power",
        description: "Direct passthrough with no speaker calibration or protection. Watch volume.",
    },
];
pub(super) fn profile(id: &str) -> &'static Profile {
    PROFILES.iter().find(|p| p.id == id).unwrap_or(&PROFILES[0])
}
fn note(text: impl Into<SharedString>, colors: Palette) -> Div {
    div()
        .text_xs()
        .text_color(rgb(colors.muted))
        .child(text.into())
}
fn rule(colors: Palette) -> Div {
    div()
        .w_full()
        .h(px(1.0))
        .flex_shrink_0()
        .bg(rgb(colors.line))
}

impl DolbyGui {
    pub(super) fn render_shell(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = colors(cx);
        let running = self.engine.is_some();
        let theme_icon = match self.theme_preference {
            ThemePreference::System => "monitor",
            ThemePreference::Light => "sun",
            ThemePreference::Dark => "moon",
        };
        v_flex()
            .size_full()
            .font_family(assets::UI_FONT_FAMILY)
            .bg(rgb(colors.bg))
            .text_color(rgb(colors.text))
            .text_sm()
            .child(
                h_flex()
                    .h(px(64.0))
                    .flex_shrink_0()
                    .px_5()
                    .gap_4()
                    .items_center()
                    .border_b_1()
                    .border_color(rgb(colors.line))
                    .child(
                        h_flex()
                            .w(px(136.0))
                            .gap_2()
                            .flex_shrink_0()
                            .items_center()
                            .child(
                                assets::app_mark()
                                    .w(px(28.0))
                                    .h(px(22.0))
                                    .flex_shrink_0()
                                    .text_color(rgb(brand_mark_color(colors.bg))),
                            )
                            .child(div().text_lg().font_semibold().child("OpenDolby")),
                    )
                    .child(
                        h_flex().flex_1().h_full().gap_4().items_stretch().children(
                            [
                                (Page::Sound, "sound", "audio-lines", "Sound"),
                                (Page::Output, "output", "speaker", "Output"),
                                (Page::Settings, "settings", "settings-2", "Settings"),
                                (Page::About, "about", "info", "About"),
                            ]
                            .into_iter()
                            .map(|(page, id, icon_name, label)| {
                                let selected = self.page == page;
                                div()
                                    .id(SharedString::from(format!("nav-{id}")))
                                    .h_full()
                                    .pt(px(2.0))
                                    .border_b_2()
                                    .border_color(rgb(if selected {
                                        colors.text
                                    } else {
                                        colors.bg
                                    }))
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .text_color(rgb(if selected {
                                        colors.text
                                    } else {
                                        colors.muted
                                    }))
                                    .when(selected, |s| s.font_semibold())
                                    .cursor_pointer()
                                    .hover(|s| s.text_color(rgb(colors.text)))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.page = page;
                                        if page == Page::Output {
                                            this.refresh_output_devices();
                                        }
                                        cx.notify();
                                    }))
                                    .child(
                                        assets::icon(icon_name)
                                            .size(px(14.0))
                                            .flex_shrink_0()
                                            .text_color(rgb(if selected {
                                                colors.text
                                            } else {
                                                colors.muted
                                            })),
                                    )
                                    .child(label)
                            }),
                        ),
                    )
                    .child(
                        Button::new("theme-toggle")
                            .ghost()
                            .small()
                            .icon(
                                gpui_kit::component::Icon::default()
                                    .path(format!("icons/{theme_icon}.svg")),
                            )
                            .tooltip(self.theme_preference.label())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.cycle_theme(cx);
                                cx.notify();
                            })),
                    )
                    .child(
                        Switch::new("engine-switch")
                            .checked(running)
                            .disabled(self.tuning.is_none())
                            .small()
                            .label(if running {
                                "Audio On"
                            } else {
                                "Enable Audio"
                            })
                            .on_click(cx.listener(|this, enabled: &bool, _, cx| {
                                this.toggle_engine(*enabled);
                                cx.notify();
                            })),
                    ),
            )
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_stretch()
                    .child(self.render_sidebar(cx))
                    .child(
                        div()
                            .id("settings-scroll")
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .overflow_y_scroll()
                            .child(match self.page {
                                Page::Sound => self.render_sound(cx),
                                Page::Output => self.render_output(cx),
                                Page::Settings => self.render_settings(cx),
                                Page::About => self.render_about(cx),
                            }),
                    ),
            )
            .child(
                h_flex()
                    .h(px(32.0))
                    .flex_shrink_0()
                    .px_6()
                    .gap_2()
                    .border_t_1()
                    .border_color(rgb(colors.line))
                    .items_center()
                    .child(
                        div()
                            .size(px(5.0))
                            .rounded_full()
                            .flex_shrink_0()
                            .bg(rgb(if running { colors.cyan } else { colors.muted })),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .text_color(rgb(colors.muted))
                            .truncate()
                            .child(self.status.clone()),
                    )
                    .child(note("48 kHz / 2 ch", colors).font_family(assets::MONO_FONT_FAMILY)),
            )
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = colors(cx);
        v_flex()
            .id("profiles-sidebar")
            .w(px(176.0))
            .flex_shrink_0()
            .h_full()
            .bg(rgb(colors.nav))
            .border_r_1()
            .border_color(rgb(colors.line))
            .pt_6()
            .pb_5()
            .overflow_y_scroll()
            .child(div().px_6().pb_4().child(note("MODES", colors)))
            .children(PROFILES.iter().enumerate().map(|(index, p)| {
                let selected = p.id == self.active_profile;
                v_flex()
                    .flex_shrink_0()
                    .when(index == 5, |s| {
                        s.child(div().px_6().pt_7().pb_3().child(note("CUSTOM", colors)))
                    })
                    .when(index == 8, |s| {
                        s.child(div().mx_6().my_5().h(px(1.0)).bg(rgb(colors.line)))
                    })
                    .child(
                        h_flex()
                            .id(SharedString::from(format!("profile-{}", p.id)))
                            .h(px(40.0))
                            .px_6()
                            .gap_3()
                            .items_center()
                            .border_l_2()
                            .border_color(rgb(if selected { colors.accent } else { colors.nav }))
                            .bg(rgb(if selected {
                                colors.soft_blue
                            } else {
                                colors.nav
                            }))
                            .text_color(rgb(if selected { colors.text } else { colors.muted }))
                            .when(selected, |s| s.font_semibold())
                            .cursor_pointer()
                            .hover(|s| s.text_color(rgb(colors.text)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.select_profile(p.id);
                                cx.notify();
                            }))
                            .child(
                                assets::icon(p.icon)
                                    .size(px(18.0))
                                    .flex_shrink_0()
                                    .text_color(rgb(if selected {
                                        colors.text
                                    } else {
                                        colors.muted
                                    })),
                            )
                            .child(p.title),
                    )
            }))
            .child(
                v_flex()
                    .mt_auto()
                    .pt_8()
                    .px_6()
                    .gap_1()
                    .child(note("Local OEM Tuning", colors))
                    .child(note("Experimental DSP", colors).text_color(rgb(colors.violet))),
            )
    }

    fn render_sound(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = colors(cx);
        let selected = profile(&self.active_profile);
        let tuning = self
            .tuning
            .as_ref()
            .and_then(|t| t.profiles.get(&self.active_profile));
        let off = self.active_profile == "off";
        let surround = tuning
            .is_some_and(|p| p.cp.surround_virtualizer_enable || p.cp.surround_decoder_enable)
            && !off;
        let dialog = tuning.is_some_and(|p| p.cp.dialog_enhancer_enable) && !off;
        v_flex()
            .px_8()
            .pt_8()
            .pb_6()
            .gap_5()
            .w_full()
            .max_w(px(1000.0))
            .child(
                v_flex()
                    .gap_3()
                    .child(
                        h_flex()
                            .items_end()
                            .justify_between()
                            .gap_3()
                            .child(
                                div()
                                    .text_size(px(38.0))
                                    .line_height(px(48.0))
                                    .font_semibold()
                                    .child(selected.title),
                            )
                            .child(note(if off { "Passthrough" } else { "Active Profile" }, colors).pb_2()),
                    )
                    .child(
                        div()
                            .text_color(rgb(colors.muted))
                            .line_height(px(22.0))
                            .child(selected.description),
                    ),
            )
            .child(rule(colors))
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(div().font_medium().child("Sound Controls"))
                    .child(
                        Button::new("reset-controls")
                            .ghost()
                            .small()
                            .label("Reset Baseline")
                            .on_click(
                                cx.listener(|this, _, window, cx| this.reset_controls(window, cx)),
                            ),
                    ),
            )
            .child(
                v_flex()
                    .gap_6()
                    .child(
                        v_flex()
                            .gap_3()
                            .child(
                                h_flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_3()
                                    .child(
                                        h_flex()
                                            .items_center()
                                            .gap_3()
                                            .child(
                                                assets::icon("audio-lines")
                                                    .size(px(16.0))
                                                    .flex_shrink_0()
                                                    .text_color(rgb(if surround {
                                                        colors.cyan
                                                    } else {
                                                        colors.muted
                                                    })),
                                            )
                                            .child(
                                                v_flex()
                                                    .gap_1()
                                                    .child(div().font_medium().child("Surround Virtualizer"))
                                                    .child(note(
                                                        if surround {
                                                            "Band-limited stereo widening"
                                                        } else {
                                                            "Not enabled in this profile"
                                                        },
                                                        colors,
                                                    )),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_lg()
                                            .font_family(assets::MONO_FONT_FAMILY)
                                            .text_color(rgb(if surround {
                                                colors.cyan
                                            } else {
                                                colors.muted
                                            }))
                                            .child(format!("{:.2} ×", self.surround_amount)),
                                    ),
                            )
                            .child(
                                Slider::new(&self.surround_slider)
                                    .disabled(!surround)
                                    .accessibility_label("Surround Virtualizer Strength")
                                    .bg(rgb(colors.cyan)),
                            )
                            .child(
                                h_flex()
                                    .justify_between()
                                    .child(note("0", colors).font_family(assets::MONO_FONT_FAMILY))
                                    .child(note("2.0", colors).font_family(assets::MONO_FONT_FAMILY)),
                            ),
                    )
                    .child(
                        v_flex()
                            .gap_3()
                            .child(
                                h_flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_3()
                                    .child(
                                        h_flex()
                                            .items_center()
                                            .gap_3()
                                            .child(
                                                assets::icon("mic")
                                                    .size(px(16.0))
                                                    .flex_shrink_0()
                                                    .text_color(rgb(if dialog {
                                                        colors.violet
                                                    } else {
                                                        colors.muted
                                                    })),
                                            )
                                            .child(
                                                v_flex()
                                                    .gap_1()
                                                    .child(div().font_medium().child("Dialog Enhancer"))
                                                    .child(note(
                                                        if dialog {
                                                            "Vocal presence boost"
                                                        } else {
                                                            "Not enabled in this profile"
                                                        },
                                                        colors,
                                                    )),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_lg()
                                            .font_family(assets::MONO_FONT_FAMILY)
                                            .text_color(rgb(if dialog {
                                                colors.violet
                                            } else {
                                                colors.muted
                                            }))
                                            .child(format!("{:.2} ×", self.dialog_amount)),
                                    ),
                            )
                            .child(
                                Slider::new(&self.dialog_slider)
                                    .disabled(!dialog)
                                    .accessibility_label("Dialog Enhancer Strength")
                                    .bg(rgb(colors.violet)),
                            )
                            .child(
                                h_flex()
                                    .justify_between()
                                    .child(note("0", colors).font_family(assets::MONO_FONT_FAMILY))
                                    .child(note("2.0", colors).font_family(assets::MONO_FONT_FAMILY)),
                            ),
                    ),
            )
            .child(rule(colors))
            .child(
                v_flex()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .child(div().mr_3().font_medium().child("A/B Audition"))
                                    .child(
                                        Button::new("audition-processed")
                                            .small()
                                            .when(!self.bypass, |b| b.primary())
                                            .when(self.bypass, |b| b.ghost())
                                            .label("Processed")
                                            .disabled(off)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.toggle_bypass(false);
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        Button::new("audition-bypass")
                                            .small()
                                            .when(self.bypass, |b| b.primary())
                                            .when(!self.bypass, |b| b.ghost())
                                            .label("Bypass")
                                            .disabled(off)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.toggle_bypass(true);
                                                cx.notify();
                                            })),
                                    ),
                            )
                            .child(
                                Switch::new("rms-match")
                                    .small()
                                    .checked(self.level_match)
                                    .disabled(off)
                                    .label("Level Match")
                                    .on_click(cx.listener(|this, enabled: &bool, _, cx| {
                                        this.toggle_level_match(*enabled);
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(note(
                        if off {
                            "Direct passthrough disables speaker calibration, safety limiter, and level matching."
                        } else {
                            "20 ms crossfade. Optional RMS level matching settles in ~1–2 s for fair A/B comparison."
                        },
                        colors,
                    )),
            )
            .child(rule(colors))
            .child(
                v_flex()
                    .gap_3()
                    .child(
                        h_flex()
                            .items_center()
                            .justify_between()
                            .child(note("DSP Pipeline", colors))
                            .child(
                                Button::new("pipeline-details")
                                    .ghost()
                                    .small()
                                    .label(if self.show_details {
                                        "Hide −"
                                    } else {
                                        "Show +"
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.show_details = !this.show_details;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .when(self.show_details, |s| s.child(self.render_pipeline(colors)))
                    .child(note(
                        "Adjustments never modify the source XML. Spatial processing is a stereo approximation, not Atmos decoding.",
                        colors,
                    )),
            )
            .into_any_element()
    }

    fn render_pipeline(&self, colors: Palette) -> AnyElement {
        let profile = self
            .tuning
            .as_ref()
            .and_then(|t| t.profiles.get(&self.active_profile));
        let off = self.active_profile == "off";
        let stages = profile
            .map(|p| {
                vec![
                    ("Volume Leveler", p.cp.volume_leveler_enable),
                    ("Dialog Enhancer", p.cp.dialog_enhancer_enable),
                    ("Graphic EQ", p.cp.geq_enable),
                    (
                        "Surround Virtualizer",
                        p.cp.surround_virtualizer_enable || p.cp.surround_decoder_enable,
                    ),
                    ("Audio Optimizer", p.vlldp.audio_optimizer_enable),
                    ("Speaker PEQ", p.vlldp.speaker_peq_enable),
                    ("Multiband Compressor", p.vlldp.mb_compressor_enable),
                ]
            })
            .unwrap_or_default();
        div()
            .flex()
            .flex_wrap()
            .gap_4()
            .children(stages.into_iter().map(|(label, enabled)| {
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .size(px(4.0))
                            .rounded_full()
                            .bg(rgb(if enabled && !off {
                                colors.cyan
                            } else {
                                colors.line
                            })),
                    )
                    .child(note(label, colors))
            }))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{assets, profile, PROFILES};
    use gpui_kit::AssetSource;

    #[test]
    fn profiles_have_unique_real_engine_ids_and_clear_fallback() {
        let app_assets = assets::application_assets();
        let mut ids = std::collections::HashSet::new();
        for profile in PROFILES {
            assert!(ids.insert(profile.id));
            assert!(!profile.title.is_empty());
            assert!(!profile.description.is_empty());
            let icon_path = format!("icons/{}.svg", profile.icon);
            assert!(
                app_assets.load(&icon_path).unwrap().is_some(),
                "missing icon asset for profile {}: {}",
                profile.id,
                icon_path
            );
        }
        assert_eq!(PROFILES.len(), 9);
        assert!(!PROFILES.iter().any(|p| p.id == "voice_onlinecourse"));
        assert_eq!(profile("music").title, "Music");
        assert_eq!(profile("missing").id, "dynamic");
    }
}
