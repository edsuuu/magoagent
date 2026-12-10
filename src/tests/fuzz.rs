//! Property tests for the readers of what comes from outside: the scene file and its three-way merge, the element JSON
//! of the MCP tools and its JSON-RPC. Each case comes from a seed; a failure names it, and
//! `MAGOAGENT_FUZZ_SEED=<seed> cargo test --release <test>` runs that case alone. `MAGOAGENT_FUZZ_CASES` sets how many
//! cases each test runs (a few by default, so `cargo test` stays quick).
// ponytail: a home-made generator with no shrinking (the failing case is whatever the seed makes) and no coverage
// feedback. Move to proptest, or to cargo-fuzz behind a `lib.rs`, when a failure is too big to read by hand.

use super::*;
use crate::mcp::elements::{add_elements, update_elements};

/// The cases a test runs when `MAGOAGENT_FUZZ_CASES` doesn't say.
const CASES: u64 = 1000;

const TYPES: &[&str] = &[
    "rectangle",
    "ellipse",
    "diamond",
    "text",
    "arrow",
    "line",
    "freedraw",
    "frame",
    "stickynote",
    "terminal",
    "portal",
    "filetree",
    "ide",
    "chat",
    "image",
    "nada",
];

/// Few, so they repeat: the same id twice, an arrow naming a shape that is there, a label's id taken.
const IDS: &[&str] = &["a", "b", "c", "d", "a-label", "é😀", ""];

const KEYS: &[&str] = &[
    "x",
    "y",
    "width",
    "height",
    "angle",
    "points",
    "text",
    "fontSize",
    "label",
    "start",
    "end",
    "startBinding",
    "endBinding",
    "startArrowhead",
    "endArrowhead",
    "strokeColor",
    "backgroundColor",
    "fillStyle",
    "strokeWidth",
    "strokeStyle",
    "roughness",
    "opacity",
    "roundness",
    "groupIds",
    "isDeleted",
    "locked",
    "link",
    "name",
    "created",
    "note",
    "rope",
    "maestro",
    "color",
    "termLook",
    "tabs",
    "active",
    "storage",
    "sort",
    "treeWidth",
    "dataURL",
    "_end",
    "type",
    "id",
];

const TEXTS: &[&str] = &["", "a", "#fff", "#1e1e1e", "#12345", "#é12345", "transparent", "inside", "ação 😀\n\u{202e}fim\u{0}", "\"}]", " \t\n"];

/// A xorshift64 stream: the same seed gives the same case on every machine, but for the ids of the elements made
/// without one (those are new on each run).
pub(crate) struct Gen(u64);

impl Gen {
    pub(crate) fn new(seed: u64) -> Self {
        // spread first: the seeds are 0, 1, 2…, and a xorshift state is never zero
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03 | 1)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// From 0 to `n - 1`.
    pub(crate) fn below(&mut self, n: usize) -> usize {
        (self.next() >> 33) as usize % n
    }

