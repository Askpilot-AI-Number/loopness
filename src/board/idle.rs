//! The reviewers that are stuck (`docs/scenarios/board.md`): idle for `[reviewers] idle_minutes`
//! with no report, while nothing works for their review. The Architect gets 1 message for each idle
//! period.
//!
//! The hook of the CLI writes the time of the end of each turn into the pane. The board reads the
//! panes each 2 seconds, and it can miss a shorter turn: so it does not measure the time itself.
//!
//! The time in a pane goes with the pane. So the board also keeps the time of the last work of each
//! service of a review (`look`), in `waits.json`: a pane that closes does not end the idle time.

use crate::agentcli::{AGENT, IDLE_SINCE, STATE, WAITING};
use crate::board::messages::{self, Fact};
use crate::board::waits::{self, Look, ReviewerWait, ServiceLook, Store};
use crate::board::{Board, change};
use crate::config;
use crate::messaging::log;
use crate::mux::{Mux, PaneInfo, Tmux};
use crate::review::parts;
use crate::review::queue::WAITED;
use crate::session::reviewer::{COMPLETE, FOLDER, LEAD, REVIEW};
use crate::session::{Project, SHIP};
use crate::ui::sync::count;
use anyhow::Result;
use std::collections::BTreeSet;
use std::path::Path;

/// The pane option of a reviewer with the time of its last `REVIEWER IDLE` message, in seconds since
/// 1970. A new board pane reads it. A restore does not give it back.
pub const TOLD: &str = "@loopness-review-idle-told";

/// The pane options that the board reads for each pane of its session. `stuck` needs a list of the
/// panes with these options.
pub const OPTIONS: [&str; 11] = [
    AGENT, WAITING, SHIP, STATE, IDLE_SINCE, REVIEW, COMPLETE, LEAD, FOLDER, TOLD, WAITED,
];

/// A reviewer that is stuck.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stuck<'a> {
    pub pane: &'a PaneInfo,
    pub name: &'a str,
    /// Each service of the review with the state of its pane: `api (idle)`.
    pub services: Vec<String>,
    /// The start of the idle time, in seconds since 1970.
    pub since: u64,
    /// The time of the message for this idle time. None: the Architect did not get it.
    pub told: Option<u64>,
}

/// The value of 1 of `OPTIONS` in `pane`. Empty: not set.
fn option<'a>(pane: &'a PaneInfo, name: &str) -> &'a str {
    let at = OPTIONS.iter().position(|option| *option == name);
    at.and_then(|at| pane.options.get(at))
        .map_or("", String::as_str)
}

/// The time in the option `name` of `pane`.
fn time(pane: &PaneInfo, name: &str) -> Option<u64> {
    option(pane, name).parse().ok()
}

/// True when the CLI of `pane` is in a turn, or waits for a person. The options of a pane stay when its
/// CLI ends.
fn in_turn(pane: &PaneInfo) -> bool {
    option(pane, STATE) == "busy" || option(pane, WAITING) == "1"
}

/// True when the pane is not idle: its CLI runs, and it is in a turn or waits for a person.
fn works(pane: &PaneInfo) -> bool {
    !pane.dead && in_turn(pane)
}

/// The services of the review of `lead`.
fn services_of(lead: &PaneInfo) -> impl Iterator<Item = &str> {
    option(lead, REVIEW).split_whitespace()
}

/// What the board knows of the service `service` after the read `panes`. `before`: what it knew.
fn look_at(
    service: &str,
    before: Option<&ServiceLook>,
    panes: &[PaneInfo],
    now: u64,
) -> ServiceLook {
    let pane = panes.iter().find(|pane| option(pane, AGENT) == service);
    let look = match pane.filter(|pane| !pane.dead) {
        Some(pane) if works(pane) => Look::Works,
        Some(_) => Look::Idle,
        None => Look::Gone,
    };
    // A CLI that ended or a pane that closed in a turn worked until now. The board can miss the start
    // of the turn: then the options of the ended pane tell it, 1 time.
    let ended = look == Look::Gone
        && match before.map(|before| before.look) {
            Some(Look::Works) => true,
            Some(Look::Gone) => false,
            Some(Look::Idle) | None => pane.is_some_and(in_turn),
        };
    let last = pane.and_then(|pane| time(pane, IDLE_SINCE)).unwrap_or(0);
    ServiceLook {
        service: service.to_string(),
        look,
        worked: match ended {
            true => now,
            false => last.max(before.map_or(0, |before| before.worked)),
        },
    }
}

