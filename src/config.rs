//! The application configuration: `config.json`'s settings and their defaults,
//! layered over the profiles `zetta_profiles` resolves with what that crate
//! cannot hold, such as themes and icons.

use std::{
    collections::{HashMap, HashSet},
    env, fs,
    path::{Path, PathBuf},
};

use anyhow::{Context as _, Result, anyhow};
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use task::Shell;
use terminal::MAX_SCROLL_HISTORY_LINES;
use ui::IconName;

use crate::pane::{MAX_PANES_PER_TAB, OverlayFontSize};
// The crate when there is a multiplexer, `zmux_stub.rs` when there is not.
use crate::profile_icon::ProfileIcon;
#[cfg(not(feature = "zmux"))]
use crate::zmux;

mod discovery;

use discovery::discovered_profiles;
/// Turning the application's `Shell` into the plain command that crosses a
/// machine boundary. Only a shared multiplexer session sends one, which is why
/// it follows that feature. See `config/discovery.rs`.
#[cfg(feature = "zmux")]
pub(crate) use discovery::profile_command;

mod pane_split;
pub use pane_split::*;

/// The terminal font sizes a configuration may choose, inclusive.
pub(crate) const MIN_TERMINAL_FONT_SIZE: f32 = 6.;
pub(crate) const MAX_TERMINAL_FONT_SIZE: f32 = 100.;
pub(crate) const DEFAULT_TERMINAL_FONT_FAMILY: &str = "MesloLGS NF";
const DEFAULT_MAX_SCROLL_HISTORY_LINES: usize = MAX_SCROLL_HISTORY_LINES;
pub(crate) const DEFAULT_INACTIVE_PANE_OPACITY: f32 = 0.8;
pub(crate) const DEFAULT_HTTP_PORT: u16 = 8000;
pub(crate) const DEFAULT_TFTP_SERVER_PORT: u16 = 69;
pub(crate) const DEFAULT_SESSION_RING_BYTES: usize = 256 * 1024;
pub(crate) const MAX_SESSION_RING_BYTES: usize = 64 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SessionRetention {
    None,
    #[default]
    Memory,
    /// Encrypt detached-session state on disk when recipients are configured.
    Disk,
}

impl SessionRetention {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Memory => "memory",
            Self::Disk => "disk",
        }
    }
}

impl std::str::FromStr for SessionRetention {
    type Err = anyhow::Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "none" => Ok(Self::None),
            "memory" => Ok(Self::Memory),
            "disk" => Ok(Self::Disk),
            "persist" => {
                anyhow::bail!("sessions.retention=\"persist\" is no longer supported; use \"disk\"")
            }
            _ => anyhow::bail!("sessions.retention must be \"none\", \"memory\", or \"disk\""),
        }
    }
}

impl std::fmt::Display for SessionRetention {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SessionPersistenceConfig {
    pub recipients: Vec<String>,
    pub identity: Option<PathBuf>,
    /// Protect background sessions with a key sealed to `recipients` instead of
    /// asking for a secret.
    ///
    /// Only meaningful with both a recipient and an identity: the recipient is
    /// what a session key is sealed to, and the identity is the only thing that
    /// can open it again. Set without them it would mint sessions nobody can
    /// reattach, which is why nothing reads this flag on its own — see
    /// [`Self::auto_protect_is_configured`].
    pub auto_protect: bool,
}

/// Automatic protection is an age feature, so these have no callers in a build
/// without one; the configuration itself is still parsed and round-tripped, so
/// the fields stay.
#[cfg(feature = "session-persistence")]
impl SessionPersistenceConfig {
    /// Whether automatic protection is asked for *and* has the two things it
    /// needs. A missing identity field may resolve to the conventional SSH
    /// identity, but only when that file exists.
    pub fn auto_protect_is_configured(&self) -> bool {
        self.auto_protect && !self.recipients.is_empty() && self.resolved_identity().is_some()
    }

    /// The effective identity with a leading `~/` expanded.
    ///
    /// When the setting is absent or blank, an existing `~/.ssh/id_ed25519` is
    /// used as the default age identity. An explicitly configured path wins,
    /// even when that path does not exist, so callers can report its useful
    /// name in an error.
    pub fn resolved_identity(&self) -> Option<PathBuf> {
        self.resolved_identity_with_home(&home_dir(), zmux::persistence::default_identity_path())
    }

