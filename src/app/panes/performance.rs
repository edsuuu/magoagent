//! Desempenho: what the app and each terminal cost now. The CPU and the memory of the app's process and of each
//! terminal's processes, the frames painted a second with the time each took (mean and worst) and how often the
//! scene's file is looked at. The processes are read by a thread that lives only while the panel shows (every
//! `EVERY` seconds while a terminal works and every `CALM` while none does, and which process comes from which every
//! `TABLE`; it leaves by itself once the panel stops drawing); the frames are counted as they are painted, which costs nothing. The MCP's `performance` reads the same numbers once, on the action's own thread.

use crate::app::system::memory::{Costs, costs, size, tree_pids, trees};
use crate::app::system::script::Frames;
use crate::prelude::*;
use crate::transcript::process::parents;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// The seconds between two readings of the processes while a terminal works, and the least the frames are counted
/// for before they show.
const EVERY: f64 = 2.0;
/// The time between two readings while no terminal works: the numbers hardly change, and each reading costs a `ps`
/// and a frame.
const CALM: Duration = Duration::from_secs(5);
/// A terminal works when its processes take this much of a core.
const WORKING: f32 = 1.0;
/// How long the first reading of the panel and the MCP's `performance` watch the processes to tell their CPU.
const FIRST: Duration = Duration::from_millis(500);
/// How long the same table of the system's processes (who comes from whom) is used: listing them all is what costs
/// (a `ps` of every process on macOS, all of `/proc` on Linux).
// ponytail: a command a terminal starts shows up to 10 s late; the table at every reading if `ps` gets cheap
const TABLE: Duration = Duration::from_secs(10);

/// The app or a terminal: its memory, its processes and the CPU they took since the reading before (none yet: the
/// first reading), in percent of one core.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Row {
    pub(crate) name: String,
    pub(crate) bytes: u64,
    pub(crate) processes: usize,
    pub(crate) cpu: Option<f32>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Sample {
    /// None: the system did not tell.
    pub(crate) app: Option<Row>,
    pub(crate) terminals: Vec<Row>,
}

/// The frames of the last stretch of at least `EVERY` seconds and the looks at the scene's file in it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Pace {
    pub(crate) seconds: f64,
    pub(crate) frames: Frames,
    pub(crate) reads: u32,
}

/// Counts the frames and the looks at the scene's file; every `EVERY` seconds what it counted becomes `last`.
#[derive(Default)]
pub(crate) struct Meter {
    since: f64,
    frames: Frames,
    /// The looks at the scene's file (`sync_from_file`) since `since`.
    pub(crate) reads: u32,
    pub(crate) last: Option<Pace>,
}

impl Meter {
    /// One frame at `now`, with what the last one cost (eframe's `cpu_usage`). An idle app paints few frames, so the
    /// stretch ends at the first frame past `EVERY` seconds, however late.
    pub(crate) fn frame(&mut self, now: f64, cpu: Option<f32>) {
        self.frames.add(cpu);
        let seconds = now - self.since;

        if seconds < EVERY {
            return;
        }

        self.last = Some(Pace { seconds, frames: self.frames, reads: self.reads });
        (self.since, self.frames, self.reads) = (now, Frames::default(), 0);
    }

    /// Counts from `now` on, with nothing to show yet: the panel opening leaves out the frames from before it.
    fn restart(&mut self, now: f64) {
        *self = Meter { since: now, ..Default::default() };
    }
}

/// The processes at one moment.
struct Reading {
    at: Instant,
    costs: Costs,
}

/// What the app and the terminals' processes (by `parents`, the system's table) cost now.
fn read(parents: &HashMap<u32, u32>, terminals: &[(String, u32)]) -> Reading {
    let mut pids = tree_pids(parents, &terminals.iter().map(|(_, pid)| *pid).collect::<HashSet<_>>());

    pids.push(std::process::id());
    Reading { at: Instant::now(), costs: costs(&pids) }
}

