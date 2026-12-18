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
use rayui::geom::Rect;
use rayui::paint::Painter;
use rayui::prelude::*;
use rayui::theme::{alpha, rgb, rgba, ColorScheme, TextStyle, Theme};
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

    /// The line above the digits: the phase, or what just ended.
    fn face_line(&self) -> String {
        let lang = self.lang;
        let timer = &self.timer;
        match timer.finished {
            Some(Phase::Focus) => {
                // The set restarts at zero after its last focus session, so the
                // finished count is the full set in that case.
                let done = if timer.cycle == 0 { timer.settings.rounds } else { timer.cycle };
                lang.did_focus(done, timer.settings.rounds)
            }
            Some(_) => lang.did_break().into(),
            None => lang.phase(timer.phase).into(),
        }
    }

    fn timer_page(&self) -> Element<Msg> {
        let lang = self.lang;
        let timer = &self.timer;
        let (width, _) = viewport();

        let face = Face {
            line: self.face_line(),
            clock: timer.clock(),
            tally: lang.today(timer.today),
            toast: self.toast.clone(),
            left: timer.left(),
            cycle: timer.cycle,
            rounds: timer.settings.rounds,
        };
        let art = custom(move |p, r, _| draw_face(p, r, &face)).fill();

        let button_w = (width * 0.0855).clamp(64.0, 108.0);
        let button_h = (width * 0.0588).clamp(44.0, 74.0);
        let label = TextStyle::new((width * 0.0267).clamp(16.0, 32.0), Weight::Regular);
        let buttons = column([
            button(lang.main_action(timer.running))
                .button_style(ButtonStyle::Filled)
                .text_style(label)
                .height(Size::Fixed(button_h))
                .autofocus()
                .on_press(Msg::Toggle),
            button(lang.skip())
                .button_style(ButtonStyle::Outlined)
                .text_style(label)
                .height(Size::Fixed(button_h))
                .on_press(Msg::Skip),
            button(lang.reset())
                .button_style(ButtonStyle::Outlined)
                .text_style(label)
                .height(Size::Fixed(button_h))
                .on_press(Msg::Reset),
            button(lang.settings())
                .button_style(ButtonStyle::Outlined)
                .text_style(label)
                .height(Size::Fixed(button_h))
                .on_press(Msg::OpenLengths),
            button(lang.stats())
                .button_style(ButtonStyle::Outlined)
                .text_style(label)
                .height(Size::Fixed(button_h))
                .on_press(Msg::OpenWeek),
        ])
        .gap((width * 0.0185).max(10.0))
        .width(Size::Fixed(button_w))
        .fill_height()
        .justify(Justify::Center);

        let side = row([buttons])
            .justify(Justify::End)
            .padding(Insets { right: width * 0.055, ..Insets::ZERO })
            .fill();

        stack([art, side]).fill().into()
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

    /// The timer sits on the fruit's red; the settings and stats pages keep
    /// the launcher's dark scheme with the tomato as their accent.
    fn theme(&self) -> Theme {
        if self.screen != Screen::Timer {
            return Theme::with_colors(ColorScheme::dark().with_primary(rgb(0xc0453b)));
        }
        let mut colors = ColorScheme::dark();
        colors.background_top = rgb(0xC94A41);
        colors.background_bottom = rgb(0xB93A34);
        colors.surface = rgb(0x8E2C27);
        colors.surface_variant = rgb(0xA03A33);
        colors.outline = rgba(0xFFF6EC, 0x66);
        colors.on_surface = cream();
        colors.on_surface_variant = rgba(0xFFF6EC, 0xD0);
        colors.faint = rgba(0xFFF6EC, 0x73);
        colors.primary = cream();
        colors.primary_bright = rgb(0xFFFFFF);
        colors.on_primary = rgb(0xB23A33);
        colors.success = cream();
        Theme::with_colors(colors)
    }

    fn seed_text(&self) -> Vec<String> {
        let lang = self.lang;
        let mut text = vec![
            lang.title().to_string(),
            lang.phase(Phase::Focus).into(),
            lang.phase(Phase::ShortBreak).into(),
            lang.phase(Phase::LongBreak).into(),
            lang.main_action(false).into(),
            lang.main_action(false).into(),
            lang.main_action(true).into(),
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

/// What the timer face shows, gathered once a frame.
struct Face {
    line: String,
    clock: String,
    tally: String,
    toast: Option<String>,
    /// The share of the phase still to go, from 1 at its start.
    left: f32,
    cycle: u8,
    rounds: u8,
}

/// A leaf: a lens between `from` and `tip`, bowed through `control`.
fn leaf(p: &mut Painter, from: (f32, f32), control: (f32, f32), tip: (f32, f32), width: f32, c: raylib_sys::Color) {
    let steps = 22;
    for step in 0..=steps {
        let t = step as f32 / steps as f32;
        let inv = 1.0 - t;
        let x = inv * inv * from.0 + 2.0 * inv * t * control.0 + t * t * tip.0;
        let y = inv * inv * from.1 + 2.0 * inv * t * control.1 + t * t * tip.1;
        let r = (std::f32::consts::PI * t).sin() * width;
        p.circle(x, y, r.max(0.5), c);
    }
}

/// Paints the tomato: the leaves behind the fruit, the cream disc with its
/// ticks, the wedge and hands for the time used, then the labels. Laid out
/// from the body's own rectangle, so the handheld's 640×480 draws the same
/// face smaller.
fn draw_face(p: &mut Painter, r: Rect, face: &Face) {
    let radius = (r.h * 0.445).min(r.w * 0.315);
    let u = radius / 321.0;
    let cream = rgb(0xFDF6EA);
    let soft = rgba(0xFFF6EC, 0xC9);
    let ink = rgb(0xA1171D);
    let tick = rgb(0xC23A32);
    let leaf_green = rgb(0x6DB63A);
    let leaf_dark = rgb(0x5E9F2F);

    let cx = r.x + r.w * 0.5;
    let overhang = radius * 0.24;
    let cy = r.y + overhang + radius;
    let top = cy - radius;

    // Two leaves bowing out and up, then the small middle one.
    for side in [-1.0f32, 1.0] {
        let from = (cx + side * 8.0 * u, top + 34.0 * u);
        let control = (cx + side * 104.0 * u, top - 42.0 * u);
        let tip = (cx + side * 168.0 * u, top - 52.0 * u);
        leaf(p, from, control, tip, 36.0 * u, leaf_green);
        let under = (control.0 - side * 4.0 * u, control.1 + 30.0 * u);
        leaf(p, from, under, (tip.0, tip.1 + 18.0 * u), 22.0 * u, leaf_dark);
    }
    leaf(p, (cx, top + 40.0 * u), (cx, top - 18.0 * u), (cx, top - 34.0 * u), 13.0 * u, leaf_green);

    // The fruit, lit from the middle.
    for step in 0..=10 {
        let t = step as f32 / 10.0;
        let shade = (0xF0 + (t * 14.0) as u32) << 16 | (0xDF + (t * 26.0) as u32) << 8 | (0xC9 + (t * 33.0) as u32);
        p.circle(cx, cy, radius * (1.0 - t * 0.88), rgb(shade));
    }
    // The stem's point over the fruit.
    p.triangle((cx - 28.0 * u, top + 22.0 * u), (cx + 28.0 * u, top + 22.0 * u), (cx, top + 76.0 * u), leaf_dark);
    p.triangle((cx - 16.0 * u, top + 24.0 * u), (cx + 16.0 * u, top + 24.0 * u), (cx, top + 54.0 * u), leaf_green);

    // Twelve ticks, the quarters longer and thicker.
    for index in 0..12 {
        let quarter = index % 3 == 0;
        let deg = index as f32 * 30.0 - 90.0;
        let (sin, cos) = deg.to_radians().sin_cos();
        let out = radius * if quarter { 0.925 } else { 0.885 };
        let inside = radius * if quarter { 0.805 } else { 0.825 };
        let thick = if quarter { 15.0 * u } else { 10.0 * u };
        let (x1, y1) = (cx + cos * out, cy + sin * out);
        let (x2, y2) = (cx + cos * inside, cy + sin * inside);
        p.line(x1, y1, x2, y2, thick, tick);
        p.circle(x1, y1, thick / 2.0, tick);
        p.circle(x2, y2, thick / 2.0, tick);
    }

    // The wedge of time used, from twelve o'clock round to the minute hand.
    let used = (1.0 - face.left).clamp(0.0, 1.0);
    let sweep = used * 360.0;
    let pink = rgba(0xEE8C87, 0x9A);
    let reach = radius * 0.615;
    let steps = ((sweep / 1.5).ceil() as i32).max(1);
    let mut from = -90.0f32;
    for step in 1..=steps {
        let to = -90.0 + sweep * step as f32 / steps as f32;
        let (s1, c1) = from.to_radians().sin_cos();
        let (s2, c2) = to.to_radians().sin_cos();
        p.triangle((cx, cy), (cx + c1 * reach, cy + s1 * reach), (cx + c2 * reach, cy + s2 * reach), pink);
        from = to;
    }

    // The hour hand stays at twelve; the minute hand shows the time used.
    let (hsin, hcos) = (-90.0f32).to_radians().sin_cos();
    let (hx, hy) = (cx + hcos * radius * 0.435, cy + hsin * radius * 0.435);
    p.line(cx, cy, hx, hy, 27.0 * u, ink);
    p.circle(hx, hy, 13.5 * u, ink);
    let (msin, mcos) = (-90.0f32 + sweep).to_radians().sin_cos();
    let (mx, my) = (cx + mcos * radius * 0.69, cy + msin * radius * 0.69);
    p.line(cx, cy, mx, my, 27.0 * u, ink);
    p.circle(mx, my, 13.5 * u, ink);
    p.circle(cx, cy, 30.0 * u, rgb(0xE32219));
    p.circle(cx, cy, 19.0 * u, rgb(0xF4302A));

    // The labels on the red, left of the fruit.
    p.text(&face.line, r.x + 2.0, r.y + 24.0 * u, 30.0 * u, Weight::Regular, soft);
    p.text(&face.clock, r.x + 2.0, r.y + 58.0 * u, 96.0 * u, Weight::Regular, cream);
    if let Some(toast) = &face.toast {
        p.text(toast, r.x + 4.0, r.y + 156.0 * u, 21.0 * u, Weight::Regular, rgba(0xFFF6EC, 0xB0));
    }

    // The set's dots and today's tally, bottom left.
    let dots_y = r.y + r.h - 74.0 * u;
    for index in 0..face.rounds {
        let filled = index < face.cycle;
        p.circle(
            r.x + 6.0 + index as f32 * 33.0 * u,
            dots_y,
            7.0 * u,
            if filled { rgba(0xFFF6EC, 0xF0) } else { rgba(0xFFF6EC, 0x59) },
        );
    }
    p.text(&face.tally, r.x + 2.0, r.y + r.h - 48.0 * u, 30.0 * u, Weight::Regular, cream);
}

fn main() {
    rayui::run(Pocket::new());
}

/// The cream of the fruit, used for text on the red.
const fn cream() -> raylib_sys::Color {
    rgb(0xFFF6EC)
}

fn parse_phase(name: &str) -> Option<Phase> {
    match name {
        "focus" => Some(Phase::Focus),
        "short" => Some(Phase::ShortBreak),
        "long" => Some(Phase::LongBreak),
        _ => None,
    }
}
