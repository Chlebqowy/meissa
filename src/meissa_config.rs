//! Meissa's own human-editable configuration file (`~/.config/acrux-ai/meissa.toml`).
//!
//! Unlike Acrux's `prefs.toml` (which holds GUI-only layout, window, font, glass, and tab state),
//! `meissa.toml` contains **only** the settings that actually work in Meissa's single-screen TUI
//! (Sidebar, Conversation, Composer, Inspector). Every available key and its allowed values are
//! documented both in [`CONFIG_SPEC`] (shown in Settings > Config) and inline as comments whenever
//! `meissa.toml` is written or dumped via `meissa --dump-config`.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use acrux::orbit::backend::BackendKind;
use acrux::orbit::config::{AppConfig, ThemeMode};
use acrux::orbit::sync::SetupAgent;
use acrux::ui::chat_fold::FilesFoldMode;
use acrux::ui::chat_subagents::SubagentVisibility;
use acrux::ui::prefs::Prefs;
use serde::{Deserialize, Deserializer, Serialize};

pub const FILE_NAME: &str = "meissa.toml";
pub const CAPABILITIES_FILE_NAME: &str = "MEISSA_CAPABILITIES.md";

/// One documented setting in `meissa.toml`: single source of truth for Settings > Config
/// and self-tests.
#[derive(Debug, Clone, Copy)]
pub struct ConfigSpecEntry {
    pub section: &'static str,
    pub key: &'static str,
    pub values: &'static str,
    pub default: &'static str,
    pub summary: &'static str,
}

