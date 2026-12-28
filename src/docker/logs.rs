//! Container log types and bounded buffer helpers.

use bollard::container::LogOutput;
use std::collections::VecDeque;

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

/// Bounded FIFO buffer for log entries so streaming never grows memory unboundedly.
#[derive(Debug, Clone)]
pub struct BoundedLogBuffer {
    entries: VecDeque<LogEntry>,
    capacity: usize,
}

impl BoundedLogBuffer {
    pub fn new(capacity: usize) -> Self {
        Self {
            entries: VecDeque::with_capacity(capacity.min(256)),
            capacity: capacity.max(1),
        }
    }

    pub fn push(&mut self, entry: LogEntry) {
        if self.entries.len() >= self.capacity {
            self.entries.pop_front();
        }
        self.entries.push_back(entry);
    }

    pub fn extend(&mut self, entries: impl IntoIterator<Item = LogEntry>) {
        for entry in entries {
            self.push(entry);
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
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
