//! A Claude Code conversation read from Claude Code's own files, for the chat view: which session
//! a terminal runs (~/.claude/sessions/<pid>.json says the folder and when it started) and what
//! was said (~/.claude/projects/<folder>/<session>.jsonl), read from where the last read stopped.
//! The files are Claude Code's, undocumented: anything unexpected is skipped, never fatal.

pub(crate) mod process;
pub(crate) mod todos;
pub(crate) mod watch;

use process::alive;
pub(crate) use process::parents;
use serde_json::Value;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// One thing to show in the chat.
// a step is ~300 bytes inline: 400 kept items are ~120 KB, not worth a box at every match
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) enum ChatItem {
    User(String),
    Agent(String),
    /// A tool the agent ran, with what its answer said once it came.
    Tool(Step),
    /// An image as the file has it: base64 and its media type; `user` when the person sent it;
    /// `at`, when (ms since 1970, 0 unknown).
    Image {
        data: String,
        media: String,
        user: bool,
        at: i64,
    },
    /// Claude Code's own note: a slash command typed, the conversation summarized.
    System(String),
    /// What failed: the API (the last of its retries) or a tool.
    Error(String),
}

/// A tool call: what it was given, when, and what its answer says (Claude Code's `toolUseResult`).
/// Saved with the Codex chats (`chats/<id>.json`): a field missing there is its default.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(crate) struct Step {
    pub(crate) id: String,
    pub(crate) name: String,
    /// Its input in one line: the command, file, pattern or address it was given.
    pub(crate) what: String,
    /// When it was called and answered, seconds since 1970 (the lines' timestamps).
    pub(crate) started: Option<f64>,
    pub(crate) ended: Option<f64>,
    pub(crate) failed: bool,
    /// What the answer says, short: "212 linhas" (Read), "novo" (Write).
    pub(crate) note: Option<String>,
    /// Lines added and removed (Edit, Write over a file).
    pub(crate) diff: Option<(usize, usize)>,
    /// The last line its command printed so far (Bash, from Claude Code's progress lines).
    pub(crate) output: Option<String>,
    /// Its whole input, every line (the card under its row shows it).
    pub(crate) input: String,
    /// The folder it ran in, when the line says (Claude Code's `cwd`).
    pub(crate) cwd: Option<String>,
    /// What it printed, stdout then stderr: the end only (`LOG_MAX`).
    pub(crate) log: String,
    /// Why it failed: the tool's error, or that it was interrupted.
    pub(crate) error: Option<String>,
    /// The files it names (Read, Edit, Write; a Codex change).
    pub(crate) files: Vec<String>,
    /// The lines of the change as the answer gives them (Edit): " context", "+added", "-removed", the first few; and
    /// the line of the file the first one is at.
    pub(crate) patch: Vec<String>,
    pub(crate) patch_line: usize,
}

/// How many lines of a change a step keeps.
const PATCH_MAX: usize = 40;

/// What a step keeps of what it printed or its error: their end.
pub(crate) const LOG_MAX: usize = 16 << 10;

/// The last `max` bytes of `text` (on a character's edge), saying it was cut.
pub(crate) fn log_tail(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_string();
    }

    let mut cut = text.len() - max;

    while !text.is_char_boundary(cut) {
        cut += 1;
    }

    format!("… (cortado: só os últimos {} KB)\n{}", max >> 10, &text[cut..])
}

impl Step {
    /// Its answer: `result` is the line's `toolUseResult`, whose shape each tool decides; `said`,
    /// the answer's text (a failure's reason).
    pub(crate) fn finish(&mut self, result: &Value, failed: bool, said: &str, at: Option<f64>) {
        (self.ended, self.failed) = (at, failed);

        // Bash: what it printed, and whether it was stopped
        let printed: Vec<&str> =
            [&result["stdout"], &result["stderr"]].iter().filter_map(|v| v.as_str()).map(str::trim_end).filter(|s| !s.is_empty()).collect();

        if !printed.is_empty() {
            self.log = log_tail(&printed.join("\n"), LOG_MAX);
        }

        if failed {
            // why, on its row (`note`) and whole in its card; an answer in JSON by what it says, not the braces
            let said = untag(said.trim());
            let readable = json_failure(said).unwrap_or_else(|| said.to_string());

            self.error = Some(log_tail(&readable, LOG_MAX)).filter(|e| !e.is_empty());
            // the row names the tool already: a JSON answer's action that is the tool's own name is not said again
            let note = failure_note(said);
            let tool = self.name.rsplit("__").next().unwrap_or_default();
            let note = note.strip_prefix(&format!("{tool}: ")).map_or(note.clone(), str::to_string);

            self.note = Some(note).filter(|note| !note.is_empty());
        } else if result["interrupted"] == true {
            self.error = Some("Interrompido".into());
        }

        if let Some(n) = result["file"]["numLines"].as_u64() {
            self.note = Some(if n == 1 { "1 linha".into() } else { format!("{n} linhas") });
        }

        if result["type"] == "create" {
            self.note = Some("novo".into());
        } else if let Some(hunks) = result["structuredPatch"].as_array() {
            let lines = hunks.iter().flat_map(|h| h["lines"].as_array().map(Vec::as_slice).unwrap_or_default()).filter_map(Value::as_str);
            let count = |mark: char| lines.clone().filter(|l| l.starts_with(mark)).count();

            self.diff = Some((count('+'), count('-')));
            self.patch = lines.take(PATCH_MAX).map(|line| one_line(line, 120)).collect();
            self.patch_line = hunks.first().and_then(|hunk| hunk["newStart"].as_u64()).unwrap_or(1) as usize;
        }
    }
}

