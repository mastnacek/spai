//! Closed vocabularies of SPAI with an escape hatch: a value this version does
//! not know (the sidebar has `win`, `mood`, …) is kept verbatim as `Other`, so a
//! read-write cycle never rewrites it.

/// Record type (`type:` in frontmatter).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoteType {
    Note,
    Todo,
    Idea,
    Other(String),
}

impl NoteType {
    pub fn as_str(&self) -> &str {
        match self {
            NoteType::Note => "Note",
            NoteType::Todo => "Todo",
            NoteType::Idea => "Idea",
            NoteType::Other(s) => s,
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "Note" => NoteType::Note,
            "Todo" => NoteType::Todo,
            "Idea" => NoteType::Idea,
            other => NoteType::Other(other.to_string()),
        }
    }
}

/// Record status (`status:` in frontmatter).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Todo,
    Working,
    Waiting,
    Done,
    Cancelled,
    Note,
    Idea,
    Inbox,
    Other(String),
}

impl Status {
    pub fn as_str(&self) -> &str {
        match self {
            Status::Todo => "todo",
            Status::Working => "working",
            Status::Waiting => "waiting",
            Status::Done => "done",
            Status::Cancelled => "cancelled",
            Status::Note => "note",
            Status::Idea => "idea",
            Status::Inbox => "inbox",
            Status::Other(s) => s,
        }
    }

    /// A status named on the command line: a name (any case) or a SPAI symbol
    /// (`.`, `/`, `/.`, `x`, `z`, `-`, `?`, `#`). `None` for anything else.
    pub fn from_arg(arg: &str) -> Option<Self> {
        let arg = arg.trim();
        let by_symbol = match arg {
            "." => Some(Status::Todo),
            "/" => Some(Status::Working),
            "/." => Some(Status::Waiting),
            "x" | "X" => Some(Status::Done),
            "z" | "Z" => Some(Status::Cancelled),
            "-" => Some(Status::Note),
            "?" => Some(Status::Idea),
            "#" => Some(Status::Inbox),
            _ => None,
        };
        by_symbol.or_else(|| match Status::parse(&arg.to_lowercase()) {
            Status::Other(_) => None,
            known => Some(known),
        })
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "todo" => Status::Todo,
            "working" => Status::Working,
            "waiting" => Status::Waiting,
            "done" => Status::Done,
            "cancelled" => Status::Cancelled,
            "note" => Status::Note,
            "idea" => Status::Idea,
            "inbox" => Status::Inbox,
            other => Status::Other(other.to_string()),
        }
    }
}

/// Priority from `!`, `!high`, `!medium`, `!low`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    High,
    Medium,
    Low,
}

impl Priority {
    pub fn as_str(self) -> &'static str {
        match self {
            Priority::High => "high",
            Priority::Medium => "medium",
            Priority::Low => "low",
        }
    }
}
