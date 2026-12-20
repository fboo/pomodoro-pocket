//! The app's own words, in the language Gizlet OS asks for through `GIZLET_LANG`.

use crate::timer::Phase;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Zh,
}

#[cfg(target_os = "emscripten")]
extern "C" {
    /// The page's answer, from `web/saves.js`: 1 for Chinese, 0 for anything else.
    fn pomodoro_chinese() -> i32;
}

impl Lang {
    /// Reads `GIZLET_LANG`, as Gizlet OS sets it; a browser page, which has no
    /// environment, asks its own page for the reader's language instead.
    pub fn from_env() -> Lang {
        match std::env::var("GIZLET_LANG") {
            Ok(value) if value.to_lowercase().starts_with("zh") => Lang::Zh,
            Ok(_) => Lang::En,
            Err(_) => Lang::from_page(),
        }
    }

    #[cfg(target_os = "emscripten")]
    fn from_page() -> Lang {
        // SAFETY: the page defines this function and only reads the browser's language.
        if unsafe { pomodoro_chinese() } == 1 { Lang::Zh } else { Lang::En }
    }

    #[cfg(not(target_os = "emscripten"))]
    fn from_page() -> Lang {
        Lang::En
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

    /// The line over the icon once the set's last session has closed it.
    /// The reward over the dots: the tomato the set that just closed earned.
    pub fn set_won(self, n: u32) -> String {
        match self {
            Lang::En => format!("Tomato {n} earned"),
            Lang::Zh => format!("恭喜获得第{n}个番茄"),
        }
    }

    pub fn set_closed(self) -> &'static str {
        match self {
            Lang::En => "Set complete · well done",
            Lang::Zh => "恭喜！本组完结",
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

    /// The hint for the key that swaps the day and the night.
    pub fn lights(self) -> &'static str {
        match self {
            Lang::En => "Lights",
            Lang::Zh => "开关灯",
        }
    }

    pub fn stats(self) -> &'static str {
        match self {
            Lang::En => "History",
            Lang::Zh => "统计",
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
            Lang::Zh => "结束提示音",
        }
    }

    pub fn minutes(self, value: u32) -> String {
        match self {
            Lang::En => format!("{value} min"),
            Lang::Zh => format!("{value} 分钟"),
        }
    }

    pub fn sessions(self, value: u8) -> String {
        match self {
            Lang::En => format!("{value}"),
            Lang::Zh => format!("{value} 个"),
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
            Lang::En => "This week, 7 days",
            Lang::Zh => "本周7日战绩",
        }
    }

    /// What the week adds up to, its best day, and what a tomato stands for.
    pub fn week_line(self, total: u32, best: u32, day: u8) -> String {
        match self {
            Lang::En => format!(
                "{total} sets this week, best day {} {best}, one tomato a set",
                self.weekday(day)
            ),
            Lang::Zh => format!(
                "本周共完成 {total} 组，最多一天是周{} {best} 组，每完成一组得 1 个番茄",
                self.weekday(day)
            ),
        }
    }

    pub fn nothing_yet(self) -> &'static str {
        match self {
            Lang::En => "Finish a set and it shows up here.",
            Lang::Zh => "完成一组专注，这里就会有记录。",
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

    pub fn leave_title(self) -> &'static str {
        match self {
            Lang::En => "Leave the timer?",
            Lang::Zh => "退出计时？",
        }
    }

    pub fn leave_body(self) -> &'static str {
        match self {
            Lang::En => "The countdown stops while you are away. Today's count is kept.",
            Lang::Zh => "退出会暂停当前倒计时，今日完成数会保留。",
        }
    }

    pub fn stay(self) -> &'static str {
        match self {
            Lang::En => "Stay",
            Lang::Zh => "留下",
        }
    }

    pub fn leave(self) -> &'static str {
        match self {
            Lang::En => "Leave",
            Lang::Zh => "退出",
        }
    }
}
