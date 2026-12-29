use crate::{
    auth::Session,
    config::Config,
    download::{self, Download, Hash},
    java,
    storage::{self, Storage},
};
use anyhow::{anyhow, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, SystemTime},
};

const MANIFEST: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
const LIBRARIES: &str = "https://libraries.minecraft.net";
const ASSETS: &str = "https://resources.download.minecraft.net";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    pub sha1: String,
    #[serde(rename = "releaseTime", default)]
    pub release_time: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Latest {
    pub release: String,
    pub snapshot: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub latest: Latest,
    pub versions: Vec<VersionEntry>,
}
#[derive(Debug, Clone)]
pub struct Catalog {
    pub manifest: Manifest,
    pub cached: bool,
}
pub fn catalog(storage: &Storage, refresh: bool) -> Result<Catalog> {
    let path = storage.root.join("metadata").join("versions.json");
    let load = || -> Result<Manifest> { Ok(serde_json::from_slice(&fs::read(&path)?)?) };
    if !refresh
        && fs::metadata(&path)
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| SystemTime::now().duration_since(t).ok())
            .is_some_and(|age| age < Duration::from_secs(6 * 3600))
    {
        if let Ok(manifest) = load() {
            return Ok(Catalog {
                manifest,
                cached: true,
            });
        }
    }
    match download::get_json::<Manifest>(&download::agent(), MANIFEST) {
        Ok(manifest) => {
            ensure!(
                !manifest.versions.is_empty(),
                "Empty official version catalog"
            );
            storage::atomic_write(&path, &serde_json::to_vec(&manifest)?)?;
            Ok(Catalog {
                manifest,
                cached: false,
            })
        }
        Err(e) => load()
            .map(|manifest| Catalog {
                manifest,
                cached: true,
            })
            .with_context(|| format!("Version catalog unavailable: {e}")),
    }
}

#[derive(Debug, Clone, Deserialize)]
struct Artifact {
    url: String,
    sha1: String,
    #[serde(default)]
    size: Option<u64>,
    #[serde(default)]
    path: Option<String>,
}
impl Artifact {
    fn download(&self, path: PathBuf) -> Download {
        Download {
            url: secure_url(&self.url),
            path,
            hash: Hash::Sha1(self.sha1.clone()),
            size: self.size,
        }
    }
}
fn secure_url(url: &str) -> String {
    for host in [
        "libraries.minecraft.net",
        "resources.download.minecraft.net",
        "launchermeta.mojang.com",
        "launcher.mojang.com",
    ] {
        let prefix = format!("http://{host}/");
        if let Some(path) = url.strip_prefix(&prefix) {
            return format!("https://{host}/{path}");
        }
    }
    url.to_owned()
}

