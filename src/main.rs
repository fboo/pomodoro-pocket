//! Pocket Tomato: a pomodoro timer for the Gizlet OS handheld. One big
//! countdown, A starts and pauses, B leaves, and today's finished sessions,
//! the lengths the player chose and the last month of days live in the
//! profile's save folder.

mod chime;
mod i18n;
mod settings;
mod store;
mod timer;

use chime::Chime;
use i18n::Lang;
use rayui::prelude::*;
use rayui::theme::{alpha, rgb, ColorScheme, TextStyle, Theme};
use settings::{Field, Settings};
use timer::{Phase, Timer};

/// Which screen the app shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    Timer,
    Lengths,
    Week,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Msg {
    Toggle,
    Skip,
    Reset,
    AskLeave,
    Stay,
    Leave,
    OpenLengths,
    OpenWeek,
    BackToTimer,
    Adjust(Field, i8),
    Defaults,
}

struct Pocket {
    timer: Timer,
    saved: store::Saved,
    lang: Lang,
    screen: Screen,
    chime: Chime,
    /// The runtime clock at the previous frame, for the countdown's step.
    last_now: f64,
    /// When the day was last checked for a rollover.
    last_day_check: f64,
    /// The line under the tally, shown for a few seconds after a phase ends.
    toast: Option<String>,
    toast_since: f64,
    /// The finished phase the toast already announced.
    last_finished: Option<Phase>,
    confirm_leave: bool,
}

impl Pocket {
    fn new() -> Pocket {
        let saved = store::load();
        let mut timer = Timer::new(saved.today, saved.settings);
        // Screenshots and scripted checks can open on a given moment:
        // POMODORO_DEMO="focus,754,3,2,1,focus" is phase, seconds left, today,
        // set position, running, and the phase that just ended.
        if let Ok(demo) = std::env::var("POMODORO_DEMO") {
            let parts: Vec<&str> = demo.split(',').map(str::trim).collect();
            if let Some(phase) = parts.first().and_then(|name| parse_phase(name)) {
                timer.phase = phase;
                if let Some(seconds) = parts.get(1).and_then(|v| v.parse::<f64>().ok()) {
                    timer.remaining = seconds;
                }
                if let Some(today) = parts.get(2).and_then(|v| v.parse::<u32>().ok()) {
                    timer.today = today;
                }
                if let Some(cycle) = parts.get(3).and_then(|v| v.parse::<u8>().ok()) {
                    timer.cycle = cycle.min(timer.settings.rounds);
                }
                if let Some(running) = parts.get(4) {
                    timer.running = *running == "1";
                }
                if let Some(ended) = parts.get(5).and_then(|name| parse_phase(name)) {
                    timer.finished = Some(ended);
                }
            }
        }
        // POMODORO_SCREEN=lengths|week opens straight on that screen, for the
        // screenshots the Store shows.
        let screen = match std::env::var("POMODORO_SCREEN").as_deref() {
            Ok("lengths") => Screen::Lengths,
            Ok("week") => Screen::Week,
            _ => Screen::Timer,
        };
        Pocket {
            saved,
            timer,
            lang: Lang::from_env(),
            screen,
            chime: Chime::new(),
            last_now: 0.0,
            last_day_check: 0.0,
            toast: None,
            toast_since: 0.0,
            last_finished: None,
            confirm_leave: false,
        }
    }

    /// Writes the tally, the lengths and the history into the save file.
    fn persist(&mut self) {
        let settings = self.timer.settings;
        if self.timer.today == self.saved.today && settings == self.saved.settings {
            return;
        }
        self.saved.today = self.timer.today;
        self.saved.settings = settings;
        self.saved.record_today();
        let _ = store::save(&self.saved);
    }

    /// The last seven days, oldest first, each with its weekday as 0–6.
    fn week(&self) -> Vec<(u32, u8)> {
        self.saved
            .recent(7)
            .into_iter()
            .map(|(day, count)| (count, store::weekday(&day).unwrap_or(0)))
            .collect()
    }

