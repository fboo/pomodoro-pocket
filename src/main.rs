//! Pocket Tomato: a pomodoro timer for the Gizlet OS handheld. One big
//! countdown, A starts and pauses, B leaves, and today's finished sessions,
//! the lengths the player chose and the last month of days live in the
//! profile's save folder.

mod chime;
mod glyphs;
mod haptic;
mod i18n;
mod power;
mod settings;
mod store;
mod timer;

use chime::Chime;
use i18n::Lang;
use power::Lease;
use rayui::ffi;
use rayui::geom::{Insets, Rect};
use rayui::icons;
use std::cell::Cell;
use std::rc::Rc;
use rayui::images::{Fit, ImageSource, Key};
use rayui::paint::Painter;
use rayui::platform::input::Button;
use rayui::platform::status::Status;
use raylib_sys::Color;
use rayui::prelude::*;
use rayui::theme::{alpha, mix, rgb, rgba, ColorScheme, TextStyle, Theme};
use settings::{Field, Settings};
use timer::{Phase, Timer};

/// Which screen the app shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    Timer,
    Lengths,
    Week,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Msg {
    Toggle,
    Skip,
    Reset,
    AskLeave,
    Stay,
    Leave,
    OpenLengths,
    OpenWeek,
    /// Turn the fruit half a turn, the way the key pressed points.
    Flip(i8),
    BackToTimer,
    Adjust(Field, i8),
    /// A click on a settings row: the row decides left or right by the mouse.
    Step(Field),
    Defaults,
    /// Moves the digits on by a minute or a second while the timer stands still.
    Nudge(u64),
    /// Puts the digits back to 00:00 while the timer stands still.
    Zero,
    /// A bound key that only writes its word on the hint bar: the pad's own
    /// edge in `tick` does the work, so the framework's press must not.
    Hint,
    /// Switches between the day and the night.
    Skin,
    /// Opens or shuts the tuning sheet, which only a development build has.
    /// Moves one of the sheet's numbers: which row, and which way.
    TuneStep(u8, i8),
    /// Plays the swing again with the numbers as they now stand.
    TunePlay,
    /// Writes the numbers into the save folder and prints them for the source.
    TuneSave,
    TuneClose,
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
    /// The line under the countdown, shown for a few seconds after a phase ends.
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
    /// Where each settings row last drew its two arrows, so a click can tell
    /// them apart; filled by the paint, read by the click.
    arrows: [Rc<Cell<(f32, f32)>>; 4],
    /// The set whose long break has been started, so its reward line stays put
    /// away from the moment the set closed.
    break_started: Option<u32>,
    /// Counts the visits back to the timer: the page carries it as its key, so
    /// a return is a page the frame has not seen and the focus starts afresh on
    /// the action instead of the capsule that opened the screen left behind.
    visits: u64,
    /// Where the pad stood the last time the settings sheet was left, as the
    /// row that held it: entering the sheet puts the focus back there. The rows
    /// write it whenever one of them draws with the focus, so leaving needs no
    /// extra word from the frame.
    settings_focus: Rc<Cell<usize>>,
    /// How many times the sheet's walk has come round one of its ends. It keys
    /// the sheet, so the page is built anew when the walk steps off the last row
    /// onto the first, or off the first onto the last, and the focus starts on
    /// the row the step names.
    sheet_round: u64,
    /// The turn of the fruit: how far it has gone and where it is going, in
    /// radians, half a turn for each press of left or right.
    flip: f32,
    flip_to: f32,
    /// How far each switch's knob has slid, 0 for off and 1 for on, eased by
    /// the app itself since the two halves are drawn by hand.
    chime_t: f32,
    flip_t: f32,
    /// Whether the greeting turn is still to be played: the first page stands
    /// with the fruit's back to the player, holds it, then turns it round.
    greet: bool,
    /// When that hold ends. It is counted from the first frame the page draws,
    /// not from the start of the process, so the player sees the back even when
    /// the window takes a moment to come up.
    flip_at: Option<f64>,
    /// Which of the capsules drew the focus last: 0–3 for the four beside the
    /// action, 4 the light switch, −1 for anything else — the action, a key that
    /// has just landed, a page that is not the timer. The page's painters write
    /// their place as they draw and keys clear it, so a value here on a frame
    /// with no input says the focus rested on that capsule when the page was last
    /// drawn, which is how the tick finds it parked away from the action.
    spot: Rc<Cell<i8>>,
    /// The spot the focus was last found parked in, and when: the timer that
    /// brings it home starts over whenever the spot changes or a key lands.
    parked: Option<(i8, f64)>,
    /// When the page came home from another screen: the fruit leans and straightens
    /// itself over the next half second, so it does not stand askew on the return.
    sway: Option<f64>,
    /// The lean the fruit stands at this frame, in radians, from the sway.
    tilt: f32,
    /// The lean a press of left or right gives the fruit, in radians, and when
    /// that lean began and which way it went.
    poke: Option<(f64, f32)>,
    poke_tilt: f32,
    /// Which way the stick is pushed this frame: −1 left, 1 right, 0 in the
    /// middle. A push turns the fruit half a turn and keeps turning it while the
    /// stick stays out, so the pad's own arrows no longer turn it at all.
    stick: i8,
    /// Whether a push still has the fruit going: set by the push, cleared when
    /// the stick comes back to the middle, which squares the fruit up.
    spin: bool,
    /// Whether the held buzz is running with that turn, so the motor is asked
    /// once at the start of a long push and once at its end, not every frame.
    spin_buzz: bool,
    /// How far the page's own furniture — the countdown, the words, the
    /// capsules, the hint bar — has come in from the greeting: 0 while the fruit
    /// turns on the bare page, 1 once the page is whole.
    reveal: f32,
    /// Whether the greeting still has the page to itself.
    intro: bool,
    /// When the page's furniture began to come in.
    reveal_at: Option<f64>,
    /// Frames still to draw after the page was rebuilt under the player's feet.
    settle: u8,
    /// The page has just brought the focus home and the framework's ring does not
    /// come back with the rebuilt page: the art rings the action itself until a
    /// key lands and the framework's own ring takes the turn.
    home_ring: bool,
    /// The numbers the swing is made of, which the tuning sheet moves.
    tune: Sway,
    /// Whether this build has the tuning sheet at all: only one made with
    /// `POMODORO_SWAY_TUNE` set does, so a shipped build never shows it.
    tune_gate: bool,
    /// Whether the sheet is open.
    tuning: bool,
    /// What the last save said, shown under the sheet's buttons.
    tune_note: Option<String>,
    /// A reader of the pad's own buttons. L3, X, Y and the arrows are not page
    /// keys: the page binds none of them, so the hint bar never names them.
    pad: Option<rayui::platform::input::Controls>,
    /// The pad's own buttons held a frame ago, in the order left, right, X, Y,
    /// L3, select, start, so a press acts once.
    keys: [bool; 7],
    /// The same for the minute and the second key, which step the digits while
    /// held: minutes first, then seconds.
    nudge_held: [f32; 2],
    nudge_next: [f32; 2],
    /// When Y opened the sheet off the pad, if it has not come up since: the
    /// page the press opens reads the same press as its own done key, which
    /// would shut the sheet again on the spot.
    sheet_key: Option<f64>,
    /// Whether the Launcher swaps A and B (`GIZLET_SWAP_AB`), as the framework
    /// reads it: the hand-lettered SELECT word has to letter A and B its way.
    swap_ab: bool,
    /// Which arrow is held now, left then right, in the order the page draws
    /// the two chevrons beside the action: the held one goes a shade deeper.
    turn: [bool; 2],
    /// Whether L3 was held a frame ago, so a press opens the sheet once.
    l3: bool,
    /// The face the timer last asked the fruit to show: true for the back, which
    /// a running break shows when the player has asked for it.
    face_back: bool,
    /// Whether this break has been started, so a break paused mid-way keeps the
    /// back it turned rather than coming round again.
    break_seen: bool,
    /// When the phase-end flash began, while it is still washing the page.
    flash: Option<f64>,
    /// How bright that flash is this frame, 0 to 1.
    flash_now: f32,
    /// The device's power socket: a running countdown holds the handheld awake
    /// through it, and stopping lets go, so it neither dims nor sleeps under the
    /// timer.
    power: Lease,
}

