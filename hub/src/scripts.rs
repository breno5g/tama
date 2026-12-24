//! What scripts tell the user: alerts, and the progress of long jobs.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

const ALERTS: usize = 50;
const ALERT_TTL_SECS: u64 = 24 * 60 * 60;
/// A job that says nothing for this long was probably killed.
const JOB_TTL_SECS: u64 = 12 * 60 * 60;
/// Each change wakes a sleeping phone.
const JOB_NOTICE_SECS: u64 = 10;
const TEXT_CHARS: usize = 2_000;

#[derive(Debug, Default, Deserialize, Serialize)]
pub struct NewAlert {
    pub text: String,
    pub title: Option<String>,
    /// Which script it is from.
    pub origin: Option<String>,
    #[serde(default)]
    pub is_error: bool,
    /// Shown without a sound.
    #[serde(default)]
    pub is_silent: bool,
    /// A page about it.
    pub url: Option<String>,
    /// A file on this computer, or an address from where to copy it.
    pub image: Option<String>,
    /// What it opens in the app: the full path of a file, or the address of a server of this computer.
    #[serde(skip_deserializing)]
    pub show: Option<String>,
    /// The conversation that shows it.
    #[serde(skip_deserializing)]
    pub session_id: Option<String>,
}

/// What `tama-hub show` prints, which is how it stays in the conversation.
#[derive(Debug, PartialEq, Deserialize, Serialize)]
pub struct Shown {
    pub show: String,
    pub text: String,
}

impl Shown {
    const MARK: &str = "shown: ";

    pub fn line(&self) -> String {
        format!("{}{}", Self::MARK, serde_json::json!(self))
    }

    pub fn from_line(line: &str) -> Option<Self> {
        serde_json::from_str(line.strip_prefix(Self::MARK)?).ok()
    }
}

#[derive(Debug, Serialize)]
pub struct Alert {
    id: String,
    #[serde(flatten)]
    content: NewAlert,
    at: u64,
}