    fn resolved_identity_with_home(
        &self,
        home: &Path,
        default_identity: Option<PathBuf>,
    ) -> Option<PathBuf> {
        let path = self.identity.clone().or(default_identity)?;
        let Some(relative) = path.to_str().and_then(|path| path.strip_prefix("~/")) else {
            return Some(path);
        };
        Some(home.join(relative))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionsConfig {
    pub retention: SessionRetention,
    pub ring_bytes: usize,
    pub persistence: SessionPersistenceConfig,
    pub remote: RemoteSessionConfig,
}

/// What Zetta says when background sessions are sealed to classical
/// recipients only: on the settings page under the recipients, and once as a
/// notice when such a configuration takes effect.
#[cfg(feature = "session-persistence")]
pub(crate) const CLASSICAL_RECIPIENTS_WARNING: &str = "Background sessions are sealed to classical \
     recipients only (age X25519, SSH or github:), so a copy taken now could be decrypted by a \
     future quantum computer. Add an age1pq1 recipient (zetta mux keygen) instead.";

#[cfg(feature = "session-persistence")]
impl SessionsConfig {
    /// Whether something seals to the persistence recipients and none of them
    /// is post-quantum. See [`seals_to_classical_recipients_only`].
    pub fn seals_to_classical_recipients_only(&self) -> bool {
        seals_to_classical_recipients_only(
            self.retention == SessionRetention::Disk,
            self.persistence.auto_protect_is_configured(),
            &self.persistence.recipients,
        )
    }
}

/// Whether disk retention or automatic protection seals to `recipients`, and
/// none of them is post-quantum. Recipients nothing seals to put nothing at
/// risk, so they are not warned about. Shared by the loaded configuration and
/// the settings form, which asks before anything is saved.
#[cfg(feature = "session-persistence")]
pub fn seals_to_classical_recipients_only(
    disk_retention: bool,
    auto_protect: bool,
    recipients: &[String],
) -> bool {
    (disk_retention || auto_protect) && zmux::persistence::recipients_are_classical(recipients)
}

/// What a remote session defaults to when the picker opens.
///
/// Only the panes are affected: finding, attaching and administering a remote
/// session is OpenSSH either way.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RemoteSessionConfig {
    /// `"ssh"` or `"zosh"`, as written in the file. It is kept as text rather
    /// than as the transport itself so this type stays free of the parts of
    /// the crate that open sessions.
    pub protocol: RemoteSessionProtocol,
    /// How long a Zosh link may go without sending before it holds itself
    /// open, or `None` for Mosh's own three-second heartbeat.
    pub keep_alive_ms: Option<u64>,
    /// Whether remote panes may forward the local SSH agent. Off by default.
    pub forward_agent: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RemoteSessionProtocol {
    #[default]
    Ssh,
    Zosh,
}

impl RemoteSessionProtocol {
    pub fn name(self) -> &'static str {
        match self {
            Self::Ssh => "ssh",
            Self::Zosh => "zosh",
        }
    }
}

impl std::str::FromStr for RemoteSessionProtocol {
    type Err = anyhow::Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "ssh" => Ok(Self::Ssh),
            "zosh" => Ok(Self::Zosh),
            other => {
                anyhow::bail!("sessions.remote.protocol must be \"ssh\" or \"zosh\", not {other:?}")
            }
        }
    }
}

impl std::fmt::Display for RemoteSessionProtocol {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

impl Default for SessionsConfig {
    fn default() -> Self {
        Self {
            retention: SessionRetention::default(),
            ring_bytes: DEFAULT_SESSION_RING_BYTES,
            persistence: SessionPersistenceConfig::default(),
            remote: RemoteSessionConfig::default(),
        }
    }
}

impl SessionsConfig {
    #[cfg(feature = "zmux")]
    pub(crate) fn to_zmux_retention(&self) -> Result<zmux::retention::Retention> {
        let retention = match self.retention {
            SessionRetention::None => zmux::retention::Retention::None,
            SessionRetention::Memory => zmux::retention::Retention::Memory {
                bytes: self.ring_bytes,
            },
            SessionRetention::Disk => zmux::retention::Retention::Disk,
        };
        retention.validate()?;
        Ok(retention)
    }

    #[cfg(not(feature = "zmux"))]
    pub(crate) fn validate_without_zmux(&self) -> Result<()> {
        anyhow::ensure!(
            (4 * 1024..=MAX_SESSION_RING_BYTES).contains(&self.ring_bytes),
            "memory retention must be between 4096 and {MAX_SESSION_RING_BYTES} bytes"
        );
        anyhow::ensure!(
            !matches!(self.retention, SessionRetention::Disk),
            "sessions.retention=\"disk\" requires the session-persistence feature (which depends on zmux)"
        );
        Ok(())
    }

    #[cfg(feature = "session-persistence")]
    pub(crate) fn to_zmux_persistence(&self) -> zmux::persistence::PersistenceOptions {
        zmux::persistence::PersistenceOptions {
            recipients: self.persistence.recipients.clone(),
            identity: self.persistence.identity.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PaneControlsPosition {
    Left,
    #[default]
    Right,
}

impl PaneControlsPosition {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
        }
    }
}

impl std::str::FromStr for PaneControlsPosition {
    type Err = anyhow::Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "left" => Ok(Self::Left),
            "right" => Ok(Self::Right),
            _ => anyhow::bail!("pane_controls_position must be \"left\" or \"right\""),
        }
    }
}