#[derive(Debug, Deserialize)]
struct AssetIndex {
    id: String,
    #[serde(flatten)]
    file: Artifact,
}
#[derive(Debug, Deserialize)]
struct Asset {
    hash: String,
    size: u64,
}
#[derive(Debug, Deserialize)]
struct Assets {
    objects: BTreeMap<String, Asset>,
    #[serde(rename = "virtual", default)]
    virtual_index: bool,
    #[serde(default)]
    map_to_resources: bool,
}
#[derive(Debug, Deserialize)]
struct LibraryDownloads {
    artifact: Option<Artifact>,
    #[serde(default)]
    classifiers: HashMap<String, Artifact>,
}
#[derive(Debug, Deserialize)]
struct Library {
    name: String,
    url: Option<String>,
    downloads: Option<LibraryDownloads>,
    natives: Option<HashMap<String, String>>,
    rules: Option<Vec<Rule>>,
    extract: Option<Extract>,
}
#[derive(Debug, Deserialize)]
struct Extract {
    #[serde(default)]
    exclude: Vec<String>,
}
#[derive(Debug, Deserialize)]
struct Rule {
    action: String,
    os: Option<OsRule>,
    features: Option<HashMap<String, bool>>,
}
#[derive(Debug, Deserialize)]
struct OsRule {
    name: Option<String>,
    arch: Option<String>,
    version: Option<String>,
}
fn os_name() -> &'static str {
    match std::env::consts::OS {
        "macos" => "osx",
        other => other,
    }
}
fn arch_name() -> &'static str {
    match std::env::consts::ARCH {
        "aarch64" => "arm64",
        other => other,
    }
}
fn os_version() -> String {
    #[cfg(windows)]
    {
        let output = Command::new("cmd").args(["/C", "ver"]).output();
        if let Ok(output) = output {
            let s = String::from_utf8_lossy(&output.stdout);
            if let Some(i) = s.find(|c: char| c.is_ascii_digit()) {
                return s[i..].trim_end_matches([']', '\r', '\n', ' ']).to_owned();
            }
        }
    }
    #[cfg(not(windows))]
    {
        let output = Command::new("uname").arg("-r").output();
        if let Ok(output) = output {
            return String::from_utf8_lossy(&output.stdout).trim().to_owned();
        }
    }
    String::new()
}
struct Platform {
    os: String,
    arch: String,
    version: String,
}
impl Platform {
    fn current() -> Self {
        Self {
            os: os_name().into(),
            arch: arch_name().into(),
            version: os_version(),
        }
    }
    fn allows(&self, rules: Option<&[Rule]>) -> bool {
        let Some(rules) = rules else {
            return true;
        };
        let mut allowed = false;
        for rule in rules {
            let os_match = rule.os.as_ref().is_none_or(|os| {
                os.name.as_ref().is_none_or(|s| s == &self.os)
                    && os.arch.as_ref().is_none_or(|s| {
                        let aliases = match self.arch.as_str() {
                            "x86_64" => ["x86_64", "amd64"],
                            "arm64" => ["arm64", "aarch64"],
                            "x86" => ["x86", "i386"],
                            x => [x, x],
                        };
                        aliases.contains(&s.as_str())
                    })
                    && os.version.as_ref().is_none_or(|s| {
                        regex::Regex::new(s).is_ok_and(|r| r.is_match(&self.version))
                    })
            });
            // Vanilla launch: no demo, custom resolution or quick-play flags set.
            let feature_match = rule
                .features
                .as_ref()
                .is_none_or(|features| features.values().all(|v| !*v));
            if os_match && feature_match {
                allowed = rule.action == "allow";
            }
        }
        allowed
    }
}
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Arg {
    Literal(String),
    Conditional { rules: Vec<Rule>, value: OneOrMany },
}
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum OneOrMany {
    One(String),
    Many(Vec<String>),
}
#[derive(Debug, Deserialize, Default)]
struct Arguments {
    #[serde(default)]
    jvm: Vec<Arg>,
    #[serde(default)]
    game: Vec<Arg>,
}
fn flatten(args: &[Arg], platform: &Platform) -> Vec<String> {
    let mut result = vec![];
    for arg in args {
        match arg {
            Arg::Literal(s) => result.push(s.clone()),
            Arg::Conditional { rules, value } if platform.allows(Some(rules)) => match value {
                OneOrMany::One(s) => result.push(s.clone()),
                OneOrMany::Many(s) => result.extend(s.clone()),
            },
            _ => {}
        }
    }
    result
}
#[derive(Debug, Deserialize)]
struct JavaVersion {
    #[serde(rename = "majorVersion")]
    major_version: u32,
}
#[derive(Debug, Deserialize)]
struct Logging {
    client: LogClient,
}
#[derive(Debug, Deserialize)]
struct LogClient {
    argument: String,
    file: LogFile,
}
#[derive(Debug, Deserialize)]
struct LogFile {
    id: String,
    #[serde(flatten)]
    artifact: Artifact,
}
#[derive(Debug, Deserialize)]
struct Version {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(rename = "mainClass")]
    main_class: String,
    downloads: HashMap<String, Artifact>,
    #[serde(default)]
    libraries: Vec<Library>,
    #[serde(rename = "assetIndex")]
    asset_index: Option<AssetIndex>,
    #[serde(rename = "javaVersion")]
    java: Option<JavaVersion>,
    arguments: Option<Arguments>,
    #[serde(rename = "minecraftArguments")]
    legacy_arguments: Option<String>,
    logging: Option<Logging>,
}

