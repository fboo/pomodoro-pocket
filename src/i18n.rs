//! The app's own words, in the language Gizlet OS asks for through `GIZLET_LANG`.

use crate::timer::Phase;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Zh,
}

impl Lang {
    /// Reads `GIZLET_LANG`, as Gizlet OS sets it; a desktop run without one
    /// speaks English.
    pub fn from_env() -> Lang {
        match std::env::var("GIZLET_LANG") {
            Ok(value) if value.to_lowercase().starts_with("zh") => Lang::Zh,
            _ => Lang::En,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Lang::En => "Pomodoro",
            Lang::Zh => "番茄钟",
        }
    }

    pub fn phase(self, phase: Phase) -> &'static str {
        match (self, phase) {
            (Lang::En, Phase::Focus) => "Focus",
            (Lang::En, Phase::ShortBreak) => "Short break",
            (Lang::En, Phase::LongBreak) => "Long break",
            (Lang::Zh, Phase::Focus) => "专注",
            (Lang::Zh, Phase::ShortBreak) => "休息",
            (Lang::Zh, Phase::LongBreak) => "长休",
        }
    }

    /// The label of the main button.
    pub fn main_action(self, running: bool) -> &'static str {
        match (self, running) {
            (Lang::En, true) => "Pause",
            (Lang::En, false) => "Start",
            (Lang::Zh, true) => "暂停",
            (Lang::Zh, false) => "开始",
        }
    }

    /// The line above the digits once a focus session has ended.
    pub fn did_focus(self) -> &'static str {
        match self {
            Lang::En => "Well done · take a break",
            Lang::Zh => "辛苦了！休息一下",
        }
    }

    /// The line above the digits once a break has ended.
    pub fn did_break(self) -> &'static str {
        match self {
            Lang::En => "Break over · keep going",
            Lang::Zh => "休息结束！继续加油～",
        }
    }

    pub fn skip(self) -> &'static str {
        match self {
            Lang::En => "Skip",
            Lang::Zh => "跳过",
        }
    }

    pub fn reset(self) -> &'static str {
        match self {
            Lang::En => "Reset",
            Lang::Zh => "重置",
        }
    }

    pub fn today(self, count: u32) -> String {
        match self {
            Lang::En => match count {
                1 => "1 tomato today".into(),
                n => format!("{n} tomatoes today"),
            },
            Lang::Zh => format!("今日战绩 {count} 个番茄"),
        }
    }

    /// The line over the icon while the long break of a closed set runs.
    pub fn long_break(self) -> &'static str {
        match self {
            Lang::En => "You did it · take a long rest",
            Lang::Zh => "休息～休息一会儿",
        }
    }

    /// The reward over the dots: the tomato the set that just closed earned.
    pub fn set_won(self, n: u32) -> String {
        match self {
            Lang::En => format!("Tomato {n} earned"),
            Lang::Zh => format!("获得今日第{n}个番茄"),
        }
    }

    /// The line the closed set gets, over the reward the mocks put under it.
    pub fn set_closed(self) -> &'static str {
        match self {
            Lang::En => "Set complete · well done",
            Lang::Zh => "恭喜！本组完成",
        }
    }

    /// The line that stays on screen while the next phase waits.
    pub fn time_is_up(self, ended: Phase) -> &'static str {
        match (self, ended) {
            (Lang::En, Phase::Focus) => "Focus done · take a break",
            (Lang::En, _) => "Break over · back to focus",
            (Lang::Zh, Phase::Focus) => "专注完成 · 该休息了",
            (Lang::Zh, _) => "休息结束 · 回到专注",
        }
    }

    /// The short message that slides in when a phase ends.
    pub fn finished_toast(self, ended: Phase) -> &'static str {
        match (self, ended) {
            (Lang::En, Phase::Focus) => "Stand up and stretch",
            (Lang::En, _) => "Ready for the next session",
            (Lang::Zh, Phase::Focus) => "起身活动一下",
            (Lang::Zh, _) => "准备下一轮",
        }
    }

    /// The two small buttons that open the other screens.
    pub fn settings(self) -> &'static str {
        match self {
            Lang::En => "Settings",
            Lang::Zh => "设置",
        }
    }

    pub fn stats(self) -> &'static str {
        match self {
            Lang::En => "History",
            Lang::Zh => "统计",
        }
    }

    /// The pad's three digit keys, as the hint bar says them while the timer
    /// stands still.
    pub fn add_second(self) -> &'static str {
        match self {
            Lang::En => "+ sec",
            Lang::Zh => "+ 秒",
        }
    }

    pub fn add_minute(self) -> &'static str {
        match self {
            Lang::En => "+ min",
            Lang::Zh => "+ 分",
        }
    }

    pub fn zero_digits(self) -> &'static str {
        match self {
            Lang::En => "Zero",
            Lang::Zh => "归零",
        }
    }

    pub fn back_to_timer(self) -> &'static str {
        match self {
            Lang::En => "Back",
            Lang::Zh => "返回计时",
        }
    }

    /// A settings row's label, and the value it shows.
    pub fn focus_len(self) -> &'static str {
        match self {
            Lang::En => "Focus",
            Lang::Zh => "专注时长",
        }
    }

    pub fn short_len(self) -> &'static str {
        match self {
            Lang::En => "Short break",
            Lang::Zh => "短休时长",
        }
    }

    pub fn long_len(self) -> &'static str {
        match self {
            Lang::En => "Long break",
            Lang::Zh => "长休时长",
        }
    }

    pub fn rounds_row(self) -> &'static str {
        match self {
            Lang::En => "Focus per set",
            Lang::Zh => "每组专注数",
        }
    }

    pub fn chime_row(self) -> &'static str {
        match self {
            Lang::En => "Chime when a phase ends",
            Lang::Zh => "倒计时结束播提示音",
        }
    }

    /// The switch that has the pad's motor say a phase ended.
    pub fn buzz_row(self) -> &'static str {
        match self {
            Lang::En => "Buzz when a phase ends",
            Lang::Zh => "倒计时结束震动提示",
        }
    }

    /// The switch that clicks the pad as its keys go down.
    pub fn click_row(self) -> &'static str {
        match self {
            Lang::En => "Key sounds",
            Lang::Zh => "按键音效",
        }
    }

    /// The switch that turns the fruit to its back while a break runs.
    pub fn flip_row(self) -> &'static str {
        match self {
            Lang::En => "Turn the dial over on breaks",
            Lang::Zh => "休息时钟表转为背面",
        }
    }

    pub fn minutes(self, value: u32) -> String {
        match self {
            Lang::En => format!("{value} min"),
            Lang::Zh => format!("{value}分钟"),
        }
    }

    pub fn sessions(self, value: u8) -> String {
        match self {
            Lang::En => format!("{value}"),
            Lang::Zh => format!("{value}个"),
        }
    }

    pub fn on(self) -> &'static str {
        match self {
            Lang::En => "On",
            Lang::Zh => "开",
        }
    }

    pub fn off(self) -> &'static str {
        match self {
            Lang::En => "Off",
            Lang::Zh => "关",
        }
    }

    pub fn defaults(self) -> &'static str {
        match self {
            Lang::En => "Reset defaults",
            Lang::Zh => "恢复默认",
        }
    }

    pub fn done(self) -> &'static str {
        match self {
            Lang::En => "Done",
            Lang::Zh => "完成",
        }
    }

    /// The settings page's footnote, a line at a time so each one fits.
    /// The settings page's footnote, a line at a time so each one fits.
    pub fn length_hint(self) -> &'static [&'static str] {
        match self {
            Lang::En => &[
                "25 minutes of focus and 5 of break, a 15-minute long break every 4 rounds.",
                "Up ↑ ↓ pick a row, left ← → change a value.",
                "A change applies at once while idle, otherwise from the next phase.",
            ],
            Lang::Zh => &[
                "默认25分钟专注、5分钟短休，每完成4轮再给15分钟长休。",
                "上下 ↑ ↓ 键切换选项，左右 ← → 键加减数值。",
                "修改空闲时立刻生效，计时中从下一段开始生效。",
            ],
        }
    }

    /// The statistics screen.
    pub fn week_title(self) -> &'static str {
        match self {
            Lang::En => "This week",
            Lang::Zh => "本周统计",
        }
    }

    /// What the week adds up to: the sets finished, and the sessions they took.
    /// A run marked true is a count, which the page sets in its own colour.
    pub fn week_total(self, sets: u32, focus: u32) -> Vec<(String, bool)> {
        match self {
            Lang::En => vec![
                (sets.to_string(), true),
                (" sets, ".into(), false),
                (focus.to_string(), true),
                (" sessions this week".into(), false),
            ],
            Lang::Zh => vec![
                ("本周共完成 ".into(), false),
                (sets.to_string(), true),
                (" 组 ".into(), false),
                (focus.to_string(), true),
                (" 个专注".into(), false),
            ],
        }
    }

    /// The day or days that finished the most sets, and what they finished.
    /// `days` holds the weekdays, already in the language of the page.
    pub fn week_best(self, days: &[String], best: u32, focus: u32) -> Vec<(String, bool)> {
        let joined = match self {
            Lang::En => days.join(", "),
            Lang::Zh => format!("周{}", days.join("、")),
        };
        let tied = days.len() > 1;
        match self {
            Lang::En => vec![
                ("Best day [".into(), false),
                (joined, false),
                ("], ".into(), false),
                ((if tied { "each " } else { "" }).into(), false),
                (best.to_string(), true),
                (" sets, ".into(), false),
                (focus.to_string(), true),
                (" sessions".into(), false),
            ],
            Lang::Zh => vec![
                ("最多一天【".into(), false),
                (joined, false),
                ("】".into(), false),
                ((if tied { "各完成 " } else { "完成 " }).into(), false),
                (best.to_string(), true),
                (" 组 ".into(), false),
                (focus.to_string(), true),
                (" 个专注".into(), false),
            ],
        }
    }

    pub fn nothing_yet(self) -> &'static str {
        match self {
            Lang::En => "Finish a set and you earn 1 tomato.",
            Lang::Zh => "每完成一组“专注”得 1 个番茄",
        }
    }

    pub fn weekday(self, index: u8) -> &'static str {
        match (self, index % 7) {
            (Lang::En, 0) => "Mon",
            (Lang::En, 1) => "Tue",
            (Lang::En, 2) => "Wed",
            (Lang::En, 3) => "Thu",
            (Lang::En, 4) => "Fri",
            (Lang::En, 5) => "Sat",
            (Lang::En, _) => "Sun",
            (Lang::Zh, 0) => "一",
            (Lang::Zh, 1) => "二",
            (Lang::Zh, 2) => "三",
            (Lang::Zh, 3) => "四",
            (Lang::Zh, 4) => "五",
            (Lang::Zh, 5) => "六",
            (Lang::Zh, _) => "日",
        }
    }

    /// The hub's cards: the two apps a later version brings, and the quit that
    /// stands where the leave dialog used to.
    pub fn hub_music(self) -> &'static str {
        match self {
            Lang::En => "Pomodoro music",
            Lang::Zh => "番茄音乐",
        }
    }

    pub fn hub_calendar(self) -> &'static str {
        match self {
            Lang::En => "Pomodoro calendar",
            Lang::Zh => "番茄日历",
        }
    }

    pub fn hub_quit(self) -> &'static str {
        match self {
            Lang::En => "Quit",
            Lang::Zh => "退出",
        }
    }

    /// The line under each card's fruit.
    pub fn hub_timer_note(self) -> &'static str {
        match self {
            Lang::En => "25 minute focus and a 5 minute break by default, with a \
                         15 minute long break after every four rounds.",
            Lang::Zh => "默认 25 分钟专注、5 分钟短休，\n每完成四轮再给 15 分钟长休。",
        }
    }

    pub fn hub_music_note(self) -> &'static str {
        match self {
            Lang::En => "A free music player from the net that also plays local MP3s",
            Lang::Zh => "在线免费音乐播放器，\n可放本地MP3",
        }
    }

    pub fn hub_calendar_note(self) -> &'static str {
        match self {
            Lang::En => "Lunar terms, study plans and the timer's record",
            Lang::Zh => "农历节气，学习计划\n与番茄钟打卡记录",
        }
    }

    pub fn hub_quit_note(self) -> &'static str {
        match self {
            Lang::En => "Save today's tomatoes and close",
            Lang::Zh => "保存今天的番茄并退出",
        }
    }

    /// The quit card's question, and the two answers under it.
    pub fn hub_quit_ask(self) -> &'static str {
        match self {
            Lang::En => "Quit now?",
            Lang::Zh => "确认退出？",
        }
    }

    pub fn hub_cancel(self) -> &'static str {
        match self {
            Lang::En => "Stay",
            Lang::Zh => "取消",
        }
    }

    /// The leave card's question, and the two answers under it.
    pub fn leave_title(self) -> &'static str {
        match self {
            Lang::En => "Quit?",
            Lang::Zh => "确认退出？",
        }
    }

    pub fn stay(self) -> &'static str {
        match self {
            Lang::En => "Cancel",
            Lang::Zh => "取消",
        }
    }

    pub fn leave(self) -> &'static str {
        match self {
            Lang::En => "Confirm",
            Lang::Zh => "确认",
        }
    }
}