impl std::fmt::Display for PaneControlsPosition {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NewTabProfile {
    #[default]
    Default,
    Inherit,
}

impl NewTabProfile {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Inherit => "inherit",
        }
    }
}

impl std::str::FromStr for NewTabProfile {
    type Err = anyhow::Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "default" => Ok(Self::Default),
            "inherit" => Ok(Self::Inherit),
            _ => anyhow::bail!("new_tab_profile must be \"default\" or \"inherit\""),
        }
    }
}

impl std::fmt::Display for NewTabProfile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WorkingDirectoryScope {
    None,
    Pane,
    #[default]
    Tab,
}

impl WorkingDirectoryScope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Pane => "pane",
            Self::Tab => "tab",
        }
    }

    pub fn inherits_for_new_tab(self) -> bool {
        matches!(self, Self::Tab)
    }

    pub fn inherits_for_new_pane(self) -> bool {
        matches!(self, Self::Pane | Self::Tab)
    }
}

impl std::str::FromStr for WorkingDirectoryScope {
    type Err = anyhow::Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "none" => Ok(Self::None),
            "pane" => Ok(Self::Pane),
            "tab" => Ok(Self::Tab),
            _ => anyhow::bail!("working_directory_scope must be \"none\", \"pane\", or \"tab\""),
        }
    }
}

impl std::fmt::Display for WorkingDirectoryScope {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

pub use zetta_profiles::ConsoleBackend;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub console_backend: ConsoleBackend,
    pub name: String,
    pub command: Shell,
    pub theme: Option<String>,
    pub dark_theme: Option<String>,
    pub icon: ProfileIcon,
}

struct ProfileConfig {
    console_backend: Option<ConsoleBackend>,
    name: String,
    command: Option<Shell>,
    theme: Option<String>,
    dark_theme: Option<String>,
    icon: Option<ProfileIcon>,
    hidden: Option<bool>,
}

/// A setting that is absent unless its key appears in the file.
///
/// Deliberately not `Option<T>`: serde reads an explicit `null` into an
/// `Option<T>` field as `None`, which would silently accept `"theme": null`
/// where this file format has always reported it as a type error. Here the
/// key's presence and the value's type are separate questions, and only the
/// value's type is serde's to decide.
enum Setting<T> {
    Unset,
    Set(T),
}

/// Written out rather than derived: `#[derive(Default)]` on a generic enum
/// bounds the impl on `T: Default`, which has nothing to do with whether a key
/// was present.
impl<T> Default for Setting<T> {
    fn default() -> Self {
        Self::Unset
    }
}

impl<T> Setting<T> {
    fn get(self) -> Option<T> {
        match self {
            Self::Unset => None,
            Self::Set(value) => Some(value),
        }
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Setting<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        T::deserialize(deserializer).map(Self::Set)
    }
}