/// The CPU `pids` took between two readings `seconds` apart, in percent of one core: how much each one's CPU time grew.
// ponytail: a process born and gone between two readings is never seen, and one seen for the first time counts from
// the next reading on; the system's own accounting of the dead children if short-lived commands matter
pub(crate) fn cpu_percent(before: &Costs, now: &Costs, pids: &[u32], seconds: f64) -> f32 {
    // from 0.0: the sum of no numbers is -0.0, which would be written "-0,0%"
    let spent = pids.iter().filter_map(|pid| Some((now.get(pid)?.1 - before.get(pid)?.1).max(0.0))).fold(0.0, |total, grew| total + grew);

    if seconds > 0.0 { (spent / seconds * 100.0) as f32 } else { 0.0 }
}

/// The app (`app`, its pid) and each terminal at `now`, with the CPU since `before` (its costs and how many seconds ago).
pub(crate) fn sample(before: Option<(&Costs, f64)>, parents: &HashMap<u32, u32>, now: &Costs, terminals: &[(String, u32)], app: u32) -> Sample {
    let row = |name: &str, pids: &[u32]| {
        let known = pids.iter().filter_map(|pid| now.get(pid)).collect::<Vec<_>>();
        let cpu = before.map(|(before, seconds)| cpu_percent(before, now, pids, seconds));

        Row { name: name.to_string(), bytes: known.iter().map(|cost| cost.0).sum(), processes: known.len(), cpu }
    };

    Sample {
        app: now.contains_key(&app).then(|| row("MagoAgent", &[app])),
        terminals: trees(parents, terminals).iter().zip(terminals).map(|(pids, (name, _))| row(name, pids)).collect(),
    }
}

fn sample_of(before: Option<&Reading>, parents: &HashMap<u32, u32>, now: &Reading, terminals: &[(String, u32)]) -> Sample {
    let before = before.map(|before| (&before.costs, (now.at - before.at).as_secs_f64()));

    sample(before, parents, &now.costs, terminals, std::process::id())
}

/// A number the way it is written in pt-BR: `1,5`.
fn decimal(value: f64, digits: usize) -> String {
    format!("{value:.digits$}").replace('.', ",")
}

fn percent(cpu: Option<f32>) -> String {
    cpu.map_or_else(|| "medindo…".into(), |cpu| format!("{}%", decimal(cpu as f64, 1)))
}

fn processes(count: usize) -> String {
    format!("{count} {}", if count == 1 { "processo" } else { "processos" })
}

/// The MCP's answer.
pub(crate) fn format(sample: &Sample, pace: Option<Pace>) -> String {
    let app = sample.app.as_ref().map_or_else(|| "indisponível".into(), |app| format!("CPU {}, {}", percent(app.cpu), size(app.bytes)));
    let mut lines = vec![format!("MagoAgent: {app}")];
    let terminal = |row: &Row| format!("{}: CPU {}, {} em {}", row.name, percent(row.cpu), size(row.bytes), processes(row.processes));

    lines.extend(sample.terminals.iter().map(terminal));

    lines.push(match pace {
        Some(pace) => format!(
            "Quadros: {} por segundo (médio {} ms, pior {} ms). Leituras da cena: {} por segundo.",
            decimal(pace.frames.count as f64 / pace.seconds, 1),
            decimal(pace.frames.mean_ms() as f64, 2),
            decimal(pace.frames.worst_ms as f64, 2),
            decimal(pace.reads as f64 / pace.seconds, 1),
        ),
        None => "Quadros: ainda sem leitura (o app acabou de abrir).".into(),
    });

    lines.push("CPU em % de um núcleo.".into());
    lines.join("\n")
}

/// What the panel and its thread share.
#[derive(Default)]
struct Shared {
    /// The terminals to read, as of the panel's last frame.
    terminals: Vec<(String, u32)>,
    sample: Option<Sample>,
    /// The panel drew since the thread last looked: the thread goes on.
    seen: bool,
    running: bool,
}