/// What the board knows of each service with a review after the read `panes` at the time `now`.
/// `before`: what it knew. With no pane in `panes`, tmux gave no list: nothing changes.
pub fn look(before: &[ServiceLook], panes: &[PaneInfo], now: u64) -> Vec<ServiceLook> {
    if panes.is_empty() {
        return before.to_vec();
    }
    let services: BTreeSet<&str> = panes.iter().flat_map(services_of).collect();
    let known = |service: &str| before.iter().find(|look| look.service == service);
    let looks = services.iter();
    looks
        .map(|service| look_at(service, known(service), panes, now))
        .collect()
}

/// The last time that the runner of the review of `lead` was alive: the gate and the parts work only
/// while it runs. 0 in solo mode.
fn runner_alive(lead: &PaneInfo) -> u64 {
    let folder = option(lead, FOLDER);
    if folder.is_empty() {
        return 0;
    }
    parts::load_state(Path::new(folder)).map_or(0, |state| state.alive)
}

/// The start of the idle time of the reviewer `lead` with the services `services`. None: it is not
/// idle, it sent its report, or a pane of its review works.
fn idle_since(lead: &PaneInfo, services: &[&ServiceLook], panes: &[PaneInfo]) -> Option<u64> {
    let idle = !lead.dead && !works(lead) && option(lead, STATE) == "idle";
    if !idle || option(lead, COMPLETE) == "1" {
        return None;
    }
    let own = time(lead, IDLE_SINCE)?;
    let name = option(lead, AGENT);
    let parts = || panes.iter().filter(|pane| option(pane, LEAD) == name);
    if services.iter().any(|service| service.look == Look::Works) || parts().any(works) {
        return None;
    }
    let last = parts().filter_map(|pane| time(pane, IDLE_SINCE));
    let last = last.chain(services.iter().map(|service| service.worked));
    // A gate that the reviewer started itself waited for a free place until this time.
    let waited = time(lead, WAITED).unwrap_or(0);
    last.chain([own, runner_alive(lead), waited]).max()
}

/// True when a message of the time `told` is about the idle time that started at `since`. A message of an
/// earlier idle time comes before the start of this one.
pub fn is_of_period(told: u64, since: u64) -> bool {
    told > since
}

/// `api (idle)`: the service `service` with the state of its pane, which does not work.
fn service_text(service: &str, panes: &[PaneInfo]) -> String {
    let state = match panes.iter().find(|pane| option(pane, AGENT) == service) {
        None => "no pane",
        Some(pane) if pane.dead => "ended",
        Some(_) => "idle",
    };
    format!("{service} ({state})")
}

/// The reviewers in `panes` that are stuck at the time `now` (seconds since 1970): idle for `minutes`
/// full minutes. 0 minutes turns the check off. `looks`: the result of `look` for the same `panes`.
pub fn stuck<'a>(
    panes: &'a [PaneInfo],
    looks: &[ServiceLook],
    minutes: u64,
    now: u64,
) -> Vec<Stuck<'a>> {
    if minutes == 0 {
        return Vec::new();
    }
    let of = |pane| {
        let services: Vec<&ServiceLook> = services_of(pane)
            .filter_map(|service| looks.iter().find(|look| look.service == service))
            .collect();
        let since = idle_since(pane, &services, panes)?;
        (now.saturating_sub(since) / 60 >= minutes).then(|| Stuck {
            pane,
            name: option(pane, AGENT),
            services: services
                .iter()
                .map(|look| service_text(&look.service, panes))
                .collect(),
            since,
            told: time(pane, TOLD).filter(|told| is_of_period(*told, since)),
        })
    };
    // Only the lead pane of a reviewer has the services of a review.
    let leads = panes.iter().filter(|pane| !option(pane, REVIEW).is_empty());
    leads.filter_map(of).collect()
}