/// The configuration file's shape.
///
/// Every field is a [`Setting`] because a configuration file is an overlay:
/// only the keys it actually names are applied over [`Config::defaults`], which
/// is what lets a project's configuration layer over the user's. The container's
/// `default` is what makes an omitted key [`Setting::Unset`].
///
/// `deny_unknown_fields` is the whole of the misspelled-setting check. It used
/// to be a hand-maintained list of the same names, which could drift from the
/// fields it was meant to describe without anything noticing.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct ConfigFile {
    default_profile: Setting<String>,
    new_tab_profile: Setting<String>,
    working_directory: Setting<String>,
    working_directory_scope: Setting<String>,
    theme: Setting<String>,
    dark_theme: Setting<String>,
    /// `null` clears the icon, so this one distinguishes three states: absent,
    /// explicitly cleared, and named.
    default_tab_icon: Setting<Option<String>>,
    terminal_font_size: Setting<f64>,
    terminal_font_family: Setting<String>,
    max_scroll_history_lines: Setting<u64>,
    mouse_clipboard: Setting<bool>,
    check_for_updates: Setting<bool>,
    inactive_pane_opacity: Setting<f64>,
    compact_mode: Setting<bool>,
    hide_pane_size: Setting<bool>,
    hide_title_bar_labels: Setting<bool>,
    hide_title_bar_buttons: Setting<bool>,
    hide_title_bar_menus: Setting<bool>,
    hide_project_sidebar: Setting<bool>,
    pane_controls_position: Setting<String>,
    pane_controls_hidden_by_default: Setting<bool>,
    http_server_port: Setting<u64>,
    tftp_server_port: Setting<u64>,
    sessions: Setting<SessionsFile>,
    /// Template nodes are polymorphic — a pane object or a one-key split object
    /// — which a derive cannot describe without losing the errors that say what
    /// was wrong with a layout. They stay hand-parsed, from here.
    pane_split_templates: Setting<serde_json::Map<String, Value>>,
    windows_console_backend: Setting<ConsoleBackend>,
    profiles: Setting<Vec<ProfileFile>>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct SessionsFile {
    retention: Setting<String>,
    ring_bytes: Setting<u64>,
    persistence: Setting<SessionPersistenceFile>,
    remote: Setting<RemoteSessionFile>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct RemoteSessionFile {
    protocol: Setting<String>,
    /// `null` means Mosh's own heartbeat, which is why this is not simply a
    /// number: leaving it out and asking for no keep-alive are the same thing,
    /// and both have to be expressible.
    keep_alive_ms: Setting<Option<u64>>,
    forward_agent: Setting<bool>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct SessionPersistenceFile {
    recipients: Setting<Vec<String>>,
    /// `null` and an empty string both mean "use the conventional identity",
    /// which is why this is not simply a path.
    identity: Setting<Option<String>>,
    auto_protect: Setting<bool>,
}

/// A profile as the file spells it. `name` is the only required key, because a
/// profile entry may exist only to re-theme or hide a detected shell.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileFile {
    #[serde(default, rename = "windows_console_backend")]
    console_backend: Setting<ConsoleBackend>,
    name: String,
    #[serde(default)]
    program: Setting<String>,
    #[serde(default)]
    args: Setting<Vec<String>>,
    #[serde(default)]
    theme: Setting<String>,
    #[serde(default)]
    dark_theme: Setting<String>,
    /// Kept as a raw value: `"auto"`, `null` and a name are all accepted, and
    /// [`ProfileIcon::parse`] is what tells them apart.
    #[serde(default)]
    icon: Setting<Value>,
    #[serde(default)]
    hidden: Setting<bool>,
}

#[derive(Clone, Debug)]
pub struct Config {
    pub config_path: PathBuf,
    pub keymap_override: Option<PathBuf>,
    pub profiles: Vec<Profile>,
    pub(crate) hidden_profiles: HashSet<String>,
    pub default_profile: usize,
    pub new_tab_profile: NewTabProfile,
    pub working_directory: Option<PathBuf>,
    pub working_directory_configured: bool,
    pub working_directory_scope: WorkingDirectoryScope,
    pub keymap_path: PathBuf,
    pub theme: Option<String>,
    pub dark_theme: Option<String>,
    pub default_tab_icon: Option<IconName>,
    pub terminal_font_size: Option<f32>,
    pub terminal_font_family: String,
    pub max_scroll_history_lines: usize,
    /// Whether a mouse selection copies itself and a plain right-click pastes.
    /// Selecting and copying with `Ctrl-C` work either way.
    pub mouse_clipboard: bool,
    /// Whether a release installation looks for a newer release while it runs.
    /// `zetta update` works either way.
    pub check_for_updates: bool,
    pub inactive_pane_opacity: f32,
    pub compact_mode: bool,
    pub hide_pane_size: bool,
    pub hide_title_bar_labels: bool,
    pub hide_title_bar_buttons: bool,
    pub hide_title_bar_menus: bool,
    /// Removes the project sidebar and its toggle, and with them tab groups:
    /// every tab is shown in one tab bar, as before projects had groups.
    pub hide_project_sidebar: bool,
    pub pane_controls_position: PaneControlsPosition,
    pub pane_controls_hidden_by_default: bool,
    pub http_server_port: u16,
    pub tftp_server_port: u16,
    pub sessions: SessionsConfig,
    pub pane_split_templates: HashMap<String, PaneSplitTemplateConfig>,
    /// The backend of every profile that does not name its own. Already folded
    /// into each [`Profile`]; kept so a profile added later can inherit it.
    pub console_backend: ConsoleBackend,
}

impl Config {
    pub fn defaults(config_path: Option<&Path>, keymap_path: Option<PathBuf>) -> Self {
        let config_dir = platform_config_dir();
        let config_path =
            config_path.map_or_else(|| config_dir.join("config.json"), Path::to_path_buf);
        Self {
            config_path: config_path.clone(),
            keymap_override: keymap_path.clone(),
            profiles: discovered_profiles(),
            hidden_profiles: HashSet::new(),
            default_profile: 0,
            new_tab_profile: NewTabProfile::default(),
            working_directory: Some(home_dir()),
            working_directory_configured: false,
            working_directory_scope: WorkingDirectoryScope::default(),
            keymap_path: keymap_path.unwrap_or_else(|| config_dir.join("keymap.json")),
            theme: None,
            dark_theme: None,
            default_tab_icon: Some(IconName::Terminal),
            terminal_font_size: None,
            terminal_font_family: DEFAULT_TERMINAL_FONT_FAMILY.to_owned(),
            max_scroll_history_lines: DEFAULT_MAX_SCROLL_HISTORY_LINES,
            mouse_clipboard: true,
            check_for_updates: true,
            inactive_pane_opacity: DEFAULT_INACTIVE_PANE_OPACITY,
            compact_mode: false,
            hide_pane_size: true,
            hide_title_bar_labels: false,
            hide_title_bar_buttons: false,
            hide_title_bar_menus: cfg!(target_os = "macos"),
            hide_project_sidebar: false,
            pane_controls_position: PaneControlsPosition::default(),
            pane_controls_hidden_by_default: false,
            http_server_port: DEFAULT_HTTP_PORT,
            tftp_server_port: DEFAULT_TFTP_SERVER_PORT,
            sessions: SessionsConfig::default(),
            pane_split_templates: default_pane_split_templates(),
            console_backend: ConsoleBackend::default(),
        }
    }

    pub fn load(config_path: Option<&Path>, keymap_path: Option<PathBuf>) -> Result<Self> {
        Self::load_with_source(config_path, keymap_path).map(|(config, _)| config)
    }

    /// [`Self::load`], also returning the text it parsed (`None` for a missing
    /// file), so a caller that needs the raw file as well reads the same
    /// revision of it rather than reading it a second time.
    pub(crate) fn load_with_source(
        config_path: Option<&Path>,
        keymap_path: Option<PathBuf>,
    ) -> Result<(Self, Option<String>)> {
        let config = Self::defaults(config_path, keymap_path);

        let content = match fs::read_to_string(&config.config_path) {
            Ok(content) => content,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok((config, None));
            }
            Err(error) => {
                return Err(error)
                    .with_context(|| format!("reading {}", config.config_path.display()));
            }
        };
        let config = Self::parse_into(&content, config)?;
        Ok((config, Some(content)))
    }

    /// Parses configuration text using the same defaults and path resolution as [`Self::load`].
    /// This lets the settings UI reject invalid edits before replacing the user's file.
    pub fn parse(
        content: &str,
        config_path: Option<&Path>,
        keymap_path: Option<PathBuf>,
    ) -> Result<Self> {
        Self::parse_into(content, Self::defaults(config_path, keymap_path))
    }

    /// Parses a configuration fragment on top of an already resolved base.
    ///
    /// Project configuration uses this after enforcing its smaller field set.
    /// Keeping the actual profile and pane-template parsing here means global
    /// and project configuration cannot drift apart in their validation rules.
    pub(crate) fn parse_overlay(content: &str, mut base: Self, config_path: &Path) -> Result<Self> {
        base.config_path = config_path.to_path_buf();
        Self::parse_into(content, base)
    }

    fn parse_into(content: &str, config: Self) -> Result<Self> {
        let file = parse_config_file(content)
            .with_context(|| format!("parsing {}", config.config_path.display()))?;
        config.apply(file)
    }

    /// Applies the keys a file actually named, leaving the rest at the value
    /// they already had. The order matters at the end: pane templates name
    /// profiles, and `default_profile` names one the file may have just added.
    fn apply(mut self, file: ConfigFile) -> Result<Self> {
        if let Some(directory) = file.working_directory.get() {
            self.working_directory = Some(expand_home(&directory));
            // An explicit home alias is equivalent to omitting the setting.
            // This distinction matters for WSL: an actual override is a
            // Windows-side cwd, while the default must be passed as `--cd ~`
            // so WSL resolves the Linux user's home directory.
            self.working_directory_configured = !matches!(directory.as_str(), "~" | "~/");
        }
        if let Some(scope) = file.working_directory_scope.get() {
            self.working_directory_scope = scope.parse()?;
        }
        if let Some(profile) = file.new_tab_profile.get() {
            self.new_tab_profile = profile.parse()?;
        }
        if let Some(theme) = file.theme.get() {
            self.theme = Some(theme);
        }
        if let Some(dark_theme) = file.dark_theme.get() {
            self.dark_theme = Some(dark_theme);
        }
        if let Some(icon) = file.default_tab_icon.get() {
            self.default_tab_icon = icon
                .map(|name| {
                    name.parse().map_err(|_| {
                        anyhow!("default_tab_icon must be a built-in icon name, got {name:?}")
                    })
                })
                .transpose()?;
        }
        if let Some(font_size) = file.terminal_font_size.get() {
            let font_size = font_size as f32;
            anyhow::ensure!(
                (MIN_TERMINAL_FONT_SIZE..=MAX_TERMINAL_FONT_SIZE).contains(&font_size),
                "terminal_font_size must be between {MIN_TERMINAL_FONT_SIZE} and {MAX_TERMINAL_FONT_SIZE}"
            );
            self.terminal_font_size = Some(font_size);
        }
        if let Some(font_family) = file.terminal_font_family.get() {
            anyhow::ensure!(
                !font_family.trim().is_empty(),
                "terminal_font_family must not be empty"
            );
            self.terminal_font_family = font_family;
        }
        if let Some(history_lines) = file.max_scroll_history_lines.get() {
            self.max_scroll_history_lines = parse_max_scroll_history_lines(history_lines)?;
        }
        if let Some(enabled) = file.mouse_clipboard.get() {
            self.mouse_clipboard = enabled;
        }
        if let Some(enabled) = file.check_for_updates.get() {
            self.check_for_updates = enabled;
        }
        if let Some(opacity) = file.inactive_pane_opacity.get() {
            self.inactive_pane_opacity = parse_inactive_pane_opacity(opacity)?;
        }
        if let Some(compact) = file.compact_mode.get() {
            self.compact_mode = compact;
        }
        if let Some(hidden) = file.hide_pane_size.get() {
            self.hide_pane_size = hidden;
        }
        if let Some(hidden) = file.hide_title_bar_labels.get() {
            self.hide_title_bar_labels = hidden;
        }
        if let Some(hidden) = file.hide_title_bar_buttons.get() {
            self.hide_title_bar_buttons = hidden;
        }
        if let Some(hidden) = file.hide_title_bar_menus.get() {
            self.hide_title_bar_menus = hidden;
        }
        if let Some(hidden) = file.hide_project_sidebar.get() {
            self.hide_project_sidebar = hidden;
        }
        if let Some(position) = file.pane_controls_position.get() {
            self.pane_controls_position = position.parse()?;
        }
        if let Some(hidden) = file.pane_controls_hidden_by_default.get() {
            self.pane_controls_hidden_by_default = hidden;
        }
        if let Some(port) = file.http_server_port.get() {
            self.http_server_port = parse_server_port(port, "http_server_port")?;
        }
        if let Some(port) = file.tftp_server_port.get() {
            self.tftp_server_port = parse_server_port(port, "tftp_server_port")?;
        }
        if let Some(sessions) = file.sessions.get() {
            sessions.apply(&mut self.sessions)?;
            // Only a file that named `sessions` is held to a retention this
            // build can actually serve.
            #[cfg(feature = "zmux")]
            self.sessions.to_zmux_retention()?;
            #[cfg(not(feature = "zmux"))]
            self.sessions.validate_without_zmux()?;
        }

        // Before the profiles: it is the backend of the ones the file does not
        // give one. Only the user's file can name it (a project's field set
        // has no such key), so every profile it reaches here is a detected
        // one, with no choice of its own to overwrite.
        if let Some(backend) = file.windows_console_backend.get() {
            self.console_backend = backend;
            for profile in &mut self.profiles {
                profile.console_backend = backend;
            }
        }

        if let Some(profiles) = file.profiles.get() {
            let parsed = profiles
                .into_iter()
                .map(ProfileFile::into_config)
                .collect::<Result<Vec<_>>>()?;
            merge_profiles(&mut self.profiles, &parsed, self.console_backend)?;
            merge_profile_visibility(&mut self.hidden_profiles, &parsed);
        }

        if let Some(templates) = file.pane_split_templates.get() {
            for (name, value) in &templates {
                anyhow::ensure!(
                    !name.trim().is_empty(),
                    "pane split template names must not be empty"
                );
                let template = parse_pane_split_template_config(value, &self.profiles)
                    .with_context(|| format!("parsing pane split template {name:?}"))?;
                anyhow::ensure!(
                    (2..=64).contains(&template.pane_count()),
                    "pane split template {name:?} must contain between 2 and 64 panes"
                );
                self.pane_split_templates.insert(name.clone(), template);
            }
        }

        if let Some(default_profile) = file.default_profile.get() {
            self.default_profile = resolve_default_profile(&self.profiles, &default_profile)?;
        }

        Ok(self)
    }
}