#[derive(Default)]
pub(crate) struct PerformancePane {
    pub(crate) meter: Meter,
    shared: Arc<Mutex<Shared>>,
}

fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// How long the thread waits for its next reading after `sample`: little after the first (the CPU takes two),
/// `EVERY` seconds while a terminal works, `CALM` while none does.
fn pause(first: bool, sample: &Sample) -> Duration {
    if first {
        FIRST
    } else if sample.terminals.iter().any(|row| row.cpu.is_some_and(|cpu| cpu >= WORKING)) {
        Duration::from_secs_f64(EVERY)
    } else {
        CALM
    }
}

/// The panel's thread: reads the processes, hands the sample to the panel and asks for a frame, then waits (`pause`).
/// It ends when the panel did not draw since its last reading: closed, or the window is not painted.
fn watch(shared: &Mutex<Shared>, ctx: &Context) {
    let mut before: Option<Reading> = None;
    let mut table = HashMap::new();
    let mut listed: Option<Instant> = None;

    loop {
        let terminals = {
            let mut shared = lock(shared);

            if !std::mem::take(&mut shared.seen) {
                (shared.running, shared.sample) = (false, None);

                return;
            }

            shared.terminals.clone()
        };

        if listed.is_none_or(|at| at.elapsed() >= TABLE) {
            (table, listed) = (parents(), Some(Instant::now()));
        }

        let now = read(&table, &terminals);
        let sample = sample_of(before.as_ref(), &table, &now, &terminals);
        let wait = pause(before.is_none(), &sample);

        lock(shared).sample = Some(sample);
        before = Some(now);
        ctx.request_repaint();
        std::thread::sleep(wait);
    }
}

impl PerformancePane {
    /// The panel showing `sample` with no thread reading the processes.
    #[cfg(test)]
    pub(crate) fn show(&self, sample: Sample) {
        let mut shared = lock(&self.shared);

        (shared.running, shared.sample) = (true, Some(sample));
    }
}

/// A line of a card: what it is on the left, its number on the right.
fn line(ui: &mut egui::Ui, colors: &UiColors, label: &str, value: String) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).size(12.5).color(colors.muted));

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(value).size(12.5).color(colors.text));
        });
    });
}

