//! Claims on the action layer: who wants which action, at what priority, and whether it is
//! held while renewed or played once. [`judge`] decides whether a new claim starts, renews
//! the current one or is refused.

/// How long a claim lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    /// While it is renewed every frame.
    While,
    /// Once: the action plays to its end.
    Once,
}

/// A request to play an action at a priority.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim {
    /// The action's name.
    pub name: String,
    /// Priority; higher interrupts lower.
    pub priority: u8,
    /// How long it lasts.
    pub keep: Keep,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveClaim {
    pub name: String,
    pub priority: u8,
    pub keep: Keep,
    pub renewed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Start,
    Renew,
    Refuse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Running {
    pub cancellable: bool,
    pub recovering: bool,
}

pub fn judge(
    active: Option<&ActiveClaim>,
    running: Option<Running>,
    spent: Option<&str>,
    wanted: &Claim,
) -> Verdict {
    if wanted.keep == Keep::While && spent == Some(wanted.name.as_str()) {
        return Verdict::Refuse;
    }
    let cancellable = running.is_none_or(|running| running.cancellable);
    let recovering = running.is_some_and(|running| running.recovering);
    let Some(active) = active else {
        return if cancellable {
            Verdict::Start
        } else {
            Verdict::Refuse
        };
    };
    if active.name == wanted.name {
        return match wanted.keep {
            Keep::While => Verdict::Renew,
            Keep::Once if cancellable || wanted.priority > active.priority => Verdict::Start,
            Keep::Once => Verdict::Refuse,
        };
    }
    if active.keep == Keep::Once && recovering {
        return Verdict::Start;
    }
    let outranked =
        wanted.priority < active.priority || (wanted.priority == active.priority && active.renewed);
    if outranked || (!cancellable && wanted.priority <= active.priority) {
        Verdict::Refuse
    } else {
        Verdict::Start
    }
}
