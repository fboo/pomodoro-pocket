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
use rayui::images::{Fit, ImageSource, Key};
use rayui::paint::Painter;
use rayui::platform::status::Status;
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
    /// The hour, the battery and the controllers the header shows, and when it
    /// was last read.
    status: Status,
    status_at: u64,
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
            status: Status::read(0),
            status_at: 0,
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
            title: self.lang.title().to_string(),
            status: self.status.clone(),
            line: self.face_line(),
            clock: timer.clock(),
            tally: lang.today(timer.today),
            toast: self.toast.clone(),
            seconds: timer.display_seconds() as u32,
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
            .padding(Insets { right: width * 0.03, ..Insets::ZERO })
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
        colors.background_top = rgb(0xC54132);
        colors.background_bottom = rgb(0xC54132);
        colors.surface = rgb(0x8E2C27);
        colors.surface_variant = rgb(0xC54132);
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
        // The header shows minutes only, so reading the clock every half minute
        // is enough.
        let at = (cx.now / 30.0) as u64;
        if at != self.status_at {
            self.status_at = at;
            self.status = Status::read(0);
            changed = true;
        }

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
    /// The page's own header, drawn over the art as the art covers it.
    title: String,
    status: Status,
    line: String,
    clock: String,
    tally: String,
    toast: Option<String>,
    /// Seconds left in the phase; the minute hand sits at their minute mark.
    seconds: u32,
    cycle: u8,
    rounds: u8,
}

/// The tomato's face, as the background art draws it: the cream disc's centre
/// and radius in the art's 1024×768 units.
const FACE_X: f32 = 512.0;
const FACE_Y: f32 = 376.0;
const FACE_R: f32 = 320.0;

/// The tomato the dial is painted on, kept in the program so a package never
/// has to find an asset file.
static BACKGROUND: ImageSource = ImageSource::bytes("tomato-background", include_bytes!("../BG.png"));

/// Paints the dial on the background art: twelve ticks, an hour hand fixed at
/// twelve and the minute hand at the minutes left, turning back towards twelve
/// as the phase runs out. The labels on the red go around it.
fn draw_face(p: &mut Painter, r: Rect, face: &Face) {
    // The art covers the whole window from its top left corner, under the title
    // and the hint bar too, so nothing of the page's own background shows. A
    // window wider or taller than 4:3 crops the art evenly on both sides; the
    // fruit stays centred and uncut.
    let (screen_w, screen_h) = viewport();
    let s = (screen_w / 1024.0).max(screen_h / 768.0);
    let (w, h) = (1024.0 * s, 768.0 * s);
    let x = (screen_w - w) / 2.0;
    let y = (screen_h - h) / 2.0;
    let key = Key::new(&BACKGROUND, w, h, p.scale * p.dpi, 0.0, 0, Fit::Fill);
    if let Some(tex) = p.images.get(&key) {
        p.texture(tex, x, y, w, h, rgb(0xffffff));
    }
    // Labels keep their own scale: the art's, taken from the body, would grow
    // them along with the fruit.
    let u = (r.w / 1024.0).max(r.h / 768.0);

    let cream = rgb(0xFFF6EC);
    let soft = rgba(0xFFF6EC, 0xC9);
    let ink = rgb(0xA1171D);
    let tick = rgb(0xC23A32);
    let cx = x + FACE_X * s;
    let cy = y + FACE_Y * s;
    let radius = FACE_R * s;

    // Eleven ticks, the quarters longer and thicker. The art's calyx already
    // covers twelve, so no tick goes there.
    for index in 1..12 {
        let quarter = index % 3 == 0;
        let deg = index as f32 * 30.0 - 90.0;
        let (sin, cos) = deg.to_radians().sin_cos();
        // The ring sits well inside the cream, under the leaves at twelve.
        let out = radius * if quarter { 0.655 } else { 0.635 };
        let inside = radius * if quarter { 0.47 } else { 0.50 };
        let thick = if quarter { 14.0 * s } else { 8.0 * s };
        let (x1, y1) = (cx + cos * out, cy + sin * out);
        let (x2, y2) = (cx + cos * inside, cy + sin * inside);
        p.line(x1, y1, x2, y2, thick, tick);
        p.circle(x1, y1, thick / 2.0, tick);
        p.circle(x2, y2, thick / 2.0, tick);
    }

    // The hour hand stays at twelve; the minute hand is the time left, at its
    // minute mark, so it walks back to twelve as the phase ends.
    let hour = radius * 0.42;
    p.line(cx, cy, cx, cy - hour, 26.0 * s, ink);
    p.circle(cx, cy - hour, 13.0 * s, ink);
    let deg = face.seconds as f32 / 10.0;
    let (msin, mcos) = (deg - 90.0).to_radians().sin_cos();
    let minute = radius * 0.66;
    let (mx, my) = (cx + mcos * minute, cy + msin * minute);
    p.line(cx, cy, mx, my, 24.0 * s, ink);
    p.circle(mx, my, 12.0 * s, ink);
    p.circle(cx, cy, 28.0 * s, rgb(0xE32219));
    p.circle(cx, cy, 17.0 * s, rgb(0xF4302A));

    // The labels on the red, left of the fruit. The clock takes the widest size
    // that still clears the fruit's edge at the height of its lowest row, so a
    // longer time never runs into the cream.
    p.text(&face.line, r.x + 2.0, r.y + 24.0 * u, 30.0 * u, Weight::Regular, soft);
    let want = 96.0 * u;
    let clock_top = r.y + 58.0 * u;
    let reach = radius * radius - (clock_top + want - cy) * (clock_top + want - cy);
    let room = (cx - reach.max(0.0).sqrt() - (r.x + 2.0) - 12.0 * u).max(40.0 * u);
    let measured = p.measure(&face.clock, want, Weight::Regular);
    let clock_size = if measured > room { (want * room / measured).max(40.0 * u) } else { want };
    let clock_top = clock_top + want - clock_size;
    p.text(&face.clock, r.x + 2.0, clock_top, clock_size, Weight::Regular, cream);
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
    // The art covers the page's own top bar, so its title, the hour and the
    // battery are put back on the red, laid out as the bar lays them out.
    let density = p.theme.density;
    let headline = p.theme.text(Type::Headline);
    let mid = density.top_bar * 0.5;
    p.text_mid(&face.title, density.margin, mid, headline.size, headline.weight, cream);
    let mut x = p.w - density.margin;
    if let Some(battery) = &face.status.battery {
        let h = 18.0;
        x -= h * 2.0 + 6.0;
        let tint = if battery.charging || battery.percent > 15 { cream } else { rgb(0xFFC7BC) };
        rayui::icons::battery(p, x, mid, h, battery.percent, battery.charging, cream, tint);
        let label = format!("{}%", battery.percent);
        x -= p.measure(&label, 22.0, Weight::Regular) + 10.0;
        p.text_mid(&label, x, mid, 22.0, Weight::Regular, soft);
        x -= 24.0;
    }
    let hour = face.status.time_text();
    x -= p.measure(&hour, 28.0, Weight::Display);
    p.text_mid(&hour, x, mid, 28.0, Weight::Display, cream);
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