/// The message to the Architect.
pub fn message(stuck: &Stuck, now: u64) -> String {
    let minutes = now.saturating_sub(stuck.since) / 60;
    format!(
        "REVIEWER IDLE {}: idle for {}, and its review is not complete. Services: {}.",
        stuck.name,
        count(minutes as usize, "minute"),
        stuck.services.join(", ")
    )
}

/// A reviewer that is stuck now, for its message that waits.
pub struct StuckNow {
    pub name: String,
    /// The start of the idle time, in seconds since 1970.
    pub since: u64,
    /// The pane has the mark of the message.
    pub marked: bool,
    /// The text of the message now.
    pub text: String,
}

/// The reviewers that are stuck now. It reads the panes: the message can wait for a long time before it
/// goes.
pub fn facts(project: &Project) -> Result<Vec<StuckNow>> {
    let panes = Tmux::loopness().panes(project.session(), &OPTIONS)?;
    let now = parts::now();
    let looks = look(&waits::load(&project.state()).services, &panes, now);
    // `idle_minutes` can change while the board runs.
    let minutes = config::load(&project.root)?.reviewers.idle_minutes;
    let fact = |stuck: Stuck| StuckNow {
        name: stuck.name.to_string(),
        since: stuck.since,
        marked: stuck.told.is_some(),
        text: message(&stuck, now),
    };
    let stuck = stuck(&panes, &looks, minutes, now);
    Ok(stuck.into_iter().map(fact).collect())
}

/// 1 round of the check: put the stuck reviewers for the section `WAITS` into `store`. The board gets a
/// message for each reviewer that the Architect does not know yet, and the loop log gets 1 line for
/// each. The message comes before the mark in the pane: when the board ends between them, the next board
/// finds the message, and it sets the mark. The message also comes before `store`: a popup that reads the
/// time of the message there also finds the message. The result is true with a new mark.
pub fn round(project: &Project, tmux: &Tmux, panes: &[PaneInfo], store: &Store) -> bool {
    let now = parts::now();
    let looks = look(&store.get().services, panes, now);
    let mut stuck = stuck(panes, &looks, project.config.reviewers.idle_minutes, now);
    let new: Vec<&mut Stuck> = stuck.iter_mut().filter(|s| s.told.is_none()).collect();
    let marked = !new.is_empty() && tell(project, tmux, new, now);
    let waits = stuck
        .iter()
        .map(|stuck| ReviewerWait {
            name: stuck.name.to_string(),
            services: stuck.services.clone(),
            since: log::utc_stamp(stuck.since),
            told: stuck.told.map_or(String::new(), log::utc_stamp),
        })
        .collect();
    store.change(|all| {
        all.services = looks;
        all.reviewers = waits;
    });
    marked
}

/// The time of the message that waits for the idle period of `stuck`: a round before this one did not
/// set the mark.
fn waiting(board: &Board, stuck: &Stuck) -> Option<u64> {
    let mut waiting = board.messages.iter().filter(|m| m.end.is_none());
    waiting.find_map(|message| match &message.fact {
        Fact::Reviewer { name, told } if name == stuck.name && is_of_period(*told, stuck.since) => {
            Some(*told)
        }
        _ => None,
    })
}

/// Give the board a message for each of `new`, then set its mark and its time `told`. With no message in
/// the board file or no mark, `told` stays None, and the next round tries again. The result is true when
/// a pane got a mark.
fn tell(project: &Project, tmux: &Tmux, mut new: Vec<&mut Stuck>, now: u64) -> bool {
    let state = project.state();
    let added = change(&state, |board| {
        let mut times = Vec::new();
        let mut lines = Vec::new();
        for stuck in &new {
            times.push(waiting(board, stuck).unwrap_or_else(|| {
                let text = message(stuck, now);
                lines.push(format!("reviewer idle: {text}"));
                let name = stuck.name.to_string();
                messages::add(board, text, Fact::Reviewer { name, told: now });
                now
            }));
        }
        Ok((times, lines))
    });
    let Ok((times, lines)) = added else {
        return false;
    };
    for line in lines {
        log::write(&state, &line);
    }
    for (stuck, told) in new.iter_mut().zip(times) {
        let mark = tmux.set_pane_option(&stuck.pane.id, TOLD, &told.to_string());
        stuck.told = mark.is_ok().then_some(told);
    }
    new.iter().any(|stuck| stuck.told.is_some())
}