impl DrawingApp {
    /// The panel's body. Drawing it is what keeps its thread reading.
    pub(crate) fn performance_pane(&mut self, ui: &mut egui::Ui) {
        let (colors, dark) = (self.colors(), self.dark());
        let mut terminals = self.memory_terminals();
        let now = ui.input(|input| input.time);
        let pane = &mut self.panes.performance;

        terminals.sort();

        let sample = {
            let mut shared = lock(&pane.shared);

            (shared.terminals, shared.seen) = (terminals, true);

            if !std::mem::replace(&mut shared.running, true) {
                let (shared, ctx) = (pane.shared.clone(), ui.ctx().clone());

                // the frames of the click that opened it (and of the app starting) are not what it is asked about
                pane.meter.restart(now);
                std::thread::spawn(move || watch(&shared, &ctx));
            }

            shared.sample.clone()
        };

        let title = |ui: &mut egui::Ui, text: &str| ui.label(egui::RichText::new(text).size(13.5).color(colors.text));

        super::card(ui, dark, |ui| {
            title(ui, "MagoAgent");

            // no sample yet, a sample the system left the app out of, or the app (its CPU comes with the second reading)
            let (cpu, memory) = match sample.as_ref().map(|sample| sample.app.as_ref()) {
                None => ("medindo…".to_string(), "medindo…".to_string()),
                Some(None) => ("indisponível".to_string(), "indisponível".to_string()),
                Some(Some(app)) => (percent(app.cpu), size(app.bytes)),
            };

            line(ui, &colors, "CPU", cpu);
            line(ui, &colors, "Memória", memory);
        });

        super::card(ui, dark, |ui| {
            title(ui, "Quadros");
            let pace = pane.meter.last;

            let number =
                |value: Option<f64>, digits: usize, unit: &str| value.map_or_else(|| "medindo…".into(), |value| format!("{}{unit}", decimal(value, digits)));

            line(ui, &colors, "Quadros por segundo", number(pace.map(|pace| pace.frames.count as f64 / pace.seconds), 1, ""));
            line(ui, &colors, "Tempo médio por quadro", number(pace.map(|pace| pace.frames.mean_ms() as f64), 2, " ms"));
            line(ui, &colors, "Pior quadro", number(pace.map(|pace| pace.frames.worst_ms as f64), 2, " ms"));
            line(ui, &colors, "Leituras da cena por segundo", number(pace.map(|pace| pace.reads as f64 / pace.seconds), 1, ""));
        });

        let measured = sample.is_some();
        let rows = sample.map(|sample| sample.terminals).unwrap_or_default();

        ui.label(egui::RichText::new(format!("Terminais ({})", rows.len())).size(12.0).color(colors.muted));

        if measured && rows.is_empty() {
            ui.label(egui::RichText::new("Nenhum terminal aberto.").size(12.5).color(colors.muted));
        }

        for row in &rows {
            super::card(ui, dark, |ui| {
                title(ui, &row.name);
                line(ui, &colors, "CPU", percent(row.cpu));
                line(ui, &colors, "Memória", format!("{} em {}", size(row.bytes), processes(row.processes)));
            });
        }

        let note = "CPU em % de um núcleo: passa de 100% com mais de um em uso. Os processos são lidos a cada 2 segundos (a cada 5 com os terminais \
                    parados), só com este painel aberto.";

        ui.add(egui::Label::new(egui::RichText::new(note).size(11.5).color(colors.muted)).wrap());
    }