/// Every available key in `meissa.toml`, grouped by section.
pub const CONFIG_SPEC: &[ConfigSpecEntry] = &[
    // [general]
    ConfigSpecEntry {
        section: "general",
        key: "show_sidebar",
        values: "true | false",
        default: "true",
        summary: "Show the left sidebar on startup",
    },
    ConfigSpecEntry {
        section: "general",
        key: "show_inspector",
        values: "true | false",
        default: "true",
        summary: "Show the right inspector on startup",
    },
    ConfigSpecEntry {
        section: "general",
        key: "show_mode_tips",
        values: "true | false",
        default: "true",
        summary: "Keep the mode-switch guide visible while in Composer mode",
    },
    ConfigSpecEntry {
        section: "general",
        key: "persist_agent_mode",
        values: "true | false",
        default: "true",
        summary: "Remember each agent's last selected mode across restarts",
    },
    ConfigSpecEntry {
        section: "general",
        key: "notify_system",
        values: "true | false",
        default: "true",
        summary: "Send desktop notifications when a turn finishes or needs approval",
    },
    ConfigSpecEntry {
        section: "general",
        key: "config_repo",
        values: "Git URL or \"\" (use setup repo)",
        default: "\"\"",
        summary: "Optional Git repository URL for hosted Acrux/Meissa config",
    },
    ConfigSpecEntry {
        section: "general",
        key: "config_branch",
        values: "branch name",
        default: "\"acrux-config\"",
        summary: "Git branch used for hosted config",
    },
    // [look]
    ConfigSpecEntry {
        section: "look",
        key: "theme",
        values: "dark (orbit) | black-hole | slate | light (starlight) | aurora-light | paper | custom",
        default: "\"dark\"",
        summary: "Colour theme (\"custom\" reads custom-theme.toml in the config folder)",
    },
    ConfigSpecEntry {
        section: "look",
        key: "per_agent_colors",
        values: "true | false",
        default: "true",
        summary: "Tint UI accents with the active agent's colours",
    },
    // [conversation]
    ConfigSpecEntry {
        section: "conversation",
        key: "expand_tools_by_default",
        values: "true | false",
        default: "false",
        summary: "Expand skills & tools details under replies by default",
    },
    ConfigSpecEntry {
        section: "conversation",
        key: "subagent_visibility",
        values: "active-only | active-or-idle | collapsed",
        default: "\"active-or-idle\"",
        summary: "Which sub-agent rows appear under replies",
    },
    ConfigSpecEntry {
        section: "conversation",
        key: "files_fold_default",
        values: "collapsed-changed-only | collapsed | changed-only | expanded",
        default: "\"collapsed-changed-only\"",
        summary: "Default display for modified/touched files under replies",
    },
    ConfigSpecEntry {
        section: "conversation",
        key: "auto_title",
        values: "true | false",
        default: "true",
        summary: "Ask the model for a short title on the first turn of an unnamed session",
    },
    ConfigSpecEntry {
        section: "conversation",
        key: "title_prompt",
        values: "string or \"\" (built-in default)",
        default: "\"\"",
        summary: "Custom instruction for model-generated conversation titles",
    },
    // [agents]
    ConfigSpecEntry {
        section: "agents",
        key: "default_backend",
        values: "agy | claude | codex | kimi | local",
        default: "\"agy\"",
        summary: "Agent selected when starting Meissa without --backend",
    },
    ConfigSpecEntry {
        section: "agents",
        key: "default_effort",
        values: "Low | Medium | High | XHigh | Max",
        default: "\"Medium\"",
        summary: "Global reasoning effort level",
    },
    ConfigSpecEntry {
        section: "agents",
        key: "ollama_url",
        values: "host:port",
        default: "\"127.0.0.1:11434\"",
        summary: "Ollama server address for the Local LLM backend",
    },
    ConfigSpecEntry {
        section: "agents",
        key: "agy_5h_cap",
        values: "integer >= 100000",
        default: "25000000",
        summary: "Antigravity 5-hour token budget",
    },
    ConfigSpecEntry {
        section: "agents",
        key: "agy_7d_cap",
        values: "integer >= 100000",
        default: "200000000",
        summary: "Antigravity 7-day token budget",
    },
    ConfigSpecEntry {
        section: "agents",
        key: "claude_5h_cap",
        values: "integer >= 100000",
        default: "19200000",
        summary: "Claude 5-hour token budget",
    },
    ConfigSpecEntry {
        section: "agents",
        key: "claude_7d_cap",
        values: "integer >= 100000",
        default: "150000000",
        summary: "Claude 7-day token budget",
    },
    ConfigSpecEntry {
        section: "agents.default_models",
        key: "<agent>",
        values: "agy | claude | codex | kimi | local = \"<model-id>\"",
        default: "{}",
        summary: "Per-agent default model ID (omit or empty = agent default)",
    },
    ConfigSpecEntry {
        section: "agents.startup_modes",
        key: "<agent>",
        values: "agy | claude | codex | kimi | local = \"<mode-id>\"",
        default: "{}",
        summary: "Per-agent startup mode override (e.g. claude = \"plan\", agy = \"auto\")",
    },
    ConfigSpecEntry {
        section: "agents.model_efforts",
        key: "<model-id>",
        values: "\"<model-id>\" = \"Low\" | \"Medium\" | \"High\" | \"XHigh\" | \"Max\"",
        default: "{}",
        summary: "Per-model reasoning effort overrides",
    },
    // [sync]
    ConfigSpecEntry {
        section: "sync",
        key: "auto_sync_cloud",
        values: "true | false",
        default: "true",
        summary: "Automatically sync cloud conversations with Git",
    },
    ConfigSpecEntry {
        section: "sync",
        key: "cloud_repo_url",
        values: "Git URL or \"\"",
        default: "\"\"",
        summary: "Cloud conversations Git repository URL",
    },
    ConfigSpecEntry {
        section: "sync",
        key: "cloud_branch",
        values: "branch name",
        default: "\"main\"",
        summary: "Cloud conversations Git branch",
    },
    ConfigSpecEntry {
        section: "sync",
        key: "cloud_local_path",
        values: "directory path or \"\"",
        default: "\"\"",
        summary: "Optional local checkout folder override for cloud conversations",
    },
    ConfigSpecEntry {
        section: "sync",
        key: "setup_base_agent",
        values: "claude | gemini | codex",
        default: "\"claude\"",
        summary: "Base agent whose folder leads config sync",
    },
    ConfigSpecEntry {
        section: "sync",
        key: "setup_repo_url",
        values: "Git URL or \"\"",
        default: "\"\"",
        summary: "Optional setup repo URL (empty = auto from base agent origin)",
    },
    ConfigSpecEntry {
        section: "sync",
        key: "sync_claude",
        values: "true | false",
        default: "true",
        summary: "Include ~/.claude in config sync",
    },
    ConfigSpecEntry {
        section: "sync",
        key: "claude_branch",
        values: "branch name",
        default: "\"main\"",
        summary: "Git branch for ~/.claude config sync",
    },
    ConfigSpecEntry {
        section: "sync",
        key: "sync_gemini",
        values: "true | false",
        default: "true",
        summary: "Include ~/.gemini in config sync",
    },
    ConfigSpecEntry {
        section: "sync",
        key: "gemini_branch",
        values: "branch name",
        default: "\"gemini\"",
        summary: "Git branch for ~/.gemini config sync",
    },
    ConfigSpecEntry {
        section: "sync",
        key: "sync_codex",
        values: "true | false",
        default: "false",
        summary: "Include ~/.codex in config sync",
    },
    ConfigSpecEntry {
        section: "sync",
        key: "codex_branch",
        values: "branch name",
        default: "\"codex\"",
        summary: "Git branch for ~/.codex config sync",
    },
    ConfigSpecEntry {
        section: "sync",
        key: "auto_sync_agent_setup",
        values: "true | false",
        default: "true",
        summary: "Automatically sync enabled agent setup folders",
    },
    ConfigSpecEntry {
        section: "sync",
        key: "auto_publish_lite_branches",
        values: "true | false",
        default: "true",
        summary: "Maintain portable stripped lite branches (main-lite, gemini-lite)",
    },
    ConfigSpecEntry {
        section: "sync",
        key: "setup_merge_branch",
        values: "branch name or \"\"",
        default: "\"\"",
        summary: "Optional extra branch merged during config sync",
    },
    // [shortcuts]
    ConfigSpecEntry {
        section: "shortcuts",
        key: "<OriginalKey>",
        values: "\"Ctrl+T\" = \"F8\", \"Ctrl+B\" = \"Alt+B\", ...",
        default: "{}",
        summary: "Rebind any Meissa shortcut (original key spec -> custom key spec)",
    },
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct MeissaConfig {
    pub general: GeneralConfig,
    pub look: LookConfig,
    pub conversation: ConversationConfig,
    pub agents: AgentsConfig,
    pub sync: SyncConfig,
    pub shortcuts: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralConfig {
    pub show_sidebar: bool,
    pub show_inspector: bool,
    pub show_mode_tips: bool,
    pub persist_agent_mode: bool,
    pub notify_system: bool,
    pub config_repo: String,
    pub config_branch: String,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            show_sidebar: true,
            show_inspector: true,
            show_mode_tips: true,
            persist_agent_mode: true,
            notify_system: true,
            config_repo: String::new(),
            config_branch: acrux::orbit::config_host::DEFAULT_BRANCH.to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LookConfig {
    #[serde(deserialize_with = "deserialize_theme")]
    pub theme: ThemeMode,
    pub per_agent_colors: bool,
}

impl Default for LookConfig {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Dark,
            per_agent_colors: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConversationConfig {
    pub expand_tools_by_default: bool,
    pub subagent_visibility: SubagentVisibility,
    pub files_fold_default: FilesFoldMode,
    pub auto_title: bool,
    pub title_prompt: String,
}

impl Default for ConversationConfig {
    fn default() -> Self {
        Self {
            expand_tools_by_default: false,
            subagent_visibility: SubagentVisibility::ActiveOrIdle,
            files_fold_default: FilesFoldMode::CollapsedChangedOnly,
            auto_title: true,
            title_prompt: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentsConfig {
    #[serde(deserialize_with = "deserialize_backend")]
    pub default_backend: BackendKind,
    pub default_effort: String,
    pub ollama_url: String,
    pub agy_5h_cap: u64,
    pub agy_7d_cap: u64,
    pub claude_5h_cap: u64,
    pub claude_7d_cap: u64,
    pub default_models: BTreeMap<String, String>,
    pub startup_modes: BTreeMap<String, String>,
    pub model_efforts: BTreeMap<String, String>,
}

impl Default for AgentsConfig {
    fn default() -> Self {
        let base = AppConfig::default();
        Self {
            default_backend: base.backend,
            default_effort: base.effort,
            ollama_url: base.ollama_url,
            agy_5h_cap: base.agy_5h_cap,
            agy_7d_cap: base.agy_7d_cap,
            claude_5h_cap: base.claude_5h_cap,
            claude_7d_cap: base.claude_7d_cap,
            default_models: BTreeMap::new(),
            startup_modes: BTreeMap::new(),
            model_efforts: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SyncConfig {
    pub auto_sync_cloud: bool,
    pub cloud_repo_url: String,
    pub cloud_branch: String,
    pub cloud_local_path: String,
    pub setup_base_agent: SetupAgent,
    pub setup_repo_url: String,
    pub sync_claude: bool,
    pub claude_branch: String,
    pub sync_gemini: bool,
    pub gemini_branch: String,
    pub sync_codex: bool,
    pub codex_branch: String,
    pub auto_sync_agent_setup: bool,
    pub auto_publish_lite_branches: bool,
    pub setup_merge_branch: String,
}

impl Default for SyncConfig {
    fn default() -> Self {
        let base = AppConfig::default();
        Self {
            auto_sync_cloud: base.auto_sync_cloud,
            cloud_repo_url: base.cloud_repo_url,
            cloud_branch: base.cloud_branch,
            cloud_local_path: String::new(),
            setup_base_agent: base.setup_base_agent,
            setup_repo_url: base.setup_repo_url,
            sync_claude: base.sync_claude,
            claude_branch: base.claude_branch,
            sync_gemini: base.sync_gemini,
            gemini_branch: base.gemini_branch,
            sync_codex: base.sync_codex,
            codex_branch: base.codex_branch,
            auto_sync_agent_setup: base.auto_sync_agent_setup,
            auto_publish_lite_branches: base.auto_publish_lite_branches,
            setup_merge_branch: base.setup_merge_branch,
        }
    }
}

/// Result of loading `meissa.toml` on startup or reload.
#[derive(Debug, Clone)]
pub struct LoadedConfig {
    pub config: MeissaConfig,
    pub path: PathBuf,
    pub custom_path: bool,
    pub warning: Option<String>,
    pub created: bool,
}

impl MeissaConfig {
    /// Default location: `~/.config/acrux-ai/meissa.toml` (or `%APPDATA%\acrux-ai\meissa.toml`).
    pub fn default_path() -> PathBuf {
        acrux::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(FILE_NAME)
    }

    /// Build a Meissa config snapshot from the shared `AppConfig` and Meissa-relevant `Prefs`.
    pub fn from_shared(cfg: &AppConfig, prefs: &Prefs) -> Self {
        let loc = cfg.active_location();
        Self {
            general: GeneralConfig {
                show_sidebar: cfg.show_sidebar,
                show_inspector: cfg.show_inspector,
                show_mode_tips: prefs.show_mode_tips,
                persist_agent_mode: cfg.persist_agent_mode,
                notify_system: prefs.notify_system,
                config_repo: prefs.config_repo.clone(),
                config_branch: if prefs.config_branch.trim().is_empty() {
                    acrux::orbit::config_host::DEFAULT_BRANCH.to_owned()
                } else {
                    prefs.config_branch.clone()
                },
            },
            look: LookConfig {
                theme: cfg.theme_mode,
                per_agent_colors: prefs.per_agent_colors,
            },
            conversation: ConversationConfig {
                expand_tools_by_default: prefs.expand_tools_by_default,
                subagent_visibility: prefs.subagent_visibility,
                files_fold_default: prefs.files_fold_default,
                auto_title: cfg.auto_title,
                title_prompt: cfg.title_prompt.clone(),
            },
            agents: AgentsConfig {
                default_backend: cfg.backend,
                default_effort: if cfg.effort.trim().is_empty() {
                    "Medium".to_owned()
                } else {
                    cfg.effort.clone()
                },
                ollama_url: cfg.ollama_url.clone(),
                agy_5h_cap: cfg.agy_5h_cap,
                agy_7d_cap: cfg.agy_7d_cap,
                claude_5h_cap: cfg.claude_5h_cap,
                claude_7d_cap: cfg.claude_7d_cap,
                default_models: cfg.default_models.clone(),
                startup_modes: cfg.startup_modes.clone(),
                model_efforts: cfg.model_efforts.clone(),
            },
            sync: SyncConfig {
                auto_sync_cloud: cfg.auto_sync_cloud,
                cloud_repo_url: loc.repo_url,
                cloud_branch: if loc.branch.trim().is_empty() {
                    "main".to_owned()
                } else {
                    loc.branch
                },
                cloud_local_path: loc.local_path,
                setup_base_agent: cfg.setup_base_agent,
                setup_repo_url: cfg.setup_repo_url.clone(),
                sync_claude: cfg.sync_claude,
                claude_branch: cfg.claude_branch.clone(),
                sync_gemini: cfg.sync_gemini,
                gemini_branch: cfg.gemini_branch.clone(),
                sync_codex: cfg.sync_codex,
                codex_branch: cfg.codex_branch.clone(),
                auto_sync_agent_setup: cfg.auto_sync_agent_setup,
                auto_publish_lite_branches: cfg.auto_publish_lite_branches,
                setup_merge_branch: cfg.setup_merge_branch.clone(),
            },
            shortcuts: prefs.shortcuts.clone(),
        }
    }

    /// Apply every field in `self` onto `cfg`, `prefs`, and Meissa's global runtime toggles.
    pub fn apply_to(&self, cfg: &mut AppConfig, prefs: &mut Prefs) {
        cfg.show_sidebar = self.general.show_sidebar;
        cfg.show_inspector = self.general.show_inspector;
        cfg.persist_agent_mode = self.general.persist_agent_mode;
        cfg.theme_mode = self.look.theme;
        cfg.auto_title = self.conversation.auto_title;
        cfg.title_prompt = self.conversation.title_prompt.clone();

        cfg.backend = self.agents.default_backend;
        cfg.effort = normalize_effort(&self.agents.default_effort);
        if !self.agents.ollama_url.trim().is_empty() {
            cfg.ollama_url = self.agents.ollama_url.trim().to_owned();
        }
        cfg.agy_5h_cap = self.agents.agy_5h_cap.max(100_000);
        cfg.agy_7d_cap = self.agents.agy_7d_cap.max(100_000);
        cfg.claude_5h_cap = self.agents.claude_5h_cap.max(100_000);
        cfg.claude_7d_cap = self.agents.claude_7d_cap.max(100_000);
        cfg.default_models = self
            .agents
            .default_models
            .iter()
            .filter(|(_, v)| !v.trim().is_empty())
            .map(|(k, v)| (k.clone(), v.trim().to_owned()))
            .collect();
        cfg.startup_modes = self
            .agents
            .startup_modes
            .iter()
            .filter(|(_, v)| !v.trim().is_empty())
            .map(|(k, v)| (k.clone(), v.trim().to_owned()))
            .collect();
        cfg.model_efforts = self
            .agents
            .model_efforts
            .iter()
            .filter(|(_, v)| !v.trim().is_empty())
            .map(|(k, v)| (k.clone(), normalize_effort(v)))
            .collect();

        cfg.auto_sync_cloud = self.sync.auto_sync_cloud;
        let mut locs = cfg.locations();
        let active = cfg.active_location().id;
        let idx = locs.iter().position(|l| l.id == active).unwrap_or(0);
        if let Some(loc) = locs.get_mut(idx) {
            loc.repo_url = self.sync.cloud_repo_url.clone();
            loc.branch = if self.sync.cloud_branch.trim().is_empty() {
                "main".to_owned()
            } else {
                self.sync.cloud_branch.clone()
            };
            loc.local_path = self.sync.cloud_local_path.clone();
        }
        cfg.set_locations(locs, &active);

        cfg.setup_base_agent = self.sync.setup_base_agent;
        cfg.setup_repo_url = self.sync.setup_repo_url.clone();
        cfg.sync_claude = self.sync.sync_claude;
        if !self.sync.claude_branch.trim().is_empty() {
            cfg.claude_branch = self.sync.claude_branch.clone();
        }
        cfg.sync_gemini = self.sync.sync_gemini;
        if !self.sync.gemini_branch.trim().is_empty() {
            cfg.gemini_branch = self.sync.gemini_branch.clone();
        }
        cfg.sync_codex = self.sync.sync_codex;
        if !self.sync.codex_branch.trim().is_empty() {
            cfg.codex_branch = self.sync.codex_branch.clone();
        }
        cfg.auto_sync_agent_setup = self.sync.auto_sync_agent_setup;
        cfg.auto_publish_lite_branches = self.sync.auto_publish_lite_branches;
        cfg.setup_merge_branch = self.sync.setup_merge_branch.clone();

        prefs.show_sidebar = self.general.show_sidebar;
        prefs.show_inspector = self.general.show_inspector;
        prefs.show_mode_tips = self.general.show_mode_tips;
        prefs.notify_system = self.general.notify_system;
        prefs.config_repo = self.general.config_repo.clone();
        prefs.config_branch = if self.general.config_branch.trim().is_empty() {
            acrux::orbit::config_host::DEFAULT_BRANCH.to_owned()
        } else {
            self.general.config_branch.clone()
        };
        prefs.per_agent_colors = self.look.per_agent_colors;
        prefs.expand_tools_by_default = self.conversation.expand_tools_by_default;
        prefs.subagent_visibility = self.conversation.subagent_visibility;
        prefs.files_fold_default = self.conversation.files_fold_default;
        prefs.shortcuts = self.shortcuts.clone();

        crate::theme::set_per_agent_colors(prefs.per_agent_colors);
        acrux::orbit::notify::set_system_enabled(prefs.notify_system);
    }

    /// Load `meissa.toml` (or `--config`), creating a richly commented starter file on first run.
    pub fn load_or_init(
        custom_path: Option<&Path>,
        demo: bool,
        base_cfg: &AppConfig,
        base_prefs: &Prefs,
    ) -> LoadedConfig {
        let path = custom_path
            .map(Path::to_path_buf)
            .unwrap_or_else(Self::default_path);
        let fallback = Self::from_shared(base_cfg, base_prefs);
        if demo && custom_path.is_none() {
            return LoadedConfig {
                config: fallback,
                path,
                custom_path: false,
                warning: None,
                created: false,
            };
        }
        match std::fs::read_to_string(&path) {
            Ok(raw) => match parse_with_fallback(&raw, &fallback) {
                Ok(config) => LoadedConfig {
                    config,
                    path,
                    custom_path: custom_path.is_some(),
                    warning: None,
                    created: false,
                },
                Err(err) => LoadedConfig {
                    config: fallback,
                    path: path.clone(),
                    custom_path: custom_path.is_some(),
                    warning: Some(format!("{} parse error: {err}", display_path(&path))),
                    created: false,
                },
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if custom_path.is_some() {
                    LoadedConfig {
                        config: fallback,
                        path: path.clone(),
                        custom_path: true,
                        warning: Some(format!("Config file not found: {}", display_path(&path))),
                        created: false,
                    }
                } else {
                    let created = fallback.save(&path).is_ok();
                    LoadedConfig {
                        config: fallback,
                        path,
                        custom_path: false,
                        warning: None,
                        created,
                    }
                }
            }
            Err(e) => LoadedConfig {
                config: fallback,
                path: path.clone(),
                custom_path: custom_path.is_some(),
                warning: Some(format!("Could not read {}: {e}", display_path(&path))),
                created: false,
            },
        }
    }

    /// Re-read `path` from disk without overwriting it on error.
    pub fn reload(path: &Path, fallback: &MeissaConfig) -> Result<Self, String> {
        let raw = std::fs::read_to_string(path)
            .map_err(|e| format!("Could not read {}: {e}", display_path(path)))?;
        parse_with_fallback(&raw, fallback)
            .map_err(|e| format!("{} parse error: {e}", display_path(path)))
    }

    /// Write this config as clean, human-editable TOML with inline docs for every setting.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
        }
        let text = self.render_commented();
        std::fs::write(path, text)
            .map_err(|e| format!("Could not write {}: {e}", display_path(path)))
    }

    /// Render a complete, valid, richly commented `meissa.toml` listing every available key
    /// and its allowed values.
    pub fn render_commented(&self) -> String {
        let mut out = String::with_capacity(4096);
        out.push_str("# Meissa configuration (human-editable, Meissa-only preferences)\n");
        out.push_str("# Only settings that work in Meissa's single-screen TUI live here.\n");
        out.push_str("# Shared agent state also syncs with config.toml (and peers stay in prefs.toml).\n");
        out.push_str("# Reload live inside Meissa with `/reload-config` or Settings > Config.\n");
        out.push_str("# Print every setting with `meissa --dump-config`.\n\n");

        out.push_str("[general]\n");
        let _ = writeln!(out, "# Show left sidebar on startup (true | false)");
        let _ = writeln!(out, "show_sidebar = {}", self.general.show_sidebar);
        let _ = writeln!(out, "# Show right inspector on startup (true | false)");
        let _ = writeln!(out, "show_inspector = {}", self.general.show_inspector);
        let _ = writeln!(out, "# Keep mode-switch guide visible while in Composer mode (true | false)");
        let _ = writeln!(out, "show_mode_tips = {}", self.general.show_mode_tips);
        let _ = writeln!(out, "# Remember each agent's last selected mode across restarts (true | false)");
        let _ = writeln!(out, "persist_agent_mode = {}", self.general.persist_agent_mode);
        let _ = writeln!(out, "# Desktop notifications on finished turns and approvals (true | false)");
        let _ = writeln!(out, "notify_system = {}", self.general.notify_system);
        let _ = writeln!(out, "# Optional Git repository URL for hosted config (\"\" = setup repo)");
        let _ = writeln!(out, "config_repo = {}", toml_str(&self.general.config_repo));
        let _ = writeln!(out, "# Git branch for hosted config (default: \"acrux-config\")");
        let _ = writeln!(out, "config_branch = {}\n", toml_str(&self.general.config_branch));

        out.push_str("[look]\n");
        let _ = writeln!(
            out,
            "# Colour theme: \"dark\" (\"orbit\") | \"black-hole\" | \"slate\" | \"light\" (\"starlight\") | \"aurora-light\" | \"paper\" | \"custom\""
        );
        let _ = writeln!(out, "theme = {}", toml_str(theme_toml_name(self.look.theme)));
        let _ = writeln!(out, "# Tint UI accents with the active agent's colours (true | false)");
        let _ = writeln!(out, "per_agent_colors = {}\n", self.look.per_agent_colors);

        out.push_str("[conversation]\n");
        let _ = writeln!(out, "# Expand skills & tools summary under replies by default (true | false)");
        let _ = writeln!(out, "expand_tools_by_default = {}", self.conversation.expand_tools_by_default);
        let _ = writeln!(out, "# Sub-agent rows shown: \"active-only\" | \"active-or-idle\" | \"collapsed\"");
        let _ = writeln!(
            out,
            "subagent_visibility = {}",
            toml_str(subagent_toml_name(self.conversation.subagent_visibility))
        );
        let _ = writeln!(
            out,
            "# Modified/touched file list: \"collapsed-changed-only\" | \"collapsed\" | \"changed-only\" | \"expanded\""
        );
        let _ = writeln!(
            out,
            "files_fold_default = {}",
            toml_str(files_fold_toml_name(self.conversation.files_fold_default))
        );
        let _ = writeln!(out, "# Ask the model for a short title on the first turn (true | false)");
        let _ = writeln!(out, "auto_title = {}", self.conversation.auto_title);
        let _ = writeln!(out, "# Custom prompt for auto-generated titles (\"\" = built-in default)");
        let _ = writeln!(out, "title_prompt = {}\n", toml_str(&self.conversation.title_prompt));

        out.push_str("[agents]\n");
        let _ = writeln!(out, "# Default agent: \"agy\" | \"claude\" | \"codex\" | \"kimi\" | \"local\"");
        let _ = writeln!(out, "default_backend = {}", toml_str(self.agents.default_backend.short_label()));
        let _ = writeln!(out, "# Global reasoning effort: \"Low\" | \"Medium\" | \"High\" | \"XHigh\" | \"Max\"");
        let _ = writeln!(out, "default_effort = {}", toml_str(&normalize_effort(&self.agents.default_effort)));
        let _ = writeln!(out, "# Ollama server address for Local LLM (default: \"127.0.0.1:11434\")");
        let _ = writeln!(out, "ollama_url = {}", toml_str(&self.agents.ollama_url));
        let _ = writeln!(out, "# Token usage budgets (integers >= 100000)");
        let _ = writeln!(out, "agy_5h_cap = {}", self.agents.agy_5h_cap);
        let _ = writeln!(out, "agy_7d_cap = {}", self.agents.agy_7d_cap);
        let _ = writeln!(out, "claude_5h_cap = {}", self.agents.claude_5h_cap);
        let _ = writeln!(out, "claude_7d_cap = {}\n", self.agents.claude_7d_cap);

        out.push_str("[agents.default_models]\n");
        out.push_str("# Per-agent default model ID (keys: agy, claude, codex, kimi, local; omit = agent default)\n");
        if self.agents.default_models.is_empty() {
            out.push_str("# claude = \"claude-sonnet-4-6\"\n");
        } else {
            for (k, v) in &self.agents.default_models {
                let _ = writeln!(out, "{} = {}", toml_key(k), toml_str(v));
            }
        }
        out.push('\n');

        out.push_str("[agents.startup_modes]\n");
        out.push_str("# Per-agent startup mode override (keys: agy, claude, codex, kimi, local; omit = usual mode)\n");
        if self.agents.startup_modes.is_empty() {
            out.push_str("# claude = \"plan\"\n");
        } else {
            for (k, v) in &self.agents.startup_modes {
                let _ = writeln!(out, "{} = {}", toml_key(k), toml_str(v));
            }
        }
        out.push('\n');

        out.push_str("[agents.model_efforts]\n");
        out.push_str("# Per-model effort overrides (\"<model-id>\" = \"Low\" | \"Medium\" | \"High\" | \"XHigh\" | \"Max\")\n");
        if self.agents.model_efforts.is_empty() {
            out.push_str("# \"claude-opus-4-6\" = \"High\"\n");
        } else {
            for (k, v) in &self.agents.model_efforts {
                let _ = writeln!(out, "{} = {}", toml_key(k), toml_str(v));
            }
        }
        out.push('\n');

        out.push_str("[sync]\n");
        let _ = writeln!(out, "# Auto-sync cloud conversations (true | false)");
        let _ = writeln!(out, "auto_sync_cloud = {}", self.sync.auto_sync_cloud);
        let _ = writeln!(out, "# Cloud conversations Git repo URL (\"\" = disabled)");
        let _ = writeln!(out, "cloud_repo_url = {}", toml_str(&self.sync.cloud_repo_url));
        let _ = writeln!(out, "# Cloud conversations Git branch (default: \"main\")");
        let _ = writeln!(out, "cloud_branch = {}", toml_str(&self.sync.cloud_branch));
        let _ = writeln!(out, "# Optional local checkout folder override for cloud conversations");
        let _ = writeln!(out, "cloud_local_path = {}", toml_str(&self.sync.cloud_local_path));
        let _ = writeln!(out, "# Base agent for config sync: \"claude\" | \"gemini\" | \"codex\"");
        let _ = writeln!(out, "setup_base_agent = {}", toml_str(setup_agent_toml_name(self.sync.setup_base_agent)));
        let _ = writeln!(out, "# Setup Git repo URL (\"\" = auto from base agent origin)");
        let _ = writeln!(out, "setup_repo_url = {}", toml_str(&self.sync.setup_repo_url));
        let _ = writeln!(out, "# Include ~/.claude in config sync (true | false) and its branch");
        let _ = writeln!(out, "sync_claude = {}", self.sync.sync_claude);
        let _ = writeln!(out, "claude_branch = {}", toml_str(&self.sync.claude_branch));
        let _ = writeln!(out, "# Include ~/.gemini in config sync (true | false) and its branch");
        let _ = writeln!(out, "sync_gemini = {}", self.sync.sync_gemini);
        let _ = writeln!(out, "gemini_branch = {}", toml_str(&self.sync.gemini_branch));
        let _ = writeln!(out, "# Include ~/.codex in config sync (true | false) and its branch");
        let _ = writeln!(out, "sync_codex = {}", self.sync.sync_codex);
        let _ = writeln!(out, "codex_branch = {}", toml_str(&self.sync.codex_branch));
        let _ = writeln!(out, "# Auto-sync enabled agent setup folders (true | false)");
        let _ = writeln!(out, "auto_sync_agent_setup = {}", self.sync.auto_sync_agent_setup);
        let _ = writeln!(out, "# Maintain stripped portable lite branches (true | false)");
        let _ = writeln!(out, "auto_publish_lite_branches = {}", self.sync.auto_publish_lite_branches);
        let _ = writeln!(out, "# Optional extra branch merged during config sync");
        let _ = writeln!(out, "setup_merge_branch = {}\n", toml_str(&self.sync.setup_merge_branch));

        out.push_str("[shortcuts]\n");
        out.push_str("# Rebind any Meissa shortcut: \"OriginalKey\" = \"CustomKey\" (shown in F1 Keys & mode guide)\n");
        if self.shortcuts.is_empty() {
            out.push_str("# \"Ctrl+T\" = \"F8\"\n");
            out.push_str("# \"Ctrl+B\" = \"Alt+B\"\n");
        } else {
            for (k, v) in &self.shortcuts {
                let _ = writeln!(out, "{} = {}", toml_key(k), toml_str(v));
            }
        }
        out
    }

    /// Current value of a key from [`CONFIG_SPEC`], formatted for Settings > Config.
    pub fn current_value(&self, section: &str, key: &str) -> String {
        match (section, key) {
            ("general", "show_sidebar") => self.general.show_sidebar.to_string(),
            ("general", "show_inspector") => self.general.show_inspector.to_string(),
            ("general", "show_mode_tips") => self.general.show_mode_tips.to_string(),
            ("general", "persist_agent_mode") => self.general.persist_agent_mode.to_string(),
            ("general", "notify_system") => self.general.notify_system.to_string(),
            ("general", "config_repo") => show_str(&self.general.config_repo),
            ("general", "config_branch") => show_str(&self.general.config_branch),
            ("look", "theme") => theme_toml_name(self.look.theme).to_owned(),
            ("look", "per_agent_colors") => self.look.per_agent_colors.to_string(),
            ("conversation", "expand_tools_by_default") => self.conversation.expand_tools_by_default.to_string(),
            ("conversation", "subagent_visibility") => subagent_toml_name(self.conversation.subagent_visibility).to_owned(),
            ("conversation", "files_fold_default") => files_fold_toml_name(self.conversation.files_fold_default).to_owned(),
            ("conversation", "auto_title") => self.conversation.auto_title.to_string(),
            ("conversation", "title_prompt") => show_str(&self.conversation.title_prompt),
            ("agents", "default_backend") => self.agents.default_backend.short_label().to_owned(),
            ("agents", "default_effort") => normalize_effort(&self.agents.default_effort),
            ("agents", "ollama_url") => self.agents.ollama_url.clone(),
            ("agents", "agy_5h_cap") => self.agents.agy_5h_cap.to_string(),
            ("agents", "agy_7d_cap") => self.agents.agy_7d_cap.to_string(),
            ("agents", "claude_5h_cap") => self.agents.claude_5h_cap.to_string(),
            ("agents", "claude_7d_cap") => self.agents.claude_7d_cap.to_string(),
            ("agents.default_models", _) => format_map(&self.agents.default_models),
            ("agents.startup_modes", _) => format_map(&self.agents.startup_modes),
            ("agents.model_efforts", _) => format_map(&self.agents.model_efforts),
            ("sync", "auto_sync_cloud") => self.sync.auto_sync_cloud.to_string(),
            ("sync", "cloud_repo_url") => show_str(&self.sync.cloud_repo_url),
            ("sync", "cloud_branch") => show_str(&self.sync.cloud_branch),
            ("sync", "cloud_local_path") => show_str(&self.sync.cloud_local_path),
            ("sync", "setup_base_agent") => setup_agent_toml_name(self.sync.setup_base_agent).to_owned(),
            ("sync", "setup_repo_url") => show_str(&self.sync.setup_repo_url),
            ("sync", "sync_claude") => self.sync.sync_claude.to_string(),
            ("sync", "claude_branch") => show_str(&self.sync.claude_branch),
            ("sync", "sync_gemini") => self.sync.sync_gemini.to_string(),
            ("sync", "gemini_branch") => show_str(&self.sync.gemini_branch),
            ("sync", "sync_codex") => self.sync.sync_codex.to_string(),
            ("sync", "codex_branch") => show_str(&self.sync.codex_branch),
            ("sync", "auto_sync_agent_setup") => self.sync.auto_sync_agent_setup.to_string(),
            ("sync", "auto_publish_lite_branches") => self.sync.auto_publish_lite_branches.to_string(),
            ("sync", "setup_merge_branch") => show_str(&self.sync.setup_merge_branch),
            ("shortcuts", _) => format_map(&self.shortcuts),
            _ => String::new(),
        }
    }
}

/// Register Meissa's runtime identity and `MEISSA_CAPABILITIES.md` with Acrux's engine so every
/// AI running inside Meissa knows it is in Meissa (not desktop Acrux), knows its single-screen
/// panes/modes/commands, and knows the exact `meissa.toml` path and every available config value.
pub fn register_ai_runtime(config_path: &Path) {
    acrux::orbit::runtime_env::set_host_runtime(acrux::orbit::runtime_env::HostRuntime {
        capabilities_filename: CAPABILITIES_FILE_NAME.to_owned(),
        capabilities_md: capabilities_markdown(config_path),
        note_template: runtime_note_template(config_path),
    });
}

/// Concise `[Meissa runtime]` note injected once on fresh sessions (with `{capabilities_path}`
/// filled in by `acrux::orbit::runtime_env::runtime_note()`).
pub fn runtime_note_template(config_path: &Path) -> String {
    let cfg_path = config_path.display();
    format!(
        "[Meissa runtime] You are running inside Meissa (Acrux's lightweight single-screen terminal TUI: Sidebar, Conversation, Composer, Inspector — no tab strip or desktop editor/files/terminal/usage/app tabs). Meissa intercepts these client commands: /cd <path>, /workspace, /new, /continue, /resume, /session [number|title|id], /clear, /halt, /theme, /backend, /model, /mode, /effort, /composer-mode, /conversation-mode, /sidebar-mode, /inspector-mode, /settings [tab], /config, /config-help, /reload-config, /keys, /setup, /cloud, /sync, /remote, /reconnect, /pause, /rollover. Meissa's human-editable config file is {cfg_path} (only Meissa-applicable preferences live there; reload live with /reload-config or r in Settings > Config; list all values with /config-help or `meissa --dump-config`). For full Meissa capabilities, modes, and every available meissa.toml config key and value, read {{capabilities_path}}."
    )
}

/// Full Markdown capabilities & configuration reference materialized as `MEISSA_CAPABILITIES.md`
/// in Acrux's state directory so agents can read every valid `meissa.toml` option on demand.
pub fn capabilities_markdown(config_path: &Path) -> String {
    let cfg_path = config_path.display();
    let cfg_dir = acrux::config_dir()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "~/.config/acrux-ai".to_owned());
    let mut out = String::with_capacity(6144);
    let _ = writeln!(out, "# Meissa Agent Capabilities & Configuration Reference\n");
    let _ = writeln!(
        out,
        "You are running inside **Meissa** (`meissa`), Acrux's lightweight terminal sibling (ratatui TUI) running Acrux's engine (`agy`, `claude`, `codex`, `kimi`, local models).\n"
    );
    let _ = writeln!(out, "## Single-Screen Layout & Modes\n");
    let _ = writeln!(
        out,
        "Meissa has **one screen** with four panes — **Sidebar**, **Conversation**, **Composer**, and **Inspector** — plus modal sheets (`Settings`, `Links`, `Setup`, `Palette`, `Keys`). It does **not** have a tab strip or Acrux's desktop-only Editor, Files, Terminal, Usage, or App tabs.\n"
    );
    let _ = writeln!(out, "- **Composer mode** (`Ctrl+L` / `Ctrl+Shift+Space` / `/composer-mode`): type prompts, `Enter` sends, `Shift+Enter` newline, `Esc` stops turn or enters Conversation mode.");
    let _ = writeln!(out, "- **Conversation mode** (`Ctrl+Shift+M` / `/conversation-mode`): scroll (`↑↓`/`jk`/`g`/`G`), select tools (`[`/`]`), fold/unfold (`←→`/`hl`/`o`), toggle thinking (`t`), copy (`c`), answer permissions (`y`/`a`/`n`), `i`/`Esc` returns to Composer.");
    let _ = writeln!(out, "- **Sidebar mode** (`Ctrl+B` / `/sidebar-mode`): jump sections (`1`–`6`), switch sections (`←→`/`hl`/`Tab`), activate (`Enter`), new session (`n`), sync (`s`), cloud save (`c`).");
    let _ = writeln!(out, "- **Inspector mode** (`Ctrl+I` / `/inspector-mode`): switch between Active sessions and Tools (`1`/`2`/`←→`/`hl`/`Tab`), select/toggle (`Enter`/`Space`), new/close active session (`n`/`x`), refresh usage limits (`r`).");
    let _ = writeln!(out, "- **Settings mode** (`Ctrl+,` / `/settings [general|look|conversation|agents|sync|config|about]`): tabbed preferences sheet; press `r` to reload `meissa.toml`.\n");

    let _ = writeln!(out, "## Client Slash Commands\n");
    let _ = writeln!(out, "Meissa intercepts these commands before they reach the agent:\n");
    let _ = writeln!(out, "- **Workspace & sessions**: `/cd <path>`, `/workspace`, `/new`, `/continue`, `/resume [id]`, `/session [number|title|id]` (go to an open or saved session; number = row in Inspector → Active sessions), `/clear`, `/halt`, `/pause`, `/rollover`");
    let _ = writeln!(out, "- **Agent & model**: `/backend`, `/model`, `/mode`, `/effort`, `/setup`");
    let _ = writeln!(out, "- **Modes**: `/composer-mode`, `/conversation-mode`, `/sidebar-mode`, `/inspector-mode`");
    let _ = writeln!(out, "- **Config & UI**: `/settings [tab]`, `/config`, `/config-help`, `/reload-config`, `/theme`, `/keys`");
    let _ = writeln!(out, "- **Cloud, sync & phone link**: `/cloud`, `/sync`, `/remote`, `/connect`, `/reconnect`\n");

    let _ = writeln!(out, "## Configuration (`meissa.toml`)\n");
    let _ = writeln!(out, "- **Active Meissa config file**: `{cfg_path}`");
    let _ = writeln!(out, "- **Shared Acrux folder**: `{cfg_dir}` (`config.toml` for shared engine defaults, `prefs.toml` for Acrux prefs and linked peers, `custom-theme.toml` when `theme = \"custom\"`).");
    let _ = writeln!(out, "- `meissa.toml` is intended for **human editing** and contains **only** preferences that work in Meissa (no Acrux desktop-only options).");
    let _ = writeln!(out, "- **Apply edits live**: after editing `{cfg_path}`, run `/reload-config` or press `r` in Settings (`Ctrl+,`).");
    let _ = writeln!(out, "- **Inspect options**: run `/config-help` (opens `Settings > Config`) or `meissa --dump-config` in a shell. Pass `meissa --config <path>` to use another file.\n");

    let _ = writeln!(out, "### All Available `meissa.toml` Keys & Values\n");
    let _ = writeln!(out, "| Section | Key | Allowed values | Default | Description |");
    let _ = writeln!(out, "|---|---|---|---|---|");
    for entry in CONFIG_SPEC {
        let vals = entry.values.replace('|', "\\|");
        let _ = writeln!(
            out,
            "| `[{}]` | `{}` | {} | `{}` | {} |",
            entry.section, entry.key, vals, entry.default, entry.summary
        );
    }
    out
}

/// Shorten `$HOME` to `~` so paths stay compact in headers, footers, and the home screen.
pub fn display_path(path: &Path) -> String {
    if let Some(home) = dirs::home_dir()
        && let Ok(rel) = path.strip_prefix(&home)
    {
        return format!("~/{}", rel.display());
    }
    path.display().to_string()
}

/// Merge parsed TOML over `fallback` so partial `meissa.toml` files inherit unspecified keys
/// from `config.toml` / `prefs.toml` instead of resetting them to hard-coded defaults.
fn parse_with_fallback(raw: &str, fallback: &MeissaConfig) -> Result<MeissaConfig, String> {
    let mut base = toml::Value::try_from(fallback).map_err(|e| e.to_string())?;
    let overlay: toml::Value = toml::from_str(raw).map_err(|e| e.to_string())?;
    merge_toml(&mut base, overlay);
    base.try_into().map_err(|e: toml::de::Error| e.to_string())
}

fn merge_toml(base: &mut toml::Value, overlay: toml::Value) {
    match (base, overlay) {
        (toml::Value::Table(dst), toml::Value::Table(src)) => {
            for (k, v) in src {
                match dst.get_mut(&k) {
                    Some(existing) if existing.is_table() && v.is_table() => merge_toml(existing, v),
                    _ => {
                        dst.insert(k, v);
                    }
                }
            }
        }
        (dst, src) => *dst = src,
    }
}

fn deserialize_theme<'de, D>(de: D) -> Result<ThemeMode, D::Error>
where
    D: Deserializer<'de>,
{
    let raw = String::deserialize(de)?;
    ThemeMode::parse(raw.trim()).ok_or_else(|| {
        serde::de::Error::custom(format!(
            "unknown theme {:?} (expected: dark, black-hole, slate, light, aurora-light, paper, custom)",
            raw
        ))
    })
}

fn deserialize_backend<'de, D>(de: D) -> Result<BackendKind, D::Error>
where
    D: Deserializer<'de>,
{
    let raw = String::deserialize(de)?;
    BackendKind::parse(raw.trim()).ok_or_else(|| {
        serde::de::Error::custom(format!(
            "unknown backend {:?} (expected: agy, claude, codex, kimi, local)",
            raw
        ))
    })
}

fn normalize_effort(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "low" => "Low".to_owned(),
        "high" => "High".to_owned(),
        "xhigh" | "x-high" => "XHigh".to_owned(),
        "max" => "Max".to_owned(),
        _ => "Medium".to_owned(),
    }
}

pub fn theme_toml_name(mode: ThemeMode) -> &'static str {
    match mode {
        ThemeMode::Dark => "dark",
        ThemeMode::BlackHole => "black-hole",
        ThemeMode::Slate => "slate",
        ThemeMode::Light => "light",
        ThemeMode::LightColor => "aurora-light",
        ThemeMode::Laptop => "paper",
        ThemeMode::Custom => "custom",
    }
}

fn subagent_toml_name(v: SubagentVisibility) -> &'static str {
    match v {
        SubagentVisibility::ActiveOnly => "active-only",
        SubagentVisibility::ActiveOrIdle => "active-or-idle",
        SubagentVisibility::Collapsed => "collapsed",
    }
}

fn files_fold_toml_name(v: FilesFoldMode) -> &'static str {
    match v {
        FilesFoldMode::CollapsedChangedOnly => "collapsed-changed-only",
        FilesFoldMode::Collapsed => "collapsed",
        FilesFoldMode::ChangedOnly => "changed-only",
        FilesFoldMode::Expanded => "expanded",
    }
}

fn setup_agent_toml_name(a: SetupAgent) -> &'static str {
    match a {
        SetupAgent::Claude => "claude",
        SetupAgent::Gemini => "gemini",
        SetupAgent::Codex => "codex",
    }
}

fn toml_str(s: &str) -> String {
    toml::Value::String(s.to_owned()).to_string()
}

fn toml_key(k: &str) -> String {
    if !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        k.to_owned()
    } else {
        toml_str(k)
    }
}

fn show_str(s: &str) -> String {
    if s.trim().is_empty() { "\"\"".to_owned() } else { s.to_owned() }
}

fn format_map(m: &BTreeMap<String, String>) -> String {
    if m.is_empty() {
        "(none)".to_owned()
    } else {
        format!("{} set", m.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commented_config_round_trips_and_covers_every_spec_key() {
        let mut cfg = MeissaConfig::default();
        cfg.general.show_sidebar = false;
        cfg.look.theme = ThemeMode::Laptop;
        cfg.look.per_agent_colors = false;
        cfg.conversation.expand_tools_by_default = true;
        cfg.conversation.subagent_visibility = SubagentVisibility::ActiveOnly;
        cfg.conversation.files_fold_default = FilesFoldMode::Expanded;
        cfg.conversation.auto_title = false;
        cfg.conversation.title_prompt = "Short 3-word title".into();
        cfg.agents.default_backend = BackendKind::Claude;
        cfg.agents.default_effort = "High".into();
        cfg.agents.default_models.insert("claude".into(), "claude-sonnet-4-6".into());
        cfg.agents.startup_modes.insert("claude".into(), "plan".into());
        cfg.agents.model_efforts.insert("claude-opus-4-6".into(), "Max".into());
        cfg.shortcuts.insert("Ctrl+T".into(), "F8".into());

        let text = cfg.render_commented();
        for entry in CONFIG_SPEC {
            assert!(
                text.contains(&format!("[{}]", entry.section)),
                "missing section [{}] in rendered meissa.toml",
                entry.section
            );
            if !entry.key.starts_with('<') {
                assert!(
                    text.contains(&format!("{} =", entry.key)),
                    "missing key {} in rendered meissa.toml",
                    entry.key
                );
            }
        }

        let parsed: MeissaConfig = toml::from_str(&text).expect("rendered meissa.toml must parse");
        assert_eq!(parsed, cfg);
    }

    #[test]
    fn partial_meissa_toml_overlays_shared_defaults_and_applies_all_fields() {
        let mut shared_cfg = AppConfig {
            ollama_url: "10.0.0.5:11434".into(),
            ..Default::default()
        };
        let mut shared_prefs = Prefs::demo();

        let partial = r#"
[general]
show_inspector = false
show_mode_tips = false

[look]
theme = "paper"
per_agent_colors = false

[conversation]
files_fold_default = "expanded"
auto_title = false

[agents]
default_backend = "kimi"
default_effort = "high"

[shortcuts]
"Ctrl+T" = "F8"
"#;
        let base = MeissaConfig::from_shared(&shared_cfg, &shared_prefs);
        let parsed = parse_with_fallback(partial, &base).unwrap();
        parsed.apply_to(&mut shared_cfg, &mut shared_prefs);

        assert!(!shared_cfg.show_inspector);
        assert!(!shared_prefs.show_mode_tips);
        assert_eq!(shared_cfg.theme_mode, ThemeMode::Laptop);
        assert!(!shared_prefs.per_agent_colors);
        assert_eq!(shared_prefs.files_fold_default, FilesFoldMode::Expanded);
        assert!(!shared_cfg.auto_title);
        assert_eq!(shared_cfg.backend, BackendKind::Kimi);
        assert_eq!(shared_cfg.effort, "High");
        // Unspecified fields keep their inherited shared values.
        assert_eq!(shared_cfg.ollama_url, "10.0.0.5:11434");
        assert_eq!(shared_prefs.shortcuts.get("Ctrl+T").map(String::as_str), Some("F8"));
    }

    #[test]
    fn invalid_theme_produces_helpful_error() {
        let bad = "[look]\ntheme = \"neon-invalid\"\n";
        let err = parse_with_fallback(bad, &MeissaConfig::default()).unwrap_err();
        assert!(err.contains("unknown theme"), "unexpected error: {err}");
    }

    #[test]
    fn ai_runtime_note_and_capabilities_cover_meissa_and_every_config_key() {
        let path = Path::new("/tmp/custom-meissa.toml");
        let note = runtime_note_template(path);
        assert!(note.starts_with("[Meissa runtime]"));
        assert!(note.contains("/tmp/custom-meissa.toml"));
        assert!(note.contains("/reload-config"));
        assert!(note.contains("/config-help"));
        assert!(note.contains("{capabilities_path}"));

        let md = capabilities_markdown(path);
        assert!(md.contains("Meissa"));
        assert!(md.contains("/tmp/custom-meissa.toml"));
        for entry in CONFIG_SPEC {
            assert!(
                md.contains(&format!("`[{}]`", entry.section)) && md.contains(&format!("`{}`", entry.key)),
                "missing [{}].{} in MEISSA_CAPABILITIES.md",
                entry.section,
                entry.key
            );
        }
    }
}
