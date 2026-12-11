//! Ditar's own ears: a NeMo transducer run inside the app by sherpa-onnx, on the CPU: no key, no network, no other
//! program. In Portuguese it is NVIDIA's FastConformer for Portuguese (about 100 MB to download, 130 MB on disk),
//! which writes nothing but Portuguese; in any other language, Parakeet TDT v3 (25 languages, about 490 MB, 640 MB on
//! disk), which guesses the language and on a short or quiet stretch may guess wrong. The model comes from
//! sherpa-onnx's releases the first time Ditar is used and stays in the data folder (`voz/`).
// ponytail: the download is checked by its size and by bzip2's own CRCs as tar unpacks it; a pinned sha256 if the
// archive ever moves from GitHub's releases

use super::SAMPLE_RATE;
use crate::prelude::*;
use sherpa_onnx::{OfflineRecognizer, OfflineRecognizerConfig, OfflineTransducerModelConfig};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

const RELEASES: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models";
/// The folder inside each archive (the archive is `<folder>.tar.bz2`) and the archive's size.
const PORTUGUESE: (&str, u64) = ("sherpa-onnx-nemo-transducer-stt_pt_fastconformer_hybrid_large_pc-int8", PORTUGUESE_BYTES);
const PORTUGUESE_BYTES: u64 = 106_541_116;
const ANY_LANGUAGE: (&str, u64) = ("sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8", 487_211_443);
const FILES: [&str; 4] = ["encoder.int8.onnx", "decoder.int8.onnx", "joiner.int8.onnx", "tokens.txt"];

/// A model and where it lives on this computer.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Model {
    pub(crate) dir: PathBuf,
    folder: &'static str,
    bytes: u64,
}

impl Model {
    /// The model that hears `language` ("pt", "en"), under `voz` in the data folder; none in the tests, which
    /// never download it.
    pub(crate) fn for_language(language: &str) -> Option<Model> {
        if cfg!(test) {
            return None;
        }

        crate::file::data_dir().map(|data| Model::at(&data.join("voz"), language))
    }

    fn at(folder: &Path, language: &str) -> Model {
        let (name, bytes) = if language == "pt" { PORTUGUESE } else { ANY_LANGUAGE };

        Model { dir: folder.join(name), folder: name, bytes }
    }

    pub(crate) fn installed(&self) -> bool {
        installed(&self.dir)
    }

    /// How far a download of `bytes` is, as the box says it.
    fn progress(&self, bytes: u64) -> String {
        format!("Baixando o modelo de voz… {}%", (bytes * 100 / self.bytes.max(1)).min(100))
    }

    /// Brings the model to its folder: curl to a `.part` beside it (picked up where an earlier try stopped),
    /// unpacked in a folder of its own and only then moved into place, so a half download is never loaded. `stop`
    /// gives up.
    pub(crate) fn download(&self, stop: &AtomicBool, say: impl Fn(String)) -> Result<(), String> {
        let parent = self.dir.parent().ok_or("Sem pasta de dados para o modelo de voz.")?;
        let (part, unpacked) = (parent.join(format!("{}.tar.bz2.part", self.folder)), parent.join(format!("{}.extraindo", self.folder)));

        fs::create_dir_all(parent).map_err(|e| format!("Pasta do modelo de voz: {e}"))?;
        let size = || fs::metadata(&part).map(|m| m.len()).unwrap_or(0);

        if size() != self.bytes {
            let mut curl = crate::editor::command("curl")
                .args(["-sSL", "--fail", "-C", "-", "-o"])
                .arg(&part)
                .arg(format!("{RELEASES}/{}.tar.bz2", self.folder))
                .stderr(std::process::Stdio::piped())
                .spawn()
                .map_err(|e| format!("curl: {e}"))?;

            let status = loop {
                if stop.load(Ordering::Relaxed) {
                    let _ = curl.kill();
                    let _ = curl.wait();

                    return Err("O download do modelo de voz foi interrompido; o próximo Ditar continua de onde parou.".into());
                }

                say(self.progress(size()));

                match curl.try_wait() {
                    Ok(Some(status)) => break status,
                    Ok(None) => std::thread::sleep(std::time::Duration::from_millis(300)),
                    Err(e) => return Err(format!("curl: {e}")),
                }
            };

            if !status.success() || size() != self.bytes {
                let why = curl.wait_with_output().map(|o| String::from_utf8_lossy(&o.stderr).trim().to_string()).unwrap_or_default();

                return Err(format!("Não consegui baixar o modelo de voz (precisa de internet só desta vez). {why}"));
            }
        }

        say("Preparando o modelo de voz…".into());
        let _ = fs::remove_dir_all(&unpacked);

        fs::create_dir_all(&unpacked).map_err(|e| format!("Pasta do modelo de voz: {e}"))?;
        let tar = crate::editor::command("tar").arg("-xf").arg(&part).arg("-C").arg(&unpacked).output().map_err(|e| format!("tar: {e}"))?;

        if !tar.status.success() || !installed(&unpacked.join(self.folder)) {
            // a broken archive: the next try downloads it again
            let _ = fs::remove_file(&part);
            let _ = fs::remove_dir_all(&unpacked);

            return Err(format!("O modelo de voz baixado não abriu; tente de novo. {}", String::from_utf8_lossy(&tar.stderr).trim()));
        }

        let _ = fs::remove_dir_all(&self.dir);

        fs::rename(unpacked.join(self.folder), &self.dir).map_err(|e| format!("Pasta do modelo de voz: {e}"))?;
        let _ = fs::remove_dir_all(&unpacked);
        let _ = fs::remove_file(&part);

        Ok(())
    }
}

