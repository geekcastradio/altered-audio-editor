// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What a screen reader is told: every thing `reach.rs` lists, by name, with what it holds, where the
//! keyboard is, and the status line as it changes. Nothing is worked out while no reader listens.

use egui::accesskit::{self, Action, Live, Role as Kind, Toggled};
use egui::{Context, Id, LayerId};

use crate::reach::{Reach, Role};
use crate::shell::View;

fn id_of(name: &str, n: usize) -> Id {
    Id::unique(("aae-reach", name, n))
}

/// Each with which of its name it is, as `View::reach_at` counts.
fn counted(all: Vec<Reach>) -> Vec<(Id, usize, Reach)> {
    let mut seen = std::collections::HashMap::<(String, bool), usize>::new();
    all.into_iter()
        .map(|r| {
            let words = r.role == Role::Words || !r.on;
            let n = seen.entry((r.name.clone(), words)).or_default();
            let at = *n;
            *n += 1;
            let id = match words {
                true => Id::unique(("aae-words", &r.name, at)),
                false => id_of(&r.name, at),
            };
            (id, at, r)
        })
        .collect()
}

pub(crate) fn tell(ctx: &Context, view: &mut View, w: f32, h: f32) {
    let root = ctx.accesskit_node_builder(Id::unique("aae-status"), |n| {
        n.set_role(Kind::Status);
        n.set_live(Live::Polite);
        n.set_label(view.chosen.clone().unwrap_or_default());
    });
    if root.is_none() {
        return;
    }
    let asked: Vec<accesskit::ActionRequest> = ctx.input(|i| {
        let of = |e: &egui::Event| match e {
            egui::Event::AccessKitActionRequest(r) => Some(r.clone()),
            _ => None,
        };
        i.events.iter().filter_map(of).collect()
    });
    for a in asked {
        let all = counted(view.reachable(w, h));
        let one = all
            .into_iter()
            .find(|r| r.0.accesskit_id() == a.target_node);
        let Some((_, n, r)) = one.filter(|r| r.2.on && r.2.role != Role::Words) else {
            continue;
        };
        view.reach_at = Some((r.name, n));
        if a.action == Action::Click {
            view.reach_press(w, h);
        }
        ctx.request_repaint();
    }
    // What changed since shows a little later.
    ctx.request_repaint_after(std::time::Duration::from_millis(500));
    let typed = view.typed_act();
    let mut at = None;
    for (id, n, r) in counted(view.reachable_lately(w, h).to_vec()) {
        let here = match (&typed, &view.reach_at) {
            (Some(act), _) => r.role == Role::Field && r.act == *act,
            (None, Some(now)) => r.on && r.role != Role::Words && now.0 == r.name && now.1 == n,
            _ => false,
        };
        if here {
            at = Some(id);
        }
        ctx.accesskit_node_builder(id, |node| {
            node.set_role(match r.role {
                Role::Button => Kind::Button,
                Role::Check(_) => Kind::CheckBox,
                Role::Radio(_) => Kind::RadioButton,
                Role::Field => Kind::TextInput,
                Role::Pick => Kind::ComboBox,
                Role::Slide(_) => Kind::Slider,
                Role::Tab(_) => Kind::Tab,
                Role::Row => Kind::ListItem,
                Role::Words => Kind::Label,
            });
            let b = r.rect;
            node.set_bounds(accesskit::Rect {
                x0: b.min.x.into(),
                y0: b.min.y.into(),
                x1: b.max.x.into(),
                y1: b.max.y.into(),
            });
            if r.role == Role::Words {
                node.set_value(r.name.clone());
                return;
            }
            node.set_label(r.name.clone());
            if !r.value.is_empty() || r.role == Role::Field {
                node.set_value(r.value.clone());
            }
            match r.role {
                Role::Check(on) | Role::Radio(on) => node.set_toggled(match on {
                    true => Toggled::True,
                    false => Toggled::False,
                }),
                Role::Tab(on) => node.set_selected(on),
                Role::Slide(share) => {
                    node.set_min_numeric_value(0.0);
                    node.set_max_numeric_value(100.0);
                    node.set_numeric_value(f64::from(share * 100.0).round());
                }
                _ => {}
            }
            if r.on {
                node.add_action(Action::Click);
                node.add_action(Action::Focus);
            } else {
                node.set_disabled();
            }
        });
    }
    const HAD: &str = "aae-reach-had";
    let had = ctx.data(|d| d.get_temp::<Id>(Id::unique(HAD)));
    ctx.memory_mut(|m| {
        if let Some(id) = at {
            m.interested_in_focus(id, LayerId::background());
            m.request_focus(id);
        } else if let Some(id) = had {
            m.surrender_focus(id);
        }
    });
    ctx.data_mut(|d| match at {
        Some(id) => {
            d.insert_temp(Id::unique(HAD), id);
        }
        None => {
            d.remove::<Id>(Id::unique(HAD));
        }
    });
}
