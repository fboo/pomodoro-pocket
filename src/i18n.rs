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
    pub fn main_action(self, running: bool, finished: bool) -> &'static str {
        match (self, running, finished) {
            (Lang::En, true, _) => "Pause",
            (Lang::En, false, true) => "Continue",
            (Lang::En, false, false) => "Start",
            (Lang::Zh, true, _) => "暂停",
            (Lang::Zh, false, true) => "继续",
            (Lang::Zh, false, false) => "开始",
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
            Lang::Zh => format!("今日已完成 {count} 个"),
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
    pub fn finished_toast(self, ended: Phase, today: u32) -> String {
        match (self, ended) {
            (Lang::En, Phase::Focus) => format!("{today} done today"),
            (Lang::En, _) => "Ready for the next session".into(),
            (Lang::Zh, Phase::Focus) => format!("今日第 {today} 个"),
            (Lang::Zh, _) => "准备下一轮".into(),
        }
    }

    pub fn step_of_set(self, cycle: u8) -> String {
        match self {
            Lang::En => format!("Set {}/{}", cycle, crate::timer::SET),
            Lang::Zh => format!("第 {}/{} 个", cycle, crate::timer::SET),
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
