//! Pinned model files. Only `xspeech models` has network access.

use std::fmt;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Component, Path};
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::config::{Profile, Settings};
use crate::vieneu::tls;

pub const WHISPER: &str = "sherpa-onnx-whisper-turbo";
pub const VAD: &str = "silero_vad_v5.onnx";
pub const VI: &str = "vits-mimic3-vi_VN-vais1000_low";
pub const EN: &str = "kokoro-int8-multi-lang-v1_0";
pub const TN: &str = "vietnamese-tn";
pub const TINY_VI: &str = "vi.tzf.gz";
pub const TINY_EN: &str = "en-es-it-pt.tzf.gz";
pub const TINY_VAD: &str = "silero_vad.onnx.gz";
pub const TINY_LID: &str = "tinylid.bin.gz";
pub const DONGLAO: &str = "student-f16.gguf";
pub const DONGLAO_CATALOG: &str = "voices.json";
pub const DONGLAO_VOICES: &str = "voices.npz";
pub const DONGLAO_DICTIONARY: &str = "sea_g2p.bin";

const ASR: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models";
const SPEECH: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models";
// The same commits as the code in vendor/, so weights and code stay tested pairs.
const TINY: &str =
    "https://raw.githubusercontent.com/dkaraush/tinyasr/c2e03f26442ab2e4b9e14c3919a85eede2f86d84/models";
const VOICES: &str = "https://raw.githubusercontent.com/DongLaoAI/donglao-tts/fb4094bdf7621174ca3f630803187eb8ca365fdc/src/donglaotts/voices";
const DICTIONARY: &str = "https://raw.githubusercontent.com/pnnbao97/sea-g2p/dae5ca83ea45f356c43bdb70a1bcd42e8729ff16/python/sea_g2p";
const WEIGHTS: &str =
    "https://huggingface.co/DongLao/DongLao-TTS-v1-f16-gguf/resolve/1c81f6bbb61989c5628219f395fa309d72d463e0";

struct Artifact {
    name: &'static str,
    source: &'static str,
    /// The download is `<name>.tar.bz2` with one folder called `<name>`.
    packed: bool,
    sha256: &'static str,
}

const fn file(name: &'static str, source: &'static str, sha256: &'static str) -> Artifact {
    Artifact { name, source, packed: false, sha256 }
}

const fn folder(name: &'static str, source: &'static str, sha256: &'static str) -> Artifact {
    Artifact { name, source, packed: true, sha256 }
}

const ARTIFACTS: [Artifact; 13] = [
    folder(WHISPER, ASR, "b11acbbcd660b44a8e0df33724feb5aaa709cf65668f2823d59f656312544f22"),
    file(VAD, ASR, "6b99cbfd39246b6706f98ec13c7c50c6b299181f2474fa05cbc8046acc274396"),
    folder(VI, SPEECH, "8dcad0d5902bea5bd62994eac0275355ce2cc755232e6d1505bedaace49d2a1f"),
    folder(EN, SPEECH, "986f8279096a8feeba7debbb229c9d878cb52caed46ad53279b2a0557bf121d7"),
    folder(TN, SPEECH, "64c95ca7fe1f1f2800bc0c03aac0c70e268f53f314ea00bc9bf6e74cf8361737"),
    file(TINY_VI, TINY, "3181dd5e2382c447fb09e204b90dd43f5cf93d44dab32ee20bb2b162cee139bb"),
    file(TINY_EN, TINY, "7f2dcfcf16abd076769291aff538afa48ae08697c1ec69b90c7b9896f28b2e20"),
    file(TINY_VAD, TINY, "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13"),
    file(TINY_LID, TINY, "3c5a84e8ef21c8245f07a9fe1f3ea2c0bf1366b2a2db7ecc26668d491ecf8e79"),
    file(DONGLAO, WEIGHTS, "c90f1b21cc49ce8622fcc01000d8c4740ab64ab3f16e8751aefe4be00fde8c40"),
    file(DONGLAO_CATALOG, VOICES, "764fb67564b6e847adcd4a3aaa159dcc52dcaab24d888c2fbad13f75edb7b768"),
    file(DONGLAO_VOICES, VOICES, "3c3b38514b0823f9fcf4b24e0541248b1b10d09902db62d0a2fcec46405ccac2"),
    file(DONGLAO_DICTIONARY, DICTIONARY, "4346e690d0711ebc5231e7a42c5c88aaf6e40377e894b4617c018fd81c6f4096"),
];

