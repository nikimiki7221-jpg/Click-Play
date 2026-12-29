#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod icons;
mod notice;
mod style;
use click_play_core::{
    auth,
    config::{Account, Config, Profile},
    minecraft::{self, Catalog, VersionEntry},
    storage::Storage,
};
use iced::{
    alignment::{Horizontal, Vertical},
    widget::{
        button, checkbox, column, container, mouse_area, pick_list, progress_bar, row, scrollable,
        slider, text, text_input, tooltip, Space,
    },
    Color, Element, Length, Subscription, Task, Theme,
};
use icons::Icon;
use notice::Notice;
use std::{
    path::PathBuf,
    process::Child,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Home,
    Versions,
    Settings,
    Accounts,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Work {
    Catalog,
    Play,
    Device,
    Login,
    Remove,
}
#[derive(Clone, Default, PartialEq, Eq)]
struct Progress {
    done: u64,
    total: u64,
    stage: String,
}
type Reply<T> = Result<T, String>;

#[derive(Clone)]
enum Message {
    Navigate(Page),
    Catalog(Reply<Catalog>),
    Refresh,
    Search(String),
    Filter(usize, bool),
    Older,
    Newer,
    Select(String),
    Play,
    Played(Reply<Arc<Mutex<Option<Child>>>>),
    Tick,
    DismissNotice(u64),
    Frame(Instant),
    Hover(bool),
    Folder,
    Ram(u32),
    Root(String),
    Java(String),
    AutoJava(bool),
    Separate(bool),
    CloseOnLaunch(bool),
    Animations(bool),
    Accent(String),
    Language(String),
    SaveSettings,
    NewProfileName(String),
    CreateProfile,
    SelectProfile(String),
    RemoveProfile,
    ClientId(String),
    SaveClientId,
    SignIn,
    Code(Reply<auth::DeviceCode>),
    Login(Reply<Account>),
    CancelLogin,
    Browser,
    ChooseAccount(String),
    RemoveAccount(String),
    Removed(Reply<String>),
}
impl std::fmt::Debug for Message {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("LauncherMessage")
    }
}

struct App {
    cfg: Config,
    config_ok: bool,
    settings_original: Option<Config>,
    page: Page,
    catalog: Option<Catalog>,
    busy: Option<Work>,
    progress: Arc<Mutex<Progress>>,
    displayed_progress: Progress,
    game: Option<Child>,
    notice: Notice,
    query: String,
    filters: [bool; 4],
    list_page: usize,
    installed: std::collections::HashSet<String>,
    device: Option<(String, String)>,
    cancelled: Arc<AtomicBool>,
    draft_root: String,
    draft_java: String,
    draft_accent: String,
    draft_client: String,
    profile_name: String,
    accent: Color,
    accent_from: Color,
    accent_to: Color,
    accent_start: Option<Instant>,
    hover: f32,
    hover_from: f32,
    hover_to: f32,
    hover_start: Option<Instant>,
    page_start: Option<Instant>,
    page_alpha: f32,
}

fn worker<T: Send + 'static>(
    job: impl FnOnce() -> click_play_core::Result<T> + Send + 'static,
    message: impl Fn(Reply<T>) -> Message + Send + 'static,
) -> Task<Message> {
    Task::perform(
        async move {
            match tokio::task::spawn_blocking(job).await {
                Ok(Ok(value)) => Ok(value),
                Ok(Err(err)) => Err(format!("{err:#}")),
                Err(_) => Err("Background task stopped unexpectedly".into()),
            }
        },
        message,
    )
}
fn catalog_task(root: PathBuf, refresh: bool) -> Task<Message> {
    worker(
        move || minecraft::catalog(&Storage::new(root), refresh),
        Message::Catalog,
    )
}
fn parse_accent(s: &str) -> Option<Color> {
    let code = s.trim().trim_start_matches('#');
    if code.len() != 6 || !code.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(code, 16).ok()?;
    Some(Color::from_rgb8((v >> 16) as u8, (v >> 8) as u8, v as u8))
}
fn mix(from: Color, to: Color, t: f32) -> Color {
    Color::from_rgba(
        from.r + (to.r - from.r) * t,
        from.g + (to.g - from.g) * t,
        from.b + (to.b - from.b) * t,
        from.a + (to.a - from.a) * t,
    )
}
fn ease(at: Instant, start: Instant, duration_ms: f32) -> f32 {
    let t =
        (at.saturating_duration_since(start).as_secs_f32() * 1000.0 / duration_ms).clamp(0.0, 1.0);
    1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t)
}

