//! Pocket Tomato: a 25/5/15 pomodoro timer for the Gizlet OS handheld. One big
//! countdown, A starts and pauses, B leaves, and today's finished sessions are
//! kept in the profile's save folder.

mod i18n;
mod store;
mod timer;

use i18n::Lang;
use rayui::prelude::*;
use rayui::theme::TextStyle;
use timer::{Phase, Timer};

/// One dot per focus session in a set, so the row shows where the player is.
const DOTS: u8 = timer::SET;

struct Pocket {
    timer: Timer,
    day: String,
    lang: Lang,
    /// The runtime clock at the previous frame, for the countdown's step.
    last_now: f64,
    /// When the day was last checked for a rollover.
    last_day_check: f64,
    saved_today: u32,
    toast: Option<(String, u32)>,
    toasts: u32,
    toast_since: f64,
    /// The finished phase the toast already announced.
    last_finished: Option<Phase>,
    confirm_leave: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Toggle,
    Skip,
    Reset,
    AskLeave,
    Stay,
    Leave,
}

impl Pocket {
    fn new() -> Pocket {
        let saved = store::load();
        let mut timer = Timer::new(saved.today);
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
                    timer.cycle = cycle.min(DOTS);
                }
                if let Some(running) = parts.get(4) {
                    timer.running = *running == "1";
                }
                if let Some(ended) = parts.get(5).and_then(|name| parse_phase(name)) {
                    timer.finished = Some(ended);
                }
            }
        }
        Pocket {
            saved_today: timer.today,
            timer,
            day: saved.day,
            lang: Lang::from_env(),
            last_now: 0.0,
            last_day_check: 0.0,
            toast: None,
            toasts: 0,
            toast_since: 0.0,
            last_finished: None,
            confirm_leave: false,
        }
    }

    fn persist(&mut self) {
        if self.timer.today == self.saved_today {
            return;
        }
        self.saved_today = self.timer.today;
        let _ = store::save(&store::Saved { day: self.day.clone(), today: self.timer.today });
    }
}

impl rayui::App for Pocket {
    type Msg = Msg;

    fn title(&self) -> String {
        self.lang.title().into()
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
            lang.today(0),
            lang.today(8),
            lang.time_is_up(Phase::Focus).into(),
            lang.time_is_up(Phase::ShortBreak).into(),
            lang.leave_title().into(),
            lang.leave_body().into(),
            lang.stay().into(),
            lang.leave().into(),
            "00:00".into(),
            "88:88".into(),
            "●".into(),
        ];
        text.push(lang.step_of_set(1));
        text
    }

    fn view(&self) -> Element<Msg> {
        let lang = self.lang;
        let timer = &self.timer;
        let (width, _) = viewport();
        // The digits take the width they can: a handheld's 640×480 and a wide
        // desktop window see the same layout, larger.
        let digits = (width * 0.185).clamp(80.0, 168.0);

        let phase_label = text(lang.phase(timer.phase))
            .style(Type::Title)
            .role(match timer.phase {
                Phase::Focus => Role::Primary,
                Phase::ShortBreak => Role::Success,
                Phase::LongBreak => Role::Success,
            });

        let clock = text(timer.clock())
            .text_style(TextStyle::new(digits, Weight::Bold))
            .role(Role::OnSurface);

        let bar = row([progress(timer.left())]).max_width(width * 0.62);

        let dots = row((0..DOTS)
            .map(|index| {
                let done = index < timer.cycle;
                text("●")
                    .text_style(TextStyle::new(18.0, Weight::Regular))
                    .role(if done { Role::Primary } else { Role::Outline })
            })
            .collect::<Vec<_>>())
        .gap(10.0)
        .justify(Justify::Center);

        let tally = text(lang.today(timer.today)).style(Type::Body).role(Role::OnSurfaceVariant);

        let buttons = row([
            button(lang.main_action(timer.running, timer.finished.is_some()))
                .button_style(ButtonStyle::Filled)
                .autofocus()
                .on_press(Msg::Toggle),
            button(lang.skip()).button_style(ButtonStyle::Outlined).on_press(Msg::Skip),
            button(lang.reset()).button_style(ButtonStyle::Text).on_press(Msg::Reset),
        ])
        .gap(16.0)
        .justify(Justify::Center);

        let mut lines = column([phase_label, clock, bar, dots, tally, buttons]).gap(16.0).center().fill();

        // While the next phase waits, say plainly that the last one ended.
        if let Some(ended) = timer.finished {
            lines = column([
                text(lang.time_is_up(ended)).style(Type::Headline).role(Role::Primary),
                lines,
            ])
            .gap(14.0)
            .center()
            .fill();
        }

        let mut page = page(lang.title()).body(lines).on_back(Msg::AskLeave);
        if let Some((message, id)) = &self.toast {
            page = page.overlay(Some(toast(message.clone(), *id)));
        }
        if self.confirm_leave {
            page = page.overlay(Some(
                dialog(lang.leave_title(), lang.leave_body())
                    .action(lang.stay(), Msg::Stay)
                    .danger(lang.leave(), Msg::Leave)
                    .on_back(Msg::Stay)
                    .into(),
            ));
        }
        page.into()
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
        }
        self.persist();
    }

    fn tick(&mut self, cx: &mut Cx) -> bool {
        // A frame can be long after the app was paused; never eat more than a
        // second of countdown at once.
        let step = (cx.now - self.last_now).clamp(0.0, 1.0);
        self.last_now = cx.now;
        let mut changed = self.timer.tick(step);

        if self.timer.finished.is_some() && self.timer.today != self.saved_today {
            self.persist();
        }
        if self.timer.finished != self.last_finished {
            self.last_finished = self.timer.finished;
            if let Some(ended) = self.timer.finished {
                self.toasts += 1;
                self.toast = Some((self.lang.finished_toast(ended, self.timer.today), self.toasts));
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
            if key != self.day {
                self.day = key;
                self.timer.today = 0;
                self.saved_today = 0;
                let _ = store::save(&store::Saved { day: self.day.clone(), today: 0 });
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