/// The step of a tool call still in the chat, by its id.
pub(crate) fn step_mut<'a>(items: &'a mut [ChatItem], id: &str) -> Option<&'a mut Step> {
    items.iter_mut().rev().find_map(|item| match item {
        ChatItem::Tool(step) if step.id == id && !id.is_empty() => Some(step),
        _ => None,
    })
}

/// "2026-10-28T20:05:00.123Z" in seconds since 1970 (UTC, as Claude Code writes them).
pub(crate) fn unix_seconds(iso: &str) -> Option<f64> {
    let num = |range: std::ops::Range<usize>| iso.get(range)?.parse::<i64>().ok();
    let (y, m, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let seconds: f64 = iso.get(17..)?.trim_end_matches('Z').parse().ok()?;
    // days since 1970-01-01 (Howard Hinnant's days_from_civil)
    let y = if m <= 2 { y - 1 } else { y };
    let (era, yoe) = (y.div_euclid(400), y.rem_euclid(400));
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;

    Some((days * 86_400 + num(11..13)? * 3600 + num(14..16)? * 60) as f64 + seconds)
}

/// How an API error starts: a retry's replaces the one before it.
const API_ERROR: &str = "Erro da API";

/// Newest messages kept in memory per conversation.
const KEEP: usize = 400;
/// Of those, the images that keep their pixels.
const KEEP_IMAGES: usize = 20;
/// On first open only the end of the file is read: they reach 100 MB.
const FIRST_READ: u64 = 2 << 20;
/// Prints make lines of megabytes: an end that holds fewer messages than this is read again,
/// four times longer, up to the most below.
const FIRST_ITEMS: usize = 50;
const FIRST_READ_MAX: u64 = 32 << 20;
/// What MagoAgent's view says under its print of the canvas.
pub(crate) const VIEW_MARK: &str = "imagem com 10px de margem";
/// What Claude Code writes as the agent's when a message asked for no answer (a local command, a note it added; its model
/// `<synthetic>`), and what the agent itself says to a message that only informs: nothing the person needs to read.
const NO_RESPONSE: &str = "No response requested.";

/// Whether an agent's `words` are only Claude Code's `NO_RESPONSE`: nothing said.
pub(crate) fn said_nothing(words: &str) -> bool {
    words.trim() == NO_RESPONSE
}

pub(crate) fn claude_dir() -> Option<PathBuf> {
    std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).or_else(|| std::env::home_dir().map(|h| h.join(".claude")))
}

/// The folder name Claude Code files a working directory's sessions under: a dash for every UTF-16 unit that is no
/// ASCII letter or digit, as Claude Code counts them (an emoji is two).
// ponytail: Claude Code cuts a name over 200 and adds a hash of its own, found here only by the hook's `transcript_path`; port the hash if it matters
pub(crate) fn project_folder(cwd: &str) -> String {
    cwd.encode_utf16().map(|unit| char::from_u32(unit.into()).filter(char::is_ascii_alphanumeric).unwrap_or('-')).collect()
}

/// A Claude Code process as ~/.claude/sessions/<pid>.json describes it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Session {
    pub(crate) id: String,
    pub(crate) cwd: String,
    /// ms since 1970
    pub(crate) started: i64,
    pub(crate) pid: u32,
    /// What Claude Code says it is doing: "busy", "idle" or "waiting" (empty in older versions).
    pub(crate) status: String,
    /// While "waiting": for what ("input needed", a permission…).
    pub(crate) waiting_for: Option<String>,
    /// When the status last changed, ms since 1970.
    pub(crate) status_at: i64,
    /// Its conversation's file when it is not under the folder asked (a Claude Code in WSL, `wsl_sessions`).
    pub(crate) file: Option<PathBuf>,
}