impl App {
    fn init() -> (Self, Task<Message>) {
        let (cfg, notice, config_ok) = match Config::load() {
            Ok(cfg) => (cfg, String::new(), true),
            Err(e) => (Config::default(), format!("{e:#}"), false),
        };
        let accent = parse_accent(&cfg.accent).unwrap_or(Color::from_rgb8(109, 145, 250));
        let root = cfg.game_root.clone();
        let draft_root = root.to_string_lossy().to_string();
        let draft_java = cfg
            .java_path
            .as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        let draft_accent = cfg.accent.clone();
        let draft_client = cfg.client_id();
        (
            Self {
                cfg,
                config_ok,
                settings_original: None,
                page: Page::Home,
                catalog: None,
                busy: Some(Work::Catalog),
                progress: Arc::new(Mutex::new(Progress::default())),
                displayed_progress: Progress::default(),
                game: None,
                notice: Notice::new(notice.clone(), !notice.is_empty()),
                query: String::new(),
                filters: [true, true, false, false],
                list_page: 0,
                installed: Default::default(),
                device: None,
                cancelled: Arc::new(AtomicBool::new(false)),
                draft_root,
                draft_java,
                draft_accent,
                draft_client,
                profile_name: String::new(),
                accent,
                accent_from: accent,
                accent_to: accent,
                accent_start: None,
                hover: 0.0,
                hover_from: 0.0,
                hover_to: 0.0,
                hover_start: None,
                page_start: None,
                page_alpha: 1.0,
            },
            catalog_task(root, false),
        )
    }
    fn t(&self, en: &'static str, ua: &'static str) -> &'static str {
        if self.cfg.language == "uk" {
            ua
        } else {
            en
        }
    }
    fn set_notice(&mut self, text: impl Into<String>, error: bool) {
        self.notice.set(text, error);
    }
    fn dismiss_success(&self) -> Task<Message> {
        let revision = self.notice.revision();
        Task::perform(
            async move {
                tokio::time::sleep(Duration::from_secs(3)).await;
                revision
            },
            Message::DismissNotice,
        )
    }
    fn persist(&mut self) {
        if !self.config_ok {
            self.set_notice(
                "Settings could not be loaded. Repair the settings file before saving.",
                true,
            );
            return;
        }
        if let Err(e) = self.cfg.save() {
            self.set_notice(format!("{e:#}"), true);
        }
    }
    fn selected_id(&self) -> String {
        if self.cfg.profile().version == "latest-release" {
            self.catalog
                .as_ref()
                .map(|c| c.manifest.latest.release.clone())
                .unwrap_or_else(|| self.t("Latest release", "Останній реліз").into())
        } else {
            self.cfg.profile().version.clone()
        }
    }
    fn selected(&self) -> Option<VersionEntry> {
        let id = self.selected_id();
        self.catalog
            .as_ref()?
            .manifest
            .versions
            .iter()
            .find(|e| e.id == id)
            .cloned()
    }
    fn navigate(&mut self, page: Page) {
        if page == Page::Settings && self.busy.is_some() && self.page != Page::Settings {
            return;
        }
        if self.page != page {
            if self.page == Page::Settings {
                if let Some(original) = self.settings_original.take() {
                    self.cfg = original;
                    self.draft_root = self.cfg.game_root.to_string_lossy().to_string();
                    self.draft_java = self
                        .cfg
                        .java_path
                        .as_ref()
                        .map(|p| p.to_string_lossy().to_string())
                        .unwrap_or_default();
                    self.draft_accent = self.cfg.accent.clone();
                    self.accent = parse_accent(&self.cfg.accent).unwrap_or(style::WHITE);
                    self.accent_to = self.accent;
                    self.accent_start = None;
                }
            }
            if page == Page::Settings {
                self.settings_original = Some(self.cfg.clone());
            }
            self.page = page;
            self.page_alpha = if self.cfg.animations { 0.25 } else { 1.0 };
            self.page_start = self.cfg.animations.then(Instant::now);
        }
    }
    fn update_installed(&mut self) {
        let storage = Storage::new(&self.cfg.game_root);
        self.installed = storage.installed_versions();
    }
    fn subscription(&self) -> Subscription<Message> {
        use iced::keyboard::{self, key::Named, Key};
        let keyboard = keyboard::on_key_press(|key, modifiers| match key {
            Key::Named(Named::Escape) => Some(Message::Navigate(Page::Home)),
            Key::Named(Named::F2) => Some(Message::Navigate(Page::Versions)),
            Key::Character(c) if modifiers.control() && c.eq_ignore_ascii_case("o") => {
                Some(Message::Folder)
            }
            Key::Character(c) if modifiers.control() && c.eq_ignore_ascii_case("l") => {
                Some(Message::Navigate(Page::Accounts))
            }
            Key::Character(c) if modifiers.control() && c.as_str() == "," => {
                Some(Message::Navigate(Page::Settings))
            }
            Key::Named(Named::Enter) => Some(Message::Play),
            _ => None,
        });
        let poll = if self.busy == Some(Work::Play) || self.game.is_some() {
            iced::time::every(Duration::from_millis(150)).map(|_| Message::Tick)
        } else {
            Subscription::none()
        };
        let animation = if self.accent_start.is_some()
            || self.hover_start.is_some()
            || self.page_start.is_some()
        {
            iced::window::frames().map(Message::Frame)
        } else {
            Subscription::none()
        };
        Subscription::batch([keyboard, poll, animation])
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Navigate(page) => self.navigate(page),
            Message::Catalog(result) => {
                self.busy = None;
                match result {
                    Ok(catalog) => {
                        self.catalog = Some(catalog);
                        self.update_installed();
                    }
                    Err(e) => self.set_notice(e, true),
                }
            }
            Message::Refresh if self.busy.is_none() => {
                self.busy = Some(Work::Catalog);
                self.notice.clear();
                return catalog_task(self.cfg.game_root.clone(), true);
            }
            Message::Search(s) => {
                self.query = s;
                self.list_page = 0;
            }
            Message::Filter(i, value) => {
                self.filters[i] = value;
                self.list_page = 0;
            }
            Message::Older => self.list_page = self.list_page.saturating_add(1),
            Message::Newer => self.list_page = self.list_page.saturating_sub(1),
            Message::Select(id) if self.busy != Some(Work::Play) => {
                self.cfg.profile_mut().version = id;
                self.persist();
                self.navigate(Page::Home);
            }
            Message::Folder => {
                if let Some(entry) = self.selected() {
                    let root = Storage::new(&self.cfg.game_root);
                    if let Err(e) = root.open_game_dir(&entry.id, self.cfg.profile().separate_dirs)
                    {
                        self.set_notice(format!("{e:#}"), true);
                    }
                } else {
                    self.set_notice(
                        self.t("Choose a version first", "Спочатку виберіть версію"),
                        true,
                    );
                }
            }
            Message::Play
                if self.page == Page::Home && self.busy.is_none() && self.game.is_none() =>
            {
                if self.cfg.account().is_none() {
                    self.navigate(Page::Accounts);
                    self.set_notice(
                        self.t(
                            "Sign in to your Minecraft Java account",
                            "Увійдіть до акаунта Minecraft Java",
                        ),
                        false,
                    );
                } else if let Some(entry) = self.selected() {
                    let cfg = self.cfg.clone();
                    let progress = self.progress.clone();
                    self.displayed_progress = Progress::default();
                    *progress.lock().unwrap() = Progress::default();
                    self.busy = Some(Work::Play);
                    self.set_notice(
                        self.t("Preparing Minecraft…", "Підготовка Minecraft…"),
                        false,
                    );
                    return worker(
                        move || {
                            minecraft::play(&cfg, &entry, &|done, total, stage| {
                                let mut p = progress.lock().unwrap();
                                let new = Progress {
                                    done,
                                    total,
                                    stage: stage.to_owned(),
                                };
                                // Parallel worker callbacks may arrive out of order.
                                if p.stage != new.stage
                                    || p.total != new.total
                                    || new.done >= p.done
                                {
                                    *p = new;
                                }
                            })
                            .map(|child| Arc::new(Mutex::new(Some(child))))
                        },
                        Message::Played,
                    );
                } else {
                    self.set_notice(
                        self.t(
                            "Version catalog not available. Refresh it first.",
                            "Каталог версій недоступний. Оновіть його.",
                        ),
                        true,
                    );
                }
            }
            Message::Played(result) => {
                self.busy = None;
                self.update_installed();
                match result {
                    Ok(child) => {
                        self.game = child.lock().unwrap().take();
                        self.set_notice(
                            self.t("Minecraft is running", "Minecraft запущено"),
                            false,
                        );
                        if self.cfg.close_on_launch {
                            return iced::exit();
                        }
                    }
                    Err(e) => self.set_notice(e, true),
                }
            }
            Message::DismissNotice(revision) => self.notice.dismiss(revision),
            Message::Tick => {
                if self.busy == Some(Work::Play) {
                    self.displayed_progress = self.progress.lock().unwrap().clone();
                }
                if let Some(child) = self.game.as_mut() {
                    match child.try_wait() {
                        Ok(Some(status)) => {
                            self.game = None;
                            let failed = !status.success();
                            self.set_notice(
                                if failed {
                                    self.t(
                                        "Minecraft exited with an error. Check the game logs.",
                                        "Minecraft завершився з помилкою. Перегляньте логи гри.",
                                    )
                                } else {
                                    self.t("Minecraft closed", "Minecraft закрито")
                                },
                                failed,
                            );
                            if !failed {
                                return self.dismiss_success();
                            }
                        }
                        Err(e) => {
                            self.game = None;
                            self.set_notice(e.to_string(), true);
                        }
                        _ => {}
                    }
                }
            }
            Message::Hover(inside) => {
                self.hover_from = self.hover;
                self.hover_to = if inside { 1.0 } else { 0.0 };
                if self.cfg.animations {
                    self.hover_start = Some(Instant::now());
                } else {
                    self.hover = self.hover_to;
                }
            }
            Message::Frame(at) => {
                if let Some(start) = self.accent_start {
                    let t = ease(at, start, 240.0);
                    self.accent = mix(self.accent_from, self.accent_to, t);
                    if t >= 1.0 {
                        self.accent_start = None;
                    }
                }
                if let Some(start) = self.hover_start {
                    let t = ease(at, start, 150.0);
                    self.hover = self.hover_from + (self.hover_to - self.hover_from) * t;
                    if t >= 1.0 {
                        self.hover_start = None;
                    }
                }
                if let Some(start) = self.page_start {
                    let t = ease(at, start, 180.0);
                    self.page_alpha = 0.25 + 0.75 * t;
                    if t >= 1.0 {
                        self.page_start = None;
                    }
                }
            }
            Message::Ram(r) => self.cfg.profile_mut().ram_mib = r,
            Message::Root(s) => self.draft_root = s,
            Message::Java(s) => self.draft_java = s,
            Message::AutoJava(auto) => {
                if auto {
                    self.cfg.java_path = None;
                    self.draft_java.clear();
                } else {
                    self.cfg.java_path = Some(PathBuf::from(&self.draft_java));
                }
            }
            Message::Separate(v) => self.cfg.profile_mut().separate_dirs = v,
            Message::CloseOnLaunch(v) => self.cfg.close_on_launch = v,
            Message::Animations(v) => {
                self.cfg.animations = v;
                if !v {
                    self.accent = self.accent_to;
                    self.accent_start = None;
                    self.hover = self.hover_to;
                    self.hover_start = None;
                    self.page_start = None;
                    self.page_alpha = 1.0;
                }
            }
            Message::Accent(s) => {
                self.draft_accent = s;
                if let Some(color) = parse_accent(&self.draft_accent) {
                    self.accent_from = self.accent;
                    self.accent_to = color;
                    if self.cfg.animations {
                        self.accent_start = Some(Instant::now());
                    } else {
                        self.accent = color;
                    }
                }
            }
            Message::Language(s) => {
                self.cfg.language = if s == "Українська" {
                    "uk"
                } else {
                    "en"
                }
                .into()
            }
            Message::SaveSettings if self.busy.is_none() => {
                let root = PathBuf::from(self.draft_root.trim());
                if !root.is_absolute() {
                    self.set_notice(
                        self.t(
                            "Enter an absolute game directory",
                            "Вкажіть абсолютний шлях до каталогу гри",
                        ),
                        true,
                    );
                    return Task::none();
                }
                if self.cfg.java_path.is_some()
                    && !PathBuf::from(self.draft_java.trim()).is_absolute()
                {
                    self.set_notice(
                        self.t(
                            "Enter an absolute Java path",
                            "Вкажіть абсолютний шлях до Java",
                        ),
                        true,
                    );
                    return Task::none();
                }
                if parse_accent(&self.draft_accent).is_none() {
                    self.set_notice(
                        self.t(
                            "Enter a six-digit HEX color",
                            "Введіть шестизначний HEX-колір",
                        ),
                        true,
                    );
                    return Task::none();
                }
                let changed = root != self.cfg.game_root;
                self.cfg.game_root = root;
                self.cfg.accent = self.draft_accent.clone();
                if self.cfg.java_path.is_some() {
                    self.cfg.java_path = Some(PathBuf::from(self.draft_java.trim()));
                }
                self.set_notice(self.t("Settings saved", "Налаштування збережено"), false);
                self.persist();
                if !self.notice.error {
                    self.settings_original = Some(self.cfg.clone());
                } else {
                    return Task::none();
                }
                self.update_installed();
                if changed {
                    self.busy = Some(Work::Catalog);
                    return Task::batch([
                        catalog_task(self.cfg.game_root.clone(), false),
                        self.dismiss_success(),
                    ]);
                }
                return self.dismiss_success();
            }
            Message::NewProfileName(s) => self.profile_name = s,
            Message::CreateProfile => {
                let name = self.profile_name.trim();
                if name.chars().count() <= 40
                    && !name.is_empty()
                    && !self.cfg.profiles.iter().any(|p| p.name == name)
                    && self.cfg.profiles.len() < 32
                {
                    self.cfg.profiles.push(Profile {
                        name: name.chars().take(40).collect(),
                        ..self.cfg.profile().clone()
                    });
                    self.cfg.active_profile = self.cfg.profiles.len() - 1;
                    self.profile_name.clear();
                }
            }
            Message::SelectProfile(name) => {
                if let Some(i) = self.cfg.profiles.iter().position(|p| p.name == name) {
                    self.cfg.active_profile = i;
                }
            }
            Message::RemoveProfile => {
                if self.cfg.profiles.len() > 1 {
                    self.cfg.profiles.remove(self.cfg.active_profile);
                    self.cfg.active_profile = 0;
                }
            }
            Message::ClientId(s) => self.draft_client = s,
            Message::SaveClientId if self.busy.is_none() => {
                self.cfg.microsoft_client_id = self.draft_client.trim().to_owned();
                self.set_notice(
                    self.t("Application ID saved", "ID застосунку збережено"),
                    false,
                );
                self.persist();
                if !self.notice.error {
                    return self.dismiss_success();
                }
            }
            Message::SignIn if self.busy.is_none() => {
                self.cfg.microsoft_client_id = self.draft_client.trim().to_owned();
                self.persist();
                let id = self.cfg.client_id();
                self.cancelled = Arc::new(AtomicBool::new(false));
                self.busy = Some(Work::Device);
                self.set_notice(
                    self.t("Requesting sign-in code…", "Отримання коду входу…"),
                    false,
                );
                return worker(move || auth::begin(&id), Message::Code);
            }
            Message::Code(result) => match result {
                Ok(code) => {
                    self.device = Some((code.user_code.clone(), code.verification_uri.clone()));
                    self.busy = Some(Work::Login);
                    self.notice.clear();
                    let id = self.cfg.client_id();
                    let cancelled = self.cancelled.clone();
                    return worker(move || auth::finish(&id, code, &cancelled), Message::Login);
                }
                Err(e) => {
                    self.busy = None;
                    self.set_notice(e, true);
                }
            },
            Message::CancelLogin => {
                self.cancelled.store(true, Ordering::Relaxed);
                self.set_notice(self.t("Cancelling…", "Скасування…"), false);
            }
            Message::Browser => {
                if let Some((_, url)) = &self.device {
                    if let Err(e) = open::that(url) {
                        self.set_notice(e.to_string(), true);
                    }
                }
            }
            Message::Login(result) => {
                self.busy = None;
                self.device = None;
                match result {
                    Ok(account) => {
                        self.cfg.add_account(account);
                        self.set_notice(self.t("Account verified", "Акаунт перевірено"), false);
                        self.persist();
                        if !self.notice.error {
                            return self.dismiss_success();
                        }
                    }
                    Err(e) => self.set_notice(e, true),
                }
            }
            Message::ChooseAccount(id) if self.busy.is_none() => {
                if self.cfg.accounts.iter().any(|a| a.uuid == id) {
                    self.cfg.active_account = Some(id);
                    self.persist();
                }
            }
            Message::RemoveAccount(id) if self.busy.is_none() => {
                self.busy = Some(Work::Remove);
                return worker(
                    move || {
                        auth::forget(&id)?;
                        Ok(id)
                    },
                    Message::Removed,
                );
            }
            Message::Removed(result) => {
                self.busy = None;
                match result {
                    Ok(id) => {
                        self.cfg.accounts.retain(|a| a.uuid != id);
                        if self.cfg.active_account.as_ref() == Some(&id) {
                            self.cfg.active_account =
                                self.cfg.accounts.first().map(|a| a.uuid.clone());
                        }
                        self.persist();
                    }
                    Err(e) => self.set_notice(e, true),
                }
            }
            _ => {}
        }
        Task::none()
    }

    fn heading(&self, label: &'static str) -> Element<'_, Message> {
        row![
            button(icons::text(Icon::Left, 18))
                .padding([4, 12])
                .style(style::ghost)
                .on_press(Message::Navigate(Page::Home)),
            text(label).size(21).font(style::bold()),
            Space::with_width(Length::Fill)
        ]
        .align_y(Vertical::Center)
        .spacing(10)
        .into()
    }
    fn status(&self) -> Element<'_, Message> {
        let progress = &self.displayed_progress;
        let line = if self.busy == Some(Work::Play) {
            let label = match progress.stage.as_str() {
                "metadata" => self.t("Reading version metadata…", "Читання метаданих версії…"),
                "account" => self.t(
                    "Checking Minecraft ownership…",
                    "Перевірка володіння Minecraft…",
                ),
                "java" => self.t("Preparing Java…", "Підготовка Java…"),
                "assets" => self.t("Organizing assets…", "Організація ресурсів…"),
                "files" => self.t(
                    "Checking and downloading files…",
                    "Перевірка та завантаження файлів…",
                ),
                _ => self.t("Preparing Minecraft…", "Підготовка Minecraft…"),
            };
            if progress.total > 0 {
                format!("{label}  {}/{}", progress.done, progress.total)
            } else {
                label.into()
            }
        } else if self.busy == Some(Work::Catalog) {
            self.t("Loading versions…", "Завантаження версій…").into()
        } else {
            self.notice.text.clone()
        };
        let mut content = column![text(line).size(12).color(if self.notice.error {
            style::ERROR
        } else {
            style::MUTED
        })]
        .spacing(6);
        if self.busy == Some(Work::Play) && progress.total > 0 {
            content = content.push(
                progress_bar(
                    0.0..=1.0,
                    (progress.done as f32 / progress.total as f32).clamp(0.0, 1.0),
                )
                .height(4)
                .style(move |_| iced::widget::progress_bar::Style {
                    background: style::SURFACE.into(),
                    bar: self.accent.into(),
                    border: iced::border::rounded(4),
                }),
            );
        }
        container(scrollable(content).height(Length::Shrink))
            .max_height(72)
            .width(Length::Fill)
            .into()
    }

    fn home(&self) -> Element<'_, Message> {
        let title = self.t("Click & Play", "Click & Play");
        let account = self
            .cfg
            .account()
            .map(|a| a.name.as_str())
            .unwrap_or(self.t("Account", "Акаунт"));
        let can_play = self.busy.is_none() && self.game.is_none() && self.selected().is_some();
        let play_label = if self.game.is_some() {
            self.t("RUNNING", "ЗАПУЩЕНО")
        } else if self.busy == Some(Work::Play) {
            self.t("PREPARING", "ПІДГОТОВКА")
        } else {
            "PLAY"
        };
        let accent = self.accent;
        let play = button(
            container(
                column![text(play_label).size(35).font(style::bold())].align_x(Horizontal::Center),
            )
            .center(Length::Fill),
        )
        .width(Length::Fill)
        .height(88)
        .padding(10)
        .style(move |_, s| style::play(accent, s))
        .on_press_maybe(can_play.then_some(Message::Play));
        let id = self.selected_id();
        let icon_style = move |_: &Theme, status| style::quick(self.hover, status);
        // Separate hit targets, visually part of the PLAY card. They retain a visible
        // low-opacity resting state for touch and keyboard discoverability.
        let edit = tooltip(
            button(icons::text(Icon::Pencil, 17))
                .padding([5, 9])
                .style(icon_style)
                .on_press(Message::Navigate(Page::Versions)),
            text(self.t("Choose version · F2", "Вибір версії · F2")).size(12),
            tooltip::Position::Top,
        );
        let folder = tooltip(
            button(icons::text(Icon::Folder, 16))
                .padding([5, 9])
                .style(icon_style)
                .on_press(Message::Folder),
            text(self.t("Open game folder · Ctrl+O", "Каталог гри · Ctrl+O")).size(12),
            tooltip::Position::Top,
        );
        let version_strip = mouse_area(
            row![
                Space::with_width(Length::Fill),
                text(id).size(16).color(style::WHITE),
                Space::with_width(6),
                edit,
                folder,
                Space::with_width(Length::Fill)
            ]
            .align_y(Vertical::Center)
            .spacing(3),
        )
        .on_enter(Message::Hover(true))
        .on_exit(Message::Hover(false));
        let play_card = container(column![play, version_strip].spacing(3))
            .padding(5)
            .width(Length::Fill)
            .style(style::panel);
        let center = column![
            play_card,
            button(text(self.t("Change version", "Змінити версію")).size(13))
                .style(style::ghost)
                .padding([6, 14])
                .on_press(Message::Navigate(Page::Versions))
        ]
        .align_x(Horizontal::Center)
        .spacing(7)
        .width(Length::Fill)
        .max_width(300);
        let cached = self.catalog.as_ref().is_some_and(|c| c.cached);
        let sub = if cached {
            self.t("Vanilla · cached catalog", "Vanilla · локальний каталог")
        } else {
            "Vanilla Minecraft"
        };
        let top = row![
            column![
                text(title).size(19).font(style::bold()),
                text(sub).size(11).color(style::MUTED)
            ]
            .spacing(4),
            Space::with_width(Length::Fill),
            text(env!("CARGO_PKG_VERSION")).size(11).color(style::MUTED)
        ]
        .align_y(Vertical::Top);
        let bottom = row![
            button(
                row![
                    icons::text(Icon::Settings, 15),
                    text(self.t("Settings", "Налаштування")).size(13)
                ]
                .spacing(6)
                .align_y(Vertical::Center)
            )
            .style(style::ghost)
            .padding([8, 10])
            .on_press_maybe(
                self.busy
                    .is_none()
                    .then_some(Message::Navigate(Page::Settings))
            ),
            Space::with_width(Length::Fill),
            button(
                row![icons::text(Icon::Account, 15), text(account).size(13)]
                    .spacing(6)
                    .align_y(Vertical::Center)
            )
            .style(style::ghost)
            .padding([8, 10])
            .on_press(Message::Navigate(Page::Accounts))
        ]
        .align_y(Vertical::Center);
        column![
            top,
            Space::with_height(Length::Fill),
            container(center).center_x(Length::Fill),
            Space::with_height(Length::Fill),
            self.status(),
            bottom
        ]
        .spacing(13)
        .height(Length::Fill)
        .into()
    }

    fn versions(&self) -> Element<'_, Message> {
        let kinds = ["release", "snapshot", "old_beta", "old_alpha"];
        let labels = [
            self.t("Release", "Реліз"),
            self.t("Snapshot", "Снапшот"),
            self.t("Beta", "Бета"),
            self.t("Alpha", "Альфа"),
        ];
        let query = self.query.trim().to_lowercase();
        let visible: Vec<_> = self
            .catalog
            .as_ref()
            .map(|catalog| {
                catalog
                    .manifest
                    .versions
                    .iter()
                    .filter(|v| {
                        kinds
                            .iter()
                            .position(|&k| k == v.kind)
                            .is_some_and(|i| self.filters[i])
                            && v.id.to_lowercase().contains(&query)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let start = (self.list_page * 50).min(visible.len());
        let end = (start + 50).min(visible.len());
        let selected = self.selected_id();
        let mut list = column![].spacing(5);
        for v in &visible[start..end] {
            let installed = self.installed.contains(&v.id);
            let selection: Element<'_, Message> = if v.id == selected {
                icons::text(Icon::Selected, 10).color(self.accent).into()
            } else {
                Space::with_width(10).into()
            };
            let suffix = if installed {
                self.t("Installed", "Встановлено")
            } else {
                match v.kind.as_str() {
                    "release" => labels[0],
                    "snapshot" => labels[1],
                    "old_beta" => labels[2],
                    _ => labels[3],
                }
            };
            list = list.push(
                button(
                    row![
                        selection,
                        text(&v.id).size(14),
                        Space::with_width(Length::Fill),
                        text(suffix).size(11).color(if installed {
                            style::SUCCESS
                        } else {
                            style::MUTED
                        })
                    ]
                    .align_y(Vertical::Center)
                    .spacing(5),
                )
                .width(Length::Fill)
                .padding([9, 11])
                .style(style::list)
                .on_press_maybe(
                    (self.busy != Some(Work::Play)).then(|| Message::Select(v.id.clone())),
                ),
            );
        }
        if visible.is_empty() {
            list = list.push(
                text(self.t("No matching versions", "Версії не знайдено"))
                    .size(13)
                    .color(style::MUTED),
            );
        }
        let filter = |i: usize| {
            checkbox(labels[i], self.filters[i])
                .size(15)
                .text_size(12)
                .spacing(5)
                .on_toggle(move |v| Message::Filter(i, v))
        };
        let pager = row![
            button(icons::text(Icon::Left, 14))
                .style(style::ghost)
                .on_press_maybe((start > 0).then_some(Message::Newer)),
            Space::with_width(Length::Fill),
            text(format!(
                "{}–{} / {}",
                if end == 0 { 0 } else { start + 1 },
                end,
                visible.len()
            ))
            .size(11)
            .color(style::MUTED),
            Space::with_width(Length::Fill),
            button(icons::text(Icon::Right, 14))
                .style(style::ghost)
                .on_press_maybe((end < visible.len()).then_some(Message::Older))
        ]
        .align_y(Vertical::Center);
        column![
            self.heading(self.t("Minecraft version", "Версія Minecraft")),
            row![
                text_input(self.t("Search versions", "Пошук версій"), &self.query)
                    .on_input(Message::Search)
                    .padding(9)
                    .size(14),
                button(icons::text(Icon::Refresh, 17))
                    .padding([6, 12])
                    .style(style::list)
                    .on_press_maybe(self.busy.is_none().then_some(Message::Refresh))
            ]
            .spacing(6),
            row![filter(0), filter(1), filter(2), filter(3)].spacing(9),
            scrollable(list).height(Length::Fill),
            pager,
            self.status()
        ]
        .spacing(10)
        .height(Length::Fill)
        .into()
    }

    fn settings(&self) -> Element<'_, Message> {
        let label = |s| text(s).size(12).color(style::MUTED);
        let profiles: Vec<_> = self.cfg.profiles.iter().map(|p| p.name.clone()).collect();
        let current = self.cfg.profile();
        let mut colors = row![].spacing(7);
        for hex in [
            "#6D91FA", "#8C68D9", "#46C99D", "#DF7D9D", "#E69956", "#BBC3D1",
        ] {
            let color = parse_accent(hex).unwrap();
            colors = colors.push(
                button(Space::new(21, 21))
                    .padding(3)
                    .style(move |_, s| style::swatch(color, s))
                    .on_press(Message::Accent(hex.into())),
            );
        }
        let profile_controls = column![
            label(self.t("Local settings profile", "Локальний профіль налаштувань")),
            row![
                pick_list(profiles, Some(current.name.clone()), Message::SelectProfile)
                    .width(Length::Fill),
                button(icons::text(Icon::Minus, 16))
                    .style(style::list)
                    .on_press_maybe(
                        (self.cfg.profiles.len() > 1).then_some(Message::RemoveProfile)
                    )
            ]
            .spacing(5),
            row![
                text_input(
                    self.t("New profile name", "Назва нового профілю"),
                    &self.profile_name
                )
                .on_input(Message::NewProfileName)
                .size(13)
                .padding(7),
                button(icons::text(Icon::Plus, 17))
                    .style(style::list)
                    .on_press(Message::CreateProfile)
            ]
            .spacing(5)
        ]
        .spacing(6);
        let content = column![
            profile_controls,
            label(self.t("Memory (RAM)", "Оперативна пам’ять")),
            row![
                slider(512..=32768, current.ram_mib.min(32768), Message::Ram).step(256u32),
                text(format!("{} MB", current.ram_mib)).size(12)
            ]
            .align_y(Vertical::Center)
            .spacing(10),
            label(self.t("Java runtime", "Середовище Java")),
            checkbox(
                self.t("Automatic Java", "Автоматичний вибір Java"),
                self.cfg.java_path.is_none()
            )
            .on_toggle(Message::AutoJava)
            .size(16)
            .text_size(13),
            if self.cfg.java_path.is_some() {
                Element::from(
                    text_input(
                        self.t("Path to Java or Java home", "Шлях до Java або JAVA_HOME"),
                        &self.draft_java,
                    )
                    .on_input(Message::Java)
                    .padding(8)
                    .size(13),
                )
            } else {
                Space::with_height(0).into()
            },
            label(self.t("Minecraft directory", "Каталог Minecraft")),
            text_input("Minecraft", &self.draft_root)
                .on_input(Message::Root)
                .size(13)
                .padding(8),
            checkbox(
                self.t(
                    "Separate game directories by version",
                    "Окремі каталоги гри для версій"
                ),
                current.separate_dirs
            )
            .on_toggle(Message::Separate)
            .size(16)
            .text_size(13),
            checkbox(
                self.t(
                    "Close launcher when game starts",
                    "Закривати лаунчер після запуску гри"
                ),
                self.cfg.close_on_launch
            )
            .on_toggle(Message::CloseOnLaunch)
            .size(16)
            .text_size(13),
            label(self.t("Accent color", "Колір інтерфейсу")),
            colors,
            text_input("#RRGGBB", &self.draft_accent)
                .on_input(Message::Accent)
                .padding(8)
                .size(13),
            checkbox(self.t("Animations", "Анімації"), self.cfg.animations)
                .on_toggle(Message::Animations)
                .size(16)
                .text_size(13),
            label(self.t("Language", "Мова")),
            pick_list(
                vec!["English".to_owned(), "Українська".to_owned()],
                Some(
                    if self.cfg.language == "uk" {
                        "Українська"
                    } else {
                        "English"
                    }
                    .to_owned()
                ),
                Message::Language
            )
            .width(Length::Fill)
        ]
        .spacing(11);
        column![
            self.heading(self.t("Settings", "Налаштування")),
            scrollable(content).height(Length::Fill),
            self.status(),
            button(text(self.t("Save settings", "Зберегти налаштування")).size(14))
                .width(Length::Fill)
                .padding(10)
                .style(move |_, s| style::primary(self.accent, s))
                .on_press_maybe(self.busy.is_none().then_some(Message::SaveSettings))
        ]
        .spacing(9)
        .height(Length::Fill)
        .into()
    }

    fn accounts(&self) -> Element<'_, Message> {
        let idle = self.busy.is_none();
        let mut content = column![text(self.t("Microsoft accounts", "Акаунти Microsoft"))
            .size(14)
            .color(style::MUTED)]
        .spacing(8);
        for account in &self.cfg.accounts {
            let selected = self.cfg.active_account.as_ref() == Some(&account.uuid);
            content = content.push(
                row![
                    button(
                        row![
                            icons::text(
                                if selected {
                                    Icon::Selected
                                } else {
                                    Icon::Unselected
                                },
                                12
                            )
                            .color(self.accent),
                            text(&account.name).size(14)
                        ]
                        .spacing(8)
                    )
                    .width(Length::Fill)
                    .style(style::list)
                    .padding(10)
                    .on_press_maybe(idle.then(|| Message::ChooseAccount(account.uuid.clone()))),
                    button(text(self.t("Remove", "Видалити")).size(12))
                        .style(style::ghost)
                        .on_press_maybe(idle.then(|| Message::RemoveAccount(account.uuid.clone())))
                ]
                .spacing(6),
            );
        }
        if self.cfg.accounts.is_empty() {
            content = content.push(
                text(self.t("No account connected", "Немає підключених акаунтів"))
                    .size(13)
                    .color(style::MUTED),
            );
        }
        if let Some((code, url)) = &self.device {
            content = content.push(
                container(
                    column![
                        text(self.t(
                            "Enter this code on Microsoft's website",
                            "Введіть цей код на сайті Microsoft"
                        ))
                        .size(12),
                        text(code).size(27).font(style::bold()),
                        text(url).size(11).color(style::MUTED),
                        button(text(
                            self.t("Open Microsoft sign-in", "Відкрити вхід Microsoft")
                        ))
                        .style(move |_, s| style::primary(self.accent, s))
                        .on_press(Message::Browser),
                        button(text(self.t("Cancel", "Скасувати")))
                            .style(style::ghost)
                            .on_press(Message::CancelLogin)
                    ]
                    .spacing(8),
                )
                .padding(12)
                .style(style::panel),
            );
        } else {
            content = content.push(
                text(self.t(
                    "Public Microsoft application ID",
                    "Публічний ID застосунку Microsoft",
                ))
                .size(12)
                .color(style::MUTED),
            );
            let input = text_input("Client ID", &self.draft_client)
                .padding(8)
                .size(13);
            content = content.push(if idle {
                input.on_input(Message::ClientId)
            } else {
                input
            });
            content = content
                .push(
                    text(self.t(
                        "Sign-in requires an approved application ID. See README.",
                        "Для входу потрібен дозволений ID застосунку. Див. README.",
                    ))
                    .size(12)
                    .color(style::MUTED),
                )
                .push(
                    row![
                        button(text(self.t("Save ID", "Зберегти ID")).size(12))
                            .padding(8)
                            .style(style::list)
                            .on_press_maybe(idle.then_some(Message::SaveClientId)),
                        button(
                            text(self.t("Sign in with Microsoft", "Увійти через Microsoft"))
                                .size(13)
                        )
                        .padding(8)
                        .style(move |_, s| style::primary(self.accent, s))
                        .on_press_maybe(idle.then_some(Message::SignIn))
                    ]
                    .spacing(6),
                );
        }
        column![
            self.heading(self.t("Accounts", "Акаунти")),
            scrollable(content).height(Length::Fill),
            self.status()
        ]
        .spacing(10)
        .height(Length::Fill)
        .into()
    }
    fn view(&self) -> Element<'_, Message> {
        let content = match self.page {
            Page::Home => self.home(),
            Page::Versions => self.versions(),
            Page::Settings => self.settings(),
            Page::Accounts => self.accounts(),
        };
        let accent = self.accent;
        let alpha = self.page_alpha;
        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(19)
            .style(move |_| style::background(accent, alpha))
            .into()
    }
}
fn main() -> iced::Result {
    if std::env::var_os("TOKIO_WORKER_THREADS").is_none() {
        std::env::set_var("TOKIO_WORKER_THREADS", "2");
    }
    iced::application("Click & Play", App::update, App::view)
        .font(icons::BYTES)
        .theme(|_| Theme::Dark)
        .window(iced::window::Settings {
            size: iced::Size::new(400.0, 400.0),
            min_size: Some(iced::Size::new(350.0, 360.0)),
            resizable: true,
            ..Default::default()
        })
        .subscription(App::subscription)
        .run_with(App::init)
}
