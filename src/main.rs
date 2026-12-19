//! Pocket Tomato: a pomodoro timer for the Gizlet OS handheld. One big
//! countdown, A starts and pauses, B leaves, and today's finished sessions,
//! the lengths the player chose and the last month of days live in the
//! profile's save folder.

mod chime;
mod glyphs;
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
use raylib_sys::Color;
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
    /// Switches between the day and the night.
    Skin,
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
    /// Whether the timer wears the night skin.
    night: bool,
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
        let saved_night = saved.night || std::env::var("POMODORO_NIGHT").is_ok_and(|v| v == "1");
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
            night: saved_night,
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
        let u = width / 1024.0;

        let face = Face {
            title: self.lang.title().to_string(),
            status: self.status.clone(),
            line: self.face_line(),
            notice: timer.finished.is_some(),
            clock: timer.clock(),
            tally: lang.today(timer.today),
            seconds: timer.display_seconds() as u32,
            cycle: timer.cycle,
            rounds: timer.settings.rounds,
            skin: skin_of(self.night),
            night: self.night,
            labels: [
                lang.main_action(timer.running).to_string(),
                lang.skip().to_string(),
                lang.reset().to_string(),
                lang.settings().to_string(),
                lang.stats().to_string(),
            ],
        };
        let art = custom(move |p, r, _| draw_face(p, r, &face)).fill();

        // Five capsules on the red, at the mocks' place and size: the first one
        // filled with the cream and lettered in the page's red, the other four
        // outlined, their lettering painted into the art so it can carry the
        // mocks' faded cream.
        let label = TextStyle::new(BUTTON_TEXT * u, Weight::Regular);
        let button = |text: &str| {
            button(text)
                .text_style(label)
                .width(Size::Fixed(BUTTON_W * u))
                .height(Size::Fixed(BUTTON_H * u))
        };
        // The column starts at the mocks' first capsule; the body already sits
        // below the page's top bar and its own padding.
        let top = BUTTON_TOP * u - self.theme().density.top_bar - 4.0;
        // Five empty capsules: the cream one and every label are painted into
        // the art, so all five are lettered at the mocks' size and colour.
        // The day and night switch, lettered into the art like the capsules.
        let switch = button("")
            .button_style(ButtonStyle::Text)
            .width(Size::Fixed(SWITCH_W * u))
            .height(Size::Fixed(SWITCH_H * u))
            .on_press(Msg::Skin);
        // X swaps the light wherever the focus is, so every focusable on the page
        // carries it; Y opens the settings from anywhere.
        let lights = lang.lights();
        let buttons = column([
            // The filled capsule's rim and lettering are the art's alone.
            button("")
                .button_style(ButtonStyle::Text)
                .autofocus()
                .on_press(Msg::Toggle)
                .on_secondary(Msg::Skin, lights),
            button("").button_style(ButtonStyle::Outlined).on_press(Msg::Skip).on_secondary(Msg::Skin, lights),
            button("").button_style(ButtonStyle::Outlined).on_press(Msg::Reset).on_secondary(Msg::Skin, lights),
            button("")
                .button_style(ButtonStyle::Outlined)
                .on_press(Msg::OpenLengths)
                .on_secondary(Msg::Skin, lights),
            button("").button_style(ButtonStyle::Outlined).on_press(Msg::OpenWeek).on_secondary(Msg::Skin, lights),
            row([switch.on_secondary(Msg::Skin, lights)]).justify(Justify::End).fill_width(),
        ])
        .gap(BUTTON_GAP * u)
        .width(Size::Fixed(BUTTON_W * u))
        .fill_height()
        .justify(Justify::Start)
        .padding(Insets { top, ..Insets::ZERO });

        let side = row([buttons]).justify(Justify::End).fill();

        stack([art, side]).fill().on_tertiary(Msg::OpenLengths, lang.settings()).into()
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
        let k = viewport().0 / 1024.0;
        let week = self.week();
        let total: u32 = week.iter().map(|(count, _)| *count).sum();
        let best = week.iter().map(|(count, _)| *count).max().unwrap_or(0);
        let bars: Vec<(String, u32)> =
            week.iter().map(|(count, weekday)| (lang.weekday(*weekday).to_string(), *count)).collect();
        let has_any = week.iter().any(|(count, _)| *count > 0);

        let chart = custom(move |p, r, _| {
            let c = p.colors();
            let label_h = PAGE_TEXT * 1.3 * k;
            let top = r.y + PAGE_TEXT * 0.9 * k;
            let bottom = r.y + r.h - label_h;
            let area = (bottom - top).max(1.0);
            let max = bars.iter().map(|(_, n)| *n).max().unwrap_or(0).max(1) as f32;
            let slot = r.w / bars.len() as f32;
            let bar_w = (slot * 0.5).min(44.0 * k);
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
                    p.text_center(
                        &count.to_string(),
                        cx,
                        bottom - h - PAGE_TEXT * 0.55 * k,
                        PAGE_TEXT * k,
                        Weight::Bold,
                        c.on_surface,
                    );
                }
                p.text_center(
                    label,
                    cx,
                    bottom + label_h / 2.0,
                    PAGE_TEXT * k,
                    Weight::Regular,
                    if today { c.primary_bright } else { c.on_surface_variant },
                );
            }
        })
        .fill_width()
        .height(Size::Fixed(250.0 * k));

        let totals = row([
            text(lang.week_total(total)).style(Type::Caption).role(Role::OnSurfaceVariant),
            text(lang.week_best(best)).style(Type::Caption).role(Role::OnSurfaceVariant),
        ])
        .gap(22.0 * k)
        .justify(Justify::Center);
        // The heading keeps the line over the week's two totals: "近 7 天" first,
        // then what it adds up to.
        let heading =
            column([text(lang.week_title()).style(Type::Headline), totals]).gap(4.0 * k).center();

        let mut lines = column([heading, chart]).gap(14.0 * k).center().fill_width();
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
            let k = viewport().0 / 1024.0;
            let mut theme = Theme::with_colors(ColorScheme::dark().with_primary(rgb(0xc0453b)));
            // The settings and stats pages write nothing smaller than the timer's
            // tally, which is PAGE_TEXT at the mocks' 1024: the same size the
            // countdown's page gives "今天已完成 n 个".
            theme.typography.headline = TextStyle::new(PAGE_TITLE * k, Weight::Display);
            theme.typography.title = TextStyle::new(PAGE_TITLE * 0.9 * k, Weight::Display);
            theme.typography.body = TextStyle::new(PAGE_TEXT * k, Weight::Regular);
            theme.typography.body_strong = TextStyle::new(PAGE_TEXT * k, Weight::Bold);
            theme.typography.label = TextStyle::new(PAGE_TEXT * k, Weight::Regular);
            theme.typography.caption = TextStyle::new(PAGE_TEXT * k, Weight::Regular);
            return theme;
        }
        let skin = skin_of(self.night);
        let mut colors = ColorScheme::dark();
        colors.background_top = skin.page;
        colors.background_bottom = skin.page;
        colors.surface = if self.night { rgb(0x2A0C08) } else { rgb(0xC53F32) };
        colors.surface_variant = skin.page;
        colors.outline = RIM;
        // The hint bar writes in on_surface: red reads on cream and on black.
        colors.on_surface = skin.ink;
        colors.on_surface_variant = skin.ink;
        colors.faint = skin.ink;
        colors.primary = skin.pill;
        colors.primary_bright = rgb(0xFFFFFF);
        colors.on_primary = skin.pill_ink;
        colors.success = skin.ink;
        let mut theme = Theme::with_colors(colors);
        // The capsules' lettering, as the mocks set it.
        theme.typography.label =
            TextStyle::new(BUTTON_TEXT * viewport().0 / 1024.0, Weight::Regular);
        theme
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
        let mut page = if self.screen == Screen::Timer {
            // The tomato art carries the bar's title, hour and battery itself.
            page("").no_status()
        } else {
            page(title)
        }
        .body(body)
        .on_back(back);
        if self.screen == Screen::Timer {
            // The capsules sit at the mocks' right margin, 60 of 1024.
            page = page.margin(60.0 * viewport().0 / 1024.0);
        }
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
            Msg::Skin => {
                self.night = !self.night;
                self.saved.night = self.night;
                let _ = store::save(&self.saved);
            }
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

