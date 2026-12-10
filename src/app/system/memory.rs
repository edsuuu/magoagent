//! The memory of the app and of each terminal's processes, for the MCP's `memory`: measured when it is asked, on the
//! action's own thread (`act_later`), never on a timer the whole session long.

use crate::prelude::*;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, Default)]
pub(crate) struct TerminalMemory {
    pub name: String,
    pub bytes: u64,
    pub processes: usize,
}
#[derive(Clone, Debug, Default)]
pub(crate) struct Snapshot {
    pub app_bytes: Option<u64>,
    pub terminals: Vec<TerminalMemory>,
}

/// Whether `pid` is one of `roots` or comes from one (its parent, its parent's parent…).
fn descends(parents: &HashMap<u32, u32>, mut pid: u32, roots: &HashSet<u32>) -> bool {
    for _ in 0..64 {
        if roots.contains(&pid) {
            return true;
        }

        match parents.get(&pid) {
            Some(&up) if up != 0 && up != pid => pid = up,
            _ => return false,
        }
    }

    false
}

/// `roots` and every process that comes from one of them.
pub(crate) fn tree_pids(parents: &HashMap<u32, u32>, roots: &HashSet<u32>) -> Vec<u32> {
    let mut pids = parents.keys().copied().filter(|pid| descends(parents, *pid, roots)).collect::<Vec<_>>();

    pids.extend(roots.iter().copied());
    pids.sort_unstable();
    pids.dedup();
    pids
}

/// The app's memory and each terminal's (its name, its shell's pid), read now: the process table and the size of the
/// shells and of what comes from them, not of every process of the system. It reads `/proc` (Linux) or runs `ps`
/// (macOS): never on the interface's thread.
pub(crate) fn measure(terminals: &[(String, u32)]) -> Snapshot {
    let parents = crate::transcript::process::parents();
    let pids = tree_pids(&parents, &terminals.iter().map(|(_, pid)| *pid).collect());
    let sizes = pids.into_iter().filter_map(|pid| process_memory(pid).map(|bytes| (pid, bytes))).collect::<HashMap<_, _>>();

    Snapshot { app_bytes: process_memory(std::process::id()), terminals: summarize(&parents, &sizes, terminals) }
}

impl DrawingApp {
    /// The terminals whose shell runs, by name, with the shell's pid: what `measure` is asked about.
    pub(crate) fn memory_terminals(&self) -> Vec<(String, u32)> {
        self.terminals
            .iter()
            .filter_map(|(id, session)| {
                let session = session.as_ref().ok()?;
                let spec = self.scene.elements.iter().find(|element| element.id == *id).and_then(|element| element.terminal.as_ref());
                let name = spec.or(self.away.get(id).map(|(_, spec)| spec)).map_or_else(|| id.clone(), |spec| spec.name.clone());

                Some((name, session.shell_pid))
            })
            .collect()
    }

    /// The MCP's `memory`, measured on the action's thread: the app goes on drawing meanwhile.
    pub(crate) fn memory_job(&self) -> Box<dyn FnOnce() -> Result<String, String> + Send> {
        let terminals = self.memory_terminals();

        Box::new(move || Ok(format(&measure(&terminals))))
    }
}

/// The processes of each terminal (its shell and what comes from it), a process two terminals share only in the first.
pub(crate) fn trees(parents: &HashMap<u32, u32>, terminals: &[(String, u32)]) -> Vec<Vec<u32>> {
    let mut claimed = HashSet::new();

    terminals
        .iter()
        .map(|(_, root)| {
            let mut todo = vec![*root];
            let mut pids = Vec::new();

            while let Some(pid) = todo.pop() {
                if !claimed.insert(pid) {
                    continue;
                }

                pids.push(pid);
                todo.extend(parents.iter().filter_map(|(&child, &parent)| (parent == pid && child != pid).then_some(child)));
            }

            pids
        })
        .collect()
}

pub(crate) fn summarize(parents: &HashMap<u32, u32>, sizes: &HashMap<u32, u64>, terminals: &[(String, u32)]) -> Vec<TerminalMemory> {
    trees(parents, terminals)
        .into_iter()
        .zip(terminals)
        .map(|(pids, (name, _))| {
            let sizes = pids.iter().filter_map(|pid| sizes.get(pid)).collect::<Vec<_>>();

            TerminalMemory { name: name.clone(), bytes: sizes.iter().copied().sum(), processes: sizes.len() }
        })
        .collect()
}

/// Each process's resident bytes and the CPU seconds it took since it started.
pub(crate) type Costs = HashMap<u32, (u64, f64)>;

