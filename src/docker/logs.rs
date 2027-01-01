// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Container log types and bounded buffer helpers.

use bollard::container::LogOutput;
use std::collections::{HashMap, VecDeque};
use std::time::Duration;

pub const LOG_TRUNCATION_BANNER: &str =
    "... older logs truncated (buffer cap reached) — export full logs via CLI";

/// Origin stream of a container log line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogStream {
    StdOut,
    StdErr,
    Console,
}

impl LogStream {
    pub fn label(self) -> &'static str {
        match self {
            LogStream::StdOut => "stdout",
            LogStream::StdErr => "stderr",
            LogStream::Console => "console",
        }
    }
}

/// Structured container log entry preserving stream identity and optional timestamp.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    pub stream: LogStream,
    pub timestamp: Option<String>,
    pub message: String,
}

impl LogEntry {
    /// Convert a Bollard `LogOutput` chunk into one or more `LogEntry` items.
    pub fn from_output(output: LogOutput) -> Vec<LogEntry> {
        let (stream, bytes) = match output {
            LogOutput::StdOut { message } => (LogStream::StdOut, message),
            LogOutput::StdErr { message } => (LogStream::StdErr, message),
            LogOutput::Console { message } => (LogStream::Console, message),
            LogOutput::StdIn { .. } => return Vec::new(),
        };
        let text = String::from_utf8_lossy(&bytes);
        text.lines()
            .map(|line| {
                let (timestamp, message) = split_rfc3339_prefix(line);
                LogEntry {
                    stream,
                    timestamp,
                    message: message.to_string(),
                }
            })
            .collect()
    }

    pub fn format_line(&self, show_timestamps: bool) -> String {
        if show_timestamps && let Some(ts) = &self.timestamp {
            format!("{ts} {}", self.message)
        } else {
            self.message.clone()
        }
    }
}

/// Split Docker's RFC3339 timestamp prefix (e.g. `2026-12-28T04:10:00.123456789Z hello`)
/// if present.
pub fn split_rfc3339_prefix(line: &str) -> (Option<String>, &str) {
    if line.len() > 21
        && line.as_bytes().get(4) == Some(&b'-')
        && line.as_bytes().get(7) == Some(&b'-')
        && line.as_bytes().get(10) == Some(&b'T')
        && let Some((prefix, rest)) = line.split_once(' ')
        && (prefix.ends_with('Z') || prefix.contains('+') || prefix.len() >= 20)
    {
        return (Some(prefix.to_string()), rest);
    }
    (None, line)
}

/// Convert an RFC3339 timestamp to Unix seconds for Docker's `since` cursor.
pub fn rfc3339_unix_seconds(timestamp: &str) -> Option<i64> {
    let bytes = timestamp.as_bytes();
    if bytes.len() < 20
        || bytes.get(4) != Some(&b'-')
        || bytes.get(7) != Some(&b'-')
        || bytes.get(10) != Some(&b'T')
        || bytes.get(13) != Some(&b':')
        || bytes.get(16) != Some(&b':')
    {
        return None;
    }
    let number = |range: std::ops::Range<usize>| timestamp.get(range)?.parse::<i64>().ok();
    let year = number(0..4)?;
    let month = number(5..7)?;
    let day = number(8..10)?;
    let hour = number(11..13)?;
    let minute = number(14..16)?;
    let second = number(17..19)?;
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }

    let adjusted_year = year - if month <= 2 { 1 } else { 0 };
    let era = adjusted_year.div_euclid(400);
    let year_of_era = adjusted_year - era * 400;
    let month_prime = month + if month > 2 { -3 } else { 9 };
    let day_of_year = (153 * month_prime + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146_097 + day_of_era - 719_468;
    let mut unix_seconds = days * 86_400 + hour * 3_600 + minute * 60 + second;

    let suffix = timestamp.get(19..)?;
    let zone = suffix.find(['Z', '+', '-']).map(|index| &suffix[index..])?;
    if zone == "Z" {
        return Some(unix_seconds);
    }
    if zone.starts_with('+') || zone.starts_with('-') {
        if zone.len() != 6 || zone.as_bytes().get(3) != Some(&b':') {
            return None;
        }
        let offset_hours = zone.get(1..3)?.parse::<i64>().ok()?;
        let offset_minutes = zone.get(4..6)?.parse::<i64>().ok()?;
        if offset_hours > 23 || offset_minutes > 59 {
            return None;
        }
        let offset = offset_hours * 3_600 + offset_minutes * 60;
        unix_seconds += if zone.starts_with('+') {
            -offset
        } else {
            offset
        };
    }
    Some(unix_seconds)
}

/// Bounded FIFO buffer for log entries so streaming never grows memory unboundedly.
#[derive(Debug, Clone)]
pub struct BoundedLogBuffer {
    entries: VecDeque<LogEntry>,
    max_lines: usize,
    max_bytes: usize,
    bytes: usize,
    truncated: bool,
}