/// The skin the timer wears. The two differ only in the art behind the dial and
/// in which way the switch at the bottom right stands; every measurement is the
/// drawings' own.
#[derive(Clone, Copy)]
struct Skin {
    art: &'static ImageSource,
    /// The page: cream by day, black by night.
    page: Color,
    /// The title, the hour and the battery.
    header: Color,
    /// The phase line, the outlined capsules' edges and lettering.
    phase: Color,
    /// The countdown, the version line, today's tally and the dots.
    ink: Color,
    /// The twelve marks and the hub.
    mark: Color,
    /// Both hands.
    hand: Color,
    /// The wash between the hands: white, faintly.
    wash: Color,
    /// The filled capsule and the switch's track.
    pill: Color,
    /// Its lettering.
    pill_ink: Color,
    /// The battery's low-charge tint.
    icon: Color,
}

/// The day: a cream page around a red fruit, red lettering.
const DAY: Skin = Skin {
    art: &DAY_ART,
    page: rgb(0xFEF4DA),
    header: rgb(0xC53F31),
    phase: rgb(0xC53F31),
    ink: rgb(0xC53F31),
    mark: rgb(0xFFFFFF),
    hand: rgb(0xFEF4DA),
    wash: rgba(0xFFFFFF, 0x30),
    pill: rgb(0xC53F32),
    pill_ink: rgb(0xFEF4DB),
    icon: rgb(0xFAB0A7),
};
/// The capsules' rims: the red, a third of the way up.
const RIM: Color = rgba(0xC53F31, 0x4D);