/// What each of `pids` costs so far (a process that is gone, or that the system does not let read, is left out). The
/// Desempenho panel's reading and the MCP's `performance`: never on the interface's thread.
#[cfg(target_os = "macos")]
pub(crate) fn costs(pids: &[u32]) -> Costs {
    let list = pids.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
    // one `ps` for the processes asked about: listing every process of the system costs ten times as much
    // ponytail: no timeout: a `ps` that hangs stops the panel's numbers (its thread waits), never the app; kill it
    // after a second if one ever does
    let out = crate::editor::command("ps").args(["-o", "pid=,rss=,time=", "-p", &list]).output();

    ps_costs(&out.map(|out| String::from_utf8_lossy(&out.stdout).into_owned()).unwrap_or_default())
}
#[cfg(not(target_os = "macos"))]
pub(crate) fn costs(pids: &[u32]) -> Costs {
    pids.iter().filter_map(|&pid| Some((pid, (process_memory(pid)?, cpu_seconds(pid)?)))).collect()
}

/// The lines of `ps -o pid=,rss=,time=`: the resident size in KiB, the CPU time as `minutes:seconds.hundredths`
/// (`hours:minutes:seconds` on other `ps`). A line that does not read is left out.
#[cfg(any(target_os = "macos", test))]
fn ps_costs(output: &str) -> Costs {
    let mut costs = Costs::new();

    for line in output.lines() {
        let mut fields = line.split_whitespace();
        let mut number = || fields.next().and_then(|field| field.parse::<u64>().ok());
        let (pid, kib) = (number(), number());
        let seconds = fields.next().and_then(|time| time.split(':').try_fold(0.0, |total, part| Some(total * 60.0 + part.parse::<f64>().ok()?)));

        if let (Some(pid), Some(kib), Some(seconds)) = (pid, kib, seconds) {
            costs.insert(pid as u32, (kib * 1024, seconds));
        }
    }

    costs
}

#[cfg(target_os = "linux")]
fn cpu_seconds(pid: u32) -> Option<f64> {
    stat_cpu_seconds(&std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?)
}
/// `/proc/<pid>/stat`: after the name in parentheses (which may hold spaces and parentheses), the 12th and 13th fields
/// are the clock ticks spent in user and in kernel mode.
#[cfg(any(target_os = "linux", test))]
fn stat_cpu_seconds(stat: &str) -> Option<f64> {
    let mut ticks = stat.rsplit_once(')')?.1.split_whitespace().skip(11).map(|field| field.parse::<u64>().ok());

    // ponytail: 100 ticks a second, as every common kernel reports (USER_HZ); `sysconf(_SC_CLK_TCK)` if one differs
    Some((ticks.next()?? + ticks.next()??) as f64 / 100.0)
}

#[cfg(windows)]
fn cpu_seconds(pid: u32) -> Option<f64> {
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
        fn GetProcessTimes(process: isize, created: *mut u64, exited: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
        fn CloseHandle(handle: isize) -> i32;
    }

    const QUERY_LIMITED: u32 = 0x1000;

    // SAFETY: each FILETIME is 64 bits, low half first, as a u64 is here; the handle is checked and closed once
    unsafe {
        let handle = OpenProcess(QUERY_LIMITED, 0, pid);

        if handle == 0 {
            return None;
        }

        let (mut created, mut exited, mut kernel, mut user) = (0u64, 0u64, 0u64, 0u64);
        let ok = GetProcessTimes(handle, &mut created, &mut exited, &mut kernel, &mut user) != 0;

        CloseHandle(handle);
        ok.then(|| filetime_seconds(kernel, user))
    }
}
/// `GetProcessTimes` counts the kernel and the user time in units of 100 nanoseconds.
#[cfg(any(windows, test))]
fn filetime_seconds(kernel: u64, user: u64) -> f64 {
    (kernel + user) as f64 / 1e7
}

#[cfg(windows)]
pub(crate) fn process_memory(pid: u32) -> Option<u64> {
    #[link(name = "psapi")]
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
        fn GetProcessMemoryInfo(process: isize, counters: *mut Counters, size: u32) -> i32;
        fn CloseHandle(handle: isize) -> i32;
    }

    #[repr(C)]
    struct Counters {
        size_in_bytes: u32,
        page_faults: u32,
        peak_working_set: usize,
        working_set: usize,
        quota_peak_paged: usize,
        quota_paged: usize,
        quota_peak_nonpaged: usize,
        quota_nonpaged: usize,
        pagefile: usize,
        peak_pagefile: usize,
    }

    const QUERY: u32 = 0x0400;
    const VM_READ: u32 = 0x0010;

    unsafe {
        let handle = OpenProcess(QUERY | VM_READ, 0, pid);

        if handle == 0 {
            return None;
        }

        let mut counters = std::mem::zeroed::<Counters>();

        counters.size_in_bytes = std::mem::size_of::<Counters>() as u32;
        let ok = GetProcessMemoryInfo(handle, &mut counters, counters.size_in_bytes) != 0;

        CloseHandle(handle);
        ok.then_some(counters.working_set as u64)
    }
}
#[cfg(target_os = "linux")]
pub(crate) fn process_memory(pid: u32) -> Option<u64> {
    let statm = std::fs::read_to_string(format!("/proc/{pid}/statm")).ok()?;
    let pages = statm.split_whitespace().nth(1)?.parse::<u64>().ok()?;

    Some(pages * 4096)
}
#[cfg(target_os = "macos")]
pub(crate) fn process_memory(pid: u32) -> Option<u64> {
    // ponytail: one `ps` per process, every 2 s; `proc_pidinfo` if the terminals' trees grow
    let out = crate::editor::command("ps").args(["-o", "rss=", "-p", &pid.to_string()]).output().ok()?;

    rss_bytes(&String::from_utf8_lossy(&out.stdout))
}
/// `ps -o rss=` prints the resident size in KiB.
#[cfg(target_os = "macos")]
fn rss_bytes(output: &str) -> Option<u64> {
    output.trim().parse::<u64>().ok().map(|kib| kib * 1024)
}