    fn timer_page(&self) -> Element<Msg> {
        let lang = self.lang;
        let timer = &self.timer;
        let (width, _) = viewport();
        // The digits take the width they can: a handheld's 640×480 and a wide
        // desktop window see the same layout, larger.
        let digits = (width * 0.175).clamp(78.0, 158.0);

        let status = match timer.finished {
            Some(ended) => text(lang.time_is_up(ended)).style(Type::Headline).role(Role::Primary),
            None => text(lang.phase(timer.phase)).style(Type::Title).role(match timer.phase {
                Phase::Focus => Role::Primary,
                Phase::ShortBreak | Phase::LongBreak => Role::Success,
            }),
        };

        let clock = text(timer.clock())
            .text_style(TextStyle::new(digits, Weight::Bold))
            .role(Role::OnSurface);

        let bar = row([progress(timer.left())]).max_width(width * 0.62);

        let dots = row((0..timer.settings.rounds)
            .map(|index| {
                let done = index < timer.cycle;
                text("●")
                    .text_style(TextStyle::new(16.0, Weight::Regular))
                    .role(if done { Role::Primary } else { Role::Outline })
            })
            .collect::<Vec<_>>())
        .gap(8.0)
        .justify(Justify::Center);

        let tally = text(lang.today(timer.today)).style(Type::Body).role(Role::OnSurfaceVariant);

        // The toast takes a line of its own above the buttons, so it never
        // covers them and nothing jumps when it goes.
        let toast_line = text(self.toast.clone().unwrap_or_default())
            .style(Type::Caption)
            .role(Role::Primary)
            .height(Size::Fixed(22.0));

        let buttons = row([
            button(lang.main_action(timer.running, timer.finished.is_some()))
                .button_style(ButtonStyle::Filled)
                .autofocus()
                .on_press(Msg::Toggle),
            button(lang.skip()).button_style(ButtonStyle::Outlined).on_press(Msg::Skip),
            button(lang.reset()).button_style(ButtonStyle::Text).on_press(Msg::Reset),
        ])
        .gap(14.0)
        .justify(Justify::Center);

        let others = row([
            button(lang.settings()).button_style(ButtonStyle::Text).on_press(Msg::OpenLengths),
            text("·").role(Role::Outline).style(Type::Caption),
            button(lang.stats()).button_style(ButtonStyle::Text).on_press(Msg::OpenWeek),
        ])
        .gap(6.0)
        .justify(Justify::Center);

        column([status, clock, bar, dots, tally, toast_line, buttons, others])
            .gap(12.0)
            .center()
            .fill()
            .into()
    }

    fn lengths_page(&self) -> Element<Msg> {
        let lang = self.lang;
        let s = self.timer.settings;
        let rows = column([
            list_row(lang.focus_len())
                .choice(lang.minutes(s.focus_min))
                .autofocus()
                .on_adjust(move |d| Msg::Adjust(Field::Focus, d)),
            list_row(lang.short_len())
                .choice(lang.minutes(s.short_min))
                .on_adjust(move |d| Msg::Adjust(Field::Short, d)),
            list_row(lang.long_len())
                .choice(lang.minutes(s.long_min))
                .on_adjust(move |d| Msg::Adjust(Field::Long, d)),
            list_row(lang.rounds_row())
                .choice(lang.sessions(s.rounds))
                .on_adjust(move |d| Msg::Adjust(Field::Rounds, d)),
            list_row(lang.chime_row())
                .with_switch(s.chime)
                .on_press(Msg::Adjust(Field::Chime, 1)),
            row([
                button(lang.defaults()).button_style(ButtonStyle::Outlined).on_press(Msg::Defaults),
                button(lang.done()).button_style(ButtonStyle::Filled).on_press(Msg::BackToTimer),
            ])
            .gap(14.0)
            .justify(Justify::Center),
            text(lang.length_hint()).style(Type::Caption).role(Role::OnSurfaceVariant).wraps(true),
        ])
        .gap(8.0)
        .fill_width();
        rows.into()
    }