fn installed(dir: &Path) -> bool {
    FILES.iter().all(|file| dir.join(file).is_file())
}

/// The model loaded (under a second), ready to write down what is said.
pub(crate) struct Ears(OfflineRecognizer);

impl Ears {
    pub(crate) fn load(model: &Model) -> Result<Ears, String> {
        let file = |name: &str| Some(model.dir.join(name).to_string_lossy().into_owned());
        let mut config = OfflineRecognizerConfig::default();

        config.model_config.transducer = OfflineTransducerModelConfig { encoder: file(FILES[0]), decoder: file(FILES[1]), joiner: file(FILES[2]) };
        config.model_config.tokens = file(FILES[3]);
        config.model_config.model_type = Some("nemo_transducer".into());
        // measured on an M2 Pro with Parakeet: 5.6 s of speech in 1.5 s on 1 thread, 0.46 s on 4, no better on 8
        // (the Portuguese model: 0.12 s on 4)
        config.model_config.num_threads = std::thread::available_parallelism().map_or(2, |n| n.get().min(4)) as i32;

        OfflineRecognizer::create(&config).map(Ears).ok_or_else(|| "O modelo de voz não carregou.".to_string())
    }

    /// The words in `samples` (16 kHz mono).
    pub(crate) fn transcribe(&self, samples: &[f32]) -> Result<String, String> {
        let stream = self.0.create_stream();

        stream.accept_waveform(SAMPLE_RATE as i32, samples);
        self.0.decode(&stream);

        stream.get_result().map(|result| result.text.trim().to_string()).ok_or_else(|| "sem resposta do modelo de voz".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("magoagent-voz-{name}-{}", uuid::Uuid::new_v4().simple()))
    }

    #[test]
    fn each_language_has_its_model_there_only_with_all_its_files() {
        let folder = scratch("local");
        let (portuguese, english) = (Model::at(&folder, "pt"), Model::at(&folder, "en"));

        assert!(portuguese.dir.ends_with(PORTUGUESE.0) && english.dir.ends_with(ANY_LANGUAGE.0));
        fs::create_dir_all(&portuguese.dir).unwrap();

        for file in &FILES[..3] {
            fs::write(portuguese.dir.join(file), "x").unwrap();
        }

        assert!(!portuguese.installed(), "tokens.txt is missing");
        fs::write(portuguese.dir.join(FILES[3]), "x").unwrap();
        assert!(portuguese.installed() && !english.installed());
        assert_eq!(english.progress(0), "Baixando o modelo de voz… 0%");
        assert_eq!(english.progress(english.bytes / 2), "Baixando o modelo de voz… 49%");
        assert_eq!(english.progress(english.bytes * 2), "Baixando o modelo de voz… 100%");
        assert!(Model::for_language("pt").is_none(), "the tests download nothing");
        let _ = fs::remove_dir_all(&folder);
    }

    /// The real thing, over the network (100 MB): `cargo test --release -- --ignored the_portuguese_model`.
    #[test]
    #[ignore]
    fn the_portuguese_model_downloads_loads_and_hears_silence_as_nothing() {
        let folder = scratch("baixado");
        let model = Model::at(&folder, "pt");

        model.download(&AtomicBool::new(false), |_| {}).unwrap();
        assert!(model.installed() && !folder.join(format!("{}.tar.bz2.part", model.folder)).exists());
        let ears = Ears::load(&model).unwrap();

        assert_eq!(ears.transcribe(&vec![0.0; SAMPLE_RATE as usize]).unwrap(), "");
        let _ = fs::remove_dir_all(&folder);
    }
}
