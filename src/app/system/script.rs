//! A scripted mouse and keyboard, to check the interface while the screen is locked (macOS then
//! blocks outside input but the app keeps drawing). Steps, separated by `;` or new lines, in
//! window points; MAGOAGENT_SCRIPT holds them or the path of a file with them:
//!   move x y · click x y · rclick x y · mclick x y (middle button; mdown x y and mup x y hold it) · dclick x y
//!   down x y · up x y · drag x1 y1 x2 y2
//!   type texto · key J cmd shift alt · hold cmd (the clicks after it are Ctrl+clicks; `hold` alone lets go) · paste /imagem.png
//!   drop x y /arquivo · scroll x y dy dx (embalo: as macOS's momentum) · pinch x y fator · wait ms · shot /caminho.png · shot-ilha /caminho.png
//!   size w h · minimize · blur (the window loses the keys, as when another program comes in front) · focus · quit
//!   swift click x y · swift dclick x y · swift drag x1 y1 x2 y2 ms · swift scroll x y dy cmd embalo inicio fim · swift mdown x y · swift mup x y · swift move x y [held]
//!   swift type texto · swift key escape|return (macOS: the SwiftUI main window's own mouse and keys, `MagoStore.drive`)
//! They go in through raw input, the same path as a real mouse. `shot` saves what egui drew;
//! native web pages are not in it (macOS and Linux save each page beside it, `<shot>-<id>.png`; the SwiftUI windows too). `shot-ilha` saves the
//! island's window, only while it draws itself (`island/replay.rs`: eframe takes no picture of it otherwise). A `wait`
//! lets the app idle as it would, so MAGOAGENT_PERF (`Perf`) measures it.

use crate::prelude::*;
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub(crate) struct Script {
    steps: VecDeque<String>,
    until: f64,
    /// A `shot` waiting for its pixels.
    shooting: Arc<AtomicBool>,
    /// The modifiers a `hold` keeps down: every frame's input says so again (the window's own events would let go).
    held: Modifiers,
    /// After a `blur`, until a `focus`: every frame's input says the window is not the one in front.
    away: bool,
    /// The path of the last `shot`, so the app also saves the native pages next to it (macOS, Linux).
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    pages: Option<String>,
    /// The window stepped aside (`crate::step_aside_window`): a test run never shows over the person's work, its
    /// `shot`s still come out.
    #[cfg(target_os = "macos")]
    aside: bool,
}

/// The frames painted in a stretch of time and the CPU they took, in ms: MAGOAGENT_PERF's line and the Desempenho
/// panel's (panes/performance.rs).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Frames {
    pub(crate) count: u32,
    cpu_ms: f32,
    pub(crate) worst_ms: f32,
}

impl Frames {
    /// One more frame, with what the last one cost (eframe's `cpu_usage`, in seconds).
    pub(crate) fn add(&mut self, cpu: Option<f32>) {
        let milliseconds = cpu.unwrap_or(0.0) * 1000.0;

        self.count += 1;
        self.cpu_ms += milliseconds;
        self.worst_ms = self.worst_ms.max(milliseconds);
    }

    pub(crate) fn mean_ms(&self) -> f32 {
        self.cpu_ms / self.count.max(1) as f32
    }
}

/// MAGOAGENT_PERF=<file>: once a second, the frames painted, the CPU they took (mean and worst,
/// in ms), the jobs sent to GTK's thread (Linux: the portals' pages and the tray; `-` elsewhere), the frames the island's
/// window drew by itself (`island/replay.rs`) and what asked for the frames (`file:line`), appended to the file as a
/// tab-separated line.
#[derive(Default)]
pub(crate) struct Perf {
    pub(crate) path: std::path::PathBuf,
    since: f64,
    frames: Frames,
    /// GTK's count of jobs at the last line.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    jobs: u64,
    causes: std::collections::BTreeSet<String>,
}

impl Perf {
    pub(crate) fn from_env() -> Option<Perf> {
        Some(Perf { path: std::env::var_os("MAGOAGENT_PERF")?.into(), ..Default::default() })
    }

    /// One frame at `now`: what the last one cost (eframe's `cpu_usage`) and who asked for it.
    pub(crate) fn frame(&mut self, now: f64, cpu: Option<f32>, causes: &[egui::RepaintCause]) {
        self.frames.add(cpu);
        self.causes.extend(causes.iter().map(|cause| format!("{}:{}", cause.file, cause.line)));

        if now - self.since < 1.0 {
            return;
        }

        let head = if self.since == 0.0 { "tempo\tquadros\tcpu_med_ms\tcpu_max_ms\tgtk\tilha_sozinha\tcausas\n" } else { "" };
        let causes = std::mem::take(&mut self.causes).into_iter().collect::<Vec<_>>().join(", ");

        #[cfg(target_os = "linux")]
        let jobs = {
            let total = crate::app::system::gtk::JOBS.load(std::sync::atomic::Ordering::Relaxed);

            (total - std::mem::replace(&mut self.jobs, total)).to_string()
        };

        #[cfg(not(target_os = "linux"))]
        let jobs = "-";

        let island = crate::app::island::replay::FRAMES.swap(0, std::sync::atomic::Ordering::Relaxed);
        let line = format!("{head}{now:.1}\t{}\t{:.2}\t{:.2}\t{jobs}\t{island}\t{causes}\n", self.frames.count, self.frames.mean_ms(), self.frames.worst_ms);
        use std::io::Write;
        let _ = std::fs::OpenOptions::new().create(true).append(true).open(&self.path).and_then(|mut file| file.write_all(line.as_bytes()));

        (self.since, self.frames) = (now, Frames::default());
    }
}