impl Pocket {
    fn new() -> Pocket {
        let saved = store::load();
        let mut timer = Timer::new(saved.today, saved.settings);
        // The set carries on across restarts, so the dots and the set line keep
        // their place instead of dropping back to the start.
        timer.cycle = saved.cycle.min(timer.settings.rounds);
        timer.sets = saved.sets;
        // Screenshots and scripted checks can open on a given moment:
        // POMODORO_DEMO="focus,754,3,2,1,focus,6" is phase, seconds left, today,
        // set position, running, the phase that just ended and the day's count.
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
                if let Some(sets) = parts.get(6).and_then(|v| v.parse::<u32>().ok()) {
                    timer.sets = sets;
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
        // The first page opens with the fruit's back to the player and turns it
        // right into the front, a once-only greeting. The demo and the shots ask
        // for a moment of their own, so they open on the front instead.
        let entrance = std::env::var("POMODORO_DEMO").is_err();
        // A tuning build opens the sheet on the swing's own numbers, or on the
        // ones the last run saved, so a session carries on where it stopped.
        let tune_gate = std::env::var_os("POMODORO_SWAY_TUNE").is_some();
        let tune = if tune_gate { Sway::load().unwrap_or_default() } else { Sway::default() };
        let chime_t = if timer.settings.chime { 1.0 } else { 0.0 };
        let flip_t = if timer.settings.flip_break { 1.0 } else { 0.0 };
        Pocket {
            saved,
            timer,
            lang: Lang::from_env(),
            screen,
            chime: Chime::new(),
            chime_t,
            flip_t,
            last_now: 0.0,
            last_day_check: 0.0,
            flip: if entrance { std::f32::consts::PI } else { 0.0 },
            flip_to: if entrance { std::f32::consts::PI } else { 0.0 },
            greet: entrance,
            flip_at: None,
            spot: Rc::new(Cell::new(-1)),
            parked: None,
            sway: None,
            tilt: 0.0,
            poke: None,
            poke_tilt: 0.0,
            stick: 0,
            spin: false,
            spin_buzz: false,
            reveal: if entrance { 0.0 } else { 1.0 },
            intro: entrance,
            reveal_at: None,
            settle: 0,
            home_ring: false,
            tune,
            tune_gate,
            tuning: false,
            tune_note: None,
            face_back: false,
            break_seen: false,
            flash: None,
            flash_now: 0.0,
            power: Lease::new(),
            pad: Some(rayui::platform::input::Controls::new(false)),
            keys: [false; 7],
            nudge_held: [0.0; 2],
            nudge_next: [0.0; 2],
            sheet_key: None,
            swap_ab: rayui::platform::input::Controls::default().swap_ab,
            turn: [false; 2],
            l3: false,
            status: Status::read(0),
            status_at: 0,
            toast: None,
            toast_since: 0.0,
            last_finished: None,
            confirm_leave: false,
            night: saved_night,
            break_started: None,
            visits: 0,
            settings_focus: Rc::new(Cell::new(0)),
            sheet_round: 0,
            arrows: [
                Rc::new(Cell::new((0.0, 0.0))),
                Rc::new(Cell::new((0.0, 0.0))),
                Rc::new(Cell::new((0.0, 0.0))),
                Rc::new(Cell::new((0.0, 0.0))),
            ],
        }
    }

    /// The kick a press of left or right gets: the fruit leans ten degrees the
    /// way the key points and the controller's motor gives one light buzz, half a
    /// second.
    fn poke_off(&mut self, dir: f32, cx: &mut Cx) {
        self.poke = Some((cx.now, dir));
        self.poke_tilt = poke_angle(0.0, dir, &self.tune);
        // The motor the kernel offers first — the handheld's own. Where the
        // kernel has none, the pad raylib has open is asked instead: a build
        // linked against a raylib that implements vibration (Gizlet's handheld
        // runtime builds its own libraylib.so) buzzes from there.
        if !haptic::buzz(BUZZ_FOR) {
            buzz_pad(BUZZ_FOR);
        }
    }

    /// Writes the tally, the set's place, the lengths and the history into the
    /// save file.
    fn persist(&mut self) {
        let settings = self.timer.settings;
        let unchanged = self.timer.today == self.saved.today
            && self.timer.sets == self.saved.sets
            && settings == self.saved.settings
            && self.timer.cycle == self.saved.cycle;
        if unchanged {
            return;
        }
        self.saved.today = self.timer.today;
        self.saved.sets = self.timer.sets;
        self.saved.settings = settings;
        self.saved.cycle = self.timer.cycle;
        self.saved.record_today();
        let _ = store::save(&self.saved);
    }

    /// The week on the statistics page, Sunday first, each day with the sets it
    /// finished, the sessions it took, and its weekday as 0–6 (Monday as 0).
    fn week(&self) -> Vec<(u32, u32, u8)> {
        self.saved
            .this_week()
            .into_iter()
            .map(|day| (day.sets, day.focus, store::weekday(&day.key).unwrap_or(0)))
            .collect()
    }

    /// The line above the digits once a phase has ended.
    fn notice_line(&self) -> String {
        let lang = self.lang;
        let timer = &self.timer;
        match timer.finished {
            Some(Phase::Focus) if timer.phase == Phase::LongBreak => lang.set_closed().into(),
            Some(Phase::Focus) => lang.did_focus().into(),
            Some(_) => lang.did_break().into(),
            None => String::new(),
        }
    }

    fn timer_page(&self) -> Element<Msg> {
        let lang = self.lang;
        let timer = &self.timer;
        let (width, _) = viewport();
        let u = width / 1024.0;

        // Only a running long break writes over the icon; a short break and both
        // countdowns leave the line empty, and a phase that just ended puts its
        // notice there instead.
        let hint = match (timer.finished, timer.phase) {
            (None, Phase::LongBreak) => Some(lang.long_break().to_string()),
            _ => None,
        };
        let face = Face {
            title: self.lang.title().to_string(),
            status: self.status.clone(),
            phase: lang.phase(timer.phase).to_string(),
            hint,
            notice: timer.finished.map(|_| self.notice_line()),
            won: (timer.phase == Phase::LongBreak
                && !timer.running
                && self.break_started != Some(timer.sets))
                .then(|| lang.set_won(timer.sets)),
            clock: timer.clock(),
            seconds: timer.display_seconds() as u32,
            cycle: timer.cycle,
            rounds: timer.settings.rounds,
            icon: if timer.phase == Phase::Focus { &ICON_FOCUS } else { &ICON_BREAK },
            skin: skin_of(self.night),
            action: lang.main_action(timer.running).to_string(),
            flip: self.flip,
            turn: self.turn,
            tilt: self.tilt,
            poke: self.poke_tilt,
            reveal: self.reveal,
            home_ring: self.home_ring && !self.confirm_leave,
            flash: self.flash_now,
        };
        let spot = self.spot.clone();
        let art = custom(move |p, r, _| draw_face(p, r, &face)).fill();

        // Five capsules on the right, at the mocks' place and size: the two that
        // steer the day, the action itself — wider, taller and filled — then the
        // two that open the other screens. The four beside the action carry the
        // drawings' own cut of themselves — rim and icon in one file — and spell
        // their name to the left of it while the focus is on them; the action is
        // the mocks' filled capsule, lettered into the art.
        let label = TextStyle::new(BUTTON_TEXT * u, Weight::Regular);
        // The column starts at the mocks' first capsule; the body already sits
        // below the page's top bar and its own padding.
        let top = CAPSULE_TOP * u - self.theme().density.top_bar - 4.0;
        let ink = skin_of(self.night).ink;
        let reveal = self.reveal;
        // SELECT, START and X step the digits while the timer stands still. The
        // pad's own edges do the stepping in `tick`; the two keys the framework
        // can bind are bound to a message that says nothing, so that their
        // words stand on the hint bar. SELECT has no binding of rayui's own and
        // is lettered there by hand.
        let still = !timer.running;
        let second = |el: Element<Msg>| if still { el.on_secondary(Msg::Hint, lang.zero_digits()) } else { el };
        let capsule = |rest: &'static ImageSource,
                       lit: &'static ImageSource,
                       name: &str,
                       msg: Msg,
                       place: i8| {
            let name = name.to_string();
            let spot = spot.clone();
            second(
                custom(move |p, r, s| {
                    if s.focused {
                        spot.set(place);
                    }
                    let keep = p.opacity;
                    p.opacity = keep * reveal;
                    draw_capsule(p, r, s, rest, lit, &name, ink);
                    p.opacity = keep;
                })
                .width(Size::Fixed(CAPSULE_W * u))
                .height(Size::Fixed(CAPSULE_H * u))
                .on_press(msg),
            )
        };
        // The day and night switch under the capsules, the drawings' own moon on
        // the day page and sun on the night one, turned red by the focus.
        let (switch_art, switch_lit) =
            if self.night { (&SWITCH_NIGHT, &SWITCH_NIGHT_LIT) } else { (&SWITCH_DAY, &SWITCH_DAY_LIT) };
        let spot_switch = spot.clone();
        let switch = second(
            custom(move |p, r, s| {
                if s.focused {
                    spot_switch.set(4);
                }
                let keep = p.opacity;
                p.opacity = keep * reveal;
                draw_icon(p, r, s, switch_art, switch_lit);
                p.opacity = keep;
            })
            .width(Size::Fixed(SWITCH_W * u))
            .height(Size::Fixed(SWITCH_H * u))
            .on_press(Msg::Skin),
        );
        let capsules = column([
            capsule(&RESET_ART, &RESET_LIT, lang.reset(), Msg::Reset, 0),
            capsule(&SKIP_ART, &SKIP_LIT, lang.skip(), Msg::Skip, 1),
            // The action is the framework's filled capsule: its own rim, ring
            // and lettering, so it can hold the focus and read on both skins.
            second(
                button("")
                    .text_style(label)
                    .button_style(ButtonStyle::Text)
                    .width(Size::Fixed(ACTION_W * u))
                    .height(Size::Fixed(ACTION_H * u))
                    .autofocus()
                    .on_press(Msg::Toggle),
            ),
            capsule(&COG_ART, &COG_LIT, lang.settings(), Msg::OpenLengths, 2),
            capsule(&STATS_ART, &STATS_LIT, lang.stats(), Msg::OpenWeek, 3),
        ])
        .gap(CAPSULE_GAP * u)
        .width(Size::Fixed(ACTION_W * u))
        .align(Align::End)
        .justify(Justify::Start);

        // The switch sits under the capsules, on the middle of their column.
        let switch_row = row([switch])
            .justify(Justify::End)
            .width(Size::Fixed(ACTION_W * u))
            .padding(Insets { right: SWITCH_INSET * u, ..Insets::ZERO });

        let side = column([capsules, switch_row])
            .gap(SWITCH_GAP * u)
            .width(Size::Fixed(ACTION_W * u))
            .align(Align::Center)
            .justify(Justify::Start)
            .fill_height()
            .padding(Insets { top, ..Insets::ZERO });

        let side = row([side]).justify(Justify::End).fill();

        // X is bound on each capsule above, since the bar asks only the focused
        // element for it. START, SELECT, Y and the arrows stay off the pad's
        // bindings: they are read in `tick`.
        stack([art, side]).fill().into()
    }

    /// The index of a settings row's arrow record.
    /// The place each row holds in the sheet, in the order the pad walks it:
    /// the four numbers, the two switches, then the two buttons.
    fn focus_index(field: Field) -> usize {
        match field {
            Field::Focus => 0,
            Field::Short => 1,
            Field::Long => 2,
            Field::Rounds => 3,
            Field::Chime => 4,
            Field::Flip => 5,
        }
    }

    fn arrows_of(field: Field) -> Option<usize> {
        match field {
            Field::Focus => Some(0),
            Field::Short => Some(1),
            Field::Long => Some(2),
            Field::Rounds => Some(3),
            Field::Chime | Field::Flip => None,
        }
    }

    /// A settings row a pointer can step both ways: the value sits between two
    /// arrows, and a click on either one moves the value that way, while the
    /// row itself keeps the frame's left and right for the pad. `lift` holds the
    /// row's rectangle back from its drawing by that many pixels, so a phantom
    /// row can stand over it and the walk up out of it has somewhere to land;
    /// the drawing keeps the lines the design draws.
    fn value_row(
        &self,
        label: String,
        value: String,
        field: Field,
        slot: Rc<Vec<String>>,
        u: f32,
        extra: f32,
        lift: f32,
    ) -> Element<Msg> {
        let arrows = self.arrows[Self::arrows_of(field).unwrap_or(0)].clone();
        let lang = self.lang;
        let mark = self.settings_focus.clone();
        let idx = Self::focus_index(field);
        custom(move |p, r, s| {
            if s.focused {
                mark.set(idx);
            }
            let drawn = Rect::new(r.x, r.y - lift * u, r.w, r.h + (extra + lift) * u);
            draw_value_row(p, drawn, &label, &value, &slot, &arrows, s)
        })
        .height(Size::Fixed((66.0 - extra - lift) * u))
            .fill_width()
            .on_adjust(move |d| Msg::Adjust(field, d))
            .on_press(Msg::Step(field))
            .on_secondary(Msg::Defaults, lang.defaults())
            .on_menu(Msg::BackToTimer, lang.done())
    }

    /// The swing's numbers as a column of rows, standing where the capsules
    /// stand while the sheet is open: left and right move the focused row's
    /// number and the swing plays again to show what it does, 保存 writes the
    /// numbers into the save folder, 关闭 puts the capsules back. Only a build
    /// made with `POMODORO_SWAY_TUNE` set ever draws it.
    fn tune_side(&self, u: f32) -> Element<Msg> {
        let mut rows: Vec<Element<Msg>> = Vec::new();
        for i in 0..5u8 {
            let label = TUNE_LABELS[i as usize].to_string();
            let value = self.tune.text(i);
            let share = self.tune.share(i);
            let mut line = custom(move |p, r, st| draw_tune_row(p, r, &label, &value, share, st))
                .height(Size::Fixed(54.0 * u))
                .fill_width()
                .on_adjust(move |d| Msg::TuneStep(i, d))
                .on_press(Msg::TunePlay);
            if i == 0 {
                line = line.autofocus();
            }
            rows.push(line);
        }
        if let Some(note) = &self.tune_note {
            let note = note.clone();
            rows.push(
                custom(move |p, r, _| {
                    let body = p.theme.text(Type::Caption);
                    p.text_mid(&note, r.x + 6.0, r.cy(), body.size, body.weight, rgb(0xC53F31));
                })
                .height(Size::Fixed(28.0 * u))
                .fill_width(),
            );
        }
        rows.push(
            row([
                button("重放").button_style(ButtonStyle::Tonal).on_press(Msg::TunePlay),
                button("保存").button_style(ButtonStyle::Filled).on_press(Msg::TuneSave),
                button("关闭").button_style(ButtonStyle::Filled).on_press(Msg::TuneClose),
            ])
            .gap(8.0 * u)
            .justify(Justify::End)
            .fill_width(),
        );
        let inner = column(rows).gap(6.0 * u).fill_width();
        // Against the right edge, so the tomato stays in sight while a number
        // is moved and the swing plays again.
        // The sheet is white at half strength, so the fruit and the page stay
        // readable through it while a number is moved.
        let sheet = card(inner)
            .width(Size::Fixed(372.0 * u))
            .pad(16.0)
            .color(alpha(rgb(0xFFFFFF), 0.5));
        // Y keeps the numbers without walking the focus down to the buttons; the
        // replay sits on its own button, as a number moved replays anyway.
        stack([sheet])
            .fill()
            .align(Align::End)
            .justify(Justify::Center)
            .padding(Insets::all(20.0))
            .on_tertiary(Msg::TuneSave, "保存")
            .modal()
    }

    /// One half of the switches' line: half a row with its label and its
    /// switch, the pair standing sixteen apart as the design draws them. The
    /// halves' rectangles touch, because the frame finds the pad's way by
    /// rectangles alone and a gap counted across would outweigh the step down
    /// to the second half; so the sixteen are taken by the highlight's own
    /// inset, and the right half's rectangle runs two pixels longer at the
    /// bottom — both are drawn from the line's top, so the step stays out of
    /// sight. The line then stands a little clear of the buttons, so Down
    /// reaches the second half before it reaches them.
    fn switch_half(
        &self,
        label: &str,
        t: f32,
        field: Field,
        u: f32,
        right: bool,
    ) -> Element<Msg> {
        let lang = self.lang;
        let text = label.to_string();
        let mark = self.settings_focus.clone();
        let idx = Self::focus_index(field);
        custom(move |p, r, s| {
            if s.focused {
                mark.set(idx);
            }
            let c = p.colors();
            let d = p.theme.density;
            let radius = p.theme.shape.medium;
            // The right half's rectangle stands two pixels lower than the left
            // one, so Up has a step back to it; what it draws stays on the line.
            let top = r.y - if right { 2.0 * u } else { 0.0 };
            let area = Rect::new(r.x, top, r.w, 54.0 * u);
            let mut block = area.grow(-7.0);
            // A pixel off the middle side, so the two highlights stand sixteen
            // apart and not fourteen.
            block.w -= 1.0;
            if right {
                block.x += 1.0;
            }
            if s.focused {
                p.rect(block.x, block.y, block.w, block.h, radius, c.surface_variant);
                p.focus_ring(block.x, block.y, block.w, block.h, radius, s.pop);
            } else if s.hovered || s.pressed {
                let a = if s.pressed { 1.0 } else { 0.7 };
                p.rect(block.x, block.y, block.w, block.h, radius, alpha(c.surface_variant, a));
            } else {
                // The rule runs out to the middle on each half, leaving the
                // sixteen between them open, as the design draws it.
                let (dx, dw) = if right {
                    (area.x, area.w - d.padding)
                } else {
                    (area.x + d.padding, area.w - d.padding)
                };
                p.rect(dx, area.bottom() - 1.0, dw.max(0.0), 1.0, 0.0, alpha(c.outline, 0.6));
            }
            let cy = area.cy();
            let (w, h) = (60.0 * u, 34.0 * u);
            let gap = 52.0 * u;
            let lx = area.x + d.padding;
            let body = p.theme.text(Type::Body);
            // Each half's label and switch hug the outside end of the line: the
            // left pair from the left edge, the right pair from the right one,
            // as the design draws them.
            let text_w = p.measure(&text, body.size, body.weight);
            let track_x = if right {
                area.right() - d.padding - w
            } else {
                (lx + text_w + gap).min(area.right() - d.padding - w)
            };
            let room = if right { track_x - gap } else { track_x - 12.0 };
            let label_w = (room - lx).max(40.0);
            let label = p.fit(&text, label_w, body.size, body.weight);
            if right {
                p.text_right(&label, track_x - gap, cy, body.size, body.weight, c.on_surface);
            } else {
                p.text_mid(&label, lx, cy, body.size, body.weight, c.on_surface);
            }
            let off = mix(c.outline, c.on_surface_variant, 0.35);
            p.rect(track_x, cy - h / 2.0, w, h, h / 2.0, mix(off, c.primary, t));
            p.circle(track_x + h / 2.0 + (w - h) * t, cy, h / 2.0 - 4.0 * u, rgb(0xffffff));
        })
        .height(Size::Fixed(54.0 * u))
        .width(Size::Fill(1.0))
        .on_press(Msg::Adjust(field, 1))
        .on_secondary(Msg::Defaults, lang.defaults())
        .on_menu(Msg::BackToTimer, lang.done())
    }

    /// One half of the buttons' line: the pill, outlined or filled, hugging
    /// the outside end of the half. The half's own rectangle is what the pad
    /// walks on; the pill keeps the ring, so the focus shows on the button
    /// itself as it always has.
    fn button_half(
        &self,
        label: &str,
        filled: bool,
        msg: Msg,
        u: f32,
        right: bool,
        idx: usize,
    ) -> Element<Msg> {
        let lang = self.lang;
        let text = label.to_string();
        let mark = self.settings_focus.clone();
        custom(move |p, r, s| {
            if s.focused {
                mark.set(idx);
            }
            let c = p.colors();
            let d = p.theme.density;
            // The right button's rectangle drops the two pixels that give Up a
            // step back to the left one; the pill it draws stays on the line.
            let top = r.y - if right { 2.0 * u } else { 0.0 };
            let cy = top + 27.0 * u;
            let style = p.theme.text(Type::Label);
            let w = (p.measure(&text, style.size, style.weight) + d.padding * 2.0)
                .max(d.control_height * 1.6)
                .min((PAIR_W * u - d.padding * 2.0).max(0.0));
            let h = d.control_height;
            // The pills hug the outside ends of the line, not the rectangles
            // the pad walks on.
            let x = if right {
                r.right() - d.padding - w
            } else {
                r.x - BTN_LEAD * u + d.padding
            };
            let y = cy - h / 2.0;
            let radius = h / 2.0;
            if s.focused {
                p.focus_ring(x, y, w, h, radius, s.pop);
            }
            let (fg, bg) = if filled { (c.on_primary, Some(c.primary)) } else { (c.primary, None) };
            match bg {
                Some(bg) => {
                    p.shadow(x, y, w, h, radius, 4.0, 0.35);
                    p.rect(x, y, w, h, radius, bg);
                }
                None => p.outline(x, y, w, h, radius, 2.0, c.outline),
            }
            let layer = p.theme.states.opacity(&States { focused: false, ..*s });
            if layer > 0.0 {
                p.rect(x, y, w, h, radius, alpha(fg, layer));
            }
            let shown = p.fit(&text, (w - h * 0.6).max(0.0), style.size, style.weight);
            let tw = p.measure(&shown, style.size, style.weight);
            p.text_mid(&shown, x + (w - tw) / 2.0, cy, style.size, style.weight, fg);
        })
        .height(Size::Fixed(54.0 * u))
        .width(Size::Fixed(if right { BTN_RIGHT_W } else { BTN_LEFT_W } * u))
        .on_press(msg)
        .on_secondary(Msg::Defaults, lang.defaults())
        .on_menu(Msg::BackToTimer, lang.done())
    }

    fn lengths_page(&self) -> Element<Msg> {
        let lang = self.lang;
        let s = self.timer.settings;
        let u = viewport().0 / 1024.0;
        // The arrows sit at fixed places, so a value that grows or shrinks never
        // moves the arrow under the pointer: the slot is as wide as the longest
        // value the four rows can show.
        let slot = Rc::new(vec![
            lang.minutes(settings::FOCUS_RANGE.1),
            lang.minutes(settings::SHORT_RANGE.1),
            lang.minutes(settings::LONG_RANGE.1),
            lang.sessions(settings::ROUNDS_RANGE.1),
        ]);
        let want = self.settings_focus.get();
        let mark = self.settings_focus.clone();
        let rows = column([
            // The first row's rectangle stands a phantom row's height below its
            // drawing, and the phantom takes that strip: Up out of the first row
            // lands on it, and from it the walk comes round to the last.
            column([
                round_row(&mark, ROUND_TO_LAST)
                    .height(Size::Fixed(ROUND_LIFT * u))
                    .fill_width(),
                focus_if(
                    self.value_row(
                        lang.focus_len().to_string(),
                        lang.minutes(s.focus_min),
                        Field::Focus,
                        slot.clone(),
                        u,
                        0.0,
                        ROUND_LIFT,
                    ),
                    0,
                    want,
                ),
            ])
            .gap(0.0)
            .fill_width(),
            focus_if(
                self.value_row(
                    lang.short_len().to_string(),
                    lang.minutes(s.short_min),
                    Field::Short,
                    slot.clone(),
                    u,
                    0.0,
                    0.0,
                ),
                1,
                want,
            ),
            focus_if(
                self.value_row(
                    lang.long_len().to_string(),
                    lang.minutes(s.long_min),
                    Field::Long,
                    slot.clone(),
                    u,
                    0.0,
                    0.0,
                ),
                2,
                want,
            ),
            focus_if(
                self.value_row(
                    lang.rounds_row().to_string(),
                    lang.sessions(s.rounds),
                    Field::Rounds,
                    slot.clone(),
                    u,
                    // The rounds row's rectangle stops ten pixels short of the
                    // rule it draws, so Up out of the switches' line finds the
                    // chime half before it finds this row. The gap it leaves is
                    // put back below, so nothing moves on screen.
                    PAIR_CLEAR,
                    0.0,
                ),
                3,
                want,
            ),
            custom(|_, _, _| {}).height(Size::Fixed((PAIR_CLEAR - 4.0) * u)).fill_width(),
            // Both switches share the line the design draws: two half rows
            // sixteen apart, each of them a place of its own. The halves'
            // rectangles still touch, since the frame finds the pad's way by
            // rectangles alone and a gap counted across would outweigh the step
            // down; the sixteen are taken by padding, and the right-hand half
            // drops two pixels to give Down a step to take. The line then
            // stands a little clear of the buttons, so Down reaches the second
            // half before it reaches them.
            row([
                focus_if(
                    self.switch_half(lang.chime_row(), self.chime_t, Field::Chime, u, false),
                    4,
                    want,
                ),
                column([
                    custom(|_, _, _| {})
                        .width(Size::Fixed(1.0 * u))
                        .height(Size::Fixed(2.0 * u)),
                    focus_if(
                        self.switch_half(lang.flip_row(), self.flip_t, Field::Flip, u, true),
                        5,
                        want,
                    ),
                ])
                .width(Size::Fill(1.0)),
            ])
            .gap(0.0)
            .align(Align::Start)
            .fill_width(),
            custom(|_, _, _| {}).height(Size::Fixed(26.0 * u)).fill_width(),
            // The buttons split the line the same way the switches do: two
            // halves whose rectangles touch, the right one running two pixels
            // longer, so Up and Down walk from one to the other instead of
            // leaving the left button out of the pad's reach. Each pill hugs
            // the outside end of its half, and no rule is drawn under them.
            row([
                custom(|_, _, _| {}).width(Size::Fill(1.0)).height(Size::Fixed(1.0 * u)),
                focus_if(
                    self.button_half(lang.defaults(), false, Msg::Defaults, u, false, 6),
                    6,
                    want,
                ),
                column([
                    custom(|_, _, _| {})
                        .width(Size::Fixed(1.0 * u))
                        .height(Size::Fixed(2.0 * u)),
                    focus_if(
                        self.button_half(lang.done(), true, Msg::BackToTimer, u, true, 7),
                        7,
                        want,
                    ),
                ])
                .width(Size::Fixed(BTN_RIGHT_W * u)),
            ])
            .gap(0.0)
            .align(Align::Start)
            .fill_width(),
            // The footnote reads at 24 with 33 between its lines, its bullets
            // lined up with the rows' labels. A phantom row lies over its top,
            // under the last button and as wide, so Down out of that button lands
            // on it and the walk comes round to the first row; it lies in a stack
            // rather than in the column, so the footnote keeps the place the
            // design gives it.
            stack([
                {
                    let lines: Vec<String> =
                        lang.length_hint().iter().map(|line| line.to_string()).collect();
                    custom(move |p, r, _| {
                        let d = p.theme.density;
                        let mut bottom = r.y;
                        for (i, line) in lines.iter().enumerate() {
                            let cy =
                                r.y + (HINT_TOP + HINT_LINE / 2.0 + i as f32 * HINT_STEP) * u;
                            bottom = cy;
                            // The ◎ sits in the font's place for it: a ring and its
                            // dot, drawn rather than shaped.
                            let cx = r.x + d.padding + HINT_MARK * u;
                            p.ring(cx, cy, 7.4 * u, 9.0 * u, 0.0, 360.0, HINT_GREY);
                            p.circle(cx, cy, 2.6 * u, HINT_GREY);
                            p.text_mid(
                                line,
                                r.x + d.padding + HINT_INDENT * u,
                                cy,
                                HINT_TEXT * u,
                                Weight::Regular,
                                HINT_GREY,
                            );
                        }
                        // The build's mark ends the last footnote line, against
                        // the same right edge the rows' values end on.
                        p.text_right(
                            MARK,
                            r.right() - d.padding,
                            bottom,
                            MARK_SIZE * u,
                            Weight::Regular,
                            HINT_GREY,
                        );
                    })
                    .height(Size::Fixed(HINT_LINE * 3.0 * u))
                    .fill_width()
                },
                row([
                    custom(|_, _, _| {}).width(Size::Fill(1.0)),
                    round_row(&mark, ROUND_TO_TOP)
                        .width(Size::Fixed(ROUND_MARK_W * u))
                        .height(Size::Fixed(ROUND_LIFT * u)),
                ])
                .height(Size::Fixed(ROUND_LIFT * u))
                .gap(0.0)
                .fill_width(),
            ])
            .fill_width(),
        ])
        .gap(4.0)
        .fill_width();
        rows.into()
    }

    fn week_page(&self) -> Element<Msg> {
        let lang = self.lang;
        let week = self.week();
        let sets: u32 = week.iter().map(|(sets, _, _)| *sets).sum();
        let focus: u32 = week.iter().map(|(_, focus, _)| *focus).sum();
        let best = week.iter().map(|(sets, _, _)| *sets).max().unwrap_or(0);
        // Every day that ties the week's best is named, in the week's own order,
        // and the sessions shown are the highest of them. A week without a
        // finished set names none, since none of its days holds the best.
        let tied: Vec<&(u32, u32, u8)> =
            week.iter().filter(|(sets, _, _)| best > 0 && *sets == best).collect();
        let best_focus = tied.iter().map(|(_, focus, _)| *focus).max().unwrap_or(0);
        let days: Vec<String> =
            tied.iter().map(|(_, _, weekday)| lang.weekday(*weekday).to_string()).collect();
        // A day's column is the sets it finished, one tomato each; the day the
        // save is on keeps its label in the tomato red as it always has.
        let today = store::weekday(&self.saved.day);
        let bars: Vec<(String, u32, bool)> = week
            .iter()
            .map(|(sets, _, weekday)| {
                (lang.weekday(*weekday).to_string(), *sets, Some(*weekday) == today)
            })
            .collect();
        let title = lang.week_title().to_string();
        let lines = if sets == 0 {
            vec![vec![(lang.nothing_yet().to_string(), false)]]
        } else {
            vec![lang.week_total(sets, focus), lang.week_best(&days, best, best_focus)]
        };
        custom(move |p, _r, _| draw_week(p, &title, &lines, &bars)).fill().into()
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
        // The leave dialog is a card on this page's surface: while the card is
        // closed the page keeps a red of its own, so the buttons never read
        // against it. Open, the card wears the tomato red and the buttons turn
        // over: the focused one a cream pill with red lettering, the other a
        // deeper red, both reading on the page's own red.
        colors.surface = if self.confirm_leave {
            rgb(0xC53F31)
        } else if self.night {
            rgb(0x2A0C08)
        } else {
            rgb(0xC53F32)
        };
        colors.surface_variant = if self.confirm_leave { rgb(0x962D24) } else { skin.page };
        colors.outline = RIM;
        // The hint bar writes in on_surface: red reads on cream and on black.
        colors.on_surface = if self.confirm_leave { rgb(0xFEF4DB) } else { skin.ink };
        colors.on_surface_variant = skin.ink;
        colors.faint = skin.ink;
        colors.primary = if self.confirm_leave { LETTERED_PILL } else { skin.pill };
        colors.primary_bright = rgb(0xFFFFFF);
        colors.on_primary = if self.confirm_leave { rgb(0xC53F31) } else { skin.pill_ink };
        colors.success = skin.ink;
        // The framework draws the hint bar, the focus ring and the capsules' own
        // lettering in these colours: the greeting takes their alpha with it, so
        // the page comes in as one piece.
        if self.reveal < 1.0 {
            // `mix(outline, background_bottom, 0.2)` keeps the background's
            // opaque alpha, so the hint bar's hairline survives any fade of the
            // outline: while the greeting runs it is given the page's own colour
            // and reads as nothing.
            colors.outline = skin.page;
            for c in [
                &mut colors.surface,
                &mut colors.surface_variant,
                &mut colors.outline,
                &mut colors.on_surface,
                &mut colors.on_surface_variant,
                &mut colors.faint,
                &mut colors.primary,
                &mut colors.primary_bright,
                &mut colors.on_primary,
            ] {
                *c = alpha(*c, self.reveal);
            }
        }
        let mut theme = Theme::with_colors(colors);
        // The capsules' lettering, as the mocks set it.
        theme.typography.label =
            TextStyle::new(BUTTON_TEXT * viewport().0 / 1024.0, Weight::Regular);
        // The leave dialog keeps its question in the card's content, centered
        // and at the buttons' size, so the title line it leaves empty shrinks
        // away rather than holding a band of blank card above the question.
        if self.confirm_leave {
            theme.typography.title = TextStyle::new(1.0, Weight::Regular);
        }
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
            lang.flip_row().into(),
            lang.on().into(),
            lang.off().into(),
            lang.defaults().into(),
            lang.done().into(),
            lang.back_to_timer().into(),
            lang.week_title().into(),
            lang.nothing_yet().into(),
            lang.today(0),
            lang.today(8),
            lang.did_focus().to_string(),
            lang.did_break().to_string(),
            lang.set_closed().to_string(),
            lang.long_break().to_string(),
            lang.time_is_up(Phase::Focus).into(),
            lang.time_is_up(Phase::ShortBreak).into(),
            lang.finished_toast(Phase::Focus).into(),
            lang.finished_toast(Phase::ShortBreak).into(),
            lang.leave_title().into(),
            lang.stay().into(),
            lang.leave().into(),

            "25 分钟".into(),
            "5 个".into(),
            "00:00".into(),
            "88:88".into(),
            "●".into(),
            "·".into(),
        ];
        for line in lang.length_hint() {
            text.push(line.to_string());
        }
        for minutes in [5, 10, 15, 20, 25, 30, 45, 60] {
            text.push(lang.minutes(minutes));
        }
        for n in 1..=8u8 {
            text.push(lang.sessions(n));
        }
        for day in ["一", "二", "三", "四", "五", "六", "日"] {
            text.push(day.to_string());
        }
        for (run, _) in lang.week_total(88, 888) {
            text.push(run);
        }
        for (run, _) in lang.week_best(&["一".to_string(), "六".to_string()], 88, 888) {
            text.push(run);
        }
        text
    }

