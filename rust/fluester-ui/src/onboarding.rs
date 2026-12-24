//! Einrichtung beim ersten Start (`fluester-ui --onboarding`): ein Fenster, sieben Schritte, Vor/Zurück.
//! Jeder Schritt nutzt dieselben Bausteine wie die Einstellungen – was hier gewählt wird, steht danach dort.

use crate::app::Ctx;
use crate::ipc;
use crate::pages::{cleanup, general, permissions, provider, recognition};
use crate::platform::Os;
use crate::theme;
use crate::widgets::{self, card, divider};
use egui::{CornerRadius, Frame, Margin, RichText, Ui, Vec2};
use serde_json::json;
#[allow(unused_imports)]
use crate::theme::Bold;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Welcome,
    Permissions,
    Microphone,
    Hotkey,
    Engine,
    Try,
    Done,
}

impl Step {
    pub const ALL: [Step; 7] = [Step::Welcome, Step::Permissions, Step::Microphone, Step::Hotkey, Step::Engine, Step::Try, Step::Done];

    pub fn index(self) -> usize {
        Step::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }

    pub fn from_index(i: usize) -> Option<Step> {
        Step::ALL.get(i).copied()
    }

    pub fn next(self) -> Option<Step> {
        Step::from_index(self.index() + 1)
    }

    pub fn prev(self) -> Option<Step> {
        self.index().checked_sub(1).and_then(Step::from_index)
    }

    pub fn is_last(self) -> bool {
        self.next().is_none()
    }

    pub fn title(self) -> &'static str {
        match self {
            Step::Welcome => "Willkommen",
            Step::Permissions => "Berechtigungen",
            Step::Microphone => "Mikrofon",
            Step::Hotkey => "Taste",
            Step::Engine => "Erkennung",
            Step::Try => "Ausprobieren",
            Step::Done => "Fertig",
        }
    }
}

pub struct Onboarding {
    pub step: Step,
    finished: bool,
}

impl Onboarding {
    pub fn new(step: Step) -> Onboarding {
        Onboarding { step, finished: false }
    }

    /// Abschluss: App Bescheid geben, Flag auch selbst setzen (falls die App gerade nicht läuft), speichern.
    fn finish(&mut self, ctx: &mut Ctx) {
        if self.finished {
            return;
        }
        self.finished = true;
        ctx.store.set_bool("onboardingDone", true);
        ctx.store.flush();
        let _ = ipc::request_at(&ipc::address(ctx.os), "onboarding-done", json!({}), std::time::Duration::from_secs(2));
    }