impl Script {
    pub(crate) fn from_env() -> Option<Script> {
        let text = std::env::var("MAGOAGENT_SCRIPT").ok()?;

        Some(Script::new(&std::fs::read_to_string(&text).unwrap_or(text)))
    }

    /// The path of a `shot` that asked for the native pages too, once.
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    pub(crate) fn take_pages(&mut self) -> Option<String> {
        self.pages.take()
    }

    pub(crate) fn new(text: &str) -> Script {
        let steps = text.split([';', '\n']).map(str::trim).filter(|step| !step.is_empty() && !step.starts_with('#')).map(String::from).collect();

        Script {
            steps,
            until: 0.0,
            shooting: Default::default(),
            held: Modifiers::NONE,
            away: false,
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            pages: None,
            #[cfg(target_os = "macos")]
            aside: false,
        }
    }

    /// One step per frame, into this frame's input. Presses and releases land on separate
    /// frames, as a hand would.
    pub(crate) fn feed(&mut self, ctx: &Context, raw: &mut egui::RawInput) {
        let now = raw.time.unwrap_or(0.0);

        #[cfg(target_os = "macos")]
        if !self.aside {
            self.aside = crate::step_aside_window(true);
        }

        if self.held != Modifiers::NONE {
            raw.events.push(egui::Event::ModifiersChanged(self.held));
        }

        if self.away {
            raw.focused = false;

            if let Some(viewport) = raw.viewports.get_mut(&raw.viewport_id) {
                viewport.focused = Some(false);
            }
        }

        let shooting = self.shooting.load(Ordering::Relaxed);

        if self.steps.is_empty() && !shooting {
            return;
        }

        // frames keep coming while there are steps; a `wait` sleeps until its end
        if !shooting && now < self.until {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(self.until - now));

            return;
        }

        ctx.request_repaint();

        if shooting {
            return;
        }