    fn view(&self) -> Element<Msg> {
        let lang = self.lang;
        let body = match self.screen {
            // The key carries whether the sheet is open, so the page is built
            // anew for each state instead of reusing the other one.
            Screen::Timer => self.timer_page().key(self.visits + if self.tuning { 1000 } else { 0 }),
            Screen::Lengths => self.lengths_page().key(self.sheet_round),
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
            // The capsules sit at the mocks' right margin: 39 of 1024, so the
            // action's 140 wide capsule is flush with their column.
            page = page.margin(COLUMN_MARGIN * viewport().0 / 1024.0);
        }
        if self.tune_gate && self.tuning && !self.confirm_leave && self.screen == Screen::Timer {
            page = page.overlay(Some(self.tune_side(viewport().0 / 1024.0)));
        }
        if self.screen == Screen::Timer && !self.timer.running && !self.confirm_leave && !self.tuning {
            // The arrows are the digit keys now, and the framework has one word
            // for its whole Adjust pair: the two are lettered on the bar here, in
            // the bar's own size, pills and colours.
            let skin = skin_of(self.night);
            let ink = alpha(skin.ink, self.reveal);
            let paper = skin.page;
            let keys = [
                ("←", lang.add_minute().to_string()),
                ("→", lang.add_second().to_string()),
            ];
            let strings = rayui::shell::Strings::current();
            let swap = self.swap_ab;
            // The framework's own words for the three it draws, so the arrows'
            // stand in their line: the letters follow the Launcher's A/B, and X
            // says what this app's own binding says.
            let words = [
                (rayui::shell::Glyph::Activate.text(swap), strings.select.to_string()),
                (rayui::shell::Glyph::Back.text(swap), strings.back.to_string()),
                (rayui::shell::Glyph::Secondary.text(swap), lang.zero_digits().to_string()),
            ];
            page = page.overlay(Some(
                custom(move |p, _r, _s| draw_digit_hints(p, &keys, &words, ink, paper)).fill(),
            ));
        }
        if self.confirm_leave && self.screen == Screen::Timer {
            page.overlay(Some(
                // The question sits in the card's middle at the buttons' own
                // size. The first action takes the focus and the primary style,
                // and the row shows it last: confirm on the right, cancel on
                // the left, both in the dialog's own styles.
                dialog("", "")
                    .content(
                        text(lang.leave_title())
                            .style(Type::Label)
                            .text_align(Align::Center)
                            .fill_width(),
                    )
                    .action(lang.leave(), Msg::Leave)
                    .action(lang.stay(), Msg::Stay)
                    .on_back(Msg::Stay)
                    .into(),
            ))
        } else {
            page
        }
        .into()
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx) {
        // A key landed: whatever the focus is on, the wait starts over from here,
        // and the place the last frame recorded is dropped for the next one. The
        // framework rings the focus itself again, so the art's ring steps back.
        self.spot.set(-1);
        self.home_ring = false;
        if let Some((spot, _)) = self.parked {
            self.parked = Some((spot, cx.now));
        }
        match msg {
            Msg::Toggle => {
                // Starting the long break puts the reward away for the rest of
                // it, pausing included.
                if self.timer.phase == Phase::LongBreak && !self.timer.running {
                    self.break_started = Some(self.timer.sets);
                }
                self.timer.toggle();
            }
            Msg::Skip => self.timer.skip(),
            Msg::Reset => self.timer.reset(),
            // The digits can be set while the timer stands still. Pressing
            // either key once steps it, holding one keeps it coming; a counting
            // timer ignores both, as X does.
            Msg::Nudge(by) => {
                if !self.timer.running {
                    self.timer.nudge(by);
                    self.timer.finished = None;
                }
            }
            Msg::Zero => {
                if !self.timer.running {
                    self.timer.zero();
                    self.timer.finished = None;
                }
            }
            Msg::Hint => {}
            Msg::Skin => {
                self.night = !self.night;
                self.saved.night = self.night;
                let _ = store::save(&self.saved);
            }
            Msg::AskLeave => {
                if self.tuning {
                    self.tuning = false;
                } else {
                    self.confirm_leave = true;
                }
            }
            Msg::TuneStep(i, d) => {
                self.tune.step(i, d);
                self.sway = Some(cx.now);
            }
            Msg::TunePlay => {
                self.sway = Some(cx.now);
                self.tilt = self.tune.from.to_radians();
            }
            Msg::TuneSave => {
                self.tune_note = Some(match self.tune.save() {
                    Ok(path) => format!("已保存到 {}", path.display()),
                    Err(err) => format!("保存失败：{err}"),
                });
            }
            Msg::TuneClose => self.tuning = false,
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
            // A press sends the fruit half a turn the way it was pressed: left
            // goes clockwise seen from above, right the other way, and every
            // further press carries on the same way instead of turning back.
            Msg::Flip(dir) => self.flip_to += std::f32::consts::PI * dir as f32,
            Msg::BackToTimer => {
                // Y opens the sheet off the pad, so the page the press opens
                // reads the very same press as its own done key: the sheet would
                // shut again before it was drawn. That one press opens and does
                // nothing else; a later press is the done key as it reads.
                if self.sheet_key.is_some_and(|at| cx.now - at < 0.15) {
                    self.sheet_key = None;
                } else {
                    self.confirm_leave = false;
                    self.screen = Screen::Timer;
                    self.visits += 1;
                    self.sway = Some(cx.now);
                }
            }
            Msg::Adjust(field, dir) => {
                let mut settings = self.timer.settings;
                if settings.adjust(field, dir) {
                    self.timer.set_settings(settings);
                }
            }
            Msg::Step(field) => {
                // A click lands on one row: the arrows themselves step that
                // way, anywhere else on the row steps up, as a click always has.
                let dir = match Self::arrows_of(field) {
                    Some(i) => arrow_step(mouse_x(), self.arrows[i].get()),
                    None => 1,
                };
                let mut settings = self.timer.settings;
                if settings.adjust(field, dir) {
                    self.timer.set_settings(settings);
                }
            }
            Msg::Defaults => {
                let settings = Settings::default();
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
        // The sheet's walk comes round: a step off either end landed on the
        // phantom row there, which marked itself as it drew with the focus. The
        // page is built anew with the other end in hand, and the focus starts
        // there — the same way the sheet comes up on the row it was left on.
        let round_end = match self.settings_focus.get() {
            ROUND_TO_LAST => Some(7),
            ROUND_TO_TOP => Some(0),
            _ => None,
        };
        if let Some(end) = round_end {
            self.settings_focus.set(end);
            self.sheet_round = self.sheet_round.wrapping_add(1);
            // The sheet is built anew, so it comes up as a new page does: keep
            // drawing until its come-in has run and the focus has landed.
            self.settle = 40;
            changed = true;
        }
        // The two settings switches slide their knobs over about a tenth of a
        // second; the halves are drawn by hand, so the app eases them itself.
        let ease = 1.0 - (-step * 18.0_f64).exp() as f32;
        for (now, want) in [
            (&mut self.chime_t, self.timer.settings.chime),
            (&mut self.flip_t, self.timer.settings.flip_break),
        ] {
            let goal = if want { 1.0 } else { 0.0 };
            if (*now - goal).abs() > 0.001 {
                *now += (goal - *now) * ease;
                changed = true;
            } else {
                *now = goal;
            }
        }
        // One read of the pad's own buttons. L3 opens a tuning build's sheet, and
        // the home page's shortcuts the hint bar says nothing of come from the
        // same read: no page key is bound for them, as rayui has none for L3 and
        // a bound key would put a word on the bar.
        let mut held = [false; 7];
        let mut stick = 0i8;
        if let Some(pad) = self.pad.as_mut() {
            let raw = pad.read_raw(cx.now);
            let mut all = raw.pad;
            all.merge(&raw.keys);
            held = [
                Button::Left,
                Button::Right,
                Button::X,
                Button::Y,
                Button::L3,
                Button::Select,
                Button::Start,
            ]
            .map(|b| all.down(b));
            // The stick is read on its own: past `STICK` on its own axis, it is
            // pushed that way, and it is the only thing that turns the fruit.
            let lx = all.axes[0];
            stick = if lx < -STICK { -1 } else if lx > STICK { 1 } else { 0 };
        }
        {
            // Two roads to the same button: the handheld's own pad, which
            // device-input reads, and a gamepad on a desktop, which raylib reads
            // straight off. Either one presses L3.
            let l3 = held[4] || unsafe { ffi::IsGamepadButtonDown(0, ffi::GamepadButton::GAMEPAD_BUTTON_LEFT_THUMB as i32) };
            if l3 && !self.l3 {
                self.tuning = !self.tuning;
                self.tune_note = None;
                self.sway = Some(cx.now);
                changed = true;
            }
            self.l3 = l3;
        }
        // The home page's own shortcuts, none of them on the hint bar: START
        // opens the settings, SELECT the week, X puts the digits back to 00:00,
        // and the d-pad's left and right step the digits — the minutes on the
        // left, the seconds on the right, as the two keys before them did. The
        // arrows keep the pad's held repeats. The stick, not the arrows, turns
        // the fruit: a push sends it half a turn and another follows while the
        // stick stays out, until it comes back to the middle.
        let home = self.screen == Screen::Timer && !self.confirm_leave && !self.tuning;
        self.turn = if home { [held[0] || stick < 0, held[1] || stick > 0] } else { [false, false] };
        if home {
            if held[6] && !self.keys[6] {
                self.sheet_key = Some(cx.now);
                self.update(Msg::OpenLengths, cx);
            }
            if held[5] && !self.keys[5] {
                self.update(Msg::OpenWeek, cx);
            }
            if held[2] && !self.keys[2] {
                self.update(Msg::Zero, cx);
            }
            // The digits step only while the timer stands still; the poke and the
            // buzz belong to the step, so they wait for it too.
            let still = !self.timer.running;
            for (i, by) in [60u64, 1].into_iter().enumerate() {
                if !held[i] || !still {
                    self.nudge_held[i] = 0.0;
                    continue;
                }
                if !self.keys[i] {
                    self.nudge_held[i] = 0.0;
                    self.nudge_next[i] = KEY_REPEAT_DELAY;
                    self.poke_off(if i == 0 { -1.0 } else { 1.0 }, cx);
                    self.update(Msg::Nudge(by), cx);
                } else {
                    self.nudge_held[i] += step as f32;
                    if self.nudge_held[i] >= self.nudge_next[i] {
                        self.nudge_next[i] += KEY_REPEAT_EVERY;
                        self.update(Msg::Nudge(by), cx);
                    }
                }
            }
        } else {
            self.nudge_held = [0.0; 2];
        }
        // The stick turns the fruit, and nothing else does. A push sends it on
        // half a turn with its own kick and buzz; held out, the stick keeps
        // moving the turn it was sent on, so the fruit goes round without
        // stopping between one half turn and the next; let go, it runs on to
        // the face it is nearest and comes to rest square.
        if home && stick != 0 {
            if self.stick == 0 {
                self.poke_off(stick as f32, cx);
                self.update(Msg::Flip(stick), cx);
                self.spin = true;
            } else if self.spin {
                // Held out, the turn goes on, and so does the motor with it: one
                // long buzz at the start, ended when the stick lets go.
                if !self.spin_buzz {
                    self.spin_buzz = haptic::buzz_hold();
                    if !self.spin_buzz {
                        buzz_pad_hold(true);
                        self.spin_buzz = true;
                    }
                }
                self.flip_to += stick as f32 * SPIN_RATE * step as f32;
                changed = true;
            }
        } else if self.spin {
            self.spin = false;
            if self.spin_buzz {
                self.spin_buzz = false;
                haptic::buzz_stop();
                buzz_pad_hold(false);
            }
            let half = std::f32::consts::PI;
            self.flip_to = (self.flip_to / half).round() * half;
            changed = true;
        }
        self.stick = stick;
        // The press is over: from here START is the done key on the page it
        // opened.
        if !held[6] {
            self.sheet_key = None;
        }
        self.keys = held;
        // The greeting holds the back for a moment, then sends the fruit round.
        // The hold keeps asking for frames, so the turn starts on its beat
        // instead of on the loop's next waking.
        if self.greet {
            let at = *self.flip_at.get_or_insert(cx.now + ENTRANCE_HOLD);
            if cx.now >= at {
                self.greet = false;
                self.flip_at = None;
                self.flip_to = std::f32::consts::TAU;
                // The greeting's turn gets the motor's own half second, so the
                // fruit arriving on its front is felt as well as seen.
                if !haptic::buzz(INTRO_BUZZ) {
                    buzz_pad(INTRO_BUZZ);
                }
            }
            changed = true;
        }
        // A break can turn the fruit round: a break the player has started shows
        // its back, and the fruit comes round again when the break is over, which
        // the state machine reads as the next phase being focus again. A break
        // paused mid-way keeps the back it turned; one that has not been started
        // yet is still the front.
        let on_break = matches!(self.timer.phase, Phase::ShortBreak | Phase::LongBreak);
        if !on_break {
            self.break_seen = false;
        } else if self.timer.running {
            self.break_seen = true;
        }
        let want_back = self.timer.settings.flip_break && on_break && self.break_seen;
        if want_back != self.face_back {
            self.face_back = want_back;
            // The nearest face in the direction the fruit is already going, so a
            // break never unwinds the half turns the player made by hand.
            let turns = (self.flip_to / std::f32::consts::PI).round() as i32;
            let target = if want_back == (turns & 1 == 0) { turns + 1 } else { turns };
            self.flip_to = target as f32 * std::f32::consts::PI;
            changed = true;
        }
        // The flash a phase's end gets when it is set not to be heard.
        if let Some(at) = self.flash {
            let since = (cx.now - at) as f32;
            self.flash_now = if since >= FLASH_SPAN {
                self.flash = None;
                0.0
            } else {
                flash_at(since)
            };
            changed = true;
        }
        // The fruit eases towards the turn it was sent on, a share of what is
        // left each second, and settles exactly on it.
        // The loop can idle for as long as the pad is still, so a frame's step
        // is no guide to how long the turn has been shown: hold it to a frame's
        // worth and the turn keeps its pace.
        if self.flip != self.flip_to {
            let left = self.flip_to - self.flip;
            let frame = (step as f32).min(1.0 / 30.0);
            let moved = left * (1.0 - (-FLIP_SPEED * frame).exp());
            self.flip = if moved.abs() < left.abs() * 0.02 {
                self.flip_to
            } else {
                self.flip + moved
            };
            changed = true;
        }
        // The page's own furniture stays away while the greeting turns the fruit:
        // it comes in over the second half of that turn, so the player watches the
        // fruit turn into the page rather than a page with a turning fruit on it.
        if self.intro && !self.greet {
            // The turn passes the half way mark, and the page comes in after it
            // over a beat of its own: the fruit's own easing never quite lands, so
            // the fade keeps its time rather than waiting on the last degrees.
            let left = (self.flip_to - self.flip).abs() / std::f32::consts::PI;
            let at = *self.reveal_at.get_or_insert_with(|| cx.now);
            if left > 0.5 {
                self.reveal_at = None;
            } else {
                let done = (((cx.now - at) as f32) / REVEAL_TIME).clamp(0.0, 1.0);
                self.reveal = (done * done * (3.0 - 2.0 * done)).max(self.reveal);
            }
            if self.reveal >= 1.0 {
                self.intro = false;
            }
            changed = true;
        }
        // Coming home from another screen the fruit straightens itself: a lean,
        // past the mark and back, settling square. The page has to be drawn while
        // it moves, so the frame keeps asking for one until the wobble is out.
        if let Some(at) = self.sway {
            let since = (cx.now - at) as f32;
            if since >= self.tune.last {
                self.sway = None;
                self.tilt = 0.0;
            } else {
                self.tilt = sway_angle(since, &self.tune);
            }
            changed = true;
        }
        // A press's own lean: the same spring, ten degrees the way the key
        // points, squared again by half a second.
        if let Some((at, dir)) = self.poke {
            let since = (cx.now - at) as f32;
            if since >= POKE_LAST {
                self.poke = None;
                self.poke_tilt = 0.0;
            } else {
                self.poke_tilt = poke_angle(since, dir, &self.tune);
            }
            changed = true;
        }
        // The focus resting on a capsule comes home to the action after a while,
        // so a pad put down leaves the page ready to start or pause. The spot the
        // page's painter recorded says where the focus is; a fresh page, another
        // screen and the leave card all count as home.
        let spot = if self.screen == Screen::Timer && !self.confirm_leave { self.spot.get() } else { -1 };
        if spot < 0 {
            self.parked = None;
        } else {
            match self.parked {
                Some((was, since)) if was == spot => {
                    if cx.now - since >= PARKED_FOR {
                        // A new page for the same screen: its key turns over, the
                        // page is one the frame has not seen, and the action takes
                        // the focus as it does on a return.
                        self.visits += 1;
                        self.spot.set(-1);
                        self.parked = None;
                        self.settle = 2;
                        self.home_ring = true;
                        changed = true;
                    }
                }
                _ => {
                    self.parked = Some((spot, cx.now));
                    changed = true;
                }
            }
        }
        if self.settle > 0 {
            self.settle -= 1;
            changed = true;
        }
        // The header shows minutes only, so reading the clock every half minute
        // is enough.
        let at = (cx.now / 30.0) as u64;
        if at != self.status_at {
            self.status_at = at;
            self.status = Status::read(0);
            changed = true;
        }

        if self.timer.finished.is_some()
            && (self.timer.today != self.saved.today
                || self.timer.sets != self.saved.sets
                || self.timer.cycle != self.saved.cycle)
        {
            self.persist();
        }
        if self.timer.finished != self.last_finished {
            self.last_finished = self.timer.finished;
            if let Some(ended) = self.timer.finished {
                if self.timer.settings.chime {
                    self.chime.play();
                } else {
                    // Not to be heard, so it is seen: three quick washes over the
                    // page instead of the chime.
                    self.flash = Some(cx.now);
                }
                self.toast = Some(self.lang.finished_toast(ended).to_string());
                self.toast_since = cx.now;
                changed = true;
            }
        }
        // The right button is the pointer's B: it leaves the other screens for
        // the timer, the way the pad's back does.
        if self.screen != Screen::Timer && right_clicked() {
            self.screen = Screen::Timer;
            self.confirm_leave = false;
            self.sway = Some(cx.now);
            changed = true;
        }
        if self.toast.is_some() && cx.now - self.toast_since > 4.0 {
            self.toast = None;
            changed = true;
        }

        // The handheld is held awake for exactly as long as the countdown runs:
        // a first asking frame takes the lease, the frames after it renew it but
        // rarely, and the frame that stops the countdown lets go at once.
        self.power.follow(self.timer.running);
        if cx.now - self.last_day_check > 60.0 {
            self.last_day_check = cx.now;
            let key = store::today_key();
            if key != self.saved.day {
                self.saved.day = key;
                self.saved.today = 0;
                self.saved.sets = 0;
                self.timer.today = 0;
                self.timer.sets = 0;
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
    /// The fruit with its twelve marks, seen from the front; the turn puts its
    /// back to the player and this one away.
    face: &'static ImageSource,
    /// The fruit's back, the other side of the turn.
    back: &'static ImageSource,
    /// The page: cream by day, black by night.
    page: Color,
    /// The title, the hour and the battery.
    header: Color,
    /// The phase line, the outlined capsules' edges and lettering.
    phase: Color,
    /// The countdown, the version line and the dots.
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
    /// The chevron beside the action, when its arrow is held: on the cream page
    /// the drawing's own grey, deepened, reads as pressed; on the black page a
    /// deeper grey would only vanish, so the pressed chevron is laid on until it
    /// stands out instead.
    chevron: Color,
    /// How many times the held chevron is laid on, over the pair already drawn.
    chevron_passes: u8,
}

/// The day: a cream page around a red fruit, red lettering.
const DAY: Skin = Skin {
    face: &DAY_FACE,
    back: &DAY_BACK,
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
    chevron: rgb(0x8A8A8A),
    chevron_passes: 1,
};
/// The capsules' rims and outlined lettering: the red at two strengths — the
/// ring a 2 px line at 30%, the words inside at 50%.
const RIM: Color = rgba(0xC53F31, 0x80);

/// The settings footnote's grey, and its type: 24 on a 33 step.
const HINT_GREY: Color = rgb(0x777777);
const HINT_TEXT: f32 = 31.5;
const HINT_STEP: f32 = 33.0;
const HINT_LINE: f32 = 33.0;
/// The footnote's bullet: its middle in from the label's left, and the text's
/// start in from the same edge.
const HINT_MARK: f32 = 13.5;
/// Where the footnote's first line sits below the buttons, as the mocks place it.
const HINT_TOP: f32 = 17.0;
const HINT_INDENT: f32 = 31.0;

/// The two lines under the fruit and over the icon: tomato red at half.
/// The pad finds its way by rectangles alone, so each line of paired items is
/// a staircase: the right item's middle sits a little right of the left one's,
/// which is what lets Down walk across a line and on to the next, and Up come
/// back the same way. The rectangles are invisible; the pills and the switches
/// are drawn on the design's own line.
const PAIR_W: f32 = 848.0;
const PAIR_CLEAR: f32 = 10.0;
const BTN_LEAD: f32 = 472.0;
const BTN_LEFT_W: f32 = 244.0;
const BTN_RIGHT_W: f32 = 132.0;
/// How far the sheet's first row keeps its rectangle back from its drawing: a
/// phantom row stands in the strip, so Up out of the first row has somewhere to
/// land. It is the smallest step the frame's search counts.
const ROUND_LIFT: f32 = 4.0;
/// How wide the phantom row under the last button is: narrow enough, and near
/// enough that button's own left edge, that left and right still find nothing
/// past it — only the step down does.
const ROUND_MARK_W: f32 = 40.0;
/// The markers the sheet's phantom rows write as they take the focus, past the
/// eight rows it draws: a step off the last row comes round to the first, and a
/// step off the first comes round to the last.
const ROUND_TO_TOP: usize = 8;
const ROUND_TO_LAST: usize = 9;
const HINT_INK: Color = rgba(0xC53F31, 0x80);
/// A dot of the set's tally no session has reached yet: the drawings' grey, at
/// the half the lit dots are red at.
const DOT_OFF: Color = rgb(0x777777);
/// The leave card's buttons: the focused one filled with the page's cream and
/// lettered in the card's red, the other one of the card's deeper reds.
const LETTERED_PILL: Color = rgb(0xFEF4DA);

/// The night: a black page around a darker fruit, the same red lettering.
const NIGHT: Skin = Skin {
    face: &NIGHT_FACE,
    back: &NIGHT_BACK,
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
    chevron: rgb(0xFFFFFF),
    chevron_passes: 3,
};

/// The skin the timer wears.
fn skin_of(night: bool) -> Skin {
    if night { NIGHT } else { DAY }
}

/// The four tomatoes, kept in the program so a package never has to find an
/// asset file: each skin's fruit from the front and from the back. They carry
/// the twelve marks, and the page behind them is one flat colour.
static DAY_FACE: ImageSource =
    ImageSource::bytes("tomato-day", include_bytes!("../assets/tomato_face_day.png"));
static DAY_BACK: ImageSource =
    ImageSource::bytes("tomato-day-back", include_bytes!("../assets/tomato_back_day.png"));
static NIGHT_FACE: ImageSource =
    ImageSource::bytes("tomato-night", include_bytes!("../assets/tomato_face_night.png"));
static NIGHT_BACK: ImageSource =
    ImageSource::bytes("tomato-night-back", include_bytes!("../assets/tomato_back_night.png"));
/// The pair of chevrons flanking the action, which the left and right keys turn
/// the fruit to.
static ARROWS: ImageSource =
    ImageSource::bytes("arrows", include_bytes!("../assets/arrows_horizontal.png"));
/// The soft shadow the fruit rests on, laid straight on the page.
static SHADOW: ImageSource =
    ImageSource::bytes("tomato-shadow", include_bytes!("../assets/tomato_shadow.png"));
/// The switch as the drawings cut it: the day page shows the moon, the night
/// page the sun, and the focus turns either one red.
static SWITCH_DAY: ImageSource =
    ImageSource::bytes("switch-day", include_bytes!("../assets/switch_moon.png"));
static SWITCH_DAY_LIT: ImageSource =
    ImageSource::bytes("switch-day-lit", include_bytes!("../assets/switch_moon_lit.png"));
static SWITCH_NIGHT: ImageSource =
    ImageSource::bytes("switch-night", include_bytes!("../assets/switch_sun.png"));
static SWITCH_NIGHT_LIT: ImageSource =
    ImageSource::bytes("switch-night-lit", include_bytes!("../assets/switch_sun_lit.png"));
/// The capsules' four icons, each cut twice: the greys of a page at rest and
/// the red the focus gives them, with the capsule's own rim in the same file.
static RESET_ART: ImageSource =
    ImageSource::bytes("capsule-reset", include_bytes!("../assets/icon_reset.png"));
static RESET_LIT: ImageSource =
    ImageSource::bytes("capsule-reset-lit", include_bytes!("../assets/icon_reset_lit.png"));
static SKIP_ART: ImageSource =
    ImageSource::bytes("capsule-skip", include_bytes!("../assets/icon_skip.png"));
static SKIP_LIT: ImageSource =
    ImageSource::bytes("capsule-skip-lit", include_bytes!("../assets/icon_skip_lit.png"));
static COG_ART: ImageSource =
    ImageSource::bytes("capsule-cog", include_bytes!("../assets/icon_cog.png"));
static COG_LIT: ImageSource =
    ImageSource::bytes("capsule-cog-lit", include_bytes!("../assets/icon_cog_lit.png"));
static STATS_ART: ImageSource =
    ImageSource::bytes("capsule-stats", include_bytes!("../assets/icon_stats.png"));
static STATS_LIT: ImageSource =
    ImageSource::bytes("capsule-stats-lit", include_bytes!("../assets/icon_stats_lit.png"));
/// The phase's icons, cut as the drawings cut them.
static ICON_FOCUS: ImageSource =
    ImageSource::bytes("icon-focus", include_bytes!("../assets/icon_focus.png"));
static ICON_BREAK: ImageSource =
    ImageSource::bytes("icon-break", include_bytes!("../assets/icon_break.png"));
/// The statistics' tomatoes: one per finished set.
static TOMATO_RED: ImageSource =
    ImageSource::bytes("tomato-red", include_bytes!("../assets/tomato_red.png"));
/// The countdown's own glyphs, one image per character: 30 wide and 65 tall in
/// the drawing, advancing 33 (17 for the colon), one drawing each.
static DIGITS: [ImageSource; 10] = [
    ImageSource::bytes("digit-0", include_bytes!("../assets/digits/0.png")),
    ImageSource::bytes("digit-1", include_bytes!("../assets/digits/1.png")),
    ImageSource::bytes("digit-2", include_bytes!("../assets/digits/2.png")),
    ImageSource::bytes("digit-3", include_bytes!("../assets/digits/3.png")),
    ImageSource::bytes("digit-4", include_bytes!("../assets/digits/4.png")),
    ImageSource::bytes("digit-5", include_bytes!("../assets/digits/5.png")),
    ImageSource::bytes("digit-6", include_bytes!("../assets/digits/6.png")),
    ImageSource::bytes("digit-7", include_bytes!("../assets/digits/7.png")),
    ImageSource::bytes("digit-8", include_bytes!("../assets/digits/8.png")),
    ImageSource::bytes("digit-9", include_bytes!("../assets/digits/9.png")),
];
static COLON: ImageSource =
    ImageSource::bytes("digit-colon", include_bytes!("../assets/digits/colon.png"));

/// The trophy over the week's card, cut from the drawing.
static TROPHY: ImageSource = ImageSource::bytes("trophy", include_bytes!("../assets/trophy.png"));

/// What the timer face shows, gathered once a frame.
struct Face {
    /// The page's own header, drawn over the art as the art covers it.
    title: String,
    status: Status,
    /// The phase's own word, under its icon.
    phase: String,
    /// The line over the icon: the set's place in a break.
    hint: Option<String>,
    /// The notice for a phase that just ended, which takes the same line.
    notice: Option<String>,
    /// The reward over the dots: the set's tomato, once the set is complete.
    won: Option<String>,
    clock: String,
    /// Seconds left in the phase; the minute hand sits at their minute mark.
    seconds: u32,
    cycle: u8,
    rounds: u8,
    /// The icon over the phase: the face of a clock for a focus, a mug for a
    /// break, cut as the drawings cut them.
    icon: &'static ImageSource,
    /// The action's own word, painted into the art; the four capsules beside it
    /// letter themselves, so only the focus shows their name.
    action: String,
    /// How far the fruit has turned about its upright axis, in radians: zero
    /// faces the player, π shows the back, 2π brings the front round again.
    flip: f32,
    /// Which way it is going, −1 left, 1 right, 0 standing still: the side that
    /// turns away follows it.
    /// Which chevron beside the action is held, left then right.
    turn: [bool; 2],
    /// How far the whole clock leans off upright this frame, in radians.
    tilt: f32,
    /// The lean a press has just given it, on the same axis as the turn's.
    poke: f32,
    /// How far the page's furniture has come in, 0 to 1.
    reveal: f32,
    /// Ring the action here: the page came home and the framework's own ring did
    /// not come back with it.
    home_ring: bool,
    /// How bright the end-of-phase flash is this frame, 0 to 1: three quick
    /// pulses when the timer is set not to chime.
    flash: f32,
    skin: Skin,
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

/// The fruit's own layer: the cut of it at the mocks' 1024, laid so the dial it
/// carries meets the hands the page draws — its hub at the mock's hub.
const FACE_Y: f32 = 41.0;
const FACE_W: f32 = 583.0;
const FACE_H: f32 = 605.0;
/// The chevrons beside the action, cut with the gap the capsule fills.
/// The shadow's cut, laid under the fruit with its own soft edges; its middle
/// falls a little below the fruit's bottom edge, on the cream.
const SHADOW_X: f32 = 362.5;
const SHADOW_Y: f32 = 643.5;
const SHADOW_W: f32 = 298.0;
const SHADOW_H: f32 = 63.0;
const ARROWS_X: f32 = 820.5;
const ARROWS_Y: f32 = 323.0;
const ARROWS_W: f32 = 189.0;
const ARROWS_H: f32 = 100.0;
/// Half a turn per press, and the pace the turn takes: the fraction of what is
/// left that each second covers, so it eases out as it arrives.
const FLIP_SPEED: f32 = 2.5;
/// How long the first page holds the fruit's back before it turns it round.
const ENTRANCE_HOLD: f64 = 1.0;
/// How long the greeting's turn buzzes the motor: half a second under a turn of
/// about a second, so the buzz sits inside the move rather than outlasting it.
const INTRO_BUZZ: f32 = 0.5;
/// How long an arrow is held before it repeats, and how often after that: the
/// pad's own beat, so a held arrow turns the fruit as it always has.
const STICK: f32 = 0.55;
/// How fast a held stick carries the fruit round, in radians a second: a little
/// over half a turn, so a held push reads as one long turn and not as a run of
/// half turns with a pause between them.
const SPIN_RATE: f32 = 3.4;
const KEY_REPEAT_DELAY: f32 = 0.38;
const KEY_REPEAT_EVERY: f32 = 0.075;
/// How long the page's own furniture takes to come in behind the greeting.
const REVEAL_TIME: f32 = 0.45;
/// The flash a silent phase end gets: three pulses, a beat apart.
const FLASH_PULSE: f32 = 0.18;
const FLASH_GAP: f32 = 0.22;
/// How long the whole flash lasts, its last pulse included.
const FLASH_SPAN: f32 = FLASH_GAP * 2.0 + FLASH_PULSE + 0.01;
/// How much taller the near side of the turn stands than the far one, as a
/// share of the picture's height: the keystone the way round reads from.
const TURN_PERSPECTIVE: f32 = 0.12;
/// How much darker the far side of the turn goes, on top of the keystone.
const TURN_SHADE: f32 = 0.30;
/// How much of the page's light the whole face takes or loses as it turns, so
/// that the way of the turn reads on a shape that is the same either way.
const TURN_LIGHT: f32 = 0.22;
/// Seconds the focus may rest on a capsule before the page brings it back to
/// the action, so a player who put the pad down is not left on the cheese.
const PARKED_FOR: f64 = 10.0;
/// Where the fruit comes home from: some thirty degrees off, about the same
/// upright axis the pads turn it on.
const SWAY_FROM: f32 = 30.0;
/// How long the swing takes to come square the first time, and so a quarter of
/// the spring's period.
const SWAY_LEG: f32 = 0.20;
/// How fast the swing dies away, as a share of its speed per second: each
/// overshoot comes back about half as far as the one before it.
const SWAY_DAMP: f32 = 1.5;
/// How far off square counts as still, in degrees: below it the fruit is square,
/// so the frame stops asking for one.
const SWAY_STILL: f32 = 0.4;
/// The second the spring's last overshoot is taken out of it, and the second the
/// swing is over. Without this the spring keeps trembling a degree or two for
/// another second, which reads as the picture shivering at the end of the move.
const SWAY_FADE: f32 = 1.3;
const SWAY_LAST: f32 = 2.0;
/// The lean a press of left or right gives the fruit: ten degrees the way the
/// key points, brought square over half a second by the swing's own spring.
const POKE_FROM: f32 = 10.0;
const POKE_LAST: f32 = 0.5;
/// How long the controller's motor buzzes under a press, and how hard the pad
/// raylib has open is asked to rumble: both of its motors, at three quarters.
const BUZZ_FOR: f32 = 0.25;
const PAD_BUZZ: f32 = 0.75;

/// The five numbers the swing is made of, as the tuning sheet has them: the
/// angle it starts from, the seconds to square, the damping, and the seconds the
/// last overshoot is faded out over and the swing ends. A development build can
/// move them on the pad; the sheet is the only thing that ever writes them.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sway {
    from: f32,
    leg: f32,
    damp: f32,
    fade: f32,
    last: f32,
}

/// What each of the sheet's rows may reach, low to high, and how far one press
/// of left or right moves it.
const TUNE_LIMITS: [(f32, f32); 5] =
    [(-60.0, 60.0), (0.06, 0.60), (0.60, 4.00), (0.20, 3.00), (0.40, 4.00)];
const TUNE_STEPS: [f32; 5] = [1.0, 0.01, 0.05, 0.05, 0.05];
/// The sheet's lettering: the page's surface is the tomato itself, so the sheet
/// writes in the cream the dialogs use rather than the theme's ink.
const TUNE_INK: Color = Color { r: 0xFE, g: 0xF4, b: 0xDB, a: 0xFF };
/// The block behind a row that is not the one being moved.
const TUNE_BLOCK: Color = Color { r: 0x96, g: 0x2D, b: 0x24, a: 0xEE };
/// The sheet's rows, in the order they are drawn. It is a development sheet and
/// never shows in a build without `POMODORO_SWAY_TUNE`, so it is written in the
/// maker's own words rather than the player's language.
const TUNE_LABELS: [&str; 5] = ["角度", "时长", "阻尼", "淡出", "结束"];

impl Default for Sway {
    fn default() -> Self {
        Sway { from: SWAY_FROM, leg: SWAY_LEG, damp: SWAY_DAMP, fade: SWAY_FADE, last: SWAY_LAST }
    }
}

impl Sway {
    /// Row `i`'s number.
    fn get(&self, i: u8) -> f32 {
        match i {
            0 => self.from,
            1 => self.leg,
            2 => self.damp,
            3 => self.fade,
            _ => self.last,
        }
    }

    /// Where row `i`'s number sits between its ends, for the slider's knob.
    fn share(&self, i: u8) -> f32 {
        let (lo, hi) = TUNE_LIMITS[i as usize];
        ((self.get(i) - lo) / (hi - lo)).clamp(0.0, 1.0)
    }

    /// Row `i`'s number as the sheet shows it.
    fn text(&self, i: u8) -> String {
        match i {
            0 => format!("{:.0}°", self.from),
            1 => format!("{:.2}s", self.leg),
            2 => format!("{:.2}", self.damp),
            3 => format!("{:.2}s", self.fade),
            _ => format!("{:.2}s", self.last),
        }
    }

    /// Move row `i` by `d` presses, keeping the fade inside the swing: the last
    /// overshoot is taken out before the move ends, so the two never cross.
    fn step(&mut self, i: u8, d: i8) {
        let (lo, hi) = TUNE_LIMITS[i as usize];
        let v = (self.get(i) + TUNE_STEPS[i as usize] * d as f32).clamp(lo, hi);
        match i {
            0 => self.from = v,
            1 => self.leg = v,
            2 => self.damp = v,
            3 => self.fade = v.min(self.last - 0.05),
            4 => self.last = v.max(self.fade + 0.10),
            _ => {}
        }
    }

    /// The numbers a tuning run wrote, if the save folder holds any.
    fn load() -> Option<Sway> {
        let text = std::fs::read_to_string(store::dir().join("sway.txt")).ok()?;
        let mut sway = Sway::default();
        for line in text.lines() {
            let mut parts = line.split_whitespace();
            let (Some(key), Some(value)) = (parts.next(), parts.next()) else { continue };
            let Ok(value) = value.parse::<f32>() else { continue };
            match key {
                "from" => sway.from = value.clamp(TUNE_LIMITS[0].0, TUNE_LIMITS[0].1),
                "leg" => sway.leg = value.clamp(TUNE_LIMITS[1].0, TUNE_LIMITS[1].1),
                "damp" => sway.damp = value.clamp(TUNE_LIMITS[2].0, TUNE_LIMITS[2].1),
                "fade" => sway.fade = value.clamp(TUNE_LIMITS[3].0, TUNE_LIMITS[3].1),
                "last" => sway.last = value.clamp(TUNE_LIMITS[4].0, TUNE_LIMITS[4].1),
                _ => {}
            }
        }
        Some(sway)
    }

    /// Writes the numbers where the next run reads them, and prints the source
    /// lines for the built-in ones, so a tuning run can be carried into the app.
    fn save(&self) -> std::io::Result<std::path::PathBuf> {
        let dir = store::dir();
        std::fs::create_dir_all(&dir)?;
        let path = dir.join("sway.txt");
        std::fs::write(
            &path,
            format!(
                "from {}\nleg {}\ndamp {}\nfade {}\nlast {}\n",
                self.from, self.leg, self.damp, self.fade, self.last
            ),
        )?;
        eprintln!(
            "const SWAY_FROM: f32 = {};\nconst SWAY_LEG: f32 = {};\nconst SWAY_DAMP: f32 = {};\nconst SWAY_FADE: f32 = {};\nconst SWAY_LAST: f32 = {};",
            self.from, self.leg, self.damp, self.fade, self.last
        );
        Ok(path)
    }
}

/// Where the labels sit, from the mocks' ink boxes.
const TITLE_X: f32 = 62.0;
const TITLE_CY: f32 = 48.5;
const TITLE_SIZE: f32 = 35.0;
/// The corner title, kept as the word and its place but not drawn: the drawings
/// of this round leave the top left empty. Turn it back on to show it again.
const TITLE_SHOWN: bool = false;
/// The phase's icon and its word under it.
const ICON_X: f32 = 61.0;
const ICON_Y: f32 = 204.0;
const ICON_SIZE: f32 = 65.0;
const PHASE_X: f32 = 61.0;
const PHASE_CY: f32 = 292.0;
const PHASE_SIZE: f32 = 35.0;
/// The words at the bottom left, at the size the mocks set them: a touch under
/// the phase's own word, in the cream strip the fruit leaves.
const WON_TEXT: f32 = 28.0;
/// The countdown's ink box, which its own glyphs are placed on: left of the
/// fruit, its middle a little above the hub. Every glyph is 65 tall, each digit
/// 30 wide and the colon 14, 3 clear between one and the next — so a digit steps
/// 33 and the colon's slot 17.
const CLOCK_X: f32 = 63.0;
const CLOCK_TOP: f32 = 341.0;
const DIGIT_W: f32 = 30.0;
const DIGIT_H: f32 = 65.0;
const COLON_W: f32 = 14.0;
const DIGIT_ADVANCE: f32 = DIGIT_W + 3.0;
const COLON_ADVANCE: f32 = COLON_W + 3.0;
/// The build's mark, small and centred under the fruit, kept as the word and its
/// place but not drawn, like the corner title. Turn it back on to show it again.
const MARK: &str = concat!("V ", env!("CARGO_PKG_VERSION"), " @FBOO");
const MARK_CX: f32 = 511.5;
const MARK_TOP: f32 = 651.0;
const MARK_SIZE: f32 = 18.3;
const MARK_SPACING: f32 = 0.16;
const MARK_SHOWN: bool = false;
const DOTS_X: f32 = 70.5;
const DOTS_Y: f32 = 656.5;
/// The reward over the dots, in the page's own words at the tally's size: its
/// left edge and the line it ends on, with a line between when it needs two,
/// each kept clear of the fruit's left edge at those heights.
const WON_X: f32 = 61.0;
const WON_CY: f32 = 620.0;
const WON_STEP: f32 = 44.0;
const WON_ROOM_TOP: f32 = 224.0;
const WON_ROOM: f32 = 280.0;
const DOT_GAP: f32 = 30.0;
const DOT_R: f32 = 5.0;
/// The settings and stats pages set nothing smaller than the home page's own
/// digits, and their page title a size over them, both at the mocks' 1024.
const PAGE_TEXT: f32 = 35.0;
const PAGE_TITLE: f32 = 44.0;
/// The hour in the top right corner, right-aligned where the mocks end it.
const HOUR_RIGHT: f32 = 966.0;
const HOUR_CY: f32 = 48.5;
const HOUR_SIZE: f32 = 28.5;
/// The mocks set the hour a touch wider than the face's own spacing.
const HOUR_SPACING: f32 = 0.085;

/// The capsules on the right, from the mocks: 107 × 62 with 23 between, and the
/// action itself 140 × 100, the four sharing the action's right edge.
const CAPSULE_W: f32 = 107.0;
const CAPSULE_TOP: f32 = 153.0;
const CAPSULE_H: f32 = 62.0;
const CAPSULE_GAP: f32 = 23.0;
const ACTION_X: f32 = 845.0;
const ACTION_W: f32 = 140.0;
const ACTION_H: f32 = 100.0;
const BUTTON_TEXT: f32 = 46.0;
/// The name a focused capsule spells to its left: the hint bar's own size and
/// colour, its last letter 11 clear of the capsule's rim.
const CAPSULE_LABEL_SIZE: f32 = 28.0;
const CAPSULE_LABEL_GAP: f32 = 11.0;
/// The right margin the column sits against: 1024 less the widest capsule.
const COLUMN_MARGIN: f32 = 1024.0 - (ACTION_X + ACTION_W);

/// Paints the countdown character by character from the drawing's own glyphs:
/// digits 30 × 65, the colon 14 × 65, three clear pixels between.
///
/// At the handheld's size the drawings scale by five eighths, and a glyph of
/// 18.75 × 40.6 over a fractional start is resampled by the texture sampler and
/// leaves a pale copy of itself beside it. Each glyph's box and start are put on
/// the screen's pixel grid instead: the step stays the drawings' own, only the
/// glyphs sit on whole pixels.
fn draw_clock(p: &mut Painter, text: &str, x: f32, y: f32, s: f32) {
    let unit = if p.scale > 0.0 { 1.0 / p.scale } else { 1.0 };
    let snap = |v: f32| (v / unit).round() * unit;
    let top = snap(y);
    let h = snap(DIGIT_H * s);
    let mut cursor = x;
    for ch in text.chars() {
        let (art, w, advance) = match ch {
            '0'..='9' => (&DIGITS[ch as usize - '0' as usize], DIGIT_W * s, DIGIT_ADVANCE * s),
            ':' => (&COLON, COLON_W * s, COLON_ADVANCE * s),
            _ => continue,
        };
        let w = snap(w);
        let key = Key::new(art, w, h, p.scale * p.dpi, 0.0, 0, Fit::Fill);
        if let Some(tex) = p.images.get(&key) {
            p.texture(tex, snap(cursor), top, w, h, rgb(0xffffff));
        }
        cursor += advance;
    }
}

/// The day and night switch under the capsules: a 32 px disc on the column's
/// middle, 32 under the last capsule.
const SWITCH_GAP: f32 = 30.0;
const SWITCH_W: f32 = 32.0;
const SWITCH_H: f32 = 32.0;
/// How far the disc's right edge stands in from the capsules'.
const SWITCH_INSET: f32 = 35.0;

// The statistics page, as the drawing lays it out: a card over the week and a
// column of tomatoes per day under it.

/// The card: its rim, and the trophy astride its top edge.
const WEEK_CARD_X: f32 = 100.0;
const WEEK_CARD_Y: f32 = 102.0;
const WEEK_CARD_W: f32 = 819.0;
const WEEK_CARD_H: f32 = 202.0;
const WEEK_CARD_R: f32 = 10.0;
const WEEK_TROPHY_X: f32 = 486.0;
const WEEK_TROPHY_TOP: f32 = 73.0;
const WEEK_TROPHY_SIZE: f32 = 48.0;
/// How far the gap in the card's top edge reaches past the trophy, each side.
const WEEK_TROPHY_GAP: f32 = 26.0;
const WEEK_TITLE_CY: f32 = 151.0;
/// The week's summary takes two lines over the card: what it adds up to, then
/// its best day.
const WEEK_LINE1_CY: f32 = 212.0;
const WEEK_LINE2_CY: f32 = 257.0;
/// The card's rim and the week's floor, a white that reads on the dark page.
const WEEK_RIM: Color = rgba(0xFFFFFF, 0x14);

/// The columns of tomatoes: their first centre, their step, the floor they stand
/// on and the highest a stack may reach, one tomato per session.
const WEEK_COL_X: f32 = 116.0;
const WEEK_COL_STEP: f32 = 131.83;
const WEEK_FLOOR: f32 = 589.0;
const WEEK_CEIL: f32 = 373.0;
const TOMATO: f32 = 34.0;
/// The most tomatoes a day's column stacks, however many sets it finished.
const WEEK_STACK: u32 = 8;
const TOMATO_STEP: f32 = 26.0;
const WEEK_NUM_SIZE: f32 = 38.0;
/// How far the count stands over the stack's top, and its own half height.
const WEEK_NUM_GAP: f32 = 11.0;
const WEEK_AXIS_Y: f32 = 591.0;
const WEEK_AXIS_H: f32 = 12.0;
const WEEK_LABEL_CY: f32 = 635.5;
const WEEK_LABEL_SIZE: f32 = 40.0;

/// A disc on the screen, narrowed to `narrow` of its width: a circle while the
/// fruit faces the player, an upright oval as it turns.
/// A picture stood on the vertical line through its middle and turned `deg`
/// away from the player, the eye `distance` off: each column of it is taller the
/// nearer it is, so the far side of the turn recedes and the way it went shows.
/// rayui's own `turned_quads` takes a render target, whose rows run the other
/// way; this one is laid on a picture loaded from a file, so its corners go the
/// way the file's own rows do. Call it inside [`Painter::turned_batch`]: the
/// columns are drawn premultiplied, as that batch expects.
/// The fruit's lean `t` seconds after the page came home: a spring let go from
/// [`SWAY_FROM`], damping as it swings. It passes square a quarter of a period
/// in, overshoots the other way, swings back a third as far, and keeps halving
/// until it hangs still — no corners in the speed, the way a real weight on a
/// spring settles.
fn sway_angle(t: f32, s: &Sway) -> f32 {
    let t = t.max(0.0);
    let rate = std::f32::consts::FRAC_PI_2 / s.leg.max(0.01);
    // The spring's last overshoot, taken out of it over the fade so the move ends
    // square instead of trembling on the spot.
    let left = ((s.last - t) / (s.last - s.fade).max(0.01)).clamp(0.0, 1.0);
    let fade = left * left * (3.0 - 2.0 * left);
    let angle = s.from * (-s.damp * t).exp() * (rate * t).cos() * fade;
    if angle.abs() < SWAY_STILL {
        0.0
    } else {
        angle.to_radians()
    }
}

/// Buzzes the pad raylib has open, for `secs` seconds, and says nothing back:
/// the second road to the same motor, for a build whose raylib implements
/// vibration. rayui's own raylib leaves it a no-op for the desktop backends it
/// builds (GLFW on macOS, DRM on the handheld's own binary), so a Mac gamepad
/// gets nothing from here; the handheld's runtime libraylib may answer instead.
fn buzz_pad(secs: f32) {
    unsafe {
        if ffi::IsGamepadAvailable(0) {
            ffi::SetGamepadVibration(0, PAD_BUZZ, PAD_BUZZ, secs);
        }
    }
}

/// The same road, held: `on` starts a buzz long enough for any turn, and `off`
/// asks for none, which stops it. A no-op on the desktop backends raylib builds.
fn buzz_pad_hold(on: bool) {
    unsafe {
        if ffi::IsGamepadAvailable(0) {
            let secs = if on { 60.0 } else { 0.0 };
            let level = if on { PAD_BUZZ } else { 0.0 };
            ffi::SetGamepadVibration(0, level, level, secs);
        }
    }
}

/// The lean a press gives the fruit, in radians: ten degrees the way the key
/// pointed, squared again by half a second, on the spring the page comes home
/// on — the same leg and damping the sheet holds, with the tail cut to the
/// press's own half second.
fn poke_angle(t: f32, dir: f32, tune: &Sway) -> f32 {
    let swing = Sway {
        from: POKE_FROM * dir,
        leg: tune.leg,
        damp: tune.damp,
        fade: POKE_LAST * 0.65,
        last: POKE_LAST,
    };
    sway_angle(t, &swing)
}

fn turned(p: &Painter, tex: ffi::Texture2D, cx: f32, cy: f32, w: f32, h: f32, squeeze: f32, far: f32) {
    let a = p.opacity.clamp(0.0, 1.0);
    if tex.id == 0 || w <= 0.0 || h <= 0.0 || a <= 0.0 {
        return;
    }
    let (cx, cy) = (cx + p.origin.0, cy + p.origin.1);
    let strips = if squeeze >= 0.999 { 1 } else { 24 };
    let t = (a * 255.0).round() as u8;
    // How far out towards either edge a column stands, from the middle out: the
    // edge that turns away stands shorter and the one coming round taller.
    let side = |u: f32| (u - 0.5) * 2.0;
    let taper = |u: f32| (1.0 - TURN_PERSPECTIVE * far * side(u)).clamp(0.86, 1.14);
    // The light stands to one side of the page, so a face turned that way takes
    // more of it and the other way less: the whole picture lifts or falls with
    // the way the turn goes, which is what tells a left turn from a right one on
    // a fruit that is the same shape either way.
    let glow = (1.0 + TURN_LIGHT * far).clamp(0.68, 1.24);
    let lit = |u: f32| {
        let shade = (1.0 - TURN_SHADE * far * side(u)).clamp(0.62, 1.08);
        (t as f32 * shade * glow).round().min(255.0) as u8
    };
    unsafe {
        ffi::rlCheckRenderBatchLimit(4 * strips);
        ffi::rlSetTexture(tex.id);
        ffi::rlBegin(ffi::RL_QUADS as i32);
        for strip in 0..strips {
            let (u0, u1) = (strip as f32 / strips as f32, (strip + 1) as f32 / strips as f32);
            // Each column lands where the turn carries it, its two upright edges
            // set by how far out they stand.
            let across = |u: f32| (u - 0.5) * w * squeeze;
            let (k0, k1) = (taper(u0), taper(u1));
            // Each column reaches a little past its neighbour: laid edge to edge
            // they leave hairline gaps the cream shows through.
            let reach = if strips > 1 { 0.8 } else { 0.0 };
            let (x0, x1) = (cx + across(u0) * k0, cx + across(u1) * k1 + reach);
            // The shade runs with the column's place rather than in steps from
            // strip to strip, so the turn reads as one surface.
            let (c0, c1) = (lit(u0), lit(u1));
            for (u, v, x, y, c) in [
                (u0, 0.0, x0, cy - h / 2.0 * k0, c0),
                (u0, 1.0, x0, cy + h / 2.0 * k0, c0),
                (u1, 1.0, x1, cy + h / 2.0 * k1, c1),
                (u1, 0.0, x1, cy - h / 2.0 * k1, c1),
            ] {
                ffi::rlColor4ub(c, c, c, t);
                ffi::rlTexCoord2f(u, v);
                ffi::rlVertex2f(x * p.scale, y * p.scale);
            }
        }
        ffi::rlEnd();
        ffi::rlSetTexture(0);
    }
}

fn disc(p: &mut Painter, cx: f32, cy: f32, r: f32, narrow: f32, c: Color) {
    let (w, radius) = (2.0 * r * narrow, r * narrow);
    p.rect(cx - r * narrow, cy - r, w, 2.0 * r, radius, c);
}

/// Splits the reward's line after its first exclamation, for a strip of cream
/// too narrow to hold the whole line at the tally's size.
fn split_reward(won: &str) -> Option<(&str, &str)> {
    let mark = won.find(['！', '!'])?;
    let after = mark + won[mark..].chars().next()?.len_utf8();
    let (head, tail) = (won[..after].trim(), won[after..].trim());
    (!tail.is_empty()).then_some((head, tail))
}

/// Paints the page, the fruit on it and the dial's hands: an hour hand fixed at
/// twelve and the minute hand at the minutes left, the wash between them turning
/// back towards twelve as the phase runs out. Left and right turn the fruit about
/// its upright axis, half a turn apiece, so the front goes and the back comes.
/// How bright the end-of-phase flash shows `since` seconds after the phase
/// ended: a quick rise and a slower fall for each of three pulses.
fn flash_at(since: f32) -> f32 {
    let mut shown: f32 = 0.0;
    for i in 0..3 {
        let t = since - i as f32 * FLASH_GAP;
        if (0.0..FLASH_PULSE).contains(&t) {
            shown = shown.max((t / FLASH_PULSE * std::f32::consts::PI).sin().powf(0.7));
        }
    }
    shown
}

/// The digit keys' words on the hint bar. Rayui letters Start and X from an
/// element's bindings and reads no arrows of its own, so the two digit keys are
/// put on the bar here, in the bar's own size, rounds and colours, to the left of
/// the words the framework draws: the mocks put the digit keys first, then the
/// back and the select.
///
/// The bar is walked from the right edge one word behind another, and the walk
/// is the framework's own: a word's box, eight clear of its round, then the
/// round, then twenty-eight clear of the next word. Taking the same step here
/// leaves the arrows' gap from the words the framework drew the same as the gap
/// between those words, which is what the mocks draw.
fn draw_digit_hints(
    p: &mut Painter,
    keys: &[(&str, String); 2],
    words: &[(&str, String)],
    ink: Color,
    paper: Color,
) {
    let (size, radius, gap) = (23.0, 14.0, 28.0);
    let cy = p.h - p.theme.density.bottom_bar / 2.0;
    // The right edge the next word ends on, moved back over the words the
    // framework drew: the arrows begin where those words leave off.
    let mut x = p.w - p.theme.density.margin;
    for (glyph, text) in words {
        x -= p.measure(text, size, Weight::Regular) + 8.0 + glyph_width(p, glyph, radius) + gap;
    }
    for (glyph, text) in keys.iter().rev() {
        let gw = glyph_width(p, glyph, radius);
        let lw = p.measure(text, size, Weight::Regular);
        // The word ends where the walk left off, its round eight to its left,
        // and the next word twenty-eight clear of that round.
        p.text_mid(text, x - lw, cy, size, Weight::Regular, ink);
        let right = x - lw - 8.0;
        draw_key_round(p, glyph, right - gw / 2.0, cy, gw / 2.0, ink, paper);
        x = right - gw - gap;
    }
}

/// How wide a key's round is on the bar: a circle for a single letter, a pill
/// for a word such as L, R or ←→.
fn glyph_width(p: &mut Painter, glyph: &str, radius: f32) -> f32 {
    if glyph.chars().count() == 1 {
        radius * 2.0
    } else {
        icons::pill_width(p, glyph, radius * 2.0)
    }
}

/// A key's round on the bar: the bar's own filled circle, with the arrows drawn
/// as the mocks draw them — a thick shaft and a broad head, far bolder than the
/// font's own arrow, which reads as a hairline at the bar's size.
fn draw_key_round(
    p: &mut Painter,
    glyph: &str,
    cx: f32,
    cy: f32,
    r: f32,
    ink: Color,
    paper: Color,
) {
    p.circle(cx, cy, r, ink);
    let dir = match glyph {
        "←" => -1.0,
        "→" => 1.0,
        _ => {
            // Anything else is a letter: the framework's own lettering, as the
            // bar draws it.
            p.text_center(glyph, cx, cy + r * 0.04, r * 1.35, Weight::Bold, paper);
            return;
        }
    };
    // The mock's arrow, measured off its cut: the head's base two tenths of the
    // round behind the middle, its point six tenths out, half the round tall,
    // and a shaft a quarter of the round thick running to the same six tenths.
    let base = cx + dir * r * 0.2;
    let tip = cx + dir * r * 0.6;
    let back = cx - dir * r * 0.6;
    p.triangle((tip, cy), (base, cy - r * 0.5), (base, cy + r * 0.5), paper);
    p.rect(
        base.min(back),
        cy - r * 0.135,
        (back - base).abs(),
        r * 0.27,
        0.0,
        paper,
    );
}

fn draw_face(p: &mut Painter, _r: Rect, face: &Face) {
    // The mocks are drawn on 1024 × 768; every measurement below is in those
    // pixels and lands here through `at`, which keeps the picture centred when
    // the window is not 4:3.
    let (screen_w, screen_h) = viewport();
    let s = (screen_w / 1024.0).max(screen_h / 768.0);
    let ox = (screen_w - 1024.0 * s) / 2.0;
    let at = |x: f32, y: f32| (ox + x * s, y * s);
    let skin = &face.skin;
    // The greeting leaves the page bare: the page, the fruit and its shadow are
    // drawn whole, and everything else comes in on `face.reveal`.
    let whole = p.opacity;
    let shown = whole * face.reveal;

    // The page: one flat colour, the drawings' cream by day and black by night,
    // with the fruit laid on it as its own layer so the turn can carry it off.
    let (ax, ay) = at(0.0, 0.0);
    p.rect(ax, ay, 1024.0 * s, 768.0 * s, 0.0, skin.page);

    // The shadow the fruit rests on: on the page, under everything else the
    // page draws, so the tally, the rule and the footer stay over it.
    let (shx, shy) = at(SHADOW_X, SHADOW_Y);
    let (shw, shh) = (SHADOW_W * s, SHADOW_H * s);
    let key = Key::new(&SHADOW, shw, shh, p.scale * p.dpi, 0.0, 0, Fit::Fill);
    if let Some(tex) = p.images.get(&key) {
        p.texture(tex, shx, shy, shw, shh, rgb(0xffffff));
    }

    p.opacity = shown;
    // The pair of chevrons the action sits between.
    let (arx, ary) = at(ARROWS_X, ARROWS_Y);
    let (arw, arh) = (ARROWS_W * s, ARROWS_H * s);
    let key = Key::new(&ARROWS, arw, arh, p.scale * p.dpi, 0.0, 0, Fit::Fill);
    if let Some(tex) = p.images.get(&key) {
        p.texture(tex, arx, ary, arw, arh, rgb(0xffffff));
        // The chevron on the side being pressed goes a shade deeper, so the pad
        // says which way the turn goes before the fruit starts on it. It is one
        // cut with the other, so each half is drawn again through a clip.
        for (i, held) in face.turn.iter().enumerate() {
            if !held {
                continue;
            }
            p.push_clip(Rect::new(arx + arw * 0.5 * i as f32, ary, arw * 0.5, arh));
            for _ in 0..skin.chevron_passes {
                p.texture(tex, arx, ary, arw, arh, skin.chevron);
            }
            p.pop_clip();
        }
    }

    // The ring the page owes the action after it brought the focus home.
    if face.home_ring {
        let (bx, by) = at(ACTION_X, capsule_top(2));
        let (bw, bh) = (ACTION_W * s, ACTION_H * s);
        p.focus_ring(bx, by, bw, bh, bh / 2.0, 0.0);
    }
    p.opacity = whole;

    let (cx, cy) = at(HUB_X, HUB_Y);
    // The turn stands on the fruit's own middle and keeps going the way it was
    // pressed: a quarter turn shows it edge on, half the back, three quarters
    // edge on again, the whole of it the front once more. Nothing is folded
    // back on itself, so pressing left keeps turning left.
    // The wobble the page comes home with rides on the same axis as the turn: it
    // is a few degrees off square on the way in, and the fruit is drawn as if the
    // pad had been pressed that far.
    let (sin, cos) = (face.flip + face.tilt + face.poke).sin_cos();
    let front = cos >= 0.0;
    let narrow = cos.abs();
    // Which edge is turning away: the way the turn is going. At rest there is
    // no edge away, and the wobble alone says which side is off.
    let far = sin;
    let across = |x: f32| cx + (x - cx) * narrow;

    if narrow > 0.01 {
        let art = if front { skin.face } else { skin.back };
        // Asked for at the cut's own size, once, and turned by the draw: a key
        // per angle would have the worker cut a texture for each frame of the
        // turn, and most would come back too late to be seen.
        let key = Key::new(art, FACE_W * s, FACE_H * s, p.scale * p.dpi, 0.0, 0, Fit::Fill);
        if let Some(tex) = p.images.get(&key) {
            let (_, face_cy) = at(0.0, FACE_Y + FACE_H / 2.0);
            let (fw, fh) = (FACE_W * s, FACE_H * s);
            p.turned_batch(|p| turned(p, tex, cx, face_cy, fw, fh, narrow, far));
        }
    }

    // The hands and the wash belong to the front of the dial: the back of the
    // fruit is bare, so they leave as it comes round.
    let deg = (face.seconds as f32 / 10.0).min(360.0);
    // The hands are ink on the face, not part of the picture: they thin with it
    // and are gone before it comes edge on, while they are too thin to read.
    let ink = ((narrow - 0.30) / 0.20).clamp(0.0, 1.0);
    if front && ink > 0.0 {
        let before = p.opacity;
        p.opacity *= ink;
        // The wash runs from twelve, clockwise, to the minute hand; a whole hour
        // closes it into a full disc, both ends meeting at twelve.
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
                    (across(cx + s0 * far), cy - c0 * far),
                    (across(cx + s1 * far), cy - c1 * far),
                    skin.wash,
                );
            }
        }

        // The hour hand stands at twelve for the whole phase; the minute hand is
        // the time left, so it walks back to twelve as the phase runs out.
        p.line(cx, cy, cx, cy - HOUR_LEN * s, HOUR_W * s, skin.hand);
        disc(p, cx, cy - HOUR_LEN * s, HOUR_W * s / 2.0, narrow, skin.hand);
        let (msin, mcos) = deg.to_radians().sin_cos();
        let (mx, my) = (cx + msin * MINUTE_LEN * s, cy - mcos * MINUTE_LEN * s);
        p.line(cx, cy, across(mx), my, MINUTE_W * s, skin.hand);
        disc(p, across(mx), my, MINUTE_W * s / 2.0, narrow, skin.hand);
        // The hub casts a soft dark-red shadow three pixels lower: ten discs,
        // each a twentieth of the shadow, thinning out to the rim.
        for step in 0..10 {
            let r = (HUB_R + HUB_SHADOW_SPREAD - step as f32) * s;
            disc(p, cx, cy + HUB_SHADOW_DROP * s, r, narrow, HUB_SHADOW);
        }
        disc(p, cx, cy, HUB_R * s, narrow, skin.mark);
        p.opacity = before;
    }

    p.opacity = shown;

    // The page's words on the left: the title — held back for now, the drawings
    // of this round leaving the corner empty — the phase's icon and word, the
    // set's place over them, and the countdown under them.
    if TITLE_SHOWN {
        let (title_x, title_y) = at(TITLE_X, TITLE_CY);
        p.text_mid(&face.title, title_x, title_y, TITLE_SIZE * s, Weight::Regular, skin.header);
    }

    let (icon_x, icon_y) = at(ICON_X, ICON_Y);
    let icon = ICON_SIZE * s;
    let key = Key::new(face.icon, icon, icon, p.scale * p.dpi, 0.0, 0, Fit::Fill);
    if let Some(tex) = p.images.get(&key) {
        p.texture(tex, icon_x, icon_y, icon, icon, rgb(0xffffff));
    }

    let (phase_x, phase_y) = at(PHASE_X, PHASE_CY);
    p.text_mid(&face.phase, phase_x, phase_y, PHASE_SIZE * s, Weight::Regular, skin.phase);

    // The countdown, in the drawings' own digit glyphs.
    let (clock_x, clock_y) = at(CLOCK_X, CLOCK_TOP);
    draw_clock(p, &face.clock, clock_x, clock_y, s);

    // The build's mark under the fruit, centred — held back with the title, for
    // the same reason — then the tally and the set's dots under the countdown.
    if MARK_SHOWN {
        let (mark_cx, mark_y) = at(MARK_CX, MARK_TOP);
        let mark_x = mark_cx - glyphs::width(p, MARK, MARK_SIZE * s, MARK_SPACING) / 2.0;
        // Drawn twice, a hair apart: the mocks set the mark a weight heavier than
        // the countdown's own face.
        glyphs::draw(p, MARK, mark_x, mark_y, MARK_SIZE * s, MARK_SPACING, skin.ink);
        glyphs::draw(p, MARK, mark_x + 0.45 * s, mark_y, MARK_SIZE * s, MARK_SPACING, skin.ink);
    }
    // The page's words at the bottom left, over the dots: the line for the phase
    // that just ended — or the long break's own line while it runs — and under
    // it the tomato a set that just closed earned. The mocks stack them in the
    // cream strip the fruit leaves, the last line on the dots' own step, each
    // sized to the room it has there.
    let mut lines: Vec<String> = Vec::new();
    if let Some(line) = face.notice.as_ref().or(face.hint.as_ref()) {
        lines.push(line.clone());
    }
    if let Some(won) = face.won.as_ref() {
        match split_reward(won) {
            Some((head, tail)) if p.measure(won, WON_TEXT * s, Weight::Regular) > WON_ROOM * s => {
                lines.push(head.to_string());
                lines.push(tail.to_string());
            }
            _ => lines.push(won.clone()),
        }
    }
    let bottom = lines.len().saturating_sub(1) as f32;
    for (index, line) in lines.iter().enumerate() {
        let last = index as f32 == bottom;
        let (x, cy) = at(WON_X, WON_CY - (bottom - index as f32) * WON_STEP);
        let want = WON_TEXT * s;
        let room = if last { WON_ROOM } else { WON_ROOM_TOP } * s;
        let measured = p.measure(line, want, Weight::Regular);
        let size = if measured > room { want * room / measured } else { want };
        p.text_mid(line, x, cy, size, Weight::Regular, HINT_INK);
    }

    for index in 0..face.rounds {
        let (dx, dy) = at(DOTS_X + index as f32 * DOT_GAP, DOTS_Y);
        let filled = index < face.cycle;
        let lit = if filled { skin.ink } else { DOT_OFF };
        p.circle(dx, dy, DOT_R * s, rgba_ink(lit, if filled { 0xFF } else { 0x4D }));
    }

    // The action, the mocks' filled capsule: the page's cream, lettered in the
    // page's own colour. The framework's focus ring still rings it. The four
    // capsules beside it draw themselves, so their focus can turn them red.
    let (bx, by) = at(ACTION_X, capsule_top(2));
    let (bw, bh) = (ACTION_W * s, ACTION_H * s);
    // One rounded shape, faded on its own colour: a rect and two discs stacked
    // would show their overlaps while they are see-through.
    p.rect(bx, by, bw, bh, bh / 2.0, rgba_ink(skin.pill, (255.0 * face.reveal).round().clamp(0.0, 255.0) as u8));
    let size = label_fit(p, &face.action, bw, s);
    p.text_center(&face.action, bx + bw / 2.0, by + bh / 2.0, size, Weight::Regular, skin.pill_ink);

    // The art covers the page's own top bar, so the hour and the battery are put
    // back on it, right-aligned as the mocks have them.
    let (hour_right, hour_cy) = at(HOUR_RIGHT, HOUR_CY);
    let hour = face.status.time_text();
    // These take their colour as an argument and never read the painter's
    // opacity, so the greeting carries it on the ink itself.
    let lit = (255.0 * face.reveal).round().clamp(0.0, 255.0) as u8;
    let header = rgba_ink(skin.header, lit);
    let hour_w = glyphs::draw_right(p, &hour, hour_right, hour_cy, HOUR_SIZE * s, HOUR_SPACING, header);
    if let Some(battery) = &face.status.battery {
        let height = 16.0 * s;
        let right = hour_right - hour_w - 16.0 * s;
        let tint = rgba_ink(if battery.charging || battery.percent > 15 { skin.header } else { skin.icon }, lit);
        rayui::icons::battery(
            p,
            right - height * 2.0,
            hour_cy,
            height,
            battery.percent,
            battery.charging,
            header,
            tint,
        );
    }

    // The flash a phase's end gets when it is not to be heard: three quick
    // washes over the page, the last of them fading out.
    if face.flash > 0.0 {
        let (fx, fy) = at(0.0, 0.0);
        p.rect(fx, fy, 1024.0 * s, 768.0 * s, 0.0, alpha(rgb(0xFFFFFF), face.flash * 0.8));
    }

    p.opacity = whole;
}

/// One of the capsules beside the action, drawn by its own element so the focus
/// can reach it: the drawings' cut of it — rim and icon in one file — grey at
/// rest and red under the focus, which also spells its name to the left.
fn draw_capsule(
    p: &mut Painter,
    r: Rect,
    s: &States,
    rest: &'static ImageSource,
    lit: &'static ImageSource,
    name: &str,
    ink: Color,
) {
    let scale = r.h / CAPSULE_H;
    draw_icon(p, r, s, rest, lit);
    if s.focused {
        p.text_right(
            name,
            r.x - CAPSULE_LABEL_GAP * scale,
            r.cy(),
            CAPSULE_LABEL_SIZE * scale,
            Weight::Regular,
            ink,
        );
    }
}

/// The day and night switch: the drawings' own moon on the day page and sun on
/// the night one, red under the focus.
fn draw_icon(
    p: &mut Painter,
    r: Rect,
    s: &States,
    rest: &'static ImageSource,
    lit: &'static ImageSource,
) {
    let face = if s.focused { lit } else { rest };
    let key = Key::new(face, r.w, r.h, p.scale * p.dpi, 0.0, 0, Fit::Fill);
    if let Some(tex) = p.images.get(&key) {
        p.texture(tex, r.x, r.y, r.w, r.h, rgb(0xffffff));
    }
}

/// The capsules' lettering at the mocks' size, shrunk to stay inside a narrow
/// capsule when a word is longer than the mocks' two characters.

/// A capsule: straight sides between two true semicircles. A rounded rect leans
/// on coarse corner tessellation and reads as a lozenge at this radius.
fn label_fit(p: &mut Painter, label: &str, capsule_w: f32, s: f32) -> f32 {
    let want = BUTTON_TEXT * s;
    let room = capsule_w - 22.0 * s;
    let measured = p.measure(label, want, Weight::Regular);
    if measured > room && measured > 0.0 {
        want * room / measured
    } else {
        want
    }
}

/// The top of the `index`th capsule: the action is the third, and taller.
fn capsule_top(index: usize) -> f32 {
    CAPSULE_TOP
        + index as f32 * (CAPSULE_H + CAPSULE_GAP)
        + if index > 2 { ACTION_H - CAPSULE_H } else { 0.0 }
}

/// The statistics page: the card over the week, the day's sets as a column of
/// tomatoes, and the weekdays under them, at the drawing's place and size.
/// Which way a click on a settings row steps it: the left arrow down, the right
/// arrow up, and anywhere else up, as a click has always worked.
fn arrow_step(x: f32, arrows: (f32, f32)) -> i8 {
    let left = arrows.0;
    if x >= left - 14.0 && x <= left + 14.0 {
        -1
    } else {
        1
    }
}

/// The pointer in the layout's own units, the way a click reports itself.
fn mouse_x() -> f32 {
    let scale = unsafe { raylib_sys::GetScreenWidth() } as f32 / viewport().0;
    (unsafe { raylib_sys::GetMouseX() }) as f32 / scale
}

/// Whether the right button went down this frame.
fn right_clicked() -> bool {
    unsafe {
        raylib_sys::IsMouseButtonPressed(
            raylib_sys::MouseButton::MOUSE_BUTTON_RIGHT as i32,
        )
    }
}

/// A settings row drawn the way the frame draws a choice row, but with its two
/// arrows always on screen: the value sits between them, and a pointer can step
/// it either way. It records where the arrows landed for the click.
/// A tuning row: its name on the left, its number on the right and the slider
/// between them, the knob standing where the number sits in its range. The page
/// under the sheet is the tomato's own red, so the row brings its colours.
fn draw_tune_row(p: &mut Painter, r: Rect, label: &str, value: &str, share: f32, s: &States) {
    let radius = p.theme.shape.medium;
    let block = r.grow(-3.0);
    if s.focused {
        p.rect(block.x, block.y, block.w, block.h, radius, TUNE_INK);
        p.focus_ring(block.x, block.y, block.w, block.h, radius, s.pop);
    } else {
        let a = if s.hovered || s.pressed { 0.85 } else { 0.55 };
        p.rect(block.x, block.y, block.w, block.h, radius, alpha(TUNE_BLOCK, a));
    }
    let ink = if s.focused { rgb(0xC53F31) } else { TUNE_INK };
    let faint = if s.focused { rgb(0x962D24) } else { alpha(TUNE_INK, 0.55) };
    let body = p.theme.text(Type::Body);
    let cy = r.cy();
    let left = r.x + 20.0;
    p.text_mid(label, left, cy, body.size, body.weight, ink);
    p.text_right(value, r.right() - 20.0, cy, body.size, Weight::Bold, ink);
    let x0 = left + 96.0;
    let x1 = r.right() - 20.0 - 96.0;
    let w = (x1 - x0).max(24.0);
    p.rect(x0, cy - 3.0, w, 6.0, 3.0, faint);
    if share > 0.0 {
        p.rect(x0, cy - 3.0, w * share, 6.0, 3.0, ink);
    }
    p.circle(x0 + w * share, cy, 8.0, ink);
}

/// Hands the page's first focus to the row the sheet was left on, and to no
/// other: only one row ever asks for it.
fn focus_if(el: Element<Msg>, idx: usize, want: usize) -> Element<Msg> {
    if idx == want {
        el.autofocus()
    } else {
        el
    }
}

/// A row the sheet has and does not draw: no size, no paint and, drawn by a
/// closure rather than one of the frame's own widgets, no ring either. Only the
/// frame's search sees it, which is what gives a step off either end of the
/// sheet somewhere to land. It writes its marker as it takes the focus, and the
/// tick then builds the sheet anew with the other end in hand.
fn round_row(mark: &Rc<Cell<usize>>, at: usize) -> Element<Msg> {
    let mark = mark.clone();
    custom(move |_, _, s| {
        if s.focused {
            mark.set(at);
        }
    })
    .focusable()
}

fn draw_value_row(
    p: &mut Painter,
    r: Rect,
    label: &str,
    value: &str,
    slot: &[String],
    arrows: &Cell<(f32, f32)>,
    s: &States,
) {
    let c = p.colors();
    let d = p.theme.density;
    let radius = p.theme.shape.medium;
    let block = r.grow(-7.0);
    if s.focused {
        p.rect(block.x, block.y, block.w, block.h, radius, c.surface_variant);
        p.focus_ring(block.x, block.y, block.w, block.h, radius, s.pop);
    } else if s.hovered || s.pressed {
        let a = if s.pressed { 1.0 } else { 0.7 };
        p.rect(block.x, block.y, block.w, block.h, radius, alpha(c.surface_variant, a));
    } else {
        p.rect(r.x + d.padding, r.bottom() - 1.0, r.w - d.padding * 2.0, 1.0, 0.0, alpha(c.outline, 0.6));
    }
    let body = p.theme.text(Type::Body);
    let cy = r.cy();
    let right = r.right() - d.padding;
    let value_right = right - 22.0;
    let fixed = slot
        .iter()
        .map(|v| p.measure(v, body.size, Weight::Bold))
        .fold(0.0, f32::max);
    let left_arrow = value_right - fixed - 20.0;
    let right_arrow = right - 8.0;
    let shown = p.fit(label, (left_arrow - 26.0 - r.x - d.padding).max(40.0), body.size, body.weight);
    let dim = if s.disabled { 0.5 } else { 1.0 };
    p.text_mid(&shown, r.x + d.padding, cy, body.size, body.weight, alpha(c.on_surface, dim));
    p.text_right(value, value_right, cy, body.size, Weight::Bold, alpha(c.primary, dim));
    let seen = if s.focused || s.hovered { 1.0 } else { 0.75 };
    icons::chevron(p, left_arrow, cy, 18.0, false, alpha(c.on_surface_variant, seen));
    icons::chevron(p, right_arrow, cy, 18.0, true, alpha(c.on_surface_variant, seen));
    arrows.set((left_arrow, right_arrow));
}

fn draw_week(
    p: &mut Painter,
    title: &str,
    lines: &[Vec<(String, bool)>],
    bars: &[(String, u32, bool)],
) {
    let (width, _) = viewport();
    let k = width / 1024.0;
    let c = p.colors();
    let at = |x: f32, y: f32| (x * k, y * k);

    // The card, with the trophy standing astride its top edge.
    let (card_x, card_y) = at(WEEK_CARD_X, WEEK_CARD_Y);
    let (card_w, card_h) = (WEEK_CARD_W * k, WEEK_CARD_H * k);
    let radius = WEEK_CARD_R * k;
    p.rect(card_x, card_y, card_w, card_h, radius, WEEK_RIM);
    p.rect(card_x + k, card_y + k, card_w - 2.0 * k, card_h - 2.0 * k, (radius - k).max(0.0), c.background_top);
    // The trophy stands astride the top edge, and the edge is cut away behind
    // it: a stretch of the card's own fill, as wide as the drawing's gap.
    let (gap_x, gap_y) = at(WEEK_TROPHY_X - WEEK_TROPHY_GAP, WEEK_CARD_Y);
    p.rect(gap_x, gap_y, (WEEK_TROPHY_SIZE + 2.0 * WEEK_TROPHY_GAP) * k, k, 0.0, c.background_top);
    let (trophy_x, trophy_y) = at(WEEK_TROPHY_X, WEEK_TROPHY_TOP);
    let trophy = WEEK_TROPHY_SIZE * k;
    let key = Key::new(&TROPHY, trophy, trophy, p.scale * p.dpi, 0.0, 0, Fit::Fill);
    if let Some(tex) = p.images.get(&key) {
        p.texture(tex, trophy_x, trophy_y, trophy, trophy, rgb(0xffffff));
    }

    let card_cx = card_x + card_w / 2.0;
    p.text_center(title, card_cx, WEEK_TITLE_CY * k, PAGE_TITLE * k, Weight::Bold, c.on_surface);
    // The summary line by line, each line of runs set in the page's greys with
    // its counts lifted out: the week's own counts in the tomato red, the best
    // day's in white.
    for (index, runs) in lines.iter().enumerate() {
        let cy = match index {
            0 => WEEK_LINE1_CY,
            _ => WEEK_LINE2_CY,
        } * k;
        let ink = if index == 0 { c.primary } else { c.on_surface };
        draw_runs(p, runs, card_cx, cy, PAGE_TEXT * k, ink);
    }

    // The week's floor the columns stand on.
    let (axis_x, axis_y) = at(WEEK_CARD_X, WEEK_AXIS_Y);
    p.rect(axis_x, axis_y, card_w, WEEK_AXIS_H * k, WEEK_AXIS_H * k / 2.0, WEEK_RIM);

    let floor = WEEK_FLOOR * k;
    let tomato = TOMATO * k;
    for (index, (label, count, today)) in bars.iter().enumerate() {
        let (cx, _) = at(WEEK_COL_X + index as f32 * WEEK_COL_STEP, 0.0);
        // A day's column is the sets it finished, one tomato each; a day with
        // none leaves the floor empty.
        // A day's stack stops at the eight tomatoes it may earn; a longer day
        // still writes its true number over the same height.
        let total = (*count).min(WEEK_STACK) as f32;
        if total > 0.0 {
            // Tall stacks overlap a little less, so the week never climbs into
            // the counts over it.
            let span = floor - WEEK_CEIL * k - tomato;
            let step = if total > 1.0 {
                (TOMATO_STEP * k).min((span / (total - 1.0)).max(2.0 * k))
            } else {
                TOMATO_STEP * k
            };
            // Laid from the group's top tomato down, each one over the last.
            for slot in (0..total as u32).rev() {
                let y = floor - tomato - slot as f32 * step;
                let key = Key::new(&TOMATO_RED, tomato, tomato, p.scale * p.dpi, 0.0, 0, Fit::Fill);
                if let Some(tex) = p.images.get(&key) {
                    p.texture(tex, cx - tomato / 2.0, y, tomato, tomato, rgb(0xffffff));
                }
            }
            // The count stands over the stack's top.
            let top = floor - tomato - (total - 1.0) * step;
            p.text_center(
                &count.to_string(),
                cx,
                top - (WEEK_NUM_GAP + WEEK_NUM_SIZE * 0.35) * k,
                WEEK_NUM_SIZE * k,
                Weight::Bold,
                c.on_surface,
            );
        }
        p.text_center(
            label,
            cx,
            WEEK_LABEL_CY * k,
            WEEK_LABEL_SIZE * k,
            Weight::Regular,
            if *today { c.primary } else { c.on_surface_variant },
        );
    }
}

/// Draws a line of text centred on `cx` at `cy`, its runs one after another: the
/// body in the page's grey, the runs marked as counts in `ink`.
fn draw_runs(p: &mut Painter, runs: &[(String, bool)], cx: f32, cy: f32, size: f32, ink: Color) {
    let body = p.colors().on_surface_variant;
    let width: f32 = runs
        .iter()
        .map(|(text, _)| p.measure(text, size, Weight::Regular))
        .sum();
    let mut x = cx - width / 2.0;
    for (text, count) in runs {
        let c = if *count { ink } else { body };
        x += p.text_mid(text, x, cy, size, Weight::Regular, c);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_steps_up_either_arrow_by_the_side_it_is_on() {
        let arrows = (700.0, 950.0);
        assert_eq!(arrow_step(700.0, arrows), -1, "on the left arrow");
        assert_eq!(arrow_step(686.0, arrows), -1, "the left arrow's edge");
        assert_eq!(arrow_step(714.0, arrows), -1, "still the left arrow");
        assert_eq!(arrow_step(950.0, arrows), 1, "on the right arrow");
        assert_eq!(arrow_step(800.0, arrows), 1, "the value between them");
        assert_eq!(arrow_step(600.0, arrows), 1, "the label's end");
        assert_eq!(arrow_step(1000.0, arrows), 1, "past the right arrow");
    }
}
