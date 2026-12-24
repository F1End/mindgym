use std::collections::BTreeSet;

use engine::{GameConfig, RangeTarget, RowConfig, SubtypeSpec};
use leptos::prelude::*;

#[derive(Clone, Debug)]
pub struct RowState {
    pub enabled: bool,
    pub target: RangeTarget,
    pub ranges: Vec<(String, String)>,
    pub flags: BTreeSet<String>,
}

impl RowState {
    pub fn defaults(spec: &'static SubtypeSpec) -> Self {
        Self {
            enabled: false,
            target: RangeTarget::Inputs,
            ranges: spec
                .inputs
                .iter()
                .map(|variable| {
                    (
                        variable.default.0.to_string(),
                        variable.default.1.to_string(),
                    )
                })
                .collect(),
            flags: BTreeSet::new(),
        }
    }

    pub fn from_config(spec: &'static SubtypeSpec, row: Option<&RowConfig>) -> Self {
        let Some(row) = row else {
            return Self::defaults(spec);
        };
        let ranges = match row.target {
            RangeTarget::Inputs => {
                if row.ranges.len() == 1 {
                    let pair = (row.ranges[0].min.to_string(), row.ranges[0].max.to_string());
                    vec![pair; spec.inputs.len()]
                } else {
                    row.ranges
                        .iter()
                        .map(|range| (range.min.to_string(), range.max.to_string()))
                        .collect()
                }
            }
            RangeTarget::Answer => {
                vec![(row.ranges[0].min.to_string(), row.ranges[0].max.to_string())]
            }
        };
        Self {
            enabled: true,
            target: row.target,
            ranges,
            flags: row.flags.clone(),
        }
    }

    pub fn encoded_pairs(&self, spec: &'static SubtypeSpec) -> Vec<(String, String)> {
        let ranges = match self.target {
            RangeTarget::Inputs => format_ranges(&self.ranges),
            RangeTarget::Answer => {
                let pair = self.ranges.first().cloned().unwrap_or_default();
                format!("{}:out", format_range(&pair))
            }
        };
        let mut pairs = vec![(spec.id.as_str().to_string(), ranges)];
        for flag in spec.flags {
            if self.flags.contains(flag.key) {
                pairs.push((format!("{}_{}", spec.id, flag.key), "1".to_string()));
            }
        }
        pairs
    }
}

pub fn form_from_config(game: engine::GameKind, config: Option<&GameConfig>) -> Vec<RowState> {
    engine::subtypes(game)
        .iter()
        .map(|spec| {
            let row =
                config.and_then(|config| config.rows.iter().find(|row| row.subtype == spec.id));
            RowState::from_config(spec, row)
        })
        .collect()
}

fn format_ranges(ranges: &[(String, String)]) -> String {
    let first = ranges.first().cloned().unwrap_or_default();
    if ranges.iter().all(|pair| pair == &first) {
        format_range(&first)
    } else {
        ranges
            .iter()
            .map(format_range)
            .collect::<Vec<_>>()
            .join(",")
    }
}

fn format_range(pair: &(String, String)) -> String {
    format!("{}-{}", pair.0, pair.1)
}