        let Some(step) = self.steps.pop_front() else { return };
        let words: Vec<&str> = step.split_whitespace().collect();
        let number = |index: usize| words.get(index).and_then(|word| word.parse::<f32>().ok()).unwrap_or(0.0);
        let at = Pos2::new(number(1), number(2));
        let button = |pressed: bool, pos: Pos2| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };

        let middle = |pressed: bool, pos: Pos2| egui::Event::PointerButton { pos, button: egui::PointerButton::Middle, pressed, modifiers: Modifiers::NONE };

        let named = |mods: &[&str]| {
            mods.iter().fold(Modifiers::NONE, |all, modifier| match *modifier {
                "cmd" => all | Modifiers::COMMAND,
                "shift" => all | Modifiers::SHIFT,
                "alt" => all | Modifiers::ALT,
                "ctrl" => all | Modifiers::CTRL,
                _ => all,
            })
        };

        match words.as_slice() {
            ["move", ..] => raw.events.push(egui::Event::PointerMoved(at)),
            ["mdown" | "mup", ..] => raw.events.extend([
                egui::Event::PointerMoved(at),
                egui::Event::PointerButton { pos: at, button: egui::PointerButton::Middle, pressed: words[0] == "mdown", modifiers: Modifiers::NONE },
            ]),
            ["down", ..] => raw.events.extend([egui::Event::PointerMoved(at), button(true, at)]),
            ["up", ..] => raw.events.extend([egui::Event::PointerMoved(at), button(false, at)]),
            ["click", ..] => {
                raw.events.extend([egui::Event::PointerMoved(at), button(true, at)]);
                self.steps.push_front(format!("up {} {}", at.x, at.y));
            }
            ["rclick", ..] => {
                // the secondary button: pressed, then released on the next frame, as `click` does
                raw.events.extend([
                    egui::Event::PointerMoved(at),
                    egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed: true, modifiers: Modifiers::NONE },
                ]);

                self.steps.push_front(format!("rup {} {}", at.x, at.y));
            }
            ["rup", ..] => {
                raw.events.push(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed: false, modifiers: Modifiers::NONE })
            }
            ["mclick", ..] => {
                raw.events.extend([egui::Event::PointerMoved(at), middle(true, at)]);
                self.steps.push_front(format!("mup {} {}", at.x, at.y));
            }
            ["dclick", ..] => {
                raw.events.extend([egui::Event::PointerMoved(at), button(true, at)]);

                for step in [format!("up {} {}", at.x, at.y), format!("down {} {}", at.x, at.y), format!("up {} {}", at.x, at.y)].into_iter().rev() {
                    self.steps.push_front(step);
                }
            }
            ["scroll", ..] => {
                // a wheel step of dy (and, sideways, dx) points over (x, y): positive scrolls the content down
                let source = if words.contains(&"embalo") { egui::MouseWheelSource::Momentum } else { egui::MouseWheelSource::Wheel };

                raw.events.extend([
                    egui::Event::PointerMoved(at),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: Vec2::new(number(4), number(3)),
                        phase: egui::TouchPhase::Move,
                        source,
                        modifiers: self.held,
                    },
                ]);
            }
            ["pinch", ..] => {
                // a touchpad's pinch over (x, y): above 1 it spreads (zooms in), below it closes
                raw.events.extend([egui::Event::PointerMoved(at), egui::Event::Zoom(number(3))]);
            }
            ["drag", ..] => {
                // pressed at the start, ten moves along the way, released at the end
                let to = Pos2::new(number(3), number(4));

                raw.events.extend([egui::Event::PointerMoved(at), button(true, at)]);
                self.steps.push_front(format!("up {} {}", to.x, to.y));

                for step_index in (1..=10).rev() {
                    let point = at.lerp(to, step_index as f32 / 10.0);

                    self.steps.push_front(format!("move {} {}", point.x, point.y));
                }
            }
            ["type", ..] => raw.events.push(egui::Event::Text(step["type".len()..].trim_start().to_string())),
            ["key", name, mods @ ..] => {
                let Some(key) = Key::from_name(name) else {
                    eprintln!("roteiro: tecla desconhecida: {name}");

                    return;
                };

                let modifiers = named(mods);
                let key_event = |pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };

                raw.events.extend([key_event(true), key_event(false)]);
            }
            // an image pasted (Ctrl+V), as the clipboard would hand it, without touching the clipboard
            ["paste", path] => match image::open(path) {
                Ok(image) => {
                    let rgba = image.to_rgba8();
                    let pixels = egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], &rgba);

                    raw.events.push(egui::Event::PasteImage(Arc::new(pixels)));
                }
                Err(error) => eprintln!("roteiro: não li {path}: {error}"),
            },
            // a file dropped on the window at (x, y), as the system hands it over
            ["drop", x, y, path @ ..] if !path.is_empty() => {
                #[derive(Debug)]
                struct Dropped(PathBuf);

                impl egui::DroppedFile for Dropped {
                    fn path(&self) -> &std::path::Path {
                        &self.0
                    }
                    fn bytes(&self) -> Result<Vec<u8>, String> {
                        Err("not read".into())
                    }
                }

                let at = Pos2::new(x.parse().unwrap_or(0.0), y.parse().unwrap_or(0.0));

                raw.events.push(egui::Event::PointerMoved(at));
                raw.dropped_files.push(Arc::new(Dropped(path.join(" ").into())));
            }
            ["hold", mods @ ..] => {
                self.held = named(mods);
                raw.events.push(egui::Event::ModifiersChanged(self.held));
            }
            ["wait", ..] => self.until = now + number(1) as f64 / 1000.0,
            ["shot", path] => {
                let (path, shooting) = (path.to_string(), self.shooting.clone());

                #[cfg(any(target_os = "macos", target_os = "linux"))]
                {
                    self.pages = Some(path.clone());
                }

                // the SwiftUI windows draw themselves beside it, `<shot>-swift-<n>.png`
                #[cfg(target_os = "macos")]
                crate::app::native::publish("shot", &path);

                shooting.store(true, Ordering::Relaxed);

                ctx.request_screenshot(move |image| {
                    let pixels = image.pixels.iter().flat_map(|pixel| pixel.to_array()).collect();
                    let saved = image::RgbaImage::from_raw(image.size[0] as u32, image.size[1] as u32, pixels).map(|rgba| rgba.save(&path));

                    if !matches!(saved, Some(Ok(()))) {
                        eprintln!("roteiro: não salvei {path}");
                    }

                    shooting.store(false, Ordering::Relaxed);
                });
            }
            ["shot-ilha", path] => {
                let path = path.to_string();
                let island = egui::ViewportId::from_hash_of("island_window");

                let saved = move |image: Arc<egui::ColorImage>| {
                    let pixels = image.pixels.iter().flat_map(|pixel| pixel.to_array()).collect();

                    if !matches!(image::RgbaImage::from_raw(image.size[0] as u32, image.size[1] as u32, pixels).map(|rgba| rgba.save(&path)), Some(Ok(()))) {
                        eprintln!("roteiro: não salvei {path}");
                    }
                };

                ctx.send_viewport_cmd_to(island, egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(saved)));
            }
            ["minimize"] => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
            ["blur"] => {
                self.away = true;
                raw.events.push(egui::Event::WindowFocused(false));
            }
            ["focus"] => {
                self.away = false;
                raw.events.push(egui::Event::WindowFocused(true));
            }
            // below the window's minimum too, to see the narrow layouts
            ["size", ..] => {
                let size = Vec2::new(number(1), number(2));

                ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(size));
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
            }
            ["quit"] => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            #[cfg(target_os = "macos")]
            ["swift", ..] => crate::app::native::script_step(step["swift".len()..].trim()),
            _ => eprintln!("roteiro: passo desconhecido: {step}"),
        }
    }
}