/// Where Claude Code writes what is said in conversation `id`: <claude dir>/projects/<folder>/<id>.jsonl.
pub(crate) fn transcript_path(dir: &Path, folder: &str, id: &str) -> PathBuf {
    dir.join("projects").join(folder).join(format!("{id}.jsonl"))
}

/// Only the ones a terminal runs: the desktop app ("claude-desktop") and headless runs ("sdk-cli")
/// file sessions here too, and would take a terminal's place in its folder.
impl Session {
    pub(crate) fn transcript(&self, dir: &Path) -> PathBuf {
        self.file.clone().unwrap_or_else(|| transcript_path(dir, &project_folder(&self.cwd), &self.id))
    }
}

pub(crate) fn sessions(dir: &Path) -> Vec<Session> {
    read_sessions(dir, alive)
}

/// The sessions of a Claude Code in WSL distro `distro` (app/system/wsl.rs), `dir` its folder as Windows reaches it: alive
/// by the distro's /proc, the folder in Windows' name (as the terminal's), the conversation where Linux files it.
pub(crate) fn wsl_sessions(dir: &Path, distro: &str) -> Vec<Session> {
    let proc = |pid: u32| pid == 0 || Path::new(&crate::app::system::wsl::windows_path(distro, &format!("/proc/{pid}"))).exists();
    let mut found = read_sessions(&dir.join("sessions"), proc);

    for session in &mut found {
        session.file = Some(transcript_path(dir, &project_folder(&session.cwd), &session.id));
        session.cwd = crate::app::system::wsl::windows_path(distro, &session.cwd);
    }

    found
}

/// The sessions here and, on Windows, those of a Claude Code in WSL (`wsl`: its folder and distro).
pub(crate) fn all_sessions(dir: Option<&Path>, wsl: Option<&(PathBuf, String)>) -> Vec<Session> {
    let mut found = dir.map(|dir| sessions(&dir.join("sessions"))).unwrap_or_default();

    if let Some((dir, distro)) = wsl {
        found.extend(wsl_sessions(dir, distro));
    }

    found
}

fn read_sessions(dir: &Path, alive: impl Fn(u32) -> bool) -> Vec<Session> {
    let read = |path: PathBuf| -> Option<Session> {
        let s: Value = crate::file::read_json(&path)?;

        if !s["entrypoint"].as_str().is_none_or(|e| e == "cli") {
            return None;
        }

        Some(Session {
            id: s["sessionId"].as_str()?.into(),
            cwd: s["cwd"].as_str()?.into(),
            started: s["startedAt"].as_i64().unwrap_or(0),
            pid: s["pid"].as_u64().unwrap_or(0) as u32,
            status: s["status"].as_str().unwrap_or_default().into(),
            waiting_for: s["waitingFor"].as_str().map(Into::into),
            status_at: s["statusUpdatedAt"].as_i64().unwrap_or(0),
            file: None,
        })
        .filter(|s| alive(s.pid))
    };

    std::fs::read_dir(dir).map(|d| d.flatten().filter_map(|e| read(e.path())).collect()).unwrap_or_default()
}

/// Who runs session `id` as its file in `dir` (~/.claude/sessions) says: "cli", "claude-desktop", "sdk-cli"…; None
/// when no file names it or it says nothing.
pub(crate) fn entrypoint(dir: &Path, id: &str) -> Option<String> {
    std::fs::read_dir(dir).ok()?.flatten().find_map(|entry| {
        let session: Value = crate::file::read_json(&entry.path())?;

        (session["sessionId"] == id).then(|| session["entrypoint"].as_str().map(str::to_string))?
    })
}