/// The night: a black page around a darker fruit, the same red lettering.
const NIGHT: Skin = Skin {
    art: &NIGHT_ART,
    page: rgb(0x000000),
    header: rgb(0xC53F31),
    phase: rgb(0xC53F31),
    ink: rgb(0xC53F31),
    mark: rgb(0xFFFFFF),
    hand: rgb(0xFEF4DA),
    wash: rgba(0xFFFFFF, 0x30),
    pill: rgb(0xC53F32),
    pill_ink: rgb(0xFEF4DB),
    icon: rgb(0xFAB0A7),
};

/// The skin the timer wears.
fn skin_of(night: bool) -> Skin {
    if night { NIGHT } else { DAY }
}

/// The two tomatoes, kept in the program so a package never has to find an
/// asset file.
static DAY_ART: ImageSource =
    ImageSource::bytes("tomato-day", include_bytes!("../assets/background_daytime.png"));
static NIGHT_ART: ImageSource =
    ImageSource::bytes("tomato-night", include_bytes!("../assets/background_night.png"));
/// The switch as the drawings cut it: the day page shows the moon side, the
/// night page the sun.
static SWITCH_DAY: ImageSource =
    ImageSource::bytes("switch-day", include_bytes!("../assets/switch_moon.png"));
static SWITCH_NIGHT: ImageSource =
    ImageSource::bytes("switch-night", include_bytes!("../assets/switch_sun.png"));

/// What the timer face shows, gathered once a frame.
struct Face {
    /// The page's own header, drawn over the art as the art covers it.
    title: String,
    status: Status,
    line: String,
    /// True when the line is the notice for a phase that just ended, which is
    /// longer than the phase's own word and takes the wider slot above.
    notice: bool,
    clock: String,
    tally: String,
    /// Seconds left in the phase; the minute hand sits at their minute mark.
    seconds: u32,
    cycle: u8,
    rounds: u8,
    /// The capsules' lettering, painted into the art: the action, then the
    /// four that open and steer the day.
    labels: [String; 5],
    skin: Skin,
    night: bool,
}

