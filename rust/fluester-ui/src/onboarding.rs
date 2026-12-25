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
        // Kopf: dezente Fortschrittsleiste aus Segmenten, rechts „Schritt n von 7“
        egui::Panel::top("kopf").show_separator_line(false).frame(Frame::new().fill(p.window).inner_margin(Margin { left: 28, right: 28, top: 18, bottom: 6 })).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(self.step.title()).small().color(p.dim));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(format!("{} / {}", self.step.index() + 1, Step::ALL.len())).small().color(p.dim));
                });
            });
            ui.add_space(6.0);
            let n = Step::ALL.len() as f32;
            let gap = 4.0;
            let (bar, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 3.0), egui::Sense::hover());
            let seg = (bar.width() - gap * (n - 1.0)) / n;
            for s in Step::ALL {
                let x = bar.left() + s.index() as f32 * (seg + gap);
                let r = egui::Rect::from_min_size(egui::pos2(x, bar.top()), Vec2::new(seg, 3.0));
                let c = if s.index() <= self.step.index() { theme::ACCENT } else { p.border };
                ui.painter().rect_filled(r, CornerRadius::same(2), c);
            }
        });
        // Fuß: Zurück / Weiter
        let mut go: Option<Step> = None;
        let mut close = false;
        egui::Panel::bottom("fuss").show_separator_line(false).frame(Frame::new().fill(p.window).inner_margin(Margin::symmetric(28, 16))).show(ui, |ui| {
            ui.horizontal(|ui| {
                // Zurück: Text-Knopf ohne Rahmen
                if let Some(prev) = self.step.prev()
                    && ui.add(egui::Button::new(RichText::new(format!("{}  Zurück", egui_phosphor::fill::CARET_LEFT)).color(p.text)).frame(false)).clicked()
                {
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
                        if self.step != Step::Welcome {
                            ui.add_space(6.0);
                            if ui.add(egui::Button::new(RichText::new("Überspringen").color(p.dim)).frame(false)).clicked() {
                                go = self.step.next();
                            }
                        }
                    }
                });
            });
        });
        egui::CentralPanel::default().frame(Frame::new().fill(p.window).inner_margin(Margin::symmetric(28, 8))).show(ui, |ui| {
            let w = ui.available_width() - 12.0;
            // Eigene Kennung je Schritt – sonst übernimmt der nächste die Bildlaufposition
            egui::ScrollArea::vertical().id_salt(self.step.title()).auto_shrink([false, false]).show(ui, |ui| {
                ui.set_max_width(w);
                if let Some(problem) = ctx.store.problem.clone() {
                    widgets::callout(ui, &p, widgets::Callout::Warn, &problem);
                }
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
            Step::Welcome => centered(ui, "welcome", |ui| {
                mark(ui, egui_phosphor::fill::WAVEFORM, theme::ACCENT);
                ui.add_space(18.0);
                ui.label(RichText::new("Willkommen bei Flüster").size(30.0).bold());
                ui.add_space(2.0);
                ui.label(RichText::new("Diktieren in jeder App – schneller als Tippen.").size(16.0).color(p.dim));
                ui.add_space(26.0);
                use egui_phosphor::regular as i;
                for (icon, title, text) in [
                    (i::KEYBOARD, "Taste halten", "Eine Taste gedrückt halten, sprechen, loslassen."),
                    (i::SPARKLE, "Sauberer Text", "Füllwörter raus, Satzzeichen rein – auf Wunsch mit KI."),
                    (i::SHIELD_CHECK, "Deine Daten", "Lokal auf deinem Gerät oder bei dem Anbieter, den du wählst."),
                ] {
                    ui.horizontal_top(|ui| {
                        ui.label(RichText::new(icon).family(egui::FontFamily::Name("phosphor-regular".into())).size(20.0).color(p.dim));
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.label(RichText::new(title).bold());
                            ui.label(RichText::new(text).color(p.dim));
                        });
                    });
                    ui.add_space(12.0);
                }
                ui.add_space(6.0);
                widgets::note(ui, &p, "Dauert etwa eine Minute. Alles lässt sich später in den Einstellungen ändern.");
            }),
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
                        widgets::section(ui, &p, "Anbieter");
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
            Step::Done => centered(ui, "done", |ui| {
                let missing = general::missing(ui, ctx);
                if missing.is_empty() {
                    mark(ui, egui_phosphor::fill::CHECK, theme::GOOD);
                } else {
                    mark(ui, egui_phosphor::fill::WARNING, theme::WARN);
                }
                ui.add_space(18.0);
                ui.label(RichText::new(if missing.is_empty() { "Fertig!" } else { "Fast fertig" }).size(30.0).bold());
                let place = match os {
                    Os::Mac => "Flüster wartet in der Menüleiste.",
                    Os::Windows => "Flüster wartet im Infobereich unten rechts.",
                    Os::Linux => "Flüster läuft im Hintergrund.",
                };
                ui.label(RichText::new(place).size(16.0).color(p.dim));
                ui.add_space(14.0);
                for m in &missing {
                    widgets::callout(ui, &p, widgets::Callout::Warn, m);
                }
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
            }),
        }
        if !running && self.step != Step::Welcome && self.step != Step::Done {
            ui.add_space(6.0);
            crate::widgets::callout(ui, &ctx.palette, crate::widgets::Callout::Warn, "Flüster läuft gerade nicht – Einstellungen werden trotzdem gespeichert.");
        }
    }
}

/// Inhalt senkrecht mittig: Höhe aus dem letzten Bild merken und oben entsprechend Luft lassen.
fn centered(ui: &mut Ui, key: &str, add: impl FnOnce(&mut Ui)) {
    let id = ui.scope_id().with(("onboarding-hoehe", key));
    let last: f32 = ui.ctx().data(|d| d.get_temp(id)).unwrap_or(0.0);
    let avail = ui.available_height();
    let top = ((avail - last) / 2.0 - 12.0).max(8.0);
    ui.add_space(top);
    let start = ui.cursor().top();
    add(ui);
    let h = ui.cursor().top() - start;
    if (h - last).abs() > 1.0 {
        ui.ctx().data_mut(|d| d.insert_temp(id, h));
        ui.ctx().request_repaint();
    }
}

/// Großes Zeichen: abgerundetes Quadrat in Farbe, weißes Symbol.
fn mark(ui: &mut Ui, icon: &str, color: egui::Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(56.0), egui::Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::same(15), color);
    ui.painter().text(
        r.center(),
        egui::Align2::CENTER_CENTER,
        icon,
        egui::FontId::new(30.0, egui::FontFamily::Name("phosphor".into())),
        egui::Color32::WHITE,
    );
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