    pub(crate) fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }

    pub(crate) fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.below(items.len())]
    }

    /// Short, long, unicode, a color, something that closes a JSON string.
    pub(crate) fn text(&mut self) -> String {
        match self.below(12) {
            0 => "linha longa de texto\n".repeat(1 + self.below(300)),
            1 => (0..self.below(12)).map(|_| char::from_u32(self.next() as u32 % 0x11_0000).unwrap_or('\u{fffd}')).collect(),
            2 => self.pick(IDS).into(),
            3 => self.pick(TYPES).into(),
            _ => self.pick(TEXTS).into(),
        }
    }

    /// The edges (what doesn't fit an `f32`, an `i64` or a `u8`, the negative, the tiny; JSON has no NaN) and the plain:
    /// a small whole number, which a version or a color takes.
    pub(crate) fn number(&mut self) -> Value {
        match self.below(16) {
            0 => json!(1e308),
            1 => json!(-1e308),
            2 => json!(1e39),
            3 => json!(3.4e38),
            4 => json!(-3.4e38),
            5 => json!(5e-324),
            6 => json!(u64::MAX),
            7 => json!(i64::MIN),
            8 => json!(4_294_967_296_u64),
            9 => json!(-1),
            10 => json!(0),
            11 => json!(0.5),
            12 | 13 => json!(self.below(300)),
            _ => json!(self.below(2000) as f64 / 2.0 - 300.0),
        }
    }

    /// Any JSON, `depth` levels deep at most.
    pub(crate) fn value(&mut self, depth: usize) -> Value {
        match self.below(if depth == 0 { 6 } else { 9 }) {
            0 => Value::Null,
            1 => self.one_in(2).into(),
            2 | 3 => self.number(),
            4 | 5 => self.text().into(),
            6 => (0..self.below(4)).map(|_| self.value(depth - 1)).collect(),
            _ => self.object(depth - 1),
        }
    }

    fn object(&mut self, depth: usize) -> Value {
        Value::Object((0..self.below(5)).map(|_| (self.pick(KEYS).to_string(), self.value(depth))).collect())
    }

    /// What a key usually holds, so a case gets past the first check and into the code behind it.
    fn plausible(&mut self, key: &str) -> Value {
        let id = self.pick(IDS);

        match key {
            "points" => (0..self.below(5)).map(|_| json!([self.number(), self.number()])).collect(),
            "_end" => (0..self.below(3)).map(|_| self.number()).collect(),
            "label" => json!({ "text": self.text(), "fontSize": self.number() }),
            "start" | "end" if self.one_in(2) => json!({ "id": id }),
            "start" | "end" | "startBinding" | "endBinding" if self.one_in(2) => json!(id),
            "start" | "end" | "startBinding" | "endBinding" => json!({ "elementId": id, "fixedPoint": [self.number(), self.number()], "mode": self.text() }),
            "groupIds" | "tabs" => (0..self.below(3)).map(|_| json!(self.text())).collect(),
            "type" => self.pick(TYPES).into(),
            "id" => id.into(),
            "text" | "name" | "link" | "strokeColor" | "backgroundColor" | "fillStyle" | "strokeStyle" | "dataURL" => self.text().into(),
            "isDeleted" | "locked" | "rope" | "maestro" => self.one_in(2).into(),
            _ => self.number(),
        }
    }

    /// An element as an agent writes it: a known type and an id most of the time, the rest between right and absurd.
    pub(crate) fn element(&mut self) -> Value {
        let mut element = serde_json::Map::new();

        if !self.one_in(20) {
            element.insert("type".into(), self.pick(TYPES).into());
        }

        if !self.one_in(4) {
            element.insert("id".into(), self.pick(IDS).into());
        }

        for _ in 0..self.below(10) {
            let key = self.pick(KEYS);
            let value = if self.one_in(4) { self.value(3) } else { self.plausible(key) };

            element.insert(key.into(), value);
        }

        if self.one_in(30) { self.value(2) } else { Value::Object(element) }
    }

    /// Text cut short, or with a stretch of it swapped for noise.
    pub(crate) fn mangle(&mut self, text: &str) -> String {
        let mut bytes = text.as_bytes().to_vec();
        let at = self.below(bytes.len() + 1);

        if self.one_in(2) {
            bytes.truncate(at);
        } else {
            let end = (at + self.below(8)).min(bytes.len());
            let noise: Vec<u8> = (0..self.below(8)).map(|_| self.next() as u8).collect();

            bytes.splice(at..end, noise);
        }

        String::from_utf8_lossy(&bytes).into_owned()
    }

    /// Swaps some of the values of a JSON tree, one in `rate` of them: a number for another most of the time, anything
    /// for anything the rest of it. With `numbers` only the numbers change: the tree still reads, most of the time, and
    /// what was swapped goes on into the drawing.
    fn spoil(&mut self, value: &mut Value, rate: usize, numbers: bool) {
        if (value.is_number() || !numbers) && self.one_in(rate) {
            *value = if value.is_number() && (numbers || !self.one_in(4)) { self.number() } else { self.value(2) };

            return;
        }

        match value {
            Value::Array(items) => items.iter_mut().for_each(|item| self.spoil(item, rate, numbers)),
            Value::Object(map) => map.values_mut().for_each(|item| self.spoil(item, rate, numbers)),
            _ => {}
        }
    }

    /// A drawing made the way an agent makes one, with whatever of it the tools took.
    fn scene(&mut self) -> Scene {
        let mut scene = Scene::default();

        self.grow(&mut scene);
        scene
    }

    /// More elements and groups on a drawing; now and then a second element under an id already there.
    fn grow(&mut self, scene: &mut Scene) {
        for _ in 0..self.below(6) {
            let _ = add_elements(scene, &[self.element()]);
        }

        if self.one_in(6) && !scene.elements.is_empty() {
            let mut twin = scene.elements[self.below(scene.elements.len())].clone();

            twin.locked = !twin.locked;
            scene.elements.push(twin);
        }

        for _ in 0..self.below(3) {
            scene.groups.push(FrameGroup { id: self.pick(IDS).into(), name: self.text(), color: self.one_in(2).then_some([self.next() as u8; 4]) });
        }
    }

    /// The drawing after someone worked on it: some elements gone, some changed, some new.
    fn edited(&mut self, base: &Scene) -> Scene {
        let mut scene = base.clone();

        scene.elements.retain(|_| !self.one_in(4));
        scene.groups.retain(|_| !self.one_in(4));

        for element in &mut scene.elements {
            if self.one_in(3) {
                element.locked = !element.locked;
            }
        }

        for group in &mut scene.groups {
            if self.one_in(3) {
                group.name.push('!');
            }
        }

        if self.one_in(3) {
            scene.background = [self.next() as u8; 4];
        }

        self.grow(&mut scene);
        scene
    }

    /// What may be in a `.mago` file: noise, a drawing cut short or with wrong values, brackets too deep, a good one.
    fn scene_text(&mut self) -> String {
        let scene = self.scene();
        let saved = serde_json::to_string(&scene).unwrap();

        match self.below(12) {
            0 => (0..self.below(200)).map(|_| char::from(b"{}[]\",:0123456789eE.-+ntfu\\ "[self.below(28)])).collect(),
            1 => String::from_utf8_lossy(&(0..self.below(200)).map(|_| self.next() as u8).collect::<Vec<_>>()).into_owned(),
            2 => "[".repeat(1 + self.below(5000)),
            3 => format!("{}{}", r#"{"version":1,"elements":"#, r#"[{"kind":"#.repeat(1 + self.below(3000))),
            4 => self.mangle(&saved),
            5 => saved,
            _ => {
                let mut value = serde_json::to_value(&scene).unwrap();
                let numbers = self.one_in(2);
                let rate = [15, 40, 120][self.below(3)];

                self.spoil(&mut value, rate, numbers);
                value.to_string()
            }
        }
    }
}