pub(crate) fn format(snapshot: &Snapshot) -> String {
    let total: u64 = snapshot.terminals.iter().map(|terminal| terminal.bytes).sum();
    let mut lines = vec![format!("MagoAgent: {}", snapshot.app_bytes.map(size).unwrap_or_else(|| "indisponível".into()))];

    lines.extend(snapshot.terminals.iter().map(|terminal| format!("{}: {} em {} processos", terminal.name, size(terminal.bytes), terminal.processes)));
    lines.push(format!("Agentes: {} em {} terminais", size(total), snapshot.terminals.len()));
    lines.join("\n")
}
pub(crate) fn size(bytes: u64) -> String {
    format!("{:.1} MiB", bytes as f64 / 1048576.0).replace('.', ",")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "macos")]
    #[test]
    fn reads_ps_rss_in_kib() {
        assert_eq!(rss_bytes("  2048\n"), Some(2 * 1024 * 1024));
        assert_eq!(rss_bytes(""), None);
        assert!(process_memory(std::process::id()).is_some_and(|bytes| bytes > 0));
    }
    #[test]
    fn ps_lines_give_each_process_its_memory_and_cpu_seconds() {
        let costs = ps_costs("    1  12345   3:07.25\n  812   2048   0:00.03\n 9000     16 1:02:03\nruim\n  7 x 0:01.00\n  8 5\n");

        assert_eq!(costs.len(), 3, "{costs:?}");
        assert_eq!(costs[&1], (12345 * 1024, 187.25));
        assert_eq!(costs[&812], (2048 * 1024, 0.03));
        assert_eq!(costs[&9000], (16 * 1024, 3723.0), "hours:minutes:seconds too");
    }
    #[cfg(target_os = "macos")]
    #[test]
    fn the_one_ps_tells_this_process_and_skips_one_that_is_gone() {
        let mut gone = std::process::Command::new("true").spawn().unwrap();

        gone.wait().unwrap();
        let costs = costs(&[std::process::id(), gone.id()]);

        assert_eq!(costs.len(), 1, "{costs:?}");
        assert!(costs.get(&std::process::id()).is_some_and(|(bytes, seconds)| *bytes > 0 && *seconds >= 0.0));
    }
    #[test]
    fn proc_stat_gives_the_user_and_kernel_ticks_as_seconds() {
        // a name with spaces and parentheses; utime 250 and stime 50 ticks
        let stat = "4242 (tmux: server (1)) S 1 4242 4242 0 -1 4194560 1200 0 3 0 250 50 7 9 20 0 1 0 5000 12345678 900 18446744073709551615";

        assert_eq!(stat_cpu_seconds(stat), Some(3.0));
        assert_eq!(stat_cpu_seconds("4242 (sh) S 1 2 3"), None);
        assert_eq!(stat_cpu_seconds(""), None);
    }
    #[test]
    fn process_times_come_in_tenths_of_a_microsecond() {
        assert_eq!(filetime_seconds(15_000_000, 5_000_000), 2.0);
    }
    #[test]
    fn sums_descendants_and_two_terminals_once() {
        let parents = HashMap::from([(2, 1), (3, 2), (5, 4)]);
        let sizes = HashMap::from([(1, 10), (2, 20), (3, 30), (4, 40), (5, 50)]);
        let rows = summarize(&parents, &sizes, &[("A".into(), 1), ("B".into(), 4)]);

        assert_eq!((rows[0].bytes, rows[0].processes), (60, 3));
        assert_eq!((rows[1].bytes, rows[1].processes), (90, 2));
    }
    #[test]
    fn skips_unknown_pid_and_handles_cycles() {
        let parents = HashMap::from([(2, 1), (3, 2), (1, 3)]);
        let sizes = HashMap::from([(2, 7), (3, 11)]);
        let rows = summarize(&parents, &sizes, &[("A".into(), 1), ("missing".into(), 99)]);

        assert_eq!((rows[0].bytes, rows[0].processes), (18, 2));
        assert_eq!(rows[1].processes, 0);
    }
}