impl BoundedLogBuffer {
    pub fn new(capacity: usize) -> Self {
        Self {
            entries: VecDeque::with_capacity(capacity.min(256)),
            max_lines: capacity.max(1),
            max_bytes: crate::constants::MAX_LOG_BYTES,
            bytes: 0,
            truncated: false,
        }
    }

    pub fn with_limits(max_lines: usize, max_bytes: usize) -> Self {
        Self {
            entries: VecDeque::with_capacity(max_lines.min(256)),
            max_lines: max_lines.max(1),
            max_bytes: max_bytes.max(1),
            bytes: 0,
            truncated: false,
        }
    }

    pub fn push(&mut self, entry: LogEntry) {
        let entry_bytes = entry.message.len() + entry.timestamp.as_ref().map_or(0, String::len);
        if entry_bytes > self.max_bytes {
            self.truncated = true;
            return;
        }
        while !self.entries.is_empty()
            && (self.entries.len() >= self.max_lines
                || self.bytes.saturating_add(entry_bytes) > self.max_bytes)
        {
            if let Some(removed) = self.entries.pop_front() {
                self.bytes = self.bytes.saturating_sub(
                    removed.message.len() + removed.timestamp.as_ref().map_or(0, String::len),
                );
                self.truncated = true;
            }
        }
        self.bytes += entry_bytes;
        self.entries.push_back(entry);
    }

    pub fn extend(&mut self, entries: impl IntoIterator<Item = LogEntry>) {
        for entry in entries {
            self.push(entry);
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.bytes = 0;
        self.truncated = false;
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn is_truncated(&self) -> bool {
        self.truncated
    }

    pub fn iter(&self) -> impl Iterator<Item = &LogEntry> {
        self.entries.iter()
    }

    pub fn as_text(&self, show_timestamps: bool, filter: &str) -> String {
        let query = filter.to_lowercase();
        let mut out = String::new();
        for entry in &self.entries {
            if !query.is_empty() && !entry.message.to_lowercase().contains(&query) {
                continue;
            }
            out.push_str(&entry.format_line(show_timestamps));
            out.push('\n');
        }
        out
    }
}

/// Deterministic bounded retry policy for interrupted log streams.
#[derive(Debug, Clone)]
pub struct LogReconnectPolicy {
    attempts: u32,
    max_attempts: u32,
}

impl Default for LogReconnectPolicy {
    fn default() -> Self {
        Self {
            attempts: 0,
            max_attempts: 5,
        }
    }
}

impl LogReconnectPolicy {
    /// Return the next delay, or `None` when manual refresh is required.
    pub fn next_delay(&mut self) -> Option<Duration> {
        self.attempts += 1;
        if self.attempts > self.max_attempts {
            return None;
        }
        Some(Duration::from_secs((1u64 << self.attempts).min(30)))
    }

    /// Reset retries only after the reattached stream delivers an item.
    pub fn stream_resumed(&mut self) {
        self.attempts = 0;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogRecoveryOutcome {
    AutoResumed,
    ManualRefreshRequired,
}

impl LogRecoveryOutcome {
    pub fn diagnostic_fields(self) -> (bool, bool) {
        match self {
            Self::AutoResumed => (true, false),
            Self::ManualRefreshRequired => (false, true),
        }
    }
}

/// Suppress entries replayed after reconnect when Docker's second-granularity
/// `since` cursor includes output already delivered before the disconnect.
#[derive(Debug, Default)]
pub struct LogResumeDeduplicator {
    recent: VecDeque<String>,
    replay_counts: HashMap<String, usize>,
    replaying: bool,
}

impl LogResumeDeduplicator {
    fn key(entry: &LogEntry) -> String {
        format!(
            "{}\0{}\0{}",
            entry.stream.label(),
            entry.timestamp.as_deref().unwrap_or(""),
            entry.message
        )
    }

    fn remember(&mut self, entry: &LogEntry) {
        let key = Self::key(entry);
        self.recent.push_back(key);
        if self.recent.len() > 300 {
            self.recent.pop_front();
        }
    }

    pub fn begin_resume(&mut self) {
        self.replay_counts.clear();
        for key in &self.recent {
            *self.replay_counts.entry(key.clone()).or_default() += 1;
        }
        self.replaying = true;
    }

    pub fn filter_resumed(&mut self, entries: impl IntoIterator<Item = LogEntry>) -> Vec<LogEntry> {
        let mut visible = Vec::new();
        for entry in entries {
            if self.replaying {
                let key = Self::key(&entry);
                let replayed = self.replay_counts.get(&key).is_some_and(|count| *count > 0);
                if replayed {
                    if let Some(count) = self.replay_counts.get_mut(&key) {
                        *count -= 1;
                    }
                    self.remember(&entry);
                    continue;
                }
                self.replaying = false;
                self.replay_counts.clear();
            }
            self.remember(&entry);
            visible.push(entry);
        }
        visible
    }

    pub fn is_resuming(&self) -> bool {
        self.replaying
    }

    pub fn observe(&mut self, entries: impl IntoIterator<Item = LogEntry>) {
        for entry in entries {
            self.remember(&entry);
        }
    }
}