/// Runs `case` on each seed; the one that panics is named, to run alone.
pub(crate) fn fuzz(name: &str, case: impl Fn(&mut Gen)) {
    let var = |key: &str| std::env::var(key).ok().and_then(|value| value.parse::<u64>().ok());

    let seeds = match var("MAGOAGENT_FUZZ_SEED") {
        Some(seed) => seed..seed.saturating_add(1),
        None => 0..var("MAGOAGENT_FUZZ_CASES").unwrap_or(CASES),
    };

    for seed in seeds {
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| case(&mut Gen::new(seed))));

        assert!(outcome.is_ok(), "fuzz `{name}` falhou na semente {seed}: MAGOAGENT_FUZZ_SEED={seed} cargo test --release {name}");
    }
}

/// Whether no id is there twice.
fn distinct<'a>(ids: impl Iterator<Item = &'a str>) -> bool {
    let mut seen = std::collections::HashSet::new();

    ids.into_iter().all(|id| seen.insert(id))
}

/// A drawing this build read is one it can save and read again, the same from then on: the next autosave must not
/// write a file it then refuses.
fn saves_and_reads_back(scene: &Scene) {
    let read = |scene: &Scene| {
        let saved = serde_json::to_string(scene).unwrap();

        parse_scene(&saved).unwrap_or_else(|error| panic!("the drawing no longer reads after a save ({error}): {saved}"))
    };

    let again = read(scene);

    assert!(read(&again) == again, "the drawing changes on each save and read: {}", serde_json::to_string(&again).unwrap());
}