// The mocks' 1024 × 768 measurements, in their own pixels: everything on the
// timer is placed from them, so the screen matches the drawings.

/// The clock's hub, its hands and the wash between them.
const HUB_X: f32 = 511.5;
const HUB_Y: f32 = 391.5;
const HUB_R: f32 = 20.0;
const HOUR_LEN: f32 = 132.0;
const HOUR_W: f32 = 26.0;
const MINUTE_LEN: f32 = 163.0;
const MINUTE_W: f32 = 20.5;
const SECTOR_R: f32 = 145.0;
/// The hub's shadow: how far it drops, how far it spreads past the hub, and its
/// colour at full strength.
const HUB_SHADOW_DROP: f32 = 3.0;
const HUB_SHADOW_SPREAD: f32 = 6.0;
const HUB_SHADOW: Color = rgba(0x7A1F16, 0x0D);

/// Where the labels sit, from the mocks' ink boxes.
const TITLE_X: f32 = 62.0;
const TITLE_CY: f32 = 48.5;
const TITLE_SIZE: f32 = 35.0;
const PHASE_X: f32 = 61.0;
const PHASE_CY: f32 = 171.5;
const PHASE_SIZE: f32 = 35.0;
/// The leaves' left edge at the phase line's height: the line stops before it.
const PHASE_ROOM: f32 = 445.0;
/// The notice is longer than the phase's own word, so it takes the line above,
/// where the fruit has not yet run out to the left of it.
const NOTICE_CY: f32 = 127.0;
const NOTICE_ROOM: f32 = 340.0;
/// The countdown's ink box, which its own typeface is placed on: left of the
/// fruit, its middle a little above the hub.
const CLOCK_X: f32 = 64.0;
const CLOCK_TOP: f32 = 351.0;
const CLOCK_SIZE: f32 = 76.0;
/// The mocks set the countdown a little tighter than the face's own spacing.
const CLOCK_SPACING: f32 = -0.005;
/// The build's mark, small above the tally.
const MARK: &str = concat!("V ", env!("CARGO_PKG_VERSION"), " @FBOO");
/// The build's mark, small under the tally.
const MARK_X: f32 = 63.0;
const MARK_TOP: f32 = 588.0;
const MARK_SIZE: f32 = 18.3;
const MARK_SPACING: f32 = 0.16;
const DOTS_X: f32 = 71.0;
const DOTS_Y: f32 = 666.5;
const DOT_GAP: f32 = 30.0;
const DOT_R: f32 = 5.0;
const TALLY_X: f32 = 61.0;
const TALLY_CY: f32 = 633.0;
const TALLY_SIZE: f32 = 35.0;
/// The settings and stats pages set nothing smaller than the tally above, and
/// their page title a size over it, both at the mocks' 1024.
const PAGE_TEXT: f32 = 35.0;
const PAGE_TITLE: f32 = 44.0;
/// The hour in the top right corner, right-aligned where the mocks end it.
const HOUR_RIGHT: f32 = 966.0;
const HOUR_CY: f32 = 48.5;
const HOUR_SIZE: f32 = 28.5;
/// The mocks set the hour a touch wider than the face's own spacing.
const HOUR_SPACING: f32 = 0.085;

/// The capsules on the right, from the mocks: 100 × 60 with 34 between.
const BUTTON_X: f32 = 864.0;
const BUTTON_TOP: f32 = 154.0;
const BUTTON_W: f32 = 100.0;
const BUTTON_H: f32 = 60.0;
const BUTTON_GAP: f32 = 34.25;
const BUTTON_TEXT: f32 = 50.0;

/// The day and night switch under the capsules.
const SWITCH_X: f32 = 883.0;
const SWITCH_Y: f32 = 627.0;
const SWITCH_W: f32 = 82.0;
const SWITCH_H: f32 = 36.0;