    fn week_page(&self) -> Element<Msg> {
        let lang = self.lang;
        let week = self.week();
        let total: u32 = week.iter().map(|(count, _)| *count).sum();
        let best = week.iter().map(|(count, _)| *count).max().unwrap_or(0);
        let bars: Vec<(String, u32)> =
            week.iter().map(|(count, weekday)| (lang.weekday(*weekday).to_string(), *count)).collect();
        let has_any = week.iter().any(|(count, _)| *count > 0);

        let chart = custom(move |p, r, _| {
            let c = p.colors();
            let label_h = 26.0;
            let top = r.y + 20.0;
            let bottom = r.y + r.h - label_h;
            let area = (bottom - top).max(1.0);
            let max = bars.iter().map(|(_, n)| *n).max().unwrap_or(0).max(1) as f32;
            let slot = r.w / bars.len() as f32;
            let bar_w = (slot * 0.5).min(44.0);
            for (i, (label, count)) in bars.iter().enumerate() {
                let cx = r.x + slot * (i as f32 + 0.5);
                let today = i + 1 == bars.len();
                let h = (*count as f32 / max * area).max(if *count > 0 { 8.0 } else { 3.0 });
                let color = if today {
                    c.primary
                } else {
                    alpha(if *count > 0 { c.primary } else { c.outline }, 0.35)
                };
                p.rect(cx - bar_w / 2.0, bottom - h, bar_w, h, 8.0, color);
                if *count > 0 {
                    p.text_center(&count.to_string(), cx, bottom - h - 13.0, 16.0, Weight::Bold, c.on_surface);
                }
                p.text_center(
                    label,
                    cx,
                    bottom + label_h / 2.0,
                    16.0,
                    Weight::Regular,
                    if today { c.primary_bright } else { c.on_surface_variant },
                );
            }
        })
        .fill_width()
        .height(Size::Fixed(190.0));

        let heading = row([
            text(lang.week_title()).style(Type::Headline),
            text(lang.week_total(total)).style(Type::Caption).role(Role::OnSurfaceVariant),
            text(lang.week_best(best)).style(Type::Caption).role(Role::OnSurfaceVariant),
        ])
        .gap(14.0)
        .justify(Justify::Center);

        let mut lines = column([heading, chart]).gap(18.0).center().fill_width();
        if !has_any {
            lines = lines.child(text(lang.nothing_yet()).style(Type::Body).role(Role::OnSurfaceVariant));
        }
        lines.into()
    }
}

impl rayui::App for Pocket {
    type Msg = Msg;

    fn title(&self) -> String {
        self.lang.title().into()
    }

    /// The tomato the app is named after, on the launcher's own dark scheme.
    fn theme(&self) -> Theme {
        Theme::with_colors(ColorScheme::dark().with_primary(rgb(0xc0453b)))
    }

    fn seed_text(&self) -> Vec<String> {
        let lang = self.lang;
        let mut text = vec![
            lang.title().to_string(),
            lang.phase(Phase::Focus).into(),
            lang.phase(Phase::ShortBreak).into(),
            lang.phase(Phase::LongBreak).into(),
            lang.main_action(false, false).into(),
            lang.main_action(false, true).into(),
            lang.main_action(true, true).into(),
            lang.skip().into(),
            lang.reset().into(),
            lang.settings().into(),
            lang.stats().into(),
            lang.focus_len().into(),
            lang.short_len().into(),
            lang.long_len().into(),
            lang.rounds_row().into(),
            lang.chime_row().into(),
            lang.on().into(),
            lang.off().into(),
            lang.defaults().into(),
            lang.done().into(),
            lang.back_to_timer().into(),
            lang.week_title().into(),
            lang.nothing_yet().into(),
            lang.today(0),
            lang.today(8),
            lang.time_is_up(Phase::Focus).into(),
            lang.time_is_up(Phase::ShortBreak).into(),
            lang.finished_toast(Phase::Focus).into(),
            lang.finished_toast(Phase::ShortBreak).into(),
            lang.leave_title().into(),
            lang.leave_body().into(),
            lang.stay().into(),
            lang.leave().into(),
            lang.length_hint().into(),
            lang.week_total(0),
            lang.week_best(0),
            lang.step_of_set(1, 4),
            "25 分钟".into(),
            "5 个".into(),
            "00:00".into(),
            "88:88".into(),
            "●".into(),
            "·".into(),
        ];
        for minutes in [5, 10, 15, 20, 25, 30, 45, 60] {
            text.push(lang.minutes(minutes));
        }
        for n in 1..=8u8 {
            text.push(lang.sessions(n));
        }
        for day in ["一", "二", "三", "四", "五", "六", "日"] {
            text.push(day.to_string());
        }
        text
    }