impl SessionsFile {
    fn apply(self, sessions: &mut SessionsConfig) -> Result<()> {
        if let Some(retention) = self.retention.get() {
            sessions.retention = retention.parse()?;
        }
        if let Some(ring_bytes) = self.ring_bytes.get() {
            sessions.ring_bytes = usize::try_from(ring_bytes)
                .ok()
                .filter(|bytes| (4 * 1024..=MAX_SESSION_RING_BYTES).contains(bytes))
                .with_context(|| {
                    format!(
                        "sessions.ring_bytes must be between 4096 and {MAX_SESSION_RING_BYTES} bytes"
                    )
                })?;
        }
        if let Some(persistence) = self.persistence.get() {
            persistence.apply(&mut sessions.persistence)?;
        }
        if let Some(remote) = self.remote.get() {
            remote.apply(&mut sessions.remote)?;
        }
        Ok(())
    }
}

impl RemoteSessionFile {
    fn apply(self, remote: &mut RemoteSessionConfig) -> Result<()> {
        if let Some(protocol) = self.protocol.get() {
            remote.protocol = protocol.parse()?;
        }
        if let Some(keep_alive_ms) = self.keep_alive_ms.get() {
            remote.keep_alive_ms = keep_alive_ms
                .map(|interval| {
                    anyhow::ensure!(
                        (REMOTE_KEEP_ALIVE_MIN_MS..=REMOTE_KEEP_ALIVE_MAX_MS).contains(&interval),
                        "sessions.remote.keep_alive_ms must be between \
                         {REMOTE_KEEP_ALIVE_MIN_MS} and {REMOTE_KEEP_ALIVE_MAX_MS} milliseconds"
                    );
                    Ok(interval)
                })
                .transpose()?;
        }
        if let Some(forward_agent) = self.forward_agent.get() {
            remote.forward_agent = forward_agent;
        }
        Ok(())
    }
}