#[test]
fn fuzz_parse_scene() {
    fuzz("fuzz_parse_scene", |g| {
        let text = g.scene_text();

        if let Ok(scene) | Err(SceneError::Newer(Some(scene))) = parse_scene(&text) {
            saves_and_reads_back(&Scene { version: SCENE_VERSION, ..scene });
        }
    });
}

#[test]
fn fuzz_merge_scenes() {
    fuzz("fuzz_merge_scenes", |g| {
        let base = g.scene();
        let (local, external) = (g.edited(&base), g.edited(&base));
        // what the merge keeps of a drawing (it drops who wrote it)
        let same = |a: &Scene, b: &Scene| a.elements == b.elements && a.groups == b.groups && a.background == b.background;

        merge_scenes(&base, &local, &external);
        assert!(same(&merge_scenes(&base, &base, &base), &base), "nothing changed, and the merge changed it");
        assert!(same(&merge_scenes(&base, &base, &external), &external), "only the outside changed, and it didn't win");
        let kept = merge_scenes(&base, &local, &base);
        let found = |id: &str| kept.elements.iter().find(|e| e.id == id);
        let elements = |scene: &Scene| distinct(scene.elements.iter().map(|e| e.id.as_str()));
        let groups = |scene: &Scene| distinct(scene.groups.iter().map(|group| group.id.as_str()));

        // by id, so only when an id is one element (or one group): the local edits survive
        if elements(&base) && elements(&local) {
            assert_eq!(kept.elements.len(), local.elements.len(), "only the local changed, and elements came or went");
            assert!(local.elements.iter().all(|e| found(&e.id) == Some(e)), "only the local changed, and an edit was lost");
        }

        if groups(&base) && groups(&local) {
            assert_eq!(kept.groups.len(), local.groups.len(), "only the local changed, and groups came or went");
            assert!(local.groups.iter().all(|group| kept.groups.contains(group)), "only the local changed, and a group's edit was lost");
        }

        assert_eq!(kept.background, local.background);
    });
}

#[test]
fn fuzz_mcp_elements() {
    fuzz("fuzz_mcp_elements", |g| {
        let mut scene = g.scene();

        for _ in 0..g.below(4) {
            let items: Vec<Value> = (0..g.below(4)).map(|_| g.element()).collect();
            let _ = if g.one_in(2) { add_elements(&mut scene, &items).map(|_| ()) } else { update_elements(&mut scene, &items).map(|_| ()) };
        }

        // what the tools left is what `magoagent mcp` writes to the scene file
        saves_and_reads_back(&scene);
    });
}

#[test]
fn fuzz_mcp_handle() {
    fuzz("fuzz_mcp_handle", |g| {
        let mut message = g.value(3);

        if !g.one_in(8) {
            // never `tools/call`: that one writes the scene file
            let method = match g.below(6) {
                0 => json!("initialize"),
                1 => json!("ping"),
                2 => json!("tools/list"),
                3 => json!("notifications/initialized"),
                _ => g.value(1),
            };

            message = json!({ "jsonrpc": "2.0", "method": method, "params": g.value(3) });

            if !g.one_in(4) {
                message["id"] = g.value(2);
            }
        }

        if message["method"] == "tools/call" {
            return;
        }

        let response = crate::mcp::handle(&message);

        match message.get("id") {
            None => assert!(response.is_none(), "a notification got an answer: {message}"),
            Some(id) => {
                let response = response.unwrap_or_else(|| panic!("a request got no answer: {message}"));

                assert_eq!(&response["id"], id, "{message}");
                assert!(response.get("result").is_some() != response.get("error").is_some(), "{response}");
            }
        }
    });
}