#[derive(Debug, Default, Deserialize, Serialize)]
pub struct JobUpdate {
    pub id: String,
    /// The start of a new run, even if the last one never ended.
    #[serde(default)]
    pub is_start: bool,
    pub title: Option<String>,
    pub text: Option<String>,
    pub percent: Option<u8>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct JobEnd {
    pub id: String,
    pub text: Option<String>,
    #[serde(default)]
    pub is_error: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Job {
    id: String,
    title: String,
    text: Option<String>,
    percent: Option<u8>,
    started_at: u64,
}

#[derive(Debug)]
struct Running {
    latest: Job,
    updated_at: u64,
    noticed: Job,
    noticed_at: u64,
}

#[derive(Debug, Default)]
pub struct Scripts {
    alerts: Vec<Alert>,
    jobs: BTreeMap<String, Running>,
}

impl Scripts {
    pub fn alert(&mut self, id: String, mut content: NewAlert, now: u64) {
        content.text = clip(content.text);
        // Shown again, it takes the place of the last time.
        self.alerts.retain(|alert| content.show.is_none() || alert.content.show != content.show || alert.content.session_id != content.session_id);
        self.alerts.push(Alert { id, content, at: now });
        let excess = self.alerts.len().saturating_sub(ALERTS);
        self.alerts.drain(..excess);
    }

    /// Without an id, all of them.
    pub fn dismiss(&mut self, id: Option<&str>) {
        self.alerts.retain(|alert| id.is_some_and(|id| alert.id != id));
    }

    /// Starts the job if it is not known: the hub may have restarted in the middle.
    pub fn update_job(&mut self, update: JobUpdate, now: u64) {
        let JobUpdate { id, is_start, title, text, percent } = update;
        let known = self.jobs.remove(&id).filter(|_| !is_start);
        let before = known.as_ref().map(|job| &job.latest);
        let latest = Job {
            title: title.or(before.map(|job| job.title.clone())).unwrap_or_else(|| id.clone()),
            text: text.map(clip).or(before.and_then(|job| job.text.clone())),
            percent: percent.map(|percent| percent.min(100)).or(before.and_then(|job| job.percent)),
            started_at: before.map_or(now, |job| job.started_at),
            id: id.clone(),
        };
        let recent = known.filter(|job| now.saturating_sub(job.noticed_at) < JOB_NOTICE_SECS);
        let (noticed, noticed_at) = recent.map_or_else(|| (latest.clone(), now), |job| (job.noticed, job.noticed_at));
        self.jobs.insert(id, Running { latest, updated_at: now, noticed, noticed_at });
    }

    /// The end is an alert like any other.
    pub fn end_job(&mut self, alert_id: String, end: JobEnd, now: u64) {
        let job = self.jobs.remove(&end.id).map(|job| job.latest);
        let elapsed = job.as_ref().map(|job| duration(now.saturating_sub(job.started_at)));
        let outcome = if end.is_error { "Falhou" } else { "Terminou" };
        let summary = elapsed.map_or(outcome.into(), |elapsed| format!("{outcome} em {elapsed}"));
        let content = NewAlert {
            text: end.text.map_or(summary.clone(), |text| format!("{summary}\n{text}")),
            title: Some(job.map_or(end.id, |job| job.title)),
            is_error: end.is_error,
            ..NewAlert::default()
        };
        self.alert(alert_id, content, now);
    }

    /// Forgets what is old, and tells phones the last step of jobs that went silent.
    pub fn tidy(&mut self, now: u64) {
        self.alerts.retain(|alert| now.saturating_sub(alert.at) < ALERT_TTL_SECS);
        self.jobs.retain(|_, job| now.saturating_sub(job.updated_at) < JOB_TTL_SECS);
        for job in self.jobs.values_mut().filter(|job| now.saturating_sub(job.noticed_at) >= JOB_NOTICE_SECS) {
            job.noticed = job.latest.clone();
        }
    }

    pub fn alerts(&self) -> &[Alert] {
        &self.alerts
    }

    pub fn alerts_since(&self, since: u64) -> &[Alert] {
        &self.alerts[self.alerts.partition_point(|alert| alert.at < since)..]
    }

    pub fn jobs(&self) -> Vec<&Job> {
        self.jobs.values().map(|job| &job.latest).collect()
    }

    /// The jobs as last told to phones, which is not at every update.
    pub fn noticed_jobs(&self) -> Vec<&Job> {
        self.jobs.values().map(|job| &job.noticed).collect()
    }
}

fn duration(secs: u64) -> String {
    match (secs / 3600, secs / 60 % 60, secs % 60) {
        (0, 0, secs) => format!("{secs}s"),
        (0, mins, secs) => format!("{mins}min {secs}s"),
        (hours, mins, _) => format!("{hours}h {mins}min"),
    }
}

fn clip(text: String) -> String {
    match text.char_indices().nth(TEXT_CHARS) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn update(percent: u8) -> JobUpdate {
        JobUpdate { id: "build".into(), percent: Some(percent), ..JobUpdate::default() }
    }

    #[test]
    fn follows_a_job_without_waking_the_phone_at_every_step() {
        let mut scripts = Scripts::default();
        scripts.update_job(JobUpdate { is_start: true, title: Some("Build".into()), ..update(0) }, 100);
        scripts.update_job(update(20), 103);
        assert_eq!((scripts.jobs()[0].percent, scripts.jobs()[0].title.as_str()), (Some(20), "Build"));
        assert_eq!(scripts.noticed_jobs()[0].percent, Some(0));
        scripts.tidy(110);
        assert_eq!(scripts.noticed_jobs()[0].percent, Some(20));
        scripts.update_job(update(250), 111);
        assert_eq!(scripts.noticed_jobs()[0].percent, Some(100));

        scripts.end_job("a1".into(), JobEnd { id: "build".into(), text: Some("2 warnings".into()), is_error: true }, 175);
        assert!(scripts.jobs().is_empty());
        let Alert { content, .. } = &scripts.alerts()[0];
        assert_eq!((content.title.as_deref(), content.text.as_str()), (Some("Build"), "Falhou em 1min 15s\n2 warnings"));
    }

    #[test]
    fn shows_the_same_thing_once_per_conversation() {
        let mut scripts = Scripts::default();
        let shown = |session: &str| NewAlert { show: Some("/a.png".into()), session_id: Some(session.into()), ..NewAlert::default() };
        for (id, session) in [("a", "s1"), ("b", "s2"), ("c", "s1")] {
            scripts.alert(id.into(), shown(session), 1);
        }
        scripts.alert("d".into(), NewAlert::default(), 1);
        scripts.alert("e".into(), NewAlert::default(), 1);
        assert_eq!(scripts.alerts().iter().map(|alert| alert.id.as_str()).collect::<Vec<_>>(), ["b", "c", "d", "e"]);
    }

    #[test]
    fn forgets_what_is_old_or_dismissed() {
        let mut scripts = Scripts::default();
        let alert = |text: &str| NewAlert { text: text.into(), ..NewAlert::default() };
        for index in 0..ALERTS as u64 + 2 {
            scripts.alert(format!("a{index}"), alert("x"), index);
        }
        assert_eq!((scripts.alerts().len(), scripts.alerts()[0].id.as_str()), (ALERTS, "a2"));
        scripts.dismiss(Some("a2"));
        assert_eq!(scripts.alerts()[0].id, "a3");
        scripts.tidy(ALERT_TTL_SECS + 10);
        assert_eq!(scripts.alerts()[0].id, "a11");
        scripts.dismiss(None);
        assert!(scripts.alerts().is_empty());
    }
}