    fn view(&self) -> Element<Msg> {
        let lang = self.lang;
        let body = match self.screen {
            Screen::Timer => self.timer_page(),
            Screen::Lengths => self.lengths_page(),
            Screen::Week => self.week_page(),
        };
        let back = match self.screen {
            Screen::Timer => Msg::AskLeave,
            _ => Msg::BackToTimer,
        };
        let title = match self.screen {
            Screen::Timer => lang.title(),
            Screen::Lengths => lang.settings(),
            Screen::Week => lang.stats(),
        };
        let page = page(title).body(body).on_back(back);
        if self.confirm_leave && self.screen == Screen::Timer {
            page.overlay(Some(
                dialog(lang.leave_title(), lang.leave_body())
                    .action(lang.stay(), Msg::Stay)
                    .danger(lang.leave(), Msg::Leave)
                    .on_back(Msg::Stay)
                    .into(),
            ))
        } else {
            page
        }
        .into()
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx) {
        match msg {
            Msg::Toggle => self.timer.toggle(),
            Msg::Skip => self.timer.skip(),
            Msg::Reset => self.timer.reset(),
            Msg::AskLeave => self.confirm_leave = true,
            Msg::Stay => self.confirm_leave = false,
            Msg::Leave => {
                self.persist();
                cx.quit();
            }
            Msg::OpenLengths => {
                self.confirm_leave = false;
                self.screen = Screen::Lengths;
            }
            Msg::OpenWeek => {
                self.confirm_leave = false;
                self.screen = Screen::Week;
            }
            Msg::BackToTimer => {
                self.confirm_leave = false;
                self.screen = Screen::Timer;
            }
            Msg::Adjust(field, dir) => {
                let mut settings = self.timer.settings;
                if settings.adjust(field, dir) {
                    self.timer.set_settings(settings);
                }
            }
            Msg::Defaults => {
                let settings = Settings { chime: self.timer.settings.chime, ..Settings::default() };
                self.timer.set_settings(settings);
            }
        }
        self.persist();
    }

    fn tick(&mut self, cx: &mut Cx) -> bool {
        // A frame can be long after the app was paused; never eat more than a
        // second of countdown at once.
        let step = (cx.now - self.last_now).clamp(0.0, 1.0);
        self.last_now = cx.now;
        let mut changed = self.timer.tick(step);

        if self.timer.finished.is_some() && self.timer.today != self.saved.today {
            self.persist();
        }
        if self.timer.finished != self.last_finished {
            self.last_finished = self.timer.finished;
            if let Some(ended) = self.timer.finished {
                if self.timer.settings.chime {
                    self.chime.play();
                }
                self.toast = Some(self.lang.finished_toast(ended).to_string());
                self.toast_since = cx.now;
                changed = true;
            }
        }
        if self.toast.is_some() && cx.now - self.toast_since > 4.0 {
            self.toast = None;
            changed = true;
        }

        if cx.now - self.last_day_check > 60.0 {
            self.last_day_check = cx.now;
            let key = store::today_key();
            if key != self.saved.day {
                self.saved.day = key;
                self.saved.today = 0;
                self.timer.today = 0;
                self.saved.record_today();
                let _ = store::save(&self.saved);
                changed = true;
            }
        }
        changed
    }
}

fn main() {
    rayui::run(Pocket::new());
}

fn parse_phase(name: &str) -> Option<Phase> {
    match name {
        "focus" => Some(Phase::Focus),
        "short" => Some(Phase::ShortBreak),
        "long" => Some(Phase::LongBreak),
        _ => None,
    }
}