    /// The MCP's `performance`, measured on the action's thread: the processes read twice, `FIRST` apart (`twice`;
    /// once and with no CPU when it is the frame that waits), and the frames of the last stretch counted.
    pub(crate) fn performance_job(&self, twice: bool) -> Box<dyn FnOnce() -> Result<String, String> + Send> {
        let mut terminals = self.memory_terminals();
        let pace = self.panes.performance.meter.last;

        terminals.sort();

        Box::new(move || {
            let table = parents();

            let before = twice.then(|| {
                let before = read(&table, &terminals);

                std::thread::sleep(FIRST);
                before
            });

            Ok(format(&sample_of(before.as_ref(), &table, &read(&table, &terminals), &terminals), pace))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cpu_is_how_much_each_process_time_grew_over_the_seconds() {
        let before = Costs::from([(1, (0, 10.0)), (2, (0, 1.0)), (4, (0, 9.0))]);
        let now = Costs::from([(1, (0, 10.5)), (2, (0, 1.5)), (3, (0, 7.0)), (4, (0, 2.0))]);

        // two processes took half a second each in two seconds: half a core
        assert_eq!(cpu_percent(&before, &now, &[1, 2], 2.0), 50.0);
        // a process first seen now counts from the next reading; a pid given to a new process does not count backwards
        assert_eq!(cpu_percent(&before, &now, &[3, 4, 99], 2.0), 0.0);
        assert!(cpu_percent(&before, &now, &[], 2.0).is_sign_positive(), "no process is 0, not -0");
        assert_eq!(cpu_percent(&before, &now, &[1], 0.0), 0.0);
    }

    #[test]
    fn a_sample_has_the_app_and_each_terminal_tree() {
        let parents = HashMap::from([(20, 10), (21, 20), (30, 1)]);
        let before = Costs::from([(7, (0, 1.0)), (10, (0, 0.0)), (20, (0, 4.0))]);
        let now = Costs::from([(7, (3 << 20, 1.02)), (10, (1 << 20, 0.0)), (20, (2 << 20, 6.0)), (30, (5 << 20, 0.0))]);
        let terminals = [("Testes".to_string(), 10), ("Parado".to_string(), 40)];
        let first = sample(None, &parents, &now, &terminals, 7);

        assert_eq!(first.app, Some(Row { name: "MagoAgent".into(), bytes: 3 << 20, processes: 1, cpu: None }));
        let second = sample(Some((&before, 2.0)), &parents, &now, &terminals, 7);

        assert_eq!(second.app.as_ref().and_then(|app| app.cpu).map(|cpu| (cpu * 10.0).round()), Some(10.0), "1%");
        // the shell and its child (21 is gone from the system's answer); the other terminal's shell is not there
        assert_eq!(second.terminals[0], Row { name: "Testes".into(), bytes: 3 << 20, processes: 2, cpu: Some(100.0) });
        assert_eq!(second.terminals[1], Row { name: "Parado".into(), bytes: 0, processes: 0, cpu: Some(0.0) });
        assert_eq!(sample(None, &parents, &now, &terminals, 99).app, None);
        let mut frames = Frames::default();

        (0..5).for_each(|_| frames.add(None));
        let said = format(&second, Some(Pace { seconds: 2.0, frames, reads: 5 }));

        assert!(
            said.starts_with("MagoAgent: CPU 1,0%, 3,0 MiB\nTestes: CPU 100,0%, 3,0 MiB em 2 processos\nParado: CPU 0,0%, 0,0 MiB em 0 processos\n"),
            "{said}"
        );

        assert!(said.contains("Quadros: 2,5 por segundo (médio 0,00 ms, pior 0,00 ms). Leituras da cena: 2,5 por segundo."), "{said}");
    }

    #[test]
    fn the_thread_leaves_when_the_panel_did_not_draw_since_its_last_reading() {
        let shared = Mutex::new(Shared { running: true, sample: Some(Sample::default()), ..Default::default() });

        // `seen` is false: it returns before reading anything
        watch(&shared, &Context::default());
        let shared = lock(&shared);

        assert_eq!((shared.running, &shared.sample), (false, &None), "the next frame of the panel starts another");
    }

    #[test]
    fn the_readings_come_slower_while_no_terminal_works() {
        let terminal = |cpu| Sample { app: None, terminals: vec![Row { cpu, ..Default::default() }] };

        assert_eq!(pause(true, &terminal(None)), FIRST, "the second reading comes soon: the CPU takes two");
        assert_eq!(pause(false, &terminal(Some(40.0))), Duration::from_secs(2));
        assert_eq!(pause(false, &terminal(Some(0.2))), CALM);
        assert_eq!(pause(false, &Sample::default()), CALM, "no terminal");
    }

    #[test]
    fn the_meter_closes_a_stretch_at_the_first_frame_past_its_seconds() {
        let mut meter = Meter::default();

        meter.frame(0.5, Some(0.001));
        meter.reads += 3;
        meter.frame(1.0, Some(0.003));
        assert_eq!(meter.last, None, "two seconds have not gone by");
        // an idle app: the next frame comes late, and the stretch is as long as it took
        meter.frame(4.0, Some(0.002));
        let pace = meter.last.unwrap();

        assert_eq!((pace.seconds, pace.frames.count, pace.reads), (4.0, 3, 3));
        assert_eq!(((pace.frames.mean_ms() * 100.0).round(), (pace.frames.worst_ms * 100.0).round()), (200.0, 300.0));
        meter.frame(4.5, None);
        assert_eq!((meter.last, meter.reads), (Some(pace), 0), "the next stretch starts from nothing");
        // the panel opening: nothing to show until two seconds from then
        meter.restart(10.0);
        meter.frame(11.9, None);
        assert_eq!(meter.last, None);
        meter.frame(12.0, None);
        assert_eq!(meter.last.map(|pace| (pace.seconds, pace.frames.count)), Some((2.0, 2)));
    }
}