#[component]
pub fn RowEditor(
    spec: &'static SubtypeSpec,
    state: RwSignal<RowState>,
    error: Signal<Option<String>>,
) -> impl IntoView {
    let id = spec.id.as_str();
    let target_name = format!("{id}-target");

    let set_range = move |index: usize, side: usize, value: String| {
        state.update(|row| {
            if let Some(pair) = row.ranges.get_mut(index) {
                if side == 0 {
                    pair.0 = value;
                } else {
                    pair.1 = value;
                }
            }
        });
    };

    view! {
        <fieldset class="settings-row" class:enabled=move || state.get().enabled>
            <legend>
                <label class="row-toggle">
                    <input
                        type="checkbox"
                        prop:checked=move || state.get().enabled
                        on:change=move |event| {
                            let enabled = event_target_checked(&event);
                            state.update(|row| row.enabled = enabled);
                        }
                    />
                    " " {spec.label}
                </label>
            </legend>

            {move || {
                if !state.get().enabled {
                    return ().into_any();
                }

                let target_selector = spec.answer.map(|answer| {
                    let inputs_id = format!("{id}-inputs");
                    let inputs_label_for = inputs_id.clone();
                    let answer_id = format!("{id}-answer");
                    let answer_label_for = answer_id.clone();
                    view! {
                        <div class="target-toggle" role="radiogroup" aria-label=format!("{}, range applies to", spec.label)>
                            <label for=inputs_label_for>
                                <input
                                    id=inputs_id
                                    type="radio"
                                    name=target_name.clone()
                                    value="in"
                                    prop:checked=move || state.get().target == RangeTarget::Inputs
                                    on:change=move |_| {
                                        state.update(|row| {
                                            if row.target != RangeTarget::Inputs {
                                                row.target = RangeTarget::Inputs;
                                                row.ranges = spec.inputs.iter().map(|variable| {
                                                    (variable.default.0.to_string(), variable.default.1.to_string())
                                                }).collect();
                                            }
                                        });
                                    }
                                />
                                {if spec.game == engine::GameKind::LinearAlgebra { "Components" } else { "Inputs" }}
                            </label>
                            <label for=answer_label_for>
                                <input
                                    id=answer_id
                                    type="radio"
                                    name=target_name.clone()
                                    value="out"
                                    prop:checked=move || state.get().target == RangeTarget::Answer
                                    on:change=move |_| {
                                        state.update(|row| {
                                            if row.target != RangeTarget::Answer {
                                                row.target = RangeTarget::Answer;
                                                row.ranges = vec![(
                                                    answer.default.0.to_string(),
                                                    answer.default.1.to_string(),
                                                )];
                                            }
                                        });
                                    }
                                />
                                "Answer"
                            </label>
                        </div>
                    }
                });

                let range_fields = match state.get().target {
                    RangeTarget::Inputs => spec.inputs.iter().enumerate().map(|(index, variable)| {
                        let min_label = format!("{}, {}, minimum", spec.label, variable.label);
                        let max_label = format!("{}, {}, maximum", spec.label, variable.label);
                        view! {
                            <div class="range-pair">
                                <span class="range-label">{variable.label}</span>
                                <label class="visually-hidden" for=format!("{id}-{}-min", variable.key)>{min_label}</label>
                                <input
                                    id=format!("{id}-{}-min", variable.key)
                                    type="text"
                                    inputmode="numeric"
                                    autocomplete="off"
                                    prop:value=move || state.get().ranges.get(index).map(|pair| pair.0.clone()).unwrap_or_default()
                                    on:input=move |event| set_range(index, 0, event_target_value(&event))
                                />
                                <span aria-hidden="true">"–"</span>
                                <label class="visually-hidden" for=format!("{id}-{}-max", variable.key)>{max_label}</label>
                                <input
                                    id=format!("{id}-{}-max", variable.key)
                                    type="text"
                                    inputmode="numeric"
                                    autocomplete="off"
                                    prop:value=move || state.get().ranges.get(index).map(|pair| pair.1.clone()).unwrap_or_default()
                                    on:input=move |event| set_range(index, 1, event_target_value(&event))
                                />
                            </div>
                        }.into_any()
                    }).collect_view(),
                    RangeTarget::Answer => {
                        let answer = spec.answer.expect("answer target requires an answer range");
                        let min_label = format!("{}, {}, minimum", spec.label, answer.label);
                        let max_label = format!("{}, {}, maximum", spec.label, answer.label);
                        vec![view! {
                            <div class="range-pair">
                                <span class="range-label">{answer.label}</span>
                                <label class="visually-hidden" for=format!("{id}-answer-min")>{min_label}</label>
                                <input
                                    id=format!("{id}-answer-min")
                                    type="text"
                                    inputmode="numeric"
                                    autocomplete="off"
                                    prop:value=move || state.get().ranges.first().map(|pair| pair.0.clone()).unwrap_or_default()
                                    on:input=move |event| set_range(0, 0, event_target_value(&event))
                                />
                                <span aria-hidden="true">"–"</span>
                                <label class="visually-hidden" for=format!("{id}-answer-max")>{max_label}</label>
                                <input
                                    id=format!("{id}-answer-max")
                                    type="text"
                                    inputmode="numeric"
                                    autocomplete="off"
                                    prop:value=move || state.get().ranges.first().map(|pair| pair.1.clone()).unwrap_or_default()
                                    on:input=move |event| set_range(0, 1, event_target_value(&event))
                                />
                            </div>
                        }.into_any()]
                    }
                };

                let flag_fields = spec.flags.iter().map(|flag| {
                    let flag_key = flag.key.to_string();
                    view! {
                        <label class="flag-toggle">
                            <input
                                type="checkbox"
                                prop:checked={
                                    let key = flag_key.clone();
                                    move || state.get().flags.contains(key.as_str())
                                }
                                on:change=move |event| {
                                    let checked = event_target_checked(&event);
                                    state.update(|row| {
                                        if checked {
                                            row.flags.insert(flag_key.clone());
                                        } else {
                                            row.flags.remove(flag_key.as_str());
                                        }
                                    });
                                }
                            />
                            " " {flag.label}
                        </label>
                    }
                }).collect_view();

                view! {
                    <div class="row-body">
                        {target_selector}
                        <div class="range-fields">{range_fields}</div>
                        {flag_fields}
                    </div>
                }.into_any()
            }}

            {move || error.get().map(|message| view! {
                <p class="row-error" role="alert">{message}</p>
            })}
        </fieldset>
    }
}