/// The bounds Mosh's own frame interval and heartbeat set on a keep-alive.
///
/// Restated here rather than taken from the Zosh crate because configuration
/// is parsed in builds that have no bundled Zosh client, and a file written
/// for a full build has to read the same way in one of those. The Zosh client
/// enforces the same pair; `remote_pane_transport` is what joins them.
pub const REMOTE_KEEP_ALIVE_MIN_MS: u64 = 20;
pub const REMOTE_KEEP_ALIVE_MAX_MS: u64 = 3000;
/// What asking for a keep-alive without naming an interval asks for.
pub const REMOTE_KEEP_ALIVE_DEFAULT_MS: u64 = 500;

impl SessionPersistenceFile {
    fn apply(self, persistence: &mut SessionPersistenceConfig) -> Result<()> {
        if let Some(recipients) = self.recipients.get() {
            persistence.recipients = recipients
                .into_iter()
                .map(|recipient| {
                    let recipient = recipient.trim();
                    (!recipient.is_empty())
                        .then(|| recipient.to_owned())
                        .context("sessions.persistence.recipients must contain strings")
                })
                .collect::<Result<Vec<_>>>()?;
        }
        if let Some(identity) = self.identity.get() {
            persistence.identity = identity
                .filter(|path| !path.trim().is_empty())
                .map(PathBuf::from);
        }
        if let Some(auto_protect) = self.auto_protect.get() {
            persistence.auto_protect = auto_protect;
        }
        Ok(())
    }
}