/// Which session each terminal runs: `terminals` are (id, folder, started ms, shell pid) of the
/// ones running Claude Code. A terminal takes the newest session whose process descends from its
/// shell: that one is its own, in whatever folder (resuming a conversation moves Claude Code to
/// that conversation's) and whatever order they started. One left without takes, newest terminal
/// first, the newest session under no terminal's shell started in its folder since it opened: a
/// Claude Code in WSL, or one the process tree lost. Folders are compared resolved: Claude Code
/// records the physical path (/private/tmp on macOS), the terminal what was typed (/tmp).
/// `parents` is only asked when there is a process to look for.
// ponytail: reads every process twice a second while a Claude Code runs (a `ps` on macOS), keep what it
// found by pid if it ever shows. By folder, two terminals in WSL in one folder can still swap, and a Claude
// started outside the app can take the place of a terminal with none of its own.
pub(crate) fn assign(terminals: &[(String, String, i64, u32)], sessions: &[Session], parents: impl FnOnce() -> HashMap<u32, u32>) -> Vec<(String, Session)> {
    let real = |p: &str| std::fs::canonicalize(p).unwrap_or_else(|_| p.into());
    let mut order: Vec<&(String, String, i64, u32)> = terminals.iter().collect();

    order.sort_by_key(|t| std::cmp::Reverse(t.2));
    // a WSL session's pid is Linux's, no kin of a Windows shell
    let native = |s: &Session| s.pid != 0 && s.file.is_none();
    let look = sessions.iter().any(native) && order.iter().any(|t| t.3 != 0);
    let parents = if look { parents() } else { HashMap::new() };

    let descends = |mut pid: u32, shell: u32| {
        for _ in 0..32 {
            match parents.get(&pid) {
                Some(&up) if up == shell => return true,
                Some(&up) if up != 0 && up != pid => pid = up,
                _ => return false,
            }
        }

        false
    };

    let under = |s: &Session, shell: u32| shell != 0 && native(s) && descends(s.pid, shell);
    let mut taken: Vec<(String, Session)> = Vec::new();

    for (id, _, _, shell) in &order {
        let own = sessions.iter().filter(|s| under(s, *shell) && !taken.iter().any(|(_, t)| t == *s));

        if let Some(pick) = own.max_by_key(|s| s.started) {
            taken.push((id.clone(), pick.clone()));
        }
    }

    // even a second claude under one terminal's shell is no other's
    let loose: Vec<&Session> = sessions.iter().filter(|s| !order.iter().any(|t| under(s, t.3))).collect();

    for (id, cwd, since, _) in &order {
        if taken.iter().any(|(terminal, _)| terminal == id) {
            continue;
        }

        let cwd = real(cwd);
        let free = loose.iter().copied().filter(|s| real(&s.cwd) == cwd && s.started >= since - 2000 && !taken.iter().any(|(_, t)| t == *s));

        if let Some(pick) = free.max_by_key(|s| s.started) {
            taken.push((id.clone(), pick.clone()));
        }
    }

    taken
}

pub(crate) struct Transcript {
    path: PathBuf,
    offset: u64,
    /// Bytes after the last newline read: a poll can land inside a line, even inside a character.
    rest: Vec<u8>,
    pub(crate) items: Vec<ChatItem>,
    pub(crate) title: Option<String>,
    /// The title is the person's (/rename): the summaries' titles don't replace it.
    named: bool,
    /// The tools called and not answered yet, oldest first: (call id, "name input").
    pub(crate) running: Vec<(String, String)>,
    /// How much of the end the first read takes.
    first_read: u64,
    /// The person's messages shown the moment they were sent, before the agent wrote them down:
    /// the file's copy of each, when it comes, is not shown twice.
    pub(crate) echoes: usize,
    /// The tokens the agent wrote since the person's last message, by its messages (each line of a message says the
    /// same usage, or a part of it on its first blocks: the largest counts).
    turn: std::collections::HashMap<String, u64>,
    /// The steps the agent planned (its todo tools), as they stand; not saved.
    // ponytail: only what the first read reaches (`FIRST_READ`, the file's end): a task created before it is not in the
    // list, and its updates are dropped; read the Task* lines of the whole file if a long conversation's plan shows short.
    pub(crate) todos: Vec<todos::Todo>,
}

impl Transcript {
    pub(crate) fn new(path: PathBuf) -> Transcript {
        Transcript {
            path,
            offset: u64::MAX,
            rest: Vec::new(),
            items: Vec::new(),
            title: None,
            named: false,
            running: Vec::new(),
            first_read: FIRST_READ,
            echoes: 0,
            turn: std::collections::HashMap::new(),
            todos: Vec::new(),
        }
    }

    /// The tokens the agent wrote in this turn (since the person's last message), as Claude Code's status line counts
    /// them: what the chat's band shows while it works.
    // ponytail: grows at each block the file gets (thinking, text, a tool), not at each token as the terminal's
    // estimate does; a live count would estimate from the stream's text deltas (`--include-partial-messages`).
    pub(crate) fn turn_tokens(&self) -> u64 {
        self.turn.values().sum()
    }