/// Paints the skin's art, the dial on it, and the labels: twelve marks, an hour
/// hand fixed at twelve and the minute hand at the minutes left, the wash
/// between them turning back towards twelve as the phase runs out.
fn draw_face(p: &mut Painter, _r: Rect, face: &Face) {
    // The mocks are drawn on 1024 × 768; every measurement below is in those
    // pixels and lands here through `at`, which keeps the picture centred when
    // the window is not 4:3.
    let (screen_w, screen_h) = viewport();
    let s = (screen_w / 1024.0).max(screen_h / 768.0);
    let ox = (screen_w - 1024.0 * s) / 2.0;
    let at = |x: f32, y: f32| (ox + x * s, y * s);
    let skin = &face.skin;

    let (ax, ay) = at(0.0, 0.0);
    let w = 1024.0 * s;
    let h = 768.0 * s;
    let key = Key::new(skin.art, w, h, p.scale * p.dpi, 0.0, 0, Fit::Fill);
    if let Some(tex) = p.images.get(&key) {
        p.texture(tex, ax, ay, w, h, rgb(0xffffff));
    }

    let (cx, cy) = at(HUB_X, HUB_Y);

    // The wash runs from twelve, clockwise, to the minute hand; a whole hour
    // closes it into a full disc, both ends meeting at twelve.
    let deg = (face.seconds as f32 / 10.0).min(360.0);
    if deg > 0.2 {
        let steps = (deg / 3.0).ceil() as i32;
        let far = SECTOR_R * s;
        for step in 0..steps {
            let a = deg * step as f32 / steps as f32;
            let b = deg * (step + 1) as f32 / steps as f32;
            let (s0, c0) = a.to_radians().sin_cos();
            let (s1, c1) = b.to_radians().sin_cos();
            p.triangle(
                (cx, cy),
                (cx + s0 * far, cy - c0 * far),
                (cx + s1 * far, cy - c1 * far),
                skin.wash,
            );
        }
    }

    // The hour hand stands at twelve for the whole phase; the minute hand is the
    // time left, so it walks back to twelve as the phase runs out.
    p.line(cx, cy, cx, cy - HOUR_LEN * s, HOUR_W * s, skin.hand);
    p.circle(cx, cy - HOUR_LEN * s, HOUR_W * s / 2.0, skin.hand);
    let (msin, mcos) = deg.to_radians().sin_cos();
    let (mx, my) = (cx + msin * MINUTE_LEN * s, cy - mcos * MINUTE_LEN * s);
    p.line(cx, cy, mx, my, MINUTE_W * s, skin.hand);
    p.circle(mx, my, MINUTE_W * s / 2.0, skin.hand);
    // The hub casts a soft dark-red shadow three pixels lower: ten discs, each
    // a twentieth of the shadow, thinning out to the rim.
    for step in 0..10 {
        p.circle(cx, cy + HUB_SHADOW_DROP * s, (HUB_R + HUB_SHADOW_SPREAD - step as f32) * s,
            HUB_SHADOW);
    }
    p.circle(cx, cy, HUB_R * s, skin.mark);

    // The labels on the page, left of the fruit.
    let (title_x, title_y) = at(TITLE_X, TITLE_CY);
    p.text_mid(&face.title, title_x, title_y, TITLE_SIZE * s, Weight::Regular, skin.header);

    // The phase line shrinks rather than run under the leaves.
    let (line_cy, line_room) =
        if face.notice { (NOTICE_CY, NOTICE_ROOM) } else { (PHASE_CY, PHASE_ROOM) };
    let (phase_x, phase_y) = at(PHASE_X, line_cy);
    let room = (at(line_room, 0.0).0 - phase_x - 3.0 * s).max(80.0 * s);
    let want = PHASE_SIZE * s;
    let measured = p.measure(&face.line, want, Weight::Regular);
    let phase_size = if measured > room { want * room / measured } else { want };
    p.text_mid(&face.line, phase_x, phase_y, phase_size, Weight::Regular, skin.phase);

    let (clock_x, clock_y) = at(CLOCK_X, CLOCK_TOP);
    glyphs::draw(p, &face.clock, clock_x, clock_y, CLOCK_SIZE * s, CLOCK_SPACING, skin.ink);

    // The build's mark, the tally and the set's dots, in that order.
    let (mark_x, mark_y) = at(MARK_X, MARK_TOP);
    // Drawn twice, a hair apart: the mocks set the mark a weight heavier than
    // the countdown's own face.
    glyphs::draw(p, MARK, mark_x, mark_y, MARK_SIZE * s, MARK_SPACING, skin.ink);
    glyphs::draw(p, MARK, mark_x + 0.45 * s, mark_y, MARK_SIZE * s, MARK_SPACING, skin.ink);
    let (tally_x, tally_y) = at(TALLY_X, TALLY_CY);
    p.text_mid(&face.tally, tally_x, tally_y, TALLY_SIZE * s, Weight::Regular, skin.ink);
    for index in 0..face.rounds {
        let (dx, dy) = at(DOTS_X + index as f32 * DOT_GAP, DOTS_Y);
        let filled = index < face.cycle;
        p.circle(dx, dy, DOT_R * s, rgba_ink(skin.ink, if filled { 0xFF } else { 0x4D }));
    }

    // The capsules: the first filled and lettered in the page's colour, the rest
    // outlined and lettered in the faded one.
    let (pill_x, pill_y) = at(BUTTON_X, BUTTON_TOP);
    p.rect(pill_x, pill_y, BUTTON_W * s, BUTTON_H * s, BUTTON_H * s / 2.0, skin.pill);
    for (index, label) in face.labels.iter().enumerate() {
        let (bx, by) = at(
            BUTTON_X + BUTTON_W / 2.0,
            BUTTON_TOP + index as f32 * (BUTTON_H + BUTTON_GAP) + BUTTON_H / 2.0,
        );
        let ink = if index == 0 { skin.pill_ink } else { skin.phase };
        p.text_center(label, bx, by, BUTTON_TEXT * s, Weight::Regular, ink);
    }

    draw_switch(p, face.night, s, at);

    // The art covers the page's own top bar, so the hour and the battery are put
    // back on it, right-aligned as the mocks have them.
    let (hour_right, hour_cy) = at(HOUR_RIGHT, HOUR_CY);
    let hour = face.status.time_text();
    let hour_w = glyphs::draw_right(p, &hour, hour_right, hour_cy, HOUR_SIZE * s, HOUR_SPACING, skin.header);
    if let Some(battery) = &face.status.battery {
        let height = 16.0 * s;
        let right = hour_right - hour_w - 16.0 * s;
        let tint = if battery.charging || battery.percent > 15 { skin.header } else { skin.icon };
        rayui::icons::battery(
            p,
            right - height * 2.0,
            hour_cy,
            height,
            battery.percent,
            battery.charging,
            skin.header,
            tint,
        );
    }
}

/// The day and night switch under the capsules: the drawings' own rim, divider,
/// knob and sun or moon, at their place and size.
fn draw_switch(p: &mut Painter, night: bool, s: f32, at: impl Fn(f32, f32) -> (f32, f32)) {
    let art = if night { &SWITCH_NIGHT } else { &SWITCH_DAY };
    let (x, y) = at(SWITCH_X, SWITCH_Y);
    let w = SWITCH_W * s;
    let h = SWITCH_H * s;
    let key = Key::new(art, w, h, p.scale * p.dpi, 0.0, 0, Fit::Fill);
    if let Some(tex) = p.images.get(&key) {
        p.texture(tex, x, y, w, h, rgb(0xffffff));
    }
}

/// The same colour at the given alpha.
fn rgba_ink(c: Color, a: u8) -> Color {
    rgba(((c.r as u32) << 16 | (c.g as u32) << 8 | c.b as u32) as u32, a)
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
