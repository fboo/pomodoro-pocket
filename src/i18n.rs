//! The app's own words, in the language Gizlet OS asks for through `GIZLET_LANG`.

use crate::timer::Phase;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Zh,
}

impl Lang {
    /// Reads `GIZLET_LANG`; anything but Chinese gets English.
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
            (Lang::Zh, Phase::ShortBreak) => "短休",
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
    pub fn did_focus(self, done: u8, rounds: u8) -> String {
        match self {
            Lang::En => format!("Focus {done}/{rounds} done, break"),
            Lang::Zh => format!("专注 {done}/{rounds} 完成，休息"),
        }
    }

    /// The line above the digits once a break has ended.
    pub fn did_break(self) -> &'static str {
        match self {
            Lang::En => "Break done, back to focus",
            Lang::Zh => "休息完成，继续专注",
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
                1 => "1 session done today".into(),
                n => format!("{n} sessions done today"),
            },
            Lang::Zh => format!("今天已完成 {count} 个"),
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

    pub fn step_of_set(self, cycle: u8, rounds: u8) -> String {
        match self {
            Lang::En => format!("Set {}/{}", cycle, rounds),
            Lang::Zh => format!("第 {}/{} 个", cycle, rounds),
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

    pub fn length_hint(self) -> &'static str {
        match self {
            Lang::En => "A change applies at once while idle, otherwise from the next phase.",
            Lang::Zh => "空闲时立刻生效，计时中从下一段开始；左右键调整数值。",
        }
    }

    /// The statistics screen.
    pub fn week_title(self) -> &'static str {
        match self {
            Lang::En => "Last 7 days",
            Lang::Zh => "近 7 天",
        }
    }

    pub fn week_total(self, total: u32) -> String {
        match self {
            Lang::En => format!("{total} sessions this week"),
            Lang::Zh => format!("本周共 {total} 个"),
        }
    }

    pub fn week_best(self, best: u32) -> String {
        match self {
            Lang::En => format!("Best day {best}"),
            Lang::Zh => format!("最多一天 {best} 个"),
        }
    }

    pub fn nothing_yet(self) -> &'static str {
        match self {
            Lang::En => "Finish a focus session and it shows up here.",
            Lang::Zh => "完成一次专注，这里就会有记录。",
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
