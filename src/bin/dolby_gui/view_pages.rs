use super::{assets, palette::*, DolbyGui, VIRTUAL_SINK};
use dolby_rs::audio_devices::DeviceKind;
use gpui_kit::base::StyledExt;
use gpui_kit::component::{
    button::{Button, ButtonVariants},
    h_flex,
    switch::Switch,
    v_flex, Disableable, Sizable,
};
use gpui_kit::{div, prelude::*, px, rgb, AnyElement, Context, Div, SharedString};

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
    pub(super) fn render_output(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = colors(cx);
        let running = self.engine.is_some();
        let routed_to_virtual = self.default_sink.as_deref() == Some(VIRTUAL_SINK);
        let target_label: SharedString = self
            .target_sink
            .as_deref()
            .and_then(|name| {
                self.outputs
                    .iter()
                    .find(|d| d.name == name)
                    .map(|d| d.description.clone())
            })
            .unwrap_or_else(|| {
                self.target_sink
                    .clone()
                    .unwrap_or_else(|| "No built-in speaker selected".to_string())
            })
            .into();

        let target_available = self
            .target_sink
            .as_deref()
            .map(|name| {
                self.outputs.iter().any(|d| {
                    d.name == name && d.available && d.is_internal_speaker && !d.is_virtual
                })
            })
            .unwrap_or(false);

        let mut sorted_outputs = self.outputs.clone();
        sorted_outputs.sort_by(|a, b| {
            b.available
                .cmp(&a.available)
                .then_with(|| b.is_internal_speaker.cmp(&a.is_internal_speaker))
                .then_with(|| a.description.cmp(&b.description))
        });

        let mut page = v_flex()
            .w_full()
            .max_w(px(1000.0))
            .px_8()
            .pt_8()
            .pb_6()
            .gap_6()
            .child(
                v_flex()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(38.0))
                            .line_height(px(44.0))
                            .font_semibold()
                            .child("Output Devices"),
                    )
                    .child(note(
                        format!(
                            "Detected: {} · Auto-refreshes every 2 s to manage the built-in speaker target and system default output.",
                            self.hardware_name
                        ),
                        colors,
                    )),
            )
            .child(rule(colors))
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .child(
                        v_flex()
                            .gap_1()
                            .flex_1()
                            .min_w_0()
                            .child(div().font_semibold().child("Automatic Target Selection"))
                            .child(note(
                                if self.auto_target {
                                    "Enabled: automatically keeps or switches to an available built-in speaker. Disable to pick manually."
                                } else {
                                    "Disabled: keeps your manual target. Pick a built-in speaker from the list below."
                                },
                                colors,
                            )),
                    )
                    .child(
                        Switch::new("auto-target")
                            .checked(self.auto_target)
                            .label("Auto-select built-in speakers")
                            .on_click(cx.listener(|this, enabled: &bool, _, cx| {
                                this.set_auto_target(*enabled);
                                cx.notify();
                            })),
                    ),
            )
            .child(rule(colors))
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .child(
                        v_flex()
                            .gap_1()
                            .flex_1()
                            .min_w_0()
                            .child(
                                h_flex()
                                    .gap_3()
                                    .items_center()
                                    .child(div().font_semibold().child("Processing Target"))
                                    .child(
                                        div()
                                            .text_color(rgb(colors.text))
                                            .truncate()
                                            .child(target_label),
                                    ),
                            )
                            .child(note(
                                if running {
                                    if routed_to_virtual {
                                        "Virtual output is active; system audio is routed through OpenDolby."
                                    } else {
                                        "Engine is running, but system default output is not routed to OpenDolby yet."
                                    }
                                } else {
                                    "Engine is stopped. Enable audio processing to route system audio through OpenDolby."
                                },
                                colors,
                            )),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .flex_shrink_0()
                            .child(
                                Button::new("route-virtual-sink")
                                    .label(if routed_to_virtual {
                                        "Routed to OpenDolby"
                                    } else {
                                        "Route to OpenDolby"
                                    })
                                    .small()
                                    .primary()
                                    .disabled(!running || !target_available || routed_to_virtual)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.set_output(VIRTUAL_SINK);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("refresh-outputs")
                                    .label("Refresh")
                                    .small()
                                    .outline()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.refresh_output_devices();
                                        cx.notify();
                                    })),
                            ),
                    ),
            );

        if let Some(err) = &self.device_error {
            page = page.child(
                v_flex()
                    .w_full()
                    .py_2()
                    .border_l_2()
                    .border_color(rgb(colors.accent))
                    .pl_3()
                    .gap_1()
                    .child(div().font_semibold().child("Failed to Read Devices"))
                    .child(note(err.clone(), colors)),
            );
        } else if self.target_sink.is_some() && !target_available {
            page = page.child(
                v_flex()
                    .w_full()
                    .py_2()
                    .border_l_2()
                    .border_color(rgb(colors.accent))
                    .pl_3()
                    .gap_1()
                    .child(div().font_semibold().child("Target Warning"))
                    .child(note(
                        "Current target is unavailable or not a built-in speaker; speaker tuning is blocked.",
                        colors,
                    )),
            );
        }

        page = page.child(rule(colors)).child(
            v_flex()
                .w_full()
                .gap_3()
                .child(div().font_semibold().child("Devices"))
                .children(if sorted_outputs.is_empty() {
                    vec![note("No audio output devices found.", colors).into_any_element()]
                } else {
                    sorted_outputs
                        .into_iter()
                        .enumerate()
                        .map(|(idx, dev)| {
                            let is_target = self.target_sink.as_deref() == Some(dev.name.as_str());
                            let is_default =
                                self.default_sink.as_deref() == Some(dev.name.as_str());
                            let kind_label = match dev.kind {
                                DeviceKind::InternalSpeaker => "Built-in Speaker",
                                DeviceKind::Headphones => "Headphones",
                                DeviceKind::Hdmi => "HDMI / DisplayPort",
                                DeviceKind::Bluetooth => "Bluetooth",
                                DeviceKind::Usb => "USB Audio",
                                DeviceKind::Virtual => "Virtual Output",
                                DeviceKind::Unknown => "Other Output",
                            };
                            let avail_label = if dev.available { "Available" } else { "Unavailable" };

                            let can_set_target = !self.auto_target
                                && !running
                                && dev.available
                                && dev.is_internal_speaker
                                && !dev.is_virtual
                                && !is_target;
                            let can_direct = dev.available && !dev.is_virtual && !is_default;

                            let name_for_target = dev.name.clone();
                            let name_for_direct = dev.name.clone();

                            v_flex()
                                .w_full()
                                .child(
                                    h_flex()
                                        .w_full()
                                        .py_3()
                                        .gap_4()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            v_flex()
                                                .gap_1()
                                                .flex_1()
                                                .min_w_0()
                                                .child(
                                                    h_flex()
                                                        .gap_2()
                                                        .items_center()
                                                        .child(
                                                            div()
                                                                .font_medium()
                                                                .truncate()
                                                                .child(dev.description),
                                                        )
                                                        .when(is_target, |s| {
                                                            s.child(note("· Target", colors))
                                                        })
                                                        .when(is_default, |s| {
                                                            s.child(note("· Default", colors))
                                                        }),
                                                )
                                                .child(note(
                                                    format!("{kind_label} · {avail_label}"),
                                                    colors,
                                                )),
                                        )
                                        .child(h_flex().gap_2().flex_shrink_0().when(
                                            !dev.is_virtual,
                                            |row| {
                                                row.when(dev.is_internal_speaker, |row| {
                                                    row.child(
                                                        Button::new(SharedString::from(format!(
                                                            "target-{idx}"
                                                        )))
                                                        .label(if is_target {
                                                            "Current Target"
                                                        } else {
                                                            "Set as Target"
                                                        })
                                                        .small()
                                                        .outline()
                                                        .disabled(!can_set_target)
                                                        .on_click(cx.listener(
                                                            move |this, _, _, cx| {
                                                                this.select_output_target(
                                                                    &name_for_target,
                                                                );
                                                                cx.notify();
                                                            },
                                                        )),
                                                    )
                                                })
                                                .child(
                                                    Button::new(SharedString::from(format!(
                                                        "direct-{idx}"
                                                    )))
                                                    .label(if is_default {
                                                        "Direct Active"
                                                    } else {
                                                        "Use Direct Output"
                                                    })
                                                    .small()
                                                    .outline()
                                                    .disabled(!can_direct)
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.set_output(&name_for_direct);
                                                        cx.notify();
                                                    })),
                                                )
                                            },
                                        )),
                                )
                                .child(rule(colors))
                                .into_any_element()
                        })
                        .collect()
                }),
        );

        page.child(note(
            "Only apply an OEM tuning file extracted from this exact machine to its built-in speakers.",
            colors,
        ))
        .into_any_element()
    }

    pub(super) fn render_about(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = colors(cx);
        let version = env!("CARGO_PKG_VERSION");
        v_flex()
            .w_full()
            .max_w(px(1000.0))
            .px_8()
            .pt_8()
            .pb_6()
            .gap_6()
            .child(
                v_flex()
                    .gap_2()
                    .child(
                        h_flex()
                            .gap_3()
                            .items_center()
                            .child(
                                assets::app_mark()
                                    .w(px(36.0))
                                    .h(px(28.0))
                                    .flex_shrink_0()
                                    .text_color(rgb(brand_mark_color(colors.bg))),
                            )
                            .child(
                                div()
                                    .text_size(px(38.0))
                                    .line_height(px(44.0))
                                    .font_semibold()
                                    .child("OpenDolby"),
                            ),
                    )
                    .child(note(
                        format!(
                            "Version {version} · Native Linux laptop speaker tuning & real-time PipeWire DSP"
                        ),
                        colors,
                    )),
            )
            .child(rule(colors))
            .child(
                v_flex()
                    .gap_3()
                    .child(div().font_semibold().child("Technical & Safety Notes"))
                    .child(
                        v_flex()
                            .gap_2()
                            .child(note(
                                "• Parses local OEM DAX3 tuning XML and runs real-time 48 kHz / 2 ch DSP.",
                                colors,
                            ))
                            .child(note(
                                "• Applies speaker tuning only to verified built-in speakers, never headphones or external devices.",
                                colors,
                            ))
                            .child(note(
                                "• Restores the previous default output automatically on stop, quit, or disconnect without modifying source XML files.",
                                colors,
                            )),
                    ),
            )
            .into_any_element()
    }
}