    pub fn ui(&mut self, ui: &mut Ui, ctx: &mut Ctx) {
        let p = ctx.palette;
        // Kopf: Fortschrittspunkte
        egui::Panel::top("kopf").frame(Frame::new().fill(p.window).inner_margin(Margin::symmetric(28, 16))).show(ui, |ui| {
            ui.horizontal(|ui| {
                for s in Step::ALL {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(if s == self.step { 22.0 } else { 8.0 }, 8.0), egui::Sense::hover());
                    let c = if s.index() <= self.step.index() { theme::ACCENT } else { p.border };
                    ui.painter().rect_filled(r, CornerRadius::same(4), c);
                }
                ui.add_space(8.0);
                ui.label(RichText::new(format!("Schritt {} von {} · {}", self.step.index() + 1, Step::ALL.len(), self.step.title())).small().color(p.dim));
            });
        });
        // Fuß: Zurück / Weiter
        let mut go: Option<Step> = None;
        let mut close = false;
        egui::Panel::bottom("fuss").frame(Frame::new().fill(p.window).inner_margin(Margin::symmetric(28, 14))).show(ui, |ui| {
            ui.horizontal(|ui| {
                if let Some(prev) = self.step.prev()
                    && ui.button("Zurück").clicked() {
                        go = Some(prev);
                    }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.step.is_last() {
                        if widgets::primary(ui, "Los geht's").clicked() {
                            close = true;
                        }
                    } else {
                        let label = if self.step == Step::Welcome { "Einrichten" } else { "Weiter" };
                        if widgets::primary(ui, label).clicked() {
                            go = self.step.next();
                        }
                        if self.step != Step::Welcome && ui.button(RichText::new("Überspringen").color(p.dim)).clicked() {
                            go = self.step.next();
                        }
                    }
                });
            });
        });
        egui::CentralPanel::default().frame(Frame::new().fill(p.window).inner_margin(Margin::symmetric(28, 8))).show(ui, |ui| {
            let w = ui.available_width() - 12.0;
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.set_max_width(w);
                self.body(ui, ctx);
                ui.add_space(16.0);
            });
        });
        if let Some(s) = go {
            self.step = s;
        }
        if close {
            self.finish(ctx);
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn body(&mut self, ui: &mut Ui, ctx: &mut Ctx) {
        let p = ctx.palette;
        let os = ctx.os;
        let running = ctx.link.running();
        match self.step {
            Step::Welcome => {
                ui.add_space(24.0);
                ui.label(RichText::new("Willkommen bei Flüster").size(30.0).bold());
                ui.label(RichText::new("Diktieren in jeder App – schneller als Tippen.").size(16.0).color(p.dim));
                ui.add_space(18.0);
                use egui_phosphor::fill as i;
                for (icon, title, text) in [
                    (i::KEYBOARD, "Taste halten", "Eine Taste gedrückt halten, sprechen, loslassen."),
                    (i::SPARKLE, "Sauberer Text", "Füllwörter raus, Satzzeichen rein – auf Wunsch mit KI."),
                    (i::LOCK, "Deine Daten", "Lokal auf deinem Gerät oder bei dem Anbieter, den du wählst."),
                ] {
                    ui.horizontal(|ui| {
                        Frame::new().fill(p.selected).corner_radius(CornerRadius::same(10)).inner_margin(Margin::same(8)).show(ui, |ui| {
                            ui.label(RichText::new(icon).size(20.0).color(theme::ACCENT));
                        });
                        ui.vertical(|ui| {
                            ui.label(RichText::new(title).bold());
                            ui.label(RichText::new(text).color(p.dim));
                        });
                    });
                    ui.add_space(8.0);
                }
                ui.add_space(8.0);
                widgets::note(ui, &p, "Dauert etwa eine Minute. Alles lässt sich später in den Einstellungen ändern.");
            }
            Step::Permissions => {
                widgets::header(ui, &p, "Berechtigungen", match os {
                    Os::Mac => "macOS fragt einmal nach – danach nie wieder, auch nicht nach Updates.",
                    Os::Windows => "Windows braucht nur den Zugriff aufs Mikrofon.",
                    Os::Linux => "Für Taste, Mikrofon und Einfügen.",
                });
                permissions::list(ui, ctx);
            }
            Step::Microphone => {
                widgets::header(ui, &p, "Mikrofon", "Welches Mikrofon soll Flüster nehmen? Kurz testen schadet nicht.");
                card(ui, &p, |ui| general::mic_picker(ui, ctx));
            }
            Step::Hotkey => {
                widgets::header(ui, &p, "Diktat-Taste", "Halten zum Sprechen, loslassen zum Einfügen.");
                card(ui, &p, |ui| {
                    general::hotkey_picker(ui, ctx);
                    divider(ui, &p);
                    widgets::toggle_row(ui, &p, &mut ctx.store, "handsFreeDoubleTap", true, "Doppeltipp: freihändig", "Zweimal kurz tippen startet, einmal tippen beendet.");
                });
            }
            Step::Engine => {
                widgets::header(ui, &p, "Erkennung", "Wie aus Sprache Text wird.");
                card(ui, &p, |ui| {
                    widgets::choice_row(ui, &p, &mut ctx.store, "engine", os.engines(), "Erkennung", match os {
                        Os::Mac => "Apple ist sofort startklar. Whisper lokal ist genauer, braucht einen Download.",
                        _ => "Whisper lokal läuft offline auf deinem Rechner (einmal laden). Cloud braucht einen API-Schlüssel.",
                    });
                });
                match ctx.store.str("engine", os.engines()[0].value).as_str() {
                    "whisperLocal" => recognition::whisper(ui, ctx),
                    "cloud" => {
                        widgets::section(ui, &p, "ANBIETER");
                        provider::show(ui, ctx, "cloudTranscription", true);
                        widgets::note(ui, &p, "Groq hat ein Gratis-Kontingent – Schlüssel holen, einfügen, fertig.");
                    }
                    _ => widgets::note(ui, &p, "Läuft auf dem Mac, kostenlos und offline."),
                }
            }
            Step::Try => {
                widgets::header(ui, &p, "Ausprobieren", "Ins Feld klicken, Taste halten und sprechen.");
                general::status_card(ui, ctx);
                if ctx.store.str("cleanup", os.cleanups()[0].value) == "llm" || running {
                    cleanup::try_it(ui, ctx);
                }
            }
            Step::Done => {
                ui.add_space(24.0);
                ui.label(RichText::new("Fertig!").size(30.0).bold());
                let place = match os {
                    Os::Mac => "Flüster wartet in der Menüleiste.",
                    Os::Windows => "Flüster wartet im Infobereich unten rechts.",
                    Os::Linux => "Flüster läuft im Hintergrund.",
                };
                ui.label(RichText::new(place).size(16.0).color(p.dim));
                ui.add_space(14.0);
                let key = general::hotkey_label(ctx);
                let mic = ctx.store.str("microphoneName", "");
                let engine = ctx.store.str("engine", os.engines()[0].value);
                let engine = os.engines().iter().find(|c| c.value == engine).map(|c| c.label).unwrap_or("");
                card(ui, &p, |ui| {
                    widgets::row(ui, &p, "Taste", "", |ui| widgets::key_cap(ui, &p, &key));
                    divider(ui, &p);
                    widgets::row(ui, &p, "Mikrofon", "", |ui| {
                        ui.label(if mic.is_empty() { "Systemstandard" } else { mic.as_str() });
                    });
                    divider(ui, &p);
                    widgets::row(ui, &p, "Erkennung", "", |ui| {
                        ui.label(engine);
                    });
                });
            }
        }
        if !running && self.step != Step::Welcome && self.step != Step::Done {
            ui.add_space(6.0);
            ui.colored_label(theme::WARN, "Flüster läuft gerade nicht – Einstellungen werden trotzdem gespeichert.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_walk_forward_and_back() {
        assert_eq!(Step::Welcome.prev(), None);
        assert_eq!(Step::Welcome.next(), Some(Step::Permissions));
        assert_eq!(Step::Done.next(), None);
        assert!(Step::Done.is_last() && !Step::Try.is_last());
        let mut s = Step::Welcome;
        let mut seen = vec![s];
        while let Some(n) = s.next() {
            assert_eq!(n.prev(), Some(s));
            s = n;
            seen.push(s);
        }
        assert_eq!(seen, Step::ALL);
        for (i, st) in Step::ALL.iter().enumerate() {
            assert_eq!(st.index(), i);
            assert_eq!(Step::from_index(i), Some(*st));
        }
        assert_eq!(Step::from_index(7), None);
    }
}
