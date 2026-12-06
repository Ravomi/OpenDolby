//! Native settings with working theme, routing preferences and local tuning selection.
use super::{
    assets,
    palette::{self, colors, Palette, ThemePreference},
    preferences, DolbyGui, Page,
};
use dolby_rs::tuning::DeviceTuning;
use gpui_kit::base::StyledExt;
use gpui_kit::component::{
    button::{Button, ButtonVariants},
    h_flex,
    switch::Switch,
    v_flex, Disableable, Sizable,
};
use gpui_kit::{
    div, prelude::*, px, rgb, AnyElement, Context, Div, PathPromptOptions, SharedString,
};
use std::path::PathBuf;

fn note(text: impl Into<SharedString>, p: Palette) -> Div {
    div()
        .text_xs()
        .text_color(rgb(p.muted))
        .line_height(px(20.0))
        .child(text.into())
}
fn rule(p: Palette) -> Div {
    div().h(px(1.0)).w_full().flex_shrink_0().bg(rgb(p.line))
}

impl DolbyGui {
    pub(super) fn persist_settings(&mut self) {
        let preferences = preferences::Preferences {
            theme: self.theme_preference,
            auto_target: self.auto_target,
            manual_target: self.target_sink.clone(),
            xml_path: Some(self.xml_path.clone()),
            profile: self.active_profile.clone(),
            level_match: self.level_match,
            surround_amount: self.surround_amount,
            dialog_amount: self.dialog_amount,
        };
        self.settings_error = preferences.save().err().map(|error| format!("{error:#}"));
    }

    pub(super) fn set_theme(&mut self, preference: ThemePreference, cx: &mut Context<Self>) {
        self.theme_preference = preference;
        palette::apply(preference, cx);
        self.persist_settings();
        self.status = format!("Appearance · {}", preference.label()).into();
        cx.notify();
    }

    pub(super) fn cycle_theme(&mut self, cx: &mut Context<Self>) {
        let next = match self.theme_preference {
            ThemePreference::System => ThemePreference::Light,
            ThemePreference::Light => ThemePreference::Dark,
            ThemePreference::Dark => ThemePreference::System,
        };
        self.set_theme(next, cx);
    }

    pub(super) fn set_auto_target(&mut self, automatic: bool) {
        self.auto_target = automatic;
        self.refresh_output_devices();
        self.persist_settings();
        self.status = if automatic {
            "Auto-detection enabled; only available built-in speakers will be selected."
        } else {
            "Switched to manual selection; current processing target unchanged."
        }
        .into();
    }

    fn load_tuning(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.engine.is_some() {
            self.status = "Stop audio processing before changing or reloading the tuning file.".into();
            cx.notify();
            return;
        }
        match DeviceTuning::from_xml_file(&path).and_then(|tuning| {
            let profile = if tuning.profiles.contains_key(&self.active_profile) {
                self.active_profile.clone()
            } else {
                [
                    "dynamic",
                    "music",
                    "movie",
                    "game",
                    "voice",
                    "personalize_user1",
                    "personalize_user2",
                    "personalize_user3",
                    "off",
                ]
                .into_iter()
                .find(|name| tuning.profiles.contains_key(*name))
                .map(str::to_owned)
                .ok_or_else(|| anyhow::anyhow!("File does not contain any supported tuning profiles"))?
            };
            Ok((tuning, profile))
        }) {
            Ok((tuning, profile)) => {
                self.tuning = Some(tuning);
                self.active_profile = profile;
                self.xml_path = path;
                self.persist_settings();
                self.status = "Local tuning file loaded. Enable audio processing to apply.".into();
            }
            Err(error) => {
                self.settings_error = Some(format!("Failed to load tuning file; previous config kept: {error:#}"));
                self.status = "Unable to load tuning file; previous config kept.".into();
            }
        }
        cx.notify();
    }