fn coordinate_path(coordinate: &str, classifier: Option<&str>) -> Result<String> {
    let (main, ext) = coordinate.split_once('@').unwrap_or((coordinate, "jar"));
    let parts: Vec<_> = main.split(':').collect();
    ensure!((3..=4).contains(&parts.len()), "Invalid Maven coordinate");
    let group = parts[0].split('.').collect::<Vec<_>>();
    for p in group
        .iter()
        .copied()
        .chain(parts[1..].iter().copied())
        .chain([ext])
        .chain(classifier)
    {
        storage::ident(p)?;
    }
    let class = classifier
        .or_else(|| parts.get(3).copied())
        .map(|c| format!("-{c}"))
        .unwrap_or_default();
    Ok(format!(
        "{}/{}/{}/{}-{}{}.{}",
        group.join("/"),
        parts[1],
        parts[2],
        parts[1],
        parts[2],
        class,
        ext
    ))
}
fn library_file(
    agent: &ureq::Agent,
    root: &Path,
    library: &Library,
    artifact: Option<&Artifact>,
    classifier: Option<&str>,
) -> Result<Download> {
    let maven = coordinate_path(&library.name, classifier)?;
    if let Some(artifact) = artifact {
        return Ok(artifact.download(root.join(storage::relative_path(
            artifact.path.as_deref().unwrap_or(&maven),
        )?)));
    }
    // Older metadata may provide only a Maven coordinate and repository.
    let base = library
        .url
        .as_deref()
        .unwrap_or(LIBRARIES)
        .trim_end_matches('/');
    let url = secure_url(&format!("{base}/{maven}"));
    download::https(&url)?;
    let path = root.join(storage::relative_path(&maven)?);
    let sum_cache = path.with_extension("sha1");
    let checksum = if let Ok(s) = fs::read_to_string(&sum_cache) {
        s
    } else {
        let response = agent.get(&format!("{url}.sha1")).call()?.into_string()?;
        let checksum = response
            .split_whitespace()
            .next()
            .context("Missing legacy library checksum")?
            .to_owned();
        ensure!(
            checksum.len() == 40 && checksum.bytes().all(|c| c.is_ascii_hexdigit()),
            "Invalid library checksum"
        );
        storage::atomic_write(&sum_cache, checksum.as_bytes())?;
        checksum
    };
    Ok(Download {
        url,
        path,
        hash: Hash::Sha1(checksum.trim().to_owned()),
        size: None,
    })
}
fn extract_native(archive: &Path, dest: &Path, excludes: &[String]) -> Result<()> {
    let mut zip = zip::ZipArchive::new(fs::File::open(archive)?)?;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i)?;
        if f.is_dir()
            || f.name().starts_with("META-INF/")
            || excludes.iter().any(|e| f.name().starts_with(e))
        {
            continue;
        }
        let rel = f.enclosed_name().context("Unsafe native archive path")?;
        ensure!(
            !f.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000),
            "Native archive symlink refused"
        );
        let target = dest.join(rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        std::io::copy(&mut f, &mut fs::File::create(target)?)?;
    }
    Ok(())
}
fn copy_asset(from: &Path, to: &Path, overwrite: bool) -> Result<()> {
    if to.exists() && !overwrite {
        return Ok(());
    }
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)?;
    }
    if to.exists() && fs::metadata(to)?.len() == fs::metadata(from)?.len() {
        // Virtual assets are managed; validate contents before reusing them.
        let mut a = fs::File::open(from)?;
        let mut b = fs::File::open(to)?;
        use std::io::Read;
        let mut x = [0; 65536];
        let mut y = [0; 65536];
        loop {
            let n = a.read(&mut x)?;
            let m = b.read(&mut y)?;
            if n != m || x[..n] != y[..m] {
                break;
            }
            if n == 0 {
                return Ok(());
            }
        }
    }
    let mut temp = tempfile::NamedTempFile::new_in(to.parent().context("Missing asset parent")?)?;
    std::io::copy(&mut fs::File::open(from)?, &mut temp)?;
    temp.persist(to).map_err(|e| e.error)?;
    Ok(())
}