/// Tells which file failed and why.
#[derive(Debug)]
pub struct Failure(String);

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Failure {}

fn wanted(settings: &Settings) -> Vec<&'static str> {
    if settings.profile == Profile::Compact {
        let mut names = vec![TINY_VI, TINY_EN, TINY_VAD, TINY_LID, DONGLAO, DONGLAO_CATALOG];
        names.extend([DONGLAO_VOICES, DONGLAO_DICTIONARY]);
        if settings.whisper_for_english {
            if settings.ct2_dir.is_none() {
                names.push(WHISPER);
            }
            names.push(VAD);
        }
        return names;
    }
    if settings.profile == Profile::ViCpu {
        return vec![TINY_VI, TINY_EN, TINY_VAD, TINY_LID, VI, TN];
    }
    let mut names = vec![VAD, VI, TN, EN];
    if settings.ct2_dir.is_none() {
        names.push(WHISPER);
    }
    names
}

/// Copy while hashing. The caller must not use the target before the digest is compared.
fn copy(mut source: impl Read, target: &mut File) -> io::Result<String> {
    let mut hash = Sha256::new();
    let mut block = vec![0; 1 << 20];
    loop {
        let count = source.read(&mut block)?;
        if count == 0 {
            break;
        }
        hash.update(&block[..count]);
        target.write_all(&block[..count])?;
    }
    target.sync_all()?;
    Ok(hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Unpack plain files and folders below `name` only: no links, devices or other paths.
fn unpack(archive: File, name: &str, target: &Path) -> io::Result<()> {
    let refuse = || io::Error::new(io::ErrorKind::InvalidData, "unexpected path in the archive");
    let mut archive = tar::Archive::new(bzip2::read::BzDecoder::new(archive));
    for entry in archive.entries()? {
        let mut entry = entry?;
        let kind = entry.header().entry_type();
        let path = entry.path()?.into_owned();
        let mut parts = path.components().filter(|part| *part != Component::CurDir);
        let inside = parts.next() == Some(Component::Normal(name.as_ref()))
            && parts.all(|part| matches!(part, Component::Normal(_)));
        if !inside || !(kind.is_file() || kind.is_dir()) || !entry.unpack_in(target)? {
            return Err(refuse());
        }
    }
    Ok(())
}

impl Artifact {
    fn download(&self) -> String {
        if self.packed { format!("{}.tar.bz2", self.name) } else { self.name.to_owned() }
    }

    /// A partial or unverified download never reaches its final name.
    fn install(&self, root: &Path, cache: Option<&Path>, agent: &ureq::Agent) -> Result<bool, Failure> {
        if root.join(self.name).exists() {
            return Ok(false);
        }
        let name = self.download();
        match self.fetch(&name, root, cache, agent) {
            Ok(true) => Ok(true),
            Ok(false) => Err(Failure(format!("SHA-256 mismatch for {name}"))),
            Err(error) => Err(Failure(format!("Cannot install {name}: {error}"))),
        }
    }

    /// False when the digest is wrong. Only a verified file moves out of the temporary folder.
    fn fetch(
        &self,
        name: &str,
        root: &Path,
        cache: Option<&Path>,
        agent: &ureq::Agent,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        let folder = tempfile::tempdir_in(root)?;
        let path = folder.path().join(name);
        let mut bundle = File::create(&path)?;
        let digest = match cache {
            Some(cache) => copy(File::open(cache.join(name))?, &mut bundle)?,
            None => {
                let mut response = agent.get(format!("{}/{name}", self.source)).call()?;
                copy(response.body_mut().as_reader(), &mut bundle)?
            }
        };
        if digest != self.sha256 {
            return Ok(false);
        }
        let ready = if self.packed {
            let unpacked = folder.path().join("unpacked");
            fs::create_dir(&unpacked)?;
            unpack(File::open(&path)?, self.name, &unpacked)?;
            unpacked.join(self.name)
        } else {
            path
        };
        fs::rename(ready, root.join(self.name))?;
        Ok(true)
    }
}

/// Download, verify and unpack what the profile needs. Installed files are kept as they are.
pub fn install(settings: &Settings) -> Result<(), Failure> {
    let names = wanted(settings);
    let needed = ARTIFACTS.iter().filter(|artifact| names.contains(&artifact.name));
    install_all(needed, &settings.models, settings.bundles.as_deref())
}

fn install_all<'a>(
    needed: impl Iterator<Item = &'a Artifact>,
    root: &Path,
    cache: Option<&Path>,
) -> Result<(), Failure> {
    fs::create_dir_all(root).map_err(|e| Failure(format!("Cannot create {}: {e}", root.display())))?;
    let agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_recv_response(Some(Duration::from_secs(90)))
        .timeout_recv_body(Some(Duration::from_secs(3600)))
        .tls_config(tls())
        .build()
        .new_agent();
    for artifact in needed {
        println!("Checking {}", artifact.name);
        if artifact.install(root, cache, &agent)? {
            println!("Installed {}", artifact.name);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent() -> ureq::Agent {
        ureq::Agent::new_with_defaults()
    }

    fn sha(data: &[u8]) -> &'static str {
        let digest: String = Sha256::digest(data).iter().map(|byte| format!("{byte:02x}")).collect();
        digest.leak()
    }

    fn bundle(entries: &[(&str, tar::EntryType)]) -> Vec<u8> {
        let packer = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::fast());
        let mut archive = tar::Builder::new(packer);
        for (path, kind) in entries {
            let mut header = tar::Header::new_gnu();
            // Written directly, because the safe setter refuses "..".
            header.as_mut_bytes()[..path.len()].copy_from_slice(path.as_bytes());
            header.set_entry_type(*kind);
            header.set_mode(if kind.is_dir() { 0o755 } else { 0o644 });
            let data: &[u8] = if kind.is_file() { b"weights" } else { b"" };
            header.set_size(data.len() as u64);
            if kind.is_symlink() {
                header.set_link_name("/etc/passwd").unwrap();
            }
            header.set_cksum();
            archive.append(&header, data).unwrap();
        }
        archive.into_inner().unwrap().finish().unwrap()
    }

    #[test]
    fn files_are_verified_before_they_get_their_name() {
        let (root, cache) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        fs::write(cache.path().join("a.bin"), b"weights").unwrap();
        let install = |sha256| file("a.bin", "", sha256).install(root.path(), Some(cache.path()), &agent());
        let message = install("00").unwrap_err().to_string();
        assert_eq!(message, "SHA-256 mismatch for a.bin");
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
        assert!(install(sha(b"weights")).unwrap());
        assert_eq!(fs::read(root.path().join("a.bin")).unwrap(), b"weights");
        assert!(!install("00").unwrap(), "installed files are not touched");
        let missing = file("b.bin", "", "00").install(root.path(), Some(cache.path()), &agent());
        assert!(missing.unwrap_err().to_string().contains("b.bin"));
    }

    #[test]
    fn damaged_bundles_leave_no_partial_installation() {
        let root = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        let packed = bundle(&[("m/x", tar::EntryType::Regular)]);
        for data in [b"not bzip2".as_slice(), &packed[..packed.len() / 2]] {
            fs::write(cache.path().join("m.tar.bz2"), data).unwrap();
            let model = folder("m", "", sha(data));
            let error = model.install(root.path(), Some(cache.path()), &agent()).unwrap_err();
            assert!(error.to_string().starts_with("Cannot install m.tar.bz2"));
            assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
        }
        let missing = root.path().join("missing");
        assert!(file("x", "", "").install(&missing, Some(cache.path()), &agent()).is_err());
        assert!(!missing.exists());
    }

    #[test]
    fn copy_propagates_read_and_write_failures() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bundle");
        let mut target = File::create(&path).unwrap();
        let unreadable = File::create(dir.path().join("source")).unwrap();
        assert!(copy(unreadable, &mut target).is_err());
        let mut readonly = File::open(&path).unwrap();
        assert!(copy(&b"weights"[..], &mut readonly).is_err());
        assert_eq!(fs::metadata(path).unwrap().len(), 0);
    }

    #[test]
    fn downloads_come_from_the_source() {
        use std::io::{BufRead, BufReader};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let source: &str = format!("http://{}/files", listener.local_addr().unwrap()).leak();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let head = BufReader::new(stream.try_clone().unwrap()).lines().next().unwrap().unwrap();
            stream
                .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 7\r\nconnection: close\r\n\r\nweights")
                .unwrap();
            head
        });
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().join("new/models");
        let wanted = [file("a.bin", source, sha(b"weights"))];
        install_all(wanted.iter(), &root, None).unwrap();
        assert_eq!(server.join().unwrap(), "GET /files/a.bin HTTP/1.1");
        // The second run finds the file and asks nobody.
        install_all(wanted.iter(), &root, None).unwrap();
        assert_eq!(fs::read(root.join("a.bin")).unwrap(), b"weights");
        let blocked = install_all(wanted.iter(), &root.join("a.bin/x"), None).unwrap_err();
        assert!(blocked.to_string().starts_with("Cannot create "));
    }

    #[test]
    fn archives_cannot_leave_their_folder() {
        use tar::EntryType::{Directory, Regular, Symlink};
        let cache = tempfile::tempdir().unwrap();
        let install = |entries: &[(&str, tar::EntryType)]| {
            let root = tempfile::tempdir().unwrap();
            let data = bundle(entries);
            fs::write(cache.path().join("m.tar.bz2"), &data).unwrap();
            let result = folder("m", "", sha(&data)).install(root.path(), Some(cache.path()), &agent());
            let found = fs::read(root.path().join("m/x/tokens.txt")).ok();
            (result.is_ok(), found)
        };
        let good = [("m/", Directory), ("m/x/", Directory), ("m/x/tokens.txt", Regular)];
        assert_eq!(install(&good), (true, Some(b"weights".to_vec())));
        for bad in [
            ("../evil", Regular),
            ("m/../../evil", Regular),
            ("/tmp/evil", Regular),
            ("other/file", Regular),
            ("m/link", Symlink),
        ] {
            assert_eq!(install(&[good[0], good[1], good[2], bad]), (false, None), "{}", bad.0);
        }
    }

    #[test]
    fn each_profile_installs_only_what_it_loads() {
        let names = |variables: &[(&str, &str)]| {
            let mut names = wanted(&Settings::load(variables.iter().copied()).unwrap());
            names.sort_unstable();
            names
        };
        let light = names(&[("SPEECH_ENGLISH_STT", "tinyasr")]);
        assert!(light.contains(&DONGLAO_VOICES) && !light.contains(&WHISPER) && light.len() == 8);
        assert_eq!(names(&[]).len(), 10);
        let local = names(&[("SPEECH_ENGLISH_STT", "ct2"), ("SPEECH_CT2_DIR", "x")]);
        assert!(local.contains(&VAD) && !local.contains(&WHISPER) && local.len() == 9);
        let bilingual = names(&[("SPEECH_PROFILE", "bilingual")]);
        assert!(bilingual.contains(&WHISPER) && bilingual.contains(&EN));
        let ct2 = names(&[("SPEECH_PROFILE", "bilingual"), ("SPEECH_CT2_DIR", "x")]);
        assert!(!ct2.contains(&WHISPER));
        let vietnamese = names(&[("SPEECH_PROFILE", "vi-cpu")]);
        assert!(vietnamese.len() == 6 && vietnamese.contains(&TINY_VI));
        assert!(!vietnamese.contains(&EN) && !vietnamese.contains(&WHISPER));
        for name in names(&[]).into_iter().chain(bilingual).chain(vietnamese) {
            assert!(ARTIFACTS.iter().any(|artifact| artifact.name == name));
        }
    }
}