    fn choose_tuning(&mut self, cx: &mut Context<Self>) {
        if self.engine.is_some() {
            return;
        }
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Select OEM Tuning XML for This Device".into()),
        });
        cx.spawn(async move |this, cx| match picker.await {
            Ok(Ok(Some(paths))) => {
                if let Some(path) = paths.into_iter().next() {
                    let _ = this.update(cx, |this, cx| this.load_tuning(path, cx));
                }
            }
            Ok(Ok(None)) => {}
            result => {
                let _ = this.update(cx, |this, cx| {
                    this.settings_error = Some(format!("Failed to open file picker: {result:?}"));
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(super) fn render_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = colors(cx);
        let running = self.engine.is_some();
        v_flex().px_8().pt_8().pb_6().gap_5().w_full().max_w(px(1000.0))
            .child(v_flex().gap_2()
                .child(h_flex().gap_3().items_center()
                    .child(assets::icon("settings-2").size(px(26.0)).text_color(rgb(p.text)))
                    .child(div().text_size(px(38.0)).line_height(px(48.0)).font_semibold().child("Settings")))
                .child(note("Appearance, device routing, and local tuning file. Changes are saved automatically.", p)))
            .child(rule(p))
            .child(v_flex().gap_4()
                .child(div().font_semibold().child("Appearance"))
                .child(div().flex().flex_wrap().gap_3().children([
                    (ThemePreference::Light, "sun"), (ThemePreference::Dark, "moon"),
                    (ThemePreference::System, "monitor"),
                ].into_iter().map(|(preference, icon)| {
                    Button::new(SharedString::from(format!("theme-{}", preference.as_str())))
                        .when(self.theme_preference == preference, |button| button.primary())
                        .when(self.theme_preference != preference, |button| button.outline())
                        .label(preference.label())
                        .icon(gpui_kit::component::Icon::default().path(format!("icons/{icon}.svg")))
                        .on_click(cx.listener(move |this, _, _, cx| this.set_theme(preference, cx)))
                })))
                .child(note("System follows your desktop light/dark appearance without restarting audio.", p)))
            .child(rule(p))
            .child(v_flex().gap_3()
                .child(div().font_semibold().child("Device Detection"))
                .child(div().child(self.hardware_name.clone()))
                .child(Switch::new("settings-auto-target").checked(self.auto_target)
                    .label("Auto-select built-in speakers")
                    .on_click(cx.listener(|this, enabled: &bool, _, cx| {
                        this.set_auto_target(*enabled); cx.notify();
                    })))
                .child(h_flex().items_center().justify_between().gap_3()
                    .child(note("Polls every 2 s. Headphones, Bluetooth, USB, and HDMI are excluded.", p).flex_1().min_w_0())
                    .child(Button::new("settings-devices").ghost().small().label("View Devices →")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.page = Page::Output; this.refresh_output_devices(); cx.notify();
                        })))))
            .child(rule(p))
            .child(v_flex().gap_3()
                .child(h_flex().justify_between().items_center().gap_3()
                    .child(div().font_semibold().child("Tuning File"))
                    .child(note(if self.tuning.is_some() { "Loaded" } else { "Not Loaded" }, p)))
                .child(div().text_xs().font_family(assets::MONO_FONT_FAMILY).text_color(rgb(p.muted)).id("tuning-path").overflow_x_scroll().child(self.xml_path.display().to_string()))
                .when_some(self.tuning.as_ref(), |view, tuning| view.child(note(
                    format!("XML {} · {} profiles", tuning.xml_version, tuning.profiles.len()), p).font_family(assets::MONO_FONT_FAMILY)))
                .child(h_flex().gap_3()
                    .child(Button::new("choose-tuning").outline().small().label("Choose Local XML…")
                        .disabled(running).on_click(cx.listener(|this, _, _, cx| this.choose_tuning(cx))))
                    .child(Button::new("reload-tuning").ghost().small().label("Reload")
                        .disabled(running).on_click(cx.listener(|this, _, _, cx| {
                            this.load_tuning(this.xml_path.clone(), cx);
                        }))))
                .child(note(if running { "Stop audio processing before changing the file. The original XML is never modified." }
                    else { "Use only the OEM tuning XML from this exact machine. Files are read locally and never uploaded." }, p)))
            .when_some(self.settings_error.as_ref(), |view, error| view.child(
                div().border_l_2().border_color(rgb(p.violet)).pl_3().child(note(error.clone(), p))))
            .child(rule(p))
            .child(note("Audio processing continues running after closing the window. Stopping or quitting restores the previous output only if OpenDolby is still the default.", p))
            .into_any_element()
    }
}