pub struct Prepared {
    version: Version,
    root: Storage,
    java: PathBuf,
    game_dir: PathBuf,
    classpath: Vec<PathBuf>,
    natives: PathBuf,
    assets_index: String,
    virtual_assets: bool,
    logging: Option<String>,
    ram_mib: u32,
}

pub fn prepare(
    config: &Config,
    entry: &VersionEntry,
    progress: crate::Progress<'_>,
) -> Result<Prepared> {
    let root = Storage::new(&config.game_root);
    let _lock = root.lock()?;
    let root = Storage::new(root.root.canonicalize()?);
    let dir = root.version_dir(&entry.id)?;
    fs::create_dir_all(&dir)?;
    progress(0, 0, "metadata");
    let agent = download::agent();
    let version_path = dir.join("version.json");
    Download {
        url: secure_url(&entry.url),
        path: version_path.clone(),
        hash: Hash::Sha1(entry.sha1.clone()),
        size: None,
    }
    .run(&agent)?;
    let version: Version = serde_json::from_slice(&fs::read(&version_path)?)?;
    ensure!(version.id == entry.id, "Version metadata ID mismatch");
    let game_dir = root.game_dir(&version.id, config.profile().separate_dirs)?;
    fs::create_dir_all(&game_dir)?;
    let platform = Platform::current();
    let client = dir.join("client.jar");
    let mut jobs = vec![version
        .downloads
        .get("client")
        .context("No client download for this version")?
        .download(client.clone())];
    let mut libraries = vec![];
    let mut natives = vec![];
    let library_root = root.root.join("libraries");
    for lib in &version.libraries {
        if !platform.allows(lib.rules.as_deref()) {
            continue;
        }
        if lib.downloads.as_ref().is_none_or(|d| d.artifact.is_some()) {
            let download = library_file(
                &agent,
                &library_root,
                lib,
                lib.downloads.as_ref().and_then(|d| d.artifact.as_ref()),
                None,
            )?;
            libraries.push(download.path.clone());
            jobs.push(download);
        }
        if let Some(native) = lib.natives.as_ref().and_then(|m| m.get(&platform.os)) {
            let arch = if platform.arch == "x86" { "32" } else { "64" };
            let classifier = native.replace("${arch}", arch);
            if platform.arch == "arm64"
                && !classifier.contains("arm64")
                && !classifier.contains("aarch64")
            {
                return Err(anyhow!(
                    "This Minecraft version supplies no ARM64 legacy natives"
                ));
            }
            let artifact = lib
                .downloads
                .as_ref()
                .and_then(|d| d.classifiers.get(&classifier));
            let download = library_file(&agent, &library_root, lib, artifact, Some(&classifier))?;
            natives.push((
                download.path.clone(),
                lib.extract
                    .as_ref()
                    .map(|x| x.exclude.clone())
                    .unwrap_or_default(),
            ));
            jobs.push(download);
        }
    }
    let logging = if let Some(log) = &version.logging {
        let path = root
            .root
            .join("assets")
            .join("log_configs")
            .join(storage::ident(&log.client.file.id)?);
        jobs.push(log.client.file.artifact.download(path.clone()));
        Some(
            log.client
                .argument
                .replace("${path}", &path.to_string_lossy()),
        )
    } else {
        None
    };
    let assets_root = root.root.join("assets");
    let mut assets_index = String::new();
    let mut virtual_assets = false;
    let mut mapped = vec![];
    if let Some(index) = &version.asset_index {
        assets_index = storage::ident(&index.id)?.to_owned();
        let path = assets_root
            .join("indexes")
            .join(format!("{assets_index}.json"));
        index.file.download(path.clone()).run(&agent)?;
        let assets: Assets = serde_json::from_slice(&fs::read(path)?)?;
        virtual_assets = assets.virtual_index;
        for (name, asset) in assets.objects {
            ensure!(
                asset.hash.len() == 40 && asset.hash.bytes().all(|c| c.is_ascii_hexdigit()),
                "Invalid asset hash"
            );
            let hash = asset.hash.to_ascii_lowercase();
            let prefix = &hash[..2];
            let path = assets_root.join("objects").join(prefix).join(&hash);
            jobs.push(Download {
                url: format!("{ASSETS}/{prefix}/{hash}"),
                path: path.clone(),
                hash: Hash::Sha1(hash),
                size: Some(asset.size),
            });
            if virtual_assets || assets.map_to_resources {
                let name = storage::relative_path(&name)?;
                if virtual_assets {
                    mapped.push((
                        path.clone(),
                        assets_root.join("virtual").join(&assets_index).join(&name),
                        true,
                    ));
                }
                if assets.map_to_resources {
                    mapped.push((path, game_dir.join("resources").join(name), false));
                }
            }
        }
    }
    download::many(&agent, jobs, progress)?;
    progress(0, mapped.len() as u64, "assets");
    for (i, (source, dest, overwrite)) in mapped.iter().enumerate() {
        copy_asset(source, dest, *overwrite)?;
        if i % 64 == 0 {
            progress(i as u64, mapped.len() as u64, "assets");
        }
    }
    // Stable version/platform-specific directories prevent each launch duplicating natives.
    let native_dir = dir
        .join("natives")
        .join(format!("{}-{}-{}", platform.os, platform.arch, entry.sha1));
    fs::create_dir_all(&native_dir)?;
    if !natives.is_empty() {
        let native_stage = tempfile::tempdir_in(&dir)?;
        for (archive, excludes) in natives {
            extract_native(&archive, native_stage.path(), &excludes)?;
        }
        fn merge(from: &Path, to: &Path) -> Result<()> {
            for entry in fs::read_dir(from)? {
                let entry = entry?;
                let dest = to.join(entry.file_name());
                if entry.file_type()?.is_dir() {
                    fs::create_dir_all(&dest)?;
                    merge(&entry.path(), &dest)?;
                } else {
                    copy_asset(&entry.path(), &dest, true)?;
                }
            }
            Ok(())
        }
        merge(native_stage.path(), &native_dir)?;
    }
    libraries.push(client);
    let mut seen = HashSet::new();
    libraries.retain(|p| seen.insert(p.clone()));
    let java = java::resolve(
        &root,
        config.java_path.as_deref(),
        version.java.as_ref().map(|v| v.major_version).unwrap_or(8),
        &agent,
        progress,
    )?;
    storage::atomic_write(
        &dir.join("installed.json"),
        &serde_json::to_vec(&serde_json::json!({"version":version.id,"sha1":entry.sha1}))?,
    )?;
    Ok(Prepared {
        version,
        root,
        java,
        game_dir,
        classpath: libraries,
        natives: native_dir,
        assets_index,
        virtual_assets,
        logging,
        ram_mib: config.profile().ram_mib.clamp(512, 65536),
    })
}