/// Reads the file's shape, reporting which setting was wrong rather than only
/// what was wrong with it.
///
/// Serde names the expected type and the offending line, but not the field; on
/// a nested value — a profile's `hidden`, a template's `env` — that is most of
/// the answer missing. `serde_path_to_error` supplies the rest, so a message
/// reads `profiles[1].hidden: invalid type: string "yes", expected a boolean`.
fn parse_config_file(content: &str) -> Result<ConfigFile> {
    let mut deserializer = serde_json::Deserializer::from_str(content);
    serde_path_to_error::deserialize(&mut deserializer).map_err(|error| {
        let path = error.path().to_string();
        let error = error.into_inner();
        if path.is_empty() || path == "." {
            anyhow!("{error}")
        } else {
            anyhow!("{path}: {error}")
        }
    })
}

fn parse_server_port(port: u64, field: &str) -> Result<u16> {
    u16::try_from(port)
        .ok()
        .filter(|port| *port != 0)
        .with_context(|| format!("{field} must be an integer from 1 to 65535"))
}

fn resolve_default_profile(profiles: &[Profile], name: &str) -> Result<usize> {
    profiles
        .iter()
        .position(|profile| profile.name.eq_ignore_ascii_case(name))
        .with_context(|| format!("default profile {name:?} is not available"))
}

fn merge_profiles(
    profiles: &mut Vec<Profile>,
    configured: impl AsRef<[ProfileConfig]>,
    default_backend: ConsoleBackend,
) -> Result<()> {
    let configured = configured.as_ref();
    for profile in configured {
        if let Some(index) = profiles
            .iter()
            .position(|existing| existing.name.eq_ignore_ascii_case(&profile.name))
        {
            if let Some(command) = profile.command.clone() {
                profiles[index].command = command;
            }
            if let Some(theme) = profile.theme.clone() {
                profiles[index].theme = Some(theme);
            }
            if let Some(dark_theme) = profile.dark_theme.clone() {
                profiles[index].dark_theme = Some(dark_theme);
            }
            if let Some(backend) = profile.console_backend {
                profiles[index].console_backend = backend;
            }
            profiles[index].icon = profile.icon.clone().unwrap_or_else(|| {
                ProfileIcon::automatic_for_profile(&profiles[index].name, &profiles[index].command)
            });
        } else {
            let command = profile.command.clone().with_context(|| {
                format!(
                    "profile {:?} must specify program because it was not detected",
                    profile.name
                )
            })?;
            profiles.push(Profile {
                console_backend: profile.console_backend.unwrap_or(default_backend),
                name: profile.name.clone(),
                command: command.clone(),
                theme: profile.theme.clone(),
                dark_theme: profile.dark_theme.clone(),
                icon: profile
                    .icon
                    .clone()
                    .unwrap_or_else(|| ProfileIcon::automatic_for_profile(&profile.name, &command)),
            });
        }
    }
    Ok(())
}