    /// Reads only what is appended from now on (an ask over the bridge waits for its answer).
    pub(crate) fn from_end(path: PathBuf) -> Transcript {
        let offset = std::fs::metadata(&path).map_or(0, |m| m.len());

        Transcript { offset, ..Transcript::new(path) }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// The agent's words read so far, paragraphs apart, with the API's errors (its only answer
    /// then); None before it said any.
    pub(crate) fn agent_words(&self) -> Option<String> {
        let words: Vec<&str> = self
            .items
            .iter()
            .filter_map(|item| match item {
                ChatItem::Agent(text) => Some(text.as_str()),
                ChatItem::Error(text) if text.starts_with(API_ERROR) => Some(text.as_str()),
                _ => None,
            })
            .collect();

        (!words.is_empty()).then(|| words.join("\n\n"))
    }

    /// Reads what was appended since the last call.
    pub(crate) fn poll(&mut self) {
        let Ok(mut file) = std::fs::File::open(&self.path) else { return };
        let len = file.metadata().map_or(0, |m| m.len());
        let first = self.offset == u64::MAX;

        if first || len < self.offset {
            // first read, or the file was rewritten: start near its end
            self.offset = len.saturating_sub(self.first_read);
            self.rest.clear();
        }

        if len == self.offset || file.seek(SeekFrom::Start(self.offset)).is_err() {
            return;
        }

        let mut bytes = Vec::new();

        if file.take(len - self.offset).read_to_end(&mut bytes).is_err() {
            return;
        }

        let skip_partial = first && self.offset > 0;

        self.offset = len;
        self.rest.append(&mut bytes);
        // whole lines only; what follows the last newline waits for the rest
        let end = self.rest.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);

        for line in self.rest[..end].split(|b| *b == b'\n').skip(skip_partial as usize) {
            if let Ok(value) = serde_json::from_slice::<Value>(line) {
                let title = match value["type"].as_str() {
                    Some("custom-title") => value["customTitle"].as_str(),
                    Some("ai-title") if !self.named => value["aiTitle"].as_str(),
                    _ => None,
                };

                if let Some(title) = title {
                    self.named |= value["type"] == "custom-title";
                    self.title = Some(title.to_string());
                }

                let api_error = value["subtype"] == "api_error" || value["isApiErrorMessage"] == true;

                if api_error && matches!(self.items.last(), Some(ChatItem::Error(e)) if e.starts_with(API_ERROR)) {
                    self.items.pop();
                }

                let said = chat_items(&value);

                // the person's new message starts a turn: what the last one left unanswered (claude
                // killed mid-call) is over
                if said.iter().any(|item| matches!(item, ChatItem::User(_))) {
                    self.running.clear();
                    self.turn.clear();
                    todos::new_turn(&mut self.todos);
                }

                if let (Some(message), Some(written)) = (value["message"]["id"].as_str(), value["message"]["usage"]["output_tokens"].as_u64())
                    && value["type"] == "assistant"
                {
                    let counted = self.turn.entry(message.to_string()).or_default();

                    *counted = (*counted).max(written);
                }

                for item in said {
                    if matches!(item, ChatItem::User(_)) && self.echoes > 0 {
                        self.echoes -= 1;

                        continue;
                    }

                    self.items.push(item);
                }

                let side = value["isSidechain"] == true || value["isMeta"] == true;
                let at = value["timestamp"].as_str().and_then(unix_seconds);

                // a running command's output so far
                if let (Some(id), Some(out), false) = (value["parentToolUseID"].as_str(), value["data"]["output"].as_str(), side)
                    && let Some(step) = step_mut(&mut self.items, id)
                {
                    step.output = out.lines().rev().map(str::trim_end).find(|l| !l.trim().is_empty()).map(Into::into);
                    step.log = log_tail(out.trim_end(), LOG_MAX);
                }

                let blocks = value["message"]["content"].as_array().filter(|_| !side).map(Vec::as_slice).unwrap_or_default();
                // the line's toolUseResult is its one answer's
                let answers = blocks.iter().filter(|b| b["type"] == "tool_result").count();

                for block in blocks {
                    match (block["type"].as_str(), block["id"].as_str()) {
                        (Some("tool_use"), Some(id)) => {
                            let name = block["name"].as_str().unwrap_or_default();
                            let what = format!("{name} {}", summary(&block["input"]));

                            todos::called(&mut self.todos, name, &block["input"]);
                            self.running.push((id.into(), what.trim_end().into()));
                        }
                        (Some("tool_result"), _) => {
                            let result = if answers == 1 { &value["toolUseResult"] } else { &Value::Null };

                            // the tool answered is the call's, by its id ("name input")
                            if let Some((_, what)) = self.running.iter().find(|(id, _)| block["tool_use_id"] == id.as_str()) {
                                todos::answered(&mut self.todos, what.split(' ').next().unwrap_or_default(), result);
                            }

                            self.running.retain(|(id, _)| block["tool_use_id"] != id.as_str());

                            if let Some(step) = step_mut(&mut self.items, block["tool_use_id"].as_str().unwrap_or_default()) {
                                step.finish(result, block["is_error"] == true, block_text(&block["content"]), at);
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        self.rest.drain(..end);
        let extra = self.items.len().saturating_sub(KEEP);

        self.items.drain(..extra);
        // the newest images keep their pixels; older ones a note: base64 is megabytes each
        let mut images = 0;

        for item in self.items.iter_mut().rev() {
            if matches!(item, ChatItem::Image { .. }) {
                images += 1;

                if images > KEEP_IMAGES {
                    *item = ChatItem::System("Imagem antiga, fora da memória.".into());
                }
            }
        }

        // skip_partial: the read started past the file's beginning
        if skip_partial && self.items.len() < FIRST_ITEMS && self.first_read < FIRST_READ_MAX {
            *self = Transcript { first_read: self.first_read * 4, ..Transcript::new(std::mem::take(&mut self.path)) };
            self.poll();
        }
    }
}

/// What one line of the file adds to the chat: the person's and the agent's words (typed while it
/// worked too), the tools it ran, images, slash commands, summaries, refusals, interruptions and
/// what failed. Tool results that worked, thinking, side conversations and bookkeeping lines are
/// skipped.
pub(crate) fn chat_items(line: &Value) -> Vec<ChatItem> {
    let queued = &line["attachment"];

    if line["type"] == "attachment" && queued["type"] == "queued_command" && queued["commandMode"] == "prompt" {
        let words = |text: &str| {
            let text = unpasted(text);

            (!text.trim().is_empty()).then(|| ChatItem::User(text.trim().into()))
        };

        // typed alone it is the words; with pictures pasted, blocks as a message's: the words and the images
        let prompt = &queued["prompt"];

        if let Some(text) = prompt.as_str() {
            return words(text).into_iter().collect();
        }

        let at = queued["timestamp"].as_str().or(line["timestamp"].as_str()).and_then(iso_ms).unwrap_or(0);
        let blocks = prompt.as_array().map(Vec::as_slice).unwrap_or_default();

        return blocks.iter().filter_map(|block| if block["type"] == "text" { words(block["text"].as_str()?) } else { image(block, true, at) }).collect();
    }

    if line["type"] == "system" && line["subtype"] == "api_error" {
        let what = line["error"]["formatted"].as_str().or(line["error"]["message"].as_str()).unwrap_or("sem detalhes");

        let attempt = match (line["retryAttempt"].as_u64(), line["maxRetries"].as_u64()) {
            (Some(n), Some(max)) => format!(" (tentativa {n} de {max})"),
            _ => String::new(),
        };

        return vec![ChatItem::Error(format!("{API_ERROR}{attempt}: {}", one_line(what, 160)))];
    }

    let user = match line["type"].as_str() {
        Some("user") => true,
        Some("assistant") => false,
        _ => return Vec::new(),
    };

    if line["isSidechain"] == true || line["isMeta"] == true {
        return Vec::new();
    }

    if line["isCompactSummary"] == true {
        return vec![ChatItem::System("A conversa foi resumida para caber no contexto.".into())];
    }

    // the API's last word after its retries: written as the agent's ("API Error: 529 …")
    if line["isApiErrorMessage"] == true {
        let content = &line["message"]["content"];
        let text = content.as_str().or_else(|| content.as_array()?.iter().find_map(|b| b["text"].as_str())).unwrap_or("sem detalhes");

        return vec![ChatItem::Error(format!("{API_ERROR}: {}", one_line(text.trim().trim_start_matches("API Error:").trim(), 160)))];
    }

    let words = |text: &str| {
        let text = if user { unpasted(text) } else { text.into() };
        let text = text.trim();

        // slash commands and Claude Code's notes arrive as tags: the command shows, the notes don't
        if whole_tag(text) {
            return slash_command(text).filter(|_| user).map(ChatItem::System);
        }

        if user && text.starts_with("[Request interrupted by user") {
            return Some(ChatItem::System("Interrompido pela pessoa.".into()));
        }

        if !user && said_nothing(text) {
            return None;
        }

        (!text.is_empty()).then(|| if user { ChatItem::User(text.into()) } else { ChatItem::Agent(text.into()) })
    };

    let at = line["timestamp"].as_str().and_then(iso_ms).unwrap_or(0);
    let content = &line["message"]["content"];

    if let Some(text) = content.as_str() {
        return words(text).into_iter().collect();
    }

    let blocks = content.as_array().map(Vec::as_slice).unwrap_or_default();

    let one = |block: &Value| match block["type"].as_str()? {
        "text" => words(block["text"].as_str()?),
        "tool_use" => Some(ChatItem::Tool(Step {
            id: block["id"].as_str().unwrap_or_default().into(),
            name: block["name"].as_str()?.into(),
            what: summary(&block["input"]),
            input: input_text(&block["input"]).into(),
            cwd: line["cwd"].as_str().map(Into::into),
            files: ["file_path", "notebook_path"].iter().find_map(|k| block["input"][*k].as_str()).map(String::from).into_iter().collect(),
            started: line["timestamp"].as_str().and_then(unix_seconds),
            ..Default::default()
        })),
        // a tool that failed shows it on its own step (✗, why on its row and whole in its card): a line of its own for
        // each one made the conversation a column of "Ferramenta falhou", most of them the agent's own retries. Only a
        // refusal and a denied permission say more.
        "tool_result" if block["is_error"] == true => {
            let text = block_text(&block["content"]);

            if text.starts_with("The user doesn't want to proceed with this tool use") {
                return Some(ChatItem::System("Você recusou o uso da ferramenta.".into()));
            }

            permission_denied(untag(text.trim())).map(ChatItem::Error)
        }
        "image" => image(block, user, at),
        _ => None,
    };

    blocks
        .iter()
        .flat_map(|block| {
            if block["type"] != "tool_result" || block["is_error"] == true {
                return one(block).into_iter().collect();
            }

            // the images a tool gave back (a PNG it read, a page's print), in their place: the agent
            // showing them; not the canvas MagoAgent's view prints, it's right behind the chat
            let parts = block["content"].as_array().map(Vec::as_slice).unwrap_or_default();

            if parts.iter().any(|b| b["text"].as_str().is_some_and(|t| t.contains(VIEW_MARK))) {
                return Vec::new();
            }

            parts.iter().filter_map(|b| image(b, false, at)).collect()
        })
        .collect()
}

fn image(block: &Value, user: bool, at: i64) -> Option<ChatItem> {
    (block["type"] == "image").then_some(())?;

    Some(ChatItem::Image {
        data: block["source"]["data"].as_str()?.into(),
        media: block["source"]["media_type"].as_str().unwrap_or("image/png").into(),
        user,
        at,
    })
}

/// "2026-10-28T19:52:03.123Z" (the lines' timestamps, always UTC) as ms since 1970.
pub(crate) fn iso_ms(text: &str) -> Option<i64> {
    let n = |r: std::ops::Range<usize>| text.get(r)?.parse::<i64>().ok();
    let (y, m, d) = (n(0..4)?, n(5..7)?, n(8..10)?);
    // days since 1970 of a civil date (H. Hinnant's days_from_civil)
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;

    Some(((days * 24 + n(11..13)?) * 60 + n(14..16)?) * 60_000 + n(17..19)? * 1000)
}

/// A tool's input: the command, file, pattern or address it was given.
fn input_text(input: &Value) -> &str {
    let field = ["command", "file_path", "pattern", "url", "description", "prompt"].iter().find_map(|k| input[*k].as_str());
    let first = || input.as_object().and_then(|o| o.values().find_map(Value::as_str));

    field.or_else(first).unwrap_or_default()
}

/// A tool's input in one line.
fn summary(input: &Value) -> String {
    one_line(input_text(input), 90)
}

/// Why a tool that answers in JSON (`{"action": "type_text", "message": "…"}`) failed: its `message` (or `error`),
/// whole, after its action. None for an answer that is not JSON or says no why.
fn json_failure(text: &str) -> Option<String> {
    let Ok(Value::Object(answer)) = serde_json::from_str::<Value>(text) else { return None };
    let field = |key: &str| answer.get(key).and_then(Value::as_str).map(str::trim).filter(|said| !said.is_empty());

    let why =
        field("message").or_else(|| field("error")).or_else(|| answer.get("error")?["message"].as_str().map(str::trim).filter(|said| !said.is_empty()))?;

    Some(match field("action") {
        Some(action) => format!("{action}: {why}"),
        None => why.to_string(),
    })
}

/// Why a step failed, in a few words for its row: a command's exit code, a call Claude Code cancelled because another
/// one beside it failed (no failure of its own), a JSON answer's message, else the first line.
pub(crate) fn failure_note(text: &str) -> String {
    let first = text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();

    if let Some(code) = first.strip_prefix("Exit code ").filter(|code| code.parse::<i64>().is_ok()) {
        return format!("saiu com o código {code}");
    }

    if first.starts_with("Cancelled: parallel tool call") {
        return "cancelada: outra ferramenta chamada junto falhou".into();
    }

    one_line(&json_failure(text).unwrap_or_else(|| first.to_string()), 120)
}

/// A tool's failure that is a permission the agent did not get (Claude Code's auto mode, a hook, a plugin, the
/// settings): the person's business, said in the conversation. None for any other failure.
fn permission_denied(text: &str) -> Option<String> {
    let first = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    let lower = first.to_lowercase();
    let denied = (lower.starts_with("permission") && lower.contains("denied")) || lower.contains("haven't granted");

    denied.then(|| format!("Permissão negada: {}", one_line(first, 200)))
}

/// A tool answer's text: a string, or its first text block.
fn block_text(content: &Value) -> &str {
    content.as_str().or_else(|| content.as_array()?.iter().find_map(|b| b["text"].as_str())).unwrap_or_default()
}

/// The first line, cut at `max` characters.
/// A chat's name from its first message, as Claude Code titles its conversations: the first line, its
/// spaces folded, 50 letters at most. None for a message with no words.
pub(crate) fn prompt_title(prompt: &str) -> Option<String> {
    let line = prompt.lines().map(str::trim).find(|line| !line.is_empty())?;

    Some(one_line(&line.split_whitespace().collect::<Vec<_>>().join(" "), 50))
}

/// A message that resumes another session (`claude --resume <id>` pasted in): that session's id as
/// written and its first message, which says what the chat is about better than the command does.
pub(crate) fn resumed_prompt(text: &str) -> Option<(String, String)> {
    resumed_in(&claude_dir()?.join("projects"), text)
}

/// `resumed_prompt` over Claude Code's `projects` folder.
pub(crate) fn resumed_in(projects: &Path, text: &str) -> Option<(String, String)> {
    let id = text.split_whitespace().skip_while(|word| !matches!(*word, "--resume" | "-r")).nth(1)?.trim_matches(['"', '\'']);

    if id.len() < 8 || !id.chars().all(|letter| letter.is_ascii_hexdigit() || letter == '-') {
        return None;
    }

    let file = std::fs::read_dir(projects).ok()?.flatten().find_map(|folder| {
        std::fs::read_dir(folder.path()).ok()?.flatten().map(|entry| entry.path()).find(|path| {
            path.extension().is_some_and(|extension| extension == "jsonl")
                && path.file_stem().and_then(|stem| stem.to_str()).is_some_and(|stem| stem.starts_with(id))
        })
    })?;

    Some((id.to_string(), first_prompt(&file).filter(|first| !pasted_command(first))?))
}

/// An agent's command line pasted as a message (`claude --resume …`): not a name for the chat.
pub(crate) fn pasted_command(text: &str) -> bool {
    matches!(text.split_whitespace().next(), Some("claude" | "codex")) && text.contains(" --")
}

/// The first thing the person said in Claude Code's file `path`, looked for in its first 500 lines
/// (a long session's file is big; its first message is near the top).
pub(crate) fn first_prompt(path: &Path) -> Option<String> {
    use std::io::BufRead;
    let file = std::io::BufReader::new(std::fs::File::open(path).ok()?);

    file.lines().map_while(Result::ok).take(500).find_map(|line| {
        let value = serde_json::from_str::<Value>(&line).ok()?;

        chat_items(&value).into_iter().find_map(|item| if let ChatItem::User(text) = item { Some(text) } else { None })
    })
}

fn one_line(text: &str, max: usize) -> String {
    let line = text.lines().next().unwrap_or_default();

    match line.char_indices().nth(max) {
        Some((cut, _)) => format!("{}…", &line[..cut]),
        None => line.to_string(),
    }
}

/// Text that is only tags (`<name>…</name>`, one after another): Claude Code's notes, not
/// anyone's words.
fn whole_tag(text: &str) -> bool {
    let mut rest = text.trim();

    while !rest.is_empty() {
        let name = rest.strip_prefix('<').and_then(|t| t.split_once('>')).map_or("", |(name, _)| name);

        if name.is_empty() || !name.chars().all(|c| c.is_ascii_lowercase() || c == '-' || c == '_') {
            return false;
        }

        let close = format!("</{name}>");
        let Some(end) = rest.find(&close) else { return false };

        rest = rest[end + close.len()..].trim_start();
    }

    !text.trim().is_empty()
}

/// The person's text without the marks around what they pasted (`<pasted_content id="1">`).
fn unpasted(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;

    while let Some(at) = [rest.find("<pasted_content"), rest.find("</pasted_content")].into_iter().flatten().min() {
        let Some(end) = rest[at..].find('>') else { break };

        out.push_str(&rest[..at]);
        rest = &rest[at + end + 1..];
    }

    out + rest
}

/// "<x>words</x>" → "words".
fn untag(text: &str) -> &str {
    if !whole_tag(text) {
        return text;
    }

    let start = text.find('>').map_or(0, |i| i + 1);
    let end = text.rfind("</").filter(|&end| end >= start).unwrap_or(text.len());

    text[start..end].trim()
}

/// A slash command typed in the terminal ("/model opus"), from the tags it comes in.
fn slash_command(text: &str) -> Option<String> {
    let inner = |tag: &str| Some(text.split_once(&format!("<{tag}>"))?.1.split_once(&format!("</{tag}>"))?.0.trim());
    let command = format!("{} {}", inner("command-name")?, inner("command-args").unwrap_or_default());

    Some(command.trim_end().to_string())
}