fn substitute(s: &str, vars: &HashMap<&str, String>) -> Result<String> {
    let mut result = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find("${") {
        result.push_str(&rest[..i]);
        rest = &rest[i + 2..];
        let end = rest.find('}').context("Unclosed launch placeholder")?;
        let key = &rest[..end];
        result.push_str(
            vars.get(key)
                .with_context(|| format!("Unsupported launch placeholder: {key}"))?,
        );
        rest = &rest[end + 1..];
    }
    result.push_str(rest);
    Ok(result)
}
impl Prepared {
    pub fn launch(self, session: &Session) -> Result<Child> {
        ensure!(session.valid(), "Minecraft session expired; sign in again");
        let platform = Platform::current();
        let root = &self.root.root;
        let path = |p: &Path| p.to_string_lossy().to_string();
        let classpath = std::env::join_paths(&self.classpath)?
            .to_string_lossy()
            .to_string();
        let asset_root = root.join("assets");
        let game_assets = if self.virtual_assets {
            asset_root.join("virtual").join(&self.assets_index)
        } else {
            asset_root.clone()
        };
        let mut vars: HashMap<&str, String> = HashMap::from([
            ("auth_player_name", session.account.name.clone()),
            ("auth_uuid", session.account.uuid.clone()),
            ("auth_access_token", session.access_token.clone()),
            (
                "auth_session",
                format!("token:{}:{}", session.access_token, session.account.uuid),
            ),
            ("auth_xuid", session.xuid.clone()),
            ("clientid", session.client_id().to_owned()),
            ("user_type", "msa".into()),
            ("user_properties", "{}".into()),
            ("version_name", self.version.id.clone()),
            ("version_type", self.version.kind.clone()),
            ("game_directory", path(&self.game_dir)),
            ("assets_root", path(&asset_root)),
            ("game_assets", path(&game_assets)),
            ("assets_index_name", self.assets_index),
            ("natives_directory", path(&self.natives)),
            ("library_directory", path(&root.join("libraries"))),
            ("classpath", classpath),
            (
                "classpath_separator",
                if cfg!(windows) { ";" } else { ":" }.into(),
            ),
            ("launcher_name", "ClickAndPlay".into()),
            ("launcher_version", env!("CARGO_PKG_VERSION").into()),
        ]);
        // Legacy installations can reference the game directory under an older variable.
        vars.insert("game_dir", path(&self.game_dir));
        let mut jvm = vec![
            format!("-Xmx{}M", self.ram_mib),
            "-Dlog4j2.formatMsgNoLookups=true".into(),
        ];
        let game;
        if let Some(args) = &self.version.arguments {
            jvm.extend(flatten(&args.jvm, &platform));
            game = flatten(&args.game, &platform);
        } else {
            jvm.extend([
                "-Djava.library.path=${natives_directory}".into(),
                "-cp".into(),
                "${classpath}".into(),
            ]);
            game = shell_words::split(
                self.version
                    .legacy_arguments
                    .as_deref()
                    .context("No launch arguments for this version")?,
            )?;
        }
        if let Some(log) = self.logging {
            jvm.push(log);
        }
        let jvm: Vec<String> = jvm
            .iter()
            .map(|s| substitute(s, &vars))
            .collect::<Result<_>>()?;
        let game: Vec<String> = game
            .iter()
            .map(|s| substitute(s, &vars))
            .collect::<Result<_>>()?;
        let log_dir = self.game_dir.join("logs");
        fs::create_dir_all(&log_dir)?;
        let log = fs::File::create(log_dir.join("click-play-latest.log"))?;
        let error = log.try_clone()?;
        // Never print or persist the command line (it contains the Minecraft access token).
        let child = Command::new(&self.java)
            .args(jvm)
            .arg(&self.version.main_class)
            .args(game)
            .current_dir(&self.game_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::from(log))
            .stderr(Stdio::from(error))
            .spawn()
            .context("Unable to start Minecraft")?;
        Ok(child)
    }
}
pub fn play(config: &Config, entry: &VersionEntry, progress: crate::Progress<'_>) -> Result<Child> {
    let account = config
        .account()
        .context("Sign in with a Minecraft Java account first")?;
    progress(0, 0, "account");
    let mut session = crate::auth::session(account)?;
    let installation = prepare(config, entry, progress)?;
    if !session.valid() {
        session = crate::auth::session(account)?;
    }
    installation.launch(&session)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn maven() {
        assert_eq!(
            coordinate_path("org.lwjgl:lwjgl:3.3.1", Some("natives-linux")).unwrap(),
            "org/lwjgl/lwjgl/3.3.1/lwjgl-3.3.1-natives-linux.jar"
        );
        assert!(coordinate_path("a:../x:1", None).is_err());
    }
    #[test]
    fn rules_order_and_features() {
        let rules: Vec<Rule> = serde_json::from_str(r#"[{"action":"allow"},{"action":"disallow","os":{"name":"linux"}},{"action":"allow","features":{"is_demo_user":true}}]"#).unwrap();
        let p = Platform {
            os: "linux".into(),
            arch: "x86_64".into(),
            version: "6.1".into(),
        };
        assert!(!p.allows(Some(&rules)));
        assert!(p.allows(None));
    }
    #[test]
    fn placeholders_are_not_shell_commands() {
        let vars = HashMap::from([("game_directory", "a path with spaces".into())]);
        assert_eq!(
            substitute("--dir=${game_directory}", &vars).unwrap(),
            "--dir=a path with spaces"
        );
        assert!(substitute("${unknown}", &vars).is_err());
    }
}

#[cfg(all(test, unix))]
mod fixture_tests {
    use super::*;
    use sha1::{Digest, Sha1};
    use std::os::unix::fs::PermissionsExt;

    fn sha(bytes: &[u8]) -> String {
        format!("{:x}", Sha1::digest(bytes))
    }
    #[test]
    fn cached_installation_prepares_isolated_game_without_network() {
        let temp = tempfile::tempdir().unwrap();
        let storage = Storage::new(temp.path().join("data"));
        let id = "fixture-1";
        let dir = storage.version_dir(id).unwrap();
        fs::create_dir_all(&dir).unwrap();
        let fake_java = temp.path().join("java");
        fs::write(
            &fake_java,
            "#!/bin/sh\necho 'openjdk version \"17.0.1\"' >&2\n",
        )
        .unwrap();
        fs::set_permissions(&fake_java, fs::Permissions::from_mode(0o700)).unwrap();
        let client = b"synthetic client fixture";
        let asset = b"synthetic asset";
        let hash = sha(asset);
        let object = storage
            .root
            .join("assets/objects")
            .join(&hash[..2])
            .join(&hash);
        storage::atomic_write(&object, asset).unwrap();
        let index = serde_json::to_vec(&serde_json::json!({
            "objects": {"fixture/example.txt":{"hash":hash, "size":asset.len()}}, "virtual":true
        }))
        .unwrap();
        storage::atomic_write(&storage.root.join("assets/indexes/fixture.json"), &index).unwrap();
        storage::atomic_write(&dir.join("client.jar"), client).unwrap();
        let version = serde_json::to_vec(&serde_json::json!({
            "id":id, "type":"release", "mainClass":"example.NoGame",
            "downloads":{"client":{"url":"https://example.invalid/client.jar","sha1":sha(client),"size":client.len()}},
            "assetIndex":{"id":"fixture","url":"https://example.invalid/assets.json","sha1":sha(&index),"size":index.len()},
            "javaVersion":{"majorVersion":17},
            "arguments":{"game":[],"jvm":[]}
        })).unwrap();
        storage::atomic_write(&dir.join("version.json"), &version).unwrap();
        let entry = VersionEntry {
            id: id.into(),
            kind: "release".into(),
            url: "https://example.invalid/version.json".into(),
            sha1: sha(&version),
            release_time: String::new(),
        };
        let mut cfg = Config {
            game_root: storage.root.clone(),
            java_path: Some(fake_java),
            ..Default::default()
        };
        cfg.profile_mut().version = id.into();
        let prepared = prepare(&cfg, &entry, &|_, _, _| {}).unwrap();
        assert_eq!(
            prepared.game_dir,
            storage.game_dir(id, true).unwrap().canonicalize().unwrap()
        );
        assert_eq!(
            fs::read(
                storage
                    .root
                    .join("assets/virtual/fixture/fixture/example.txt")
            )
            .unwrap(),
            asset
        );
        assert!(storage.installed(id));
        let native_dir = prepared.natives;
        let old_world = prepared.game_dir.join("saves/fixture-world");
        fs::create_dir_all(&old_world).unwrap();
        cfg.profile_mut().separate_dirs = false;
        let shared = prepare(&cfg, &entry, &|_, _, _| {}).unwrap();
        assert_ne!(shared.game_dir, prepared.game_dir);
        assert_eq!(shared.natives, native_dir);
        assert!(old_world.is_dir());
    }
}