fn profile_name_key(name: &str) -> String {
    name.to_ascii_lowercase()
}

fn merge_profile_visibility(hidden_profiles: &mut HashSet<String>, configured: &[ProfileConfig]) {
    for profile in configured {
        let Some(hidden) = profile.hidden else {
            continue;
        };
        let key = profile_name_key(&profile.name);
        if hidden {
            hidden_profiles.insert(key);
        } else {
            hidden_profiles.remove(&key);
        }
    }
}

pub(crate) fn profile_is_hidden(profile: &Profile, hidden_profiles: &HashSet<String>) -> bool {
    hidden_profiles.contains(&profile_name_key(&profile.name))
}

pub(crate) fn visible_profile_count(
    profiles: &[Profile],
    hidden_profiles: &HashSet<String>,
) -> usize {
    profiles
        .iter()
        .filter(|profile| !profile_is_hidden(profile, hidden_profiles))
        .count()
}

pub(crate) fn visible_profile_index(
    profiles: &[Profile],
    hidden_profiles: &HashSet<String>,
    slot: usize,
) -> Option<usize> {
    profiles
        .iter()
        .enumerate()
        .filter(|(_, profile)| !profile_is_hidden(profile, hidden_profiles))
        .nth(slot.checked_sub(1)?)
        .map(|(index, _)| index)
}

fn parse_inactive_pane_opacity(opacity: f64) -> Result<f32> {
    anyhow::ensure!(
        (0.0..=1.0).contains(&opacity),
        "inactive_pane_opacity must be between 0 and 1"
    );
    Ok(opacity as f32)
}

fn parse_max_scroll_history_lines(history_lines: u64) -> Result<usize> {
    anyhow::ensure!(
        history_lines <= MAX_SCROLL_HISTORY_LINES as u64,
        "max_scroll_history_lines must not exceed {MAX_SCROLL_HISTORY_LINES}"
    );
    Ok(history_lines as usize)
}

/// Checks a profile entry's fields against the configuration's own file
/// mirror, so a project's profile overrides accept exactly the fields a user
/// profile does and name a misspelled one the same way. The project form used
/// to keep its own list of these fields.
pub(crate) fn check_profile_fields(value: &Value) -> anyhow::Result<()> {
    ProfileFile::deserialize(value)
        .map(|_| ())
        .map_err(|error| anyhow!("{error}"))
}

impl ProfileFile {
    fn into_config(self) -> Result<ProfileConfig> {
        let args = self.args.get().unwrap_or_default();
        let program = self.program.get();
        anyhow::ensure!(
            program.is_some() || args.is_empty(),
            "profile.args requires program"
        );
        let name = self.name;
        let command = program.map(|program| {
            if args.is_empty() {
                Shell::Program(program)
            } else {
                Shell::WithArguments {
                    program,
                    args,
                    title_override: Some(name.clone()),
                }
            }
        });
        Ok(ProfileConfig {
            console_backend: self.console_backend.get(),
            name,
            command,
            theme: self.theme.get(),
            dark_theme: self.dark_theme.get(),
            icon: self
                .icon
                .get()
                .map(|icon| ProfileIcon::parse(&icon))
                .transpose()?
                .flatten(),
            hidden: self.hidden.get(),
        })
    }
}

/// Resolved by `zmux`, which needs the same directory without depending on
/// this module: it holds the session catalogs and the control endpoint.
pub(crate) fn platform_config_dir() -> PathBuf {
    zmux::paths::platform_config_dir()
}

pub fn themes_dir() -> PathBuf {
    platform_config_dir().join("themes")
}

fn expand_home(path: &str) -> PathBuf {
    if path == "~" {
        home_dir()
    } else if let Some(relative) = path.strip_prefix("~/") {
        home_dir().join(relative)
    } else {
        PathBuf::from(path)
    }
}

fn home_dir() -> PathBuf {
    env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map_or_else(|| PathBuf::from("."), PathBuf::from)
}

#[cfg(test)]
#[path = "tests/config.rs"]
mod tests;
