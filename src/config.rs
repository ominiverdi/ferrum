use crate::{atomic_file, ui_colors::ColorPalette};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize, Serializer};
use std::{
    collections::BTreeMap,
    collections::BTreeSet,
    env, fmt, fs,
    path::{Path, PathBuf},
};
use toml_edit::{DocumentMut, InlineTable, Item, Table, Value, value};

pub const OPENAI_CODEX_PROVIDER_NAME: &str = "openai-codex";
pub(crate) const MAX_LOGIN_MODEL_BYTES: usize = 256;
const MAX_INLINE_API_KEY_BYTES: usize = 16 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub model: String,
    pub provider_model: String,
    pub provider_name: String,
    pub provider: ProviderConfig,
    pub providers: BTreeMap<String, ProviderDefinition>,
    pub models: BTreeMap<String, ModelDefinition>,
    pub offline: bool,
    #[serde(skip)]
    pub provider_is_implicit_fake: bool,
    pub max_context_tokens: usize,
    pub base_max_context_tokens: usize,
    pub max_tool_rounds: usize,
    pub thinking: ThinkingLevel,
    #[serde(default)]
    pub perf_enabled: bool,
    pub mcp_enabled: bool,
    pub mcp_server_allow: Option<Vec<String>>,
    pub color_mode: ColorMode,
    pub colors: ColorPalette,
    pub diff_mode: DiffMode,
    #[serde(default)]
    pub markdown: MarkdownMode,
    pub safety: SafetyLevel,
    pub tools_allow: Option<Vec<String>>,
    pub tools_deny: Vec<String>,
    pub readable_roots: Option<Vec<PathBuf>>,
    pub writable_roots: Vec<PathBuf>,
    pub allow_external_global_skill_symlinks: bool,
    pub inherit_global_skills: bool,
    pub skills_allow: Option<Vec<String>>,
    pub skills_deny: Vec<String>,
    pub tool_selection: Option<ToolSelection>,
    pub mcp_servers: Vec<McpServerConfig>,
    pub mcp_server_deny: Vec<String>,
    pub project_config_path: Option<PathBuf>,
    pub project_safety_floor: Option<SafetyLevel>,
    pub project_mcp_disabled: bool,
    pub project_mcp_allow: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToolSelection {
    None,
    List(Vec<String>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerConfig {
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: Vec<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThinkingLevel {
    Off,
    Minimal,
    Low,
    Medium,
    High,
    Xhigh,
    Max,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorMode {
    Auto,
    On,
    Off,
}

impl ColorMode {
    pub fn parse(value: &str) -> Result<Self> {
        match value {
            "auto" => Ok(Self::Auto),
            "on" => Ok(Self::On),
            "off" => Ok(Self::Off),
            other => anyhow::bail!("unsupported color mode: {other}"),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::On => "on",
            Self::Off => "off",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffMode {
    Unified,
    Compact,
    Full,
    Words,
    SideBySide,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkdownMode {
    #[default]
    Off,
    Auto,
}

impl MarkdownMode {
    pub fn parse(value: &str) -> Result<Self> {
        match value {
            "auto" => Ok(Self::Auto),
            "off" => Ok(Self::Off),
            other => {
                anyhow::bail!("unsupported markdown mode: {other}; expected auto or off")
            }
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Off => "off",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SafetyLevel {
    Low,
    Medium,
    High,
}

impl SafetyLevel {
    pub fn parse(value: &str) -> Result<Self> {
        match value {
            "low" => Ok(Self::Low),
            "medium" | "med" => Ok(Self::Medium),
            "high" => Ok(Self::High),
            other => {
                anyhow::bail!("unsupported safety level: {other}; expected low, medium, or high")
            }
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }
}

impl DiffMode {
    pub fn parse(value: &str) -> Result<Self> {
        match value {
            "unified" => Ok(Self::Unified),
            "compact" => Ok(Self::Compact),
            "full" => Ok(Self::Full),
            "words" | "word" => Ok(Self::Words),
            "side_by_side" | "side-by-side" | "side" | "split" => Ok(Self::SideBySide),
            other => anyhow::bail!("unsupported diff mode: {other}"),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unified => "unified",
            Self::Compact => "compact",
            Self::Full => "full",
            Self::Words => "words",
            Self::SideBySide => "side_by_side",
        }
    }
}

impl ThinkingLevel {
    pub fn parse(value: &str) -> Result<Self> {
        match value {
            "off" => Ok(Self::Off),
            "minimal" => Ok(Self::Minimal),
            "low" => Ok(Self::Low),
            "medium" => Ok(Self::Medium),
            "high" => Ok(Self::High),
            "xhigh" => Ok(Self::Xhigh),
            "max" => Ok(Self::Max),
            other => anyhow::bail!("unsupported thinking level: {other}"),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Minimal => "minimal",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Xhigh => "xhigh",
            Self::Max => "max",
        }
    }
}

#[derive(Clone, Deserialize)]
#[serde(transparent)]
pub struct SecretString(String);

impl SecretString {
    pub(crate) fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SecretString {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("[REDACTED]")
    }
}

impl Serialize for SecretString {
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str("[REDACTED]")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ApiKeySource {
    Environment(String),
    Inline(SecretString),
}

impl ApiKeySource {
    pub(crate) fn resolve(&self) -> Result<String> {
        match self {
            Self::Environment(name) => env::var(name).with_context(|| format!("{name} is not set")),
            Self::Inline(value) => Ok(value.expose().to_string()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ProviderConfig {
    Fake,
    OpenAiCompat {
        api_key: Option<ApiKeySource>,
        base_url: String,
        streaming: bool,
        stream_usage: bool,
        #[serde(default)]
        timeout_seconds: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        routing: Option<serde_json::Value>,
    },
    OpenAiCodex {
        base_url: String,
        auth_path: PathBuf,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderDefinition {
    #[serde(rename = "type")]
    pub kind: String,
    pub base_url: Option<String>,
    pub api_key_env: Option<String>,
    pub api_key: Option<SecretString>,
    pub default_model: Option<String>,
    pub streaming: Option<bool>,
    pub stream_usage: Option<bool>,
    pub timeout_seconds: Option<u64>,
    #[serde(default)]
    pub allow_insecure_http: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub routing: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelDefinition {
    pub provider: Option<String>,
    pub actual_model: Option<String>,
    pub max_context_tokens: Option<usize>,
    pub supports_images: Option<bool>,
}

#[derive(Debug, Deserialize, Default)]
struct FileConfig {
    model: Option<String>,
    provider: Option<String>,
    max_context_tokens: Option<usize>,
    max_tool_rounds: Option<usize>,
    thinking: Option<String>,
    perf_enabled: Option<bool>,
    mcp_enabled: Option<bool>,
    color: Option<String>,
    diff_mode: Option<String>,
    markdown: Option<String>,
    safety: Option<String>,
    skills: Option<FileSkillsConfig>,
    tools: Option<FileToolsConfig>,
    mcp: Option<FileMcpConfig>,
    #[serde(default)]
    providers: BTreeMap<String, ProviderDefinition>,
    #[serde(default)]
    models: BTreeMap<String, ModelDefinition>,
}

#[derive(Debug, Deserialize, Default)]
struct FileSkillsConfig {
    #[serde(default)]
    allow_external_global_symlinks: bool,
}

#[derive(Debug, Deserialize, Default)]
struct FileToolsConfig {
    allow: Option<Vec<String>>,
    #[serde(default)]
    deny: Vec<String>,
    readable_roots: Option<Vec<PathBuf>>,
    #[serde(default = "default_writable_roots")]
    writable_roots: Vec<PathBuf>,
}

fn default_writable_roots() -> Vec<PathBuf> {
    vec![PathBuf::from(".")]
}

#[derive(Debug, Deserialize, Default)]
struct FileMcpConfig {
    #[serde(default)]
    servers: Vec<McpServerConfig>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct ProjectConfig {
    safety: Option<String>,
    max_tool_rounds: Option<usize>,
    tools: Option<ProjectToolsConfig>,
    skills: Option<ProjectSkillsConfig>,
    mcp: Option<ProjectMcpConfig>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct ProjectToolsConfig {
    allow: Option<Vec<String>>,
    #[serde(default)]
    deny: Vec<String>,
    readable_roots: Option<Vec<PathBuf>>,
    writable_roots: Option<Vec<PathBuf>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectSkillsConfig {
    #[serde(default = "default_true")]
    inherit_global: bool,
    allow: Option<Vec<String>>,
    #[serde(default)]
    deny: Vec<String>,
}

impl Default for ProjectSkillsConfig {
    fn default() -> Self {
        Self {
            inherit_global: true,
            allow: None,
            deny: Vec::new(),
        }
    }
}

fn source_contains_inline_api_key(source: &str) -> bool {
    source.lines().any(|line| {
        let Some((key, _)) = line.split_once('=') else {
            return false;
        };
        matches!(
            key.trim().rsplit('.').next().map(str::trim),
            Some("api_key" | "\"api_key\"" | "'api_key'")
        )
    })
}

fn safe_toml_error(error: &toml::de::Error, source: &str) -> String {
    let message = if source_contains_inline_api_key(source) {
        "invalid TOML configuration containing an inline API key"
    } else {
        error.message()
    };
    let Some(span) = error.span() else {
        return message.to_string();
    };
    let mut offset = span.start.min(source.len());
    while !source.is_char_boundary(offset) {
        offset -= 1;
    }
    let before = &source[..offset];
    let line = before.bytes().filter(|byte| *byte == b'\n').count() + 1;
    let column = before
        .rsplit_once('\n')
        .map_or(before, |(_, current_line)| current_line)
        .chars()
        .count()
        + 1;
    format!("{message} at line {line}, column {column}")
}

#[derive(Debug, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct ProjectMcpConfig {
    enabled: Option<bool>,
    allow: Option<Vec<String>>,
    #[serde(default)]
    deny: Vec<String>,
}

impl Config {
    pub fn load() -> Result<Self> {
        let config_dir = match env::var_os("FERRUM_CONFIG_DIR") {
            Some(path) => PathBuf::from(path),
            None => home_dir()?.join(".config/ferrum"),
        };
        let data_dir = match env::var_os("FERRUM_DATA_DIR") {
            Some(path) => PathBuf::from(path),
            None => match env::var_os("XDG_DATA_HOME") {
                Some(path) => PathBuf::from(path).join("ferrum"),
                None => home_dir()?.join(".local/share/ferrum"),
            },
        };
        Self::load_from_dirs(config_dir, data_dir)
    }

    #[cfg(test)]
    pub(crate) fn load_from_dir(config_dir: PathBuf) -> Result<Self> {
        Self::load_from_dirs(config_dir.clone(), config_dir)
    }

    fn load_from_dirs(config_dir: PathBuf, data_dir: PathBuf) -> Result<Self> {
        let file = config_dir.join("config.toml");
        let file_config: FileConfig = if file.exists() {
            let text = fs::read_to_string(&file)
                .with_context(|| format!("failed to read {}", file.display()))?;
            toml::from_str(&text).map_err(|error| {
                anyhow::anyhow!(
                    "failed to parse {}: {}",
                    file.display(),
                    safe_toml_error(&error, &text)
                )
            })?
        } else {
            FileConfig::default()
        };

        let offline = env::var("FERRUM_OFFLINE")
            .is_ok_and(|value| value == "1" || value.eq_ignore_ascii_case("true"));
        let mut provider_was_explicitly_selected = file_config.provider.is_some();
        let model_was_configured = file_config.model.is_some();
        let providers = file_config.providers;
        let models = file_config.models;
        let mut provider_name = if offline {
            "fake".to_string()
        } else {
            file_config.provider.unwrap_or_else(|| "fake".to_string())
        };

        let selected_model = file_config
            .model
            .or_else(|| {
                providers
                    .get(&provider_name)
                    .and_then(|definition| definition.default_model.clone())
            })
            .unwrap_or_else(|| "fake".to_string());
        if let Some(model_provider) = models
            .get(&selected_model)
            .and_then(|definition| definition.provider.as_ref())
        {
            provider_was_explicitly_selected = true;
            if offline && model_provider != "fake" {
                anyhow::bail!(
                    "model {selected_model} requires provider {model_provider}, but FERRUM_OFFLINE is set"
                );
            }
            provider_name = model_provider.clone();
        }
        let provider = resolve_provider(&provider_name, &providers, &config_dir)?;
        let explicit_fake_model = model_was_configured && selected_model == "fake";
        let provider_is_implicit_fake = provider_name == "fake"
            && !(offline || provider_was_explicitly_selected || explicit_fake_model);
        let provider_model = provider_model_for(&selected_model, &models);
        let max_context_tokens = models
            .get(&selected_model)
            .and_then(|definition| definition.max_context_tokens)
            .or(file_config.max_context_tokens)
            .unwrap_or(256_000);
        let skills_config = file_config.skills.unwrap_or_default();
        let tools_config = file_config.tools.unwrap_or_default();
        let tools_allow = tools_config
            .allow
            .map(validate_tool_name_list)
            .transpose()?;
        let tools_deny = validate_tool_name_list(tools_config.deny)?;
        let readable_roots = tools_config
            .readable_roots
            .map(|roots| validate_root_list(roots, "readable_roots"))
            .transpose()?;
        let writable_roots = if tools_config.writable_roots.is_empty() {
            default_writable_roots()
        } else {
            validate_root_list(tools_config.writable_roots, "writable_roots")?
        };

        let colors = ColorPalette::load(&config_dir)?;

        crate::ui_colors::seed_palettes(&config_dir);

        Ok(Self {
            config_dir,
            data_dir,
            model: selected_model,
            provider_model,
            provider_name,
            provider,
            providers,
            models,
            offline,
            provider_is_implicit_fake,
            max_context_tokens,
            base_max_context_tokens: file_config.max_context_tokens.unwrap_or(256_000),
            max_tool_rounds: env::var("FERRUM_MAX_TOOL_ROUNDS")
                .ok()
                .and_then(|value| value.parse::<usize>().ok())
                .or(file_config.max_tool_rounds)
                .unwrap_or(0)
                .min(256),
            thinking: file_config
                .thinking
                .as_deref()
                .map(ThinkingLevel::parse)
                .transpose()?
                .unwrap_or(ThinkingLevel::Off),
            perf_enabled: file_config.perf_enabled.unwrap_or(false),
            mcp_enabled: file_config.mcp_enabled.unwrap_or(true),
            mcp_server_allow: None,
            color_mode: file_config
                .color
                .as_deref()
                .map(ColorMode::parse)
                .transpose()?
                .unwrap_or(ColorMode::Auto),
            colors,
            diff_mode: file_config
                .diff_mode
                .as_deref()
                .map(DiffMode::parse)
                .transpose()?
                .unwrap_or(DiffMode::Unified),
            markdown: file_config
                .markdown
                .as_deref()
                .map(MarkdownMode::parse)
                .transpose()?
                .unwrap_or(MarkdownMode::Off),
            safety: file_config
                .safety
                .as_deref()
                .map(SafetyLevel::parse)
                .transpose()?
                .unwrap_or(SafetyLevel::Medium),
            tools_allow,
            tools_deny,
            readable_roots,
            writable_roots,
            allow_external_global_skill_symlinks: skills_config.allow_external_global_symlinks,
            inherit_global_skills: true,
            skills_allow: None,
            skills_deny: Vec::new(),
            tool_selection: None,
            mcp_servers: file_config.mcp.map(|mcp| mcp.servers).unwrap_or_default(),
            mcp_server_deny: Vec::new(),
            project_config_path: None,
            project_safety_floor: None,
            project_mcp_disabled: false,
            project_mcp_allow: None,
        })
    }

    pub fn for_cwd(&self, cwd: &Path) -> Result<Self> {
        let mut candidate = self.clone();
        candidate.apply_project_config(cwd)?;
        Ok(candidate)
    }

    pub fn apply_project_config(&mut self, cwd: &Path) -> Result<()> {
        let cwd = cwd
            .canonicalize()
            .with_context(|| format!("failed to resolve project cwd {}", cwd.display()))?;
        if !cwd.is_dir() {
            anyhow::bail!("project cwd is not a directory: {}", cwd.display());
        }
        let Some(path) = find_project_config(&cwd) else {
            return Ok(());
        };
        let metadata =
            fs::metadata(&path).with_context(|| format!("failed to inspect {}", path.display()))?;
        const MAX_PROJECT_CONFIG_BYTES: u64 = 1024 * 1024;
        if metadata.len() > MAX_PROJECT_CONFIG_BYTES {
            anyhow::bail!(
                "project config exceeds {MAX_PROJECT_CONFIG_BYTES} bytes: {}",
                path.display()
            );
        }
        let text = fs::read_to_string(&path)
            .with_context(|| format!("failed to read {}", path.display()))?;
        let project: ProjectConfig =
            toml::from_str(&text).with_context(|| format!("failed to parse {}", path.display()))?;
        let mut candidate = self.clone();
        candidate.apply_project_policy(project, &cwd, &path)?;
        *self = candidate;
        Ok(())
    }

    fn apply_project_policy(
        &mut self,
        project: ProjectConfig,
        cwd: &Path,
        path: &Path,
    ) -> Result<()> {
        if let Some(safety) = project.safety.as_deref() {
            let safety = SafetyLevel::parse(safety)?;
            self.safety = stricter_safety(self.safety, safety);
            self.project_safety_floor = Some(self.safety);
        }
        if let Some(limit) = project.max_tool_rounds {
            if limit == 0 {
                anyhow::bail!("project max_tool_rounds must be greater than zero");
            }
            self.max_tool_rounds = narrower_round_limit(self.max_tool_rounds, limit);
        }
        if let Some(tools) = project.tools {
            if let Some(allow) = tools.allow {
                let allow = validate_tool_name_list(allow)?;
                self.tools_allow = intersect_optional_allow(self.tools_allow.take(), allow);
            }
            merge_unique(&mut self.tools_deny, validate_tool_name_list(tools.deny)?);
            if let Some(roots) = tools.readable_roots {
                let roots = validate_root_list(roots, "readable_roots")?;
                if let Some(global) = &self.readable_roots {
                    ensure_roots_narrow(global, &roots, cwd, "readable_roots")?;
                }
                self.readable_roots = Some(roots);
            }
            if let Some(roots) = tools.writable_roots {
                let roots = validate_root_list(roots, "writable_roots")?;
                ensure_roots_narrow(&self.writable_roots, &roots, cwd, "writable_roots")?;
                self.writable_roots = roots;
            }
        }
        if let Some(skills) = project.skills {
            self.inherit_global_skills &= skills.inherit_global;
            if let Some(allow) = skills.allow {
                let allow = validate_named_list(allow, "skill")?;
                self.skills_allow = intersect_optional_allow(self.skills_allow.take(), allow);
            }
            merge_unique(
                &mut self.skills_deny,
                validate_named_list(skills.deny, "skill")?,
            );
        }
        if let Some(mcp) = project.mcp {
            if mcp.enabled == Some(false) {
                self.mcp_enabled = false;
                self.project_mcp_disabled = true;
            }
            if let Some(allow) = mcp.allow {
                let allow = validate_mcp_server_name_list(allow)?;
                self.project_mcp_allow = Some(allow.clone());
                let configured_allow = allow
                    .into_iter()
                    .filter(|name| self.mcp_servers.iter().any(|server| server.name == *name))
                    .collect();
                self.mcp_server_allow =
                    intersect_optional_allow(self.mcp_server_allow.take(), configured_allow);
            }
            let deny = validate_mcp_server_name_list(mcp.deny)?;
            merge_unique(&mut self.mcp_server_deny, deny);
        }
        self.project_config_path = Some(path.to_path_buf());
        Ok(())
    }

    pub fn enforce_project_constraints(&mut self) {
        if let Some(floor) = self.project_safety_floor {
            self.safety = stricter_safety(self.safety, floor);
        }
        if self.project_mcp_disabled {
            self.mcp_enabled = false;
        }
    }

    pub fn constrained_safety(&self, requested: SafetyLevel) -> SafetyLevel {
        self.project_safety_floor
            .map_or(requested, |floor| stricter_safety(requested, floor))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn apply_cli_overrides(
        &mut self,
        provider: Option<&str>,
        model: Option<&str>,
        thinking: Option<&str>,
        safety: Option<&str>,
        mcp_enabled: Option<bool>,
        mcp_server_allow: Option<Vec<String>>,
        tools: Option<ToolSelection>,
    ) -> Result<()> {
        let mut candidate = self.clone();
        if let Some(provider) = provider {
            candidate.set_provider(provider)?;
        }
        if let Some(model) = model {
            candidate.set_model(model)?;
        }
        if let Some(thinking) = thinking {
            candidate.thinking = ThinkingLevel::parse(thinking)?;
        }
        if let Some(safety) = safety {
            candidate.safety = SafetyLevel::parse(safety)?;
        }
        if let Some(mcp_enabled) = mcp_enabled {
            candidate.mcp_enabled = mcp_enabled;
        }
        if let Some(mcp_server_allow) = mcp_server_allow {
            candidate.mcp_enabled = true;
            candidate.set_mcp_server_allow(mcp_server_allow)?;
        }
        if let Some(tools) = tools {
            candidate.tool_selection = Some(match tools {
                ToolSelection::None => ToolSelection::None,
                ToolSelection::List(names) => ToolSelection::List(validate_tool_name_list(names)?),
            });
        }
        candidate.enforce_project_constraints();
        *self = candidate;
        Ok(())
    }

    pub fn set_provider(&mut self, provider: &str) -> Result<()> {
        let mut candidate = self.clone();
        let mut visited_providers = BTreeSet::new();
        let mut visited_models = BTreeSet::new();
        candidate.set_provider_inner(provider, &mut visited_providers, &mut visited_models)?;
        candidate.provider_is_implicit_fake = false;
        *self = candidate;
        Ok(())
    }

    fn set_provider_inner(
        &mut self,
        provider: &str,
        visited_providers: &mut BTreeSet<String>,
        visited_models: &mut BTreeSet<String>,
    ) -> Result<()> {
        if !visited_providers.insert(provider.to_string()) {
            anyhow::bail!("provider/model configuration cycle involving provider `{provider}`");
        }
        if self.offline && provider != "fake" {
            anyhow::bail!("cannot override provider to {provider} while FERRUM_OFFLINE is set");
        }
        self.provider = resolve_provider(provider, &self.providers, &self.config_dir)?;
        self.provider_name = provider.to_string();
        if let Some(default_model) = self
            .providers
            .get(provider)
            .and_then(|definition| definition.default_model.clone())
        {
            self.apply_model_name_inner(default_model, visited_providers, visited_models)?;
        }
        Ok(())
    }

    pub fn set_model(&mut self, model: &str) -> Result<()> {
        let mut candidate = self.clone();
        let model_selects_provider = candidate
            .models
            .get(model)
            .and_then(|definition| definition.provider.as_ref())
            .is_some();
        let mut visited_providers = BTreeSet::new();
        let mut visited_models = BTreeSet::new();
        candidate.apply_model_name_inner(
            model.to_string(),
            &mut visited_providers,
            &mut visited_models,
        )?;
        if candidate.provider_name != "fake" || model == "fake" || model_selects_provider {
            candidate.provider_is_implicit_fake = false;
        }
        *self = candidate;
        Ok(())
    }

    fn apply_model_name_inner(
        &mut self,
        model: String,
        visited_providers: &mut BTreeSet<String>,
        visited_models: &mut BTreeSet<String>,
    ) -> Result<()> {
        if !visited_models.insert(model.clone()) {
            anyhow::bail!("provider/model configuration cycle involving model `{model}`");
        }
        if let Some(model_provider) = self
            .models
            .get(&model)
            .and_then(|definition| definition.provider.clone())
        {
            self.set_provider_inner(&model_provider, visited_providers, visited_models)?;
        }
        self.provider_model = provider_model_for(&model, &self.models);
        self.max_context_tokens = self
            .models
            .get(&model)
            .and_then(|definition| definition.max_context_tokens)
            .unwrap_or(self.base_max_context_tokens);
        self.model = model;
        Ok(())
    }

    /// Returns the endpoint slug pinned for the current session, if any.
    pub fn session_hosts_pin(&self) -> Option<&str> {
        let ProviderConfig::OpenAiCompat {
            routing: Some(routing),
            ..
        } = &self.provider
        else {
            return None;
        };
        let only = routing.get("only")?.as_array()?;
        if only.len() != 1 {
            return None;
        }
        only[0].as_str()
    }

    /// Pins an endpoint slug for the current session by overriding the
    /// provider `only` routing field; `None` clears the pin.
    pub fn set_session_hosts_pin(&mut self, pin: Option<&str>) -> Result<()> {
        let ProviderConfig::OpenAiCompat { routing, .. } = &mut self.provider else {
            anyhow::bail!(
                "provider {} does not support host routing preferences",
                self.provider_name
            );
        };
        let mut value = routing
            .take()
            .unwrap_or_else(|| serde_json::Value::Object(Default::default()));
        let empty = {
            let map = value
                .as_object_mut()
                .ok_or_else(|| anyhow::anyhow!("provider routing preferences must be a table"))?;
            match pin {
                Some(pin) => {
                    map.insert("only".to_string(), serde_json::json!([pin]));
                }
                None => {
                    map.remove("only");
                }
            }
            map.is_empty()
        };
        *routing = if empty { None } else { Some(value) };
        Ok(())
    }

    pub fn supports_image_input(&self) -> bool {
        self.models
            .get(&self.model)
            .and_then(|definition| definition.supports_images)
            .unwrap_or(true)
    }

    pub fn should_configure_provider_after_login(&self) -> bool {
        self.provider_is_implicit_fake
    }

    pub fn openai_codex_provider_for_login(&self) -> Result<ProviderConfig> {
        if let Some(definition) = self.providers.get(OPENAI_CODEX_PROVIDER_NAME)
            && definition.kind != "openai-codex"
        {
            anyhow::bail!(
                "providers.{OPENAI_CODEX_PROVIDER_NAME} has type `{}` instead of `openai-codex`",
                definition.kind
            );
        }
        let provider = resolve_provider(
            OPENAI_CODEX_PROVIDER_NAME,
            &self.providers,
            &self.config_dir,
        )?;
        if !matches!(provider, ProviderConfig::OpenAiCodex { .. }) {
            anyhow::bail!("{OPENAI_CODEX_PROVIDER_NAME} is not an OpenAI Codex provider");
        }
        Ok(provider)
    }

    pub fn configure_openai_codex_after_login(&mut self, model: &str) -> Result<PathBuf> {
        validate_login_model(model)?;
        if !self.should_configure_provider_after_login() {
            anyhow::bail!(
                "provider setup was not changed because `{}` is already selected",
                self.provider_name
            );
        }

        let path = self.config_dir.join("config.toml");
        let (text, expected) = match atomic_file::target_identity(&path)? {
            Some(_) => {
                let (text, identity) = atomic_file::read_text_with_identity(&path)?;
                (text, Some(identity))
            }
            None => (String::new(), None),
        };
        let fresh = Self::load_from_dirs(self.config_dir.clone(), self.data_dir.clone())?;
        if !fresh.should_configure_provider_after_login() {
            anyhow::bail!(
                "provider setup was not changed because `{}` is now selected",
                fresh.provider_name
            );
        }
        let mut candidate = self.clone();
        candidate.providers = fresh.providers;
        candidate.models = fresh.models;
        {
            let definition = candidate
                .providers
                .entry(OPENAI_CODEX_PROVIDER_NAME.to_string())
                .or_insert_with(default_openai_codex_definition);
            if definition.kind != "openai-codex" {
                anyhow::bail!(
                    "providers.{OPENAI_CODEX_PROVIDER_NAME} has type `{}` instead of `openai-codex`",
                    definition.kind
                );
            }
            if definition.default_model.is_none() {
                definition.default_model = Some(model.to_string());
            }
        }
        let model_max_context_tokens = match candidate.models.get(model) {
            Some(definition)
                if definition
                    .provider
                    .as_deref()
                    .is_some_and(|provider| provider != OPENAI_CODEX_PROVIDER_NAME)
                    || definition
                        .actual_model
                        .as_deref()
                        .is_some_and(|actual| actual != model) =>
            {
                anyhow::bail!(
                    "model `{model}` conflicts with an existing model alias; choose another Codex model"
                );
            }
            Some(definition) => definition.max_context_tokens,
            None => None,
        };
        candidate.provider = resolve_provider(
            OPENAI_CODEX_PROVIDER_NAME,
            &candidate.providers,
            &candidate.config_dir,
        )?;
        candidate.provider_name = OPENAI_CODEX_PROVIDER_NAME.to_string();
        candidate.provider_model = model.to_string();
        candidate.model = model.to_string();
        candidate.max_context_tokens =
            model_max_context_tokens.unwrap_or(candidate.base_max_context_tokens);
        candidate.provider_is_implicit_fake = false;

        let rendered = configure_openai_codex_document(&text, model)
            .with_context(|| format!("failed to update {}", path.display()))?;
        toml::from_str::<FileConfig>(&rendered).map_err(|error| {
            anyhow::anyhow!(
                "automatic provider setup produced invalid {}: {}",
                path.display(),
                safe_toml_error(&error, &rendered)
            )
        })?;
        atomic_file::replace(&path, rendered.as_bytes(), expected)
            .with_context(|| format!("failed to write {}", path.display()))?;

        *self = candidate;
        Ok(path)
    }

    /// Saves `mode` as the default for new sessions.
    pub fn save_markdown_mode(&mut self, mode: MarkdownMode) -> Result<()> {
        self.save_string_preference("markdown", mode.as_str(), "markdown preference")?;
        self.markdown = mode;
        Ok(())
    }

    /// Saves `enabled` as the default for new sessions.
    pub fn save_perf_enabled(&mut self, enabled: bool) -> Result<()> {
        self.save_value_preference("perf_enabled", value(enabled), "performance preference")?;
        self.perf_enabled = enabled;
        Ok(())
    }

    fn save_string_preference(&self, key: &str, setting: &str, label: &str) -> Result<()> {
        self.save_value_preference(key, value(setting), label)
    }

    /// Writes one top-level key into config.toml, preserving comments, decor,
    /// unrelated settings, and the target file identity.
    fn save_value_preference(&self, key: &str, setting: Item, label: &str) -> Result<()> {
        let path = self.config_dir.join("config.toml");
        let (text, expected) = match atomic_file::target_identity(&path)? {
            Some(_) => {
                let (text, identity) = atomic_file::read_text_with_identity(&path)?;
                (text, Some(identity))
            }
            None => (String::new(), None),
        };
        let mut document = text
            .parse::<DocumentMut>()
            .map_err(|_| anyhow::anyhow!("failed to parse {} as editable TOML", path.display()))?;
        let root = document.as_table_mut();
        if let Some(existing) = root.get_mut(key) {
            let decor = existing.as_value().map(|value| value.decor().clone());
            *existing = setting;
            if let (Some(decor), Some(value)) = (decor, existing.as_value_mut()) {
                *value.decor_mut() = decor;
            }
        } else {
            root.insert(key, setting);
        }
        atomic_file::replace(&path, document.to_string().as_bytes(), expected)
            .with_context(|| format!("failed to save {label} in {}", path.display()))
    }

    pub fn sessions_dir(&self) -> PathBuf {
        self.data_dir.join("sessions")
    }

    pub fn history_path(&self) -> PathBuf {
        self.data_dir.join("history.txt")
    }

    pub fn auth_path(&self) -> PathBuf {
        self.config_dir.join("auth.json")
    }

    fn set_mcp_server_allow(&mut self, servers: Vec<String>) -> Result<()> {
        let servers = validate_mcp_server_name_list(servers)?;
        self.ensure_known_mcp_servers(&servers, "--mcp list")?;
        self.mcp_server_allow = intersect_optional_allow(self.mcp_server_allow.take(), servers);
        Ok(())
    }

    fn ensure_known_mcp_servers(&self, servers: &[String], source: &str) -> Result<()> {
        let configured = self
            .mcp_servers
            .iter()
            .map(|server| server.name.as_str())
            .collect::<BTreeSet<_>>();
        for server in servers {
            if !configured.contains(server.as_str()) {
                anyhow::bail!("unknown MCP server in {source}: {server}");
            }
        }
        Ok(())
    }
}

fn find_project_config(cwd: &Path) -> Option<PathBuf> {
    cwd.ancestors()
        .map(|dir| dir.join(".ferrum/config.toml"))
        .find(|path| path.is_file())
}

fn stricter_safety(left: SafetyLevel, right: SafetyLevel) -> SafetyLevel {
    use SafetyLevel::{High, Low, Medium};
    match (left, right) {
        (High, _) | (_, High) => High,
        (Medium, _) | (_, Medium) => Medium,
        (Low, Low) => Low,
    }
}

fn narrower_round_limit(current: usize, project: usize) -> usize {
    if current == 0 {
        project
    } else {
        current.min(project)
    }
}

fn intersect_optional_allow(
    current: Option<Vec<String>>,
    proposed: Vec<String>,
) -> Option<Vec<String>> {
    let Some(current) = current else {
        return Some(proposed);
    };
    let proposed = proposed.into_iter().collect::<BTreeSet<_>>();
    Some(
        current
            .into_iter()
            .filter(|name| proposed.contains(name))
            .collect(),
    )
}

fn merge_unique(target: &mut Vec<String>, values: Vec<String>) {
    let mut seen = target.iter().cloned().collect::<BTreeSet<_>>();
    for value in values {
        if seen.insert(value.clone()) {
            target.push(value);
        }
    }
}

fn validate_named_list(values: Vec<String>, kind: &str) -> Result<Vec<String>> {
    let mut seen = BTreeSet::new();
    let mut normalized = Vec::new();
    for raw in values {
        let name = raw.trim();
        if name.is_empty() {
            anyhow::bail!("{kind} lists must not contain empty entries");
        }
        if !seen.insert(name.to_string()) {
            anyhow::bail!("duplicate {kind} name in {kind} list: {name}");
        }
        normalized.push(name.to_string());
    }
    Ok(normalized)
}

fn validate_root_list(values: Vec<PathBuf>, key: &str) -> Result<Vec<PathBuf>> {
    if values.is_empty() {
        anyhow::bail!("{key} must not be empty");
    }
    let mut seen = BTreeSet::new();
    for value in &values {
        if value.as_os_str().is_empty() {
            anyhow::bail!("{key} must not contain empty paths");
        }
        if !seen.insert(value.clone()) {
            anyhow::bail!("{key} contains duplicate path: {}", value.display());
        }
    }
    Ok(values)
}

fn ensure_roots_narrow(
    current: &[PathBuf],
    proposed: &[PathBuf],
    cwd: &Path,
    key: &str,
) -> Result<()> {
    let current = crate::tools::write_policy::canonical_roots(cwd, current)?;
    let proposed_resolved = crate::tools::write_policy::canonical_roots(cwd, proposed)?;
    for (raw, resolved) in proposed.iter().zip(proposed_resolved) {
        if !current.iter().any(|root| resolved.starts_with(root)) {
            anyhow::bail!(
                "project {key} entry {} broadens the global roots",
                raw.display()
            );
        }
    }
    Ok(())
}

fn validate_mcp_server_name_list(values: Vec<String>) -> Result<Vec<String>> {
    let mut seen = BTreeSet::new();
    let mut normalized = Vec::new();
    for raw in values {
        let name = raw.trim();
        if name.is_empty() {
            anyhow::bail!("MCP server lists must not contain empty entries");
        }
        if !seen.insert(name.to_string()) {
            anyhow::bail!("duplicate MCP server in --mcp list: {name}");
        }
        normalized.push(name.to_string());
    }
    Ok(normalized)
}

fn provider_model_for(model: &str, models: &BTreeMap<String, ModelDefinition>) -> String {
    models
        .get(model)
        .and_then(|definition| definition.actual_model.clone())
        .unwrap_or_else(|| model.to_string())
}

fn validate_tool_name_list(values: Vec<String>) -> Result<Vec<String>> {
    let mut seen = BTreeSet::new();
    let mut normalized = Vec::new();
    for raw in values {
        let name = raw.trim();
        if name.is_empty() {
            anyhow::bail!("tool lists must not contain empty entries");
        }
        if !seen.insert(name.to_string()) {
            anyhow::bail!("duplicate tool name in tool list: {name}");
        }
        normalized.push(name.to_string());
    }
    Ok(normalized)
}

fn default_true() -> bool {
    true
}

pub(crate) fn validate_login_model(model: &str) -> Result<()> {
    if model.is_empty()
        || model.len() > MAX_LOGIN_MODEL_BYTES
        || model
            .chars()
            .any(|character| character.is_control() || character.is_whitespace())
    {
        anyhow::bail!("invalid model selected during provider setup");
    }
    Ok(())
}

fn default_openai_codex_definition() -> ProviderDefinition {
    ProviderDefinition {
        kind: "openai-codex".to_string(),
        base_url: None,
        api_key_env: None,
        api_key: None,
        default_model: None,
        streaming: None,
        stream_usage: None,
        timeout_seconds: None,
        allow_insecure_http: false,
        routing: None,
    }
}

fn configure_openai_codex_document(text: &str, model: &str) -> Result<String> {
    let mut document = if text.trim().is_empty() {
        DocumentMut::new()
    } else {
        text.parse::<DocumentMut>()
            .context("failed to parse config as editable TOML")?
    };
    let root = document.as_table_mut();
    set_toml_string(root, "provider", OPENAI_CODEX_PROVIDER_NAME);
    set_toml_string(root, "model", model);

    let providers = root
        .entry("providers")
        .or_insert_with(|| Item::Table(Table::new()));
    let provider = table_like_child(
        providers,
        OPENAI_CODEX_PROVIDER_NAME,
        "providers.openai-codex",
    )?;
    let provider = provider
        .as_table_like_mut()
        .context("providers.openai-codex must be a table")?;
    if let Some(kind) = provider.get("type") {
        let kind = kind
            .as_str()
            .context("providers.openai-codex.type must be a string")?;
        if kind != "openai-codex" {
            anyhow::bail!("providers.openai-codex has type `{kind}` instead of `openai-codex`");
        }
    } else {
        set_toml_string(provider, "type", "openai-codex");
    }
    if !provider.contains_key("default_model") {
        set_toml_string(provider, "default_model", model);
    }
    Ok(document.to_string())
}

fn table_like_child<'a>(parent: &'a mut Item, key: &str, path: &str) -> Result<&'a mut Item> {
    match parent {
        Item::Table(table) => Ok(table
            .entry(key)
            .or_insert_with(|| Item::Table(Table::new()))),
        Item::Value(Value::InlineTable(table)) => Ok(toml_edit::TableLike::entry(table, key)
            .or_insert_with(|| Item::Value(Value::InlineTable(InlineTable::new())))),
        _ => anyhow::bail!("{path} parent must be a table"),
    }
}

fn set_toml_string(table: &mut dyn toml_edit::TableLike, key: &str, value_text: &str) {
    let replacement = value(value_text);
    if let Some(existing) = table.get_mut(key) {
        let decor = existing.as_value().map(|value| value.decor().clone());
        *existing = replacement;
        if let (Some(decor), Some(value)) = (decor, existing.as_value_mut()) {
            *value.decor_mut() = decor;
        }
    } else {
        table.insert(key, replacement);
    }
}

fn resolve_provider(
    name: &str,
    providers: &BTreeMap<String, ProviderDefinition>,
    config_dir: &std::path::Path,
) -> Result<ProviderConfig> {
    if let Some(definition) = providers.get(name) {
        return provider_from_definition(name, definition, config_dir);
    }
    legacy_provider_from_name(name, config_dir)
}

fn provider_api_key(name: &str, definition: &ProviderDefinition) -> Result<Option<ApiKeySource>> {
    match (&definition.api_key_env, &definition.api_key) {
        (Some(_), Some(_)) => anyhow::bail!(
            "providers.{name}.api_key and providers.{name}.api_key_env are mutually exclusive"
        ),
        (Some(environment), None) => Ok(Some(ApiKeySource::Environment(environment.clone()))),
        (None, Some(value)) => {
            let value = value.expose();
            if value.is_empty() {
                anyhow::bail!("providers.{name}.api_key cannot be empty");
            }
            if value.len() > MAX_INLINE_API_KEY_BYTES {
                anyhow::bail!("providers.{name}.api_key exceeds {MAX_INLINE_API_KEY_BYTES} bytes");
            }
            if value.chars().any(char::is_control) {
                anyhow::bail!("providers.{name}.api_key cannot contain control characters");
            }
            Ok(Some(ApiKeySource::Inline(SecretString::new(value))))
        }
        (None, None) => Ok(None),
    }
}

pub(crate) fn validate_provider_timeout(timeout_seconds: Option<u64>) -> Result<()> {
    if let Some(seconds) = timeout_seconds
        && !(1..=86_400).contains(&seconds)
    {
        anyhow::bail!("timeout_seconds must be between 1 and 86400, got {seconds}");
    }
    Ok(())
}

fn provider_from_definition(
    name: &str,
    definition: &ProviderDefinition,
    config_dir: &std::path::Path,
) -> Result<ProviderConfig> {
    validate_provider_timeout(definition.timeout_seconds)
        .with_context(|| format!("invalid providers.{name}.timeout_seconds"))?;
    if definition.timeout_seconds.is_some() && definition.kind != "openai-compatible" {
        anyhow::bail!("providers.{name}.timeout_seconds requires type = \"openai-compatible\"");
    }
    if let Some(routing) = &definition.routing {
        if definition.kind != "openai-compatible" {
            anyhow::bail!("providers.{name}.routing requires type = \"openai-compatible\"");
        }
        if !routing.is_object() {
            anyhow::bail!("providers.{name}.routing must be a table");
        }
    }
    match definition.kind.as_str() {
        "fake" => Ok(ProviderConfig::Fake),
        "openai-compatible" => {
            let base_url = definition
                .base_url
                .clone()
                .with_context(|| format!("providers.{name}.base_url is required"))?;
            let api_key = provider_api_key(name, definition)?;
            validate_provider_base_url(
                name,
                &base_url,
                api_key.is_some(),
                definition.allow_insecure_http,
            )?;
            Ok(ProviderConfig::OpenAiCompat {
                api_key,
                base_url,
                streaming: definition.streaming.unwrap_or(true),
                stream_usage: definition.stream_usage.unwrap_or(true),
                timeout_seconds: definition.timeout_seconds,
                routing: definition.routing.clone(),
            })
        }
        "openai-codex" => {
            let base_url = definition
                .base_url
                .clone()
                .unwrap_or_else(|| "https://chatgpt.com/backend-api".to_string());
            validate_provider_base_url(name, &base_url, true, definition.allow_insecure_http)?;
            Ok(ProviderConfig::OpenAiCodex {
                base_url,
                auth_path: config_dir.join("auth.json"),
            })
        }
        other => anyhow::bail!("unsupported provider type for {name}: {other}"),
    }
}

fn legacy_provider_from_name(name: &str, config_dir: &std::path::Path) -> Result<ProviderConfig> {
    match name {
        "fake" => Ok(ProviderConfig::Fake),
        "openai" | "openai-compatible" => {
            let base_url = env::var("OPENAI_BASE_URL")
                .unwrap_or_else(|_| "https://api.openai.com/v1".to_string());
            validate_provider_base_url(name, &base_url, true, false)?;
            Ok(ProviderConfig::OpenAiCompat {
                api_key: Some(ApiKeySource::Environment("OPENAI_API_KEY".to_string())),
                base_url,
                streaming: true,
                stream_usage: true,
                timeout_seconds: None,
                routing: None,
            })
        }
        "openai-codex" => {
            let base_url = env::var("OPENAI_CODEX_BASE_URL")
                .unwrap_or_else(|_| "https://chatgpt.com/backend-api".to_string());
            validate_provider_base_url(name, &base_url, true, false)?;
            Ok(ProviderConfig::OpenAiCodex {
                base_url,
                auth_path: config_dir.join("auth.json"),
            })
        }
        other => anyhow::bail!("unsupported provider: {other}"),
    }
}

fn validate_provider_base_url(
    name: &str,
    base_url: &str,
    authenticated: bool,
    allow_insecure_http: bool,
) -> Result<()> {
    let url = url::Url::parse(base_url)
        .with_context(|| format!("provider {name} has an invalid base_url"))?;
    if !matches!(url.scheme(), "http" | "https") {
        anyhow::bail!("provider {name} base_url must use http or https");
    }
    if url.host().is_none() {
        anyhow::bail!("provider {name} base_url must include a host");
    }
    let authenticated = authenticated || !url.username().is_empty() || url.password().is_some();
    if url.scheme() == "http"
        && authenticated
        && !allow_insecure_http
        && !url_host_is_loopback(&url)
    {
        anyhow::bail!(
            "provider {name} would send credentials over non-loopback cleartext HTTP; use HTTPS or set allow_insecure_http = true explicitly"
        );
    }
    Ok(())
}

fn url_host_is_loopback(url: &url::Url) -> bool {
    match url.host() {
        Some(url::Host::Domain(host)) => host.eq_ignore_ascii_case("localhost"),
        Some(url::Host::Ipv4(address)) => address.is_loopback(),
        Some(url::Host::Ipv6(address)) => address.is_loopback(),
        None => false,
    }
}

fn home_dir() -> Result<PathBuf> {
    env::var_os("HOME")
        .map(PathBuf::from)
        .context("HOME is not set")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use tempfile::TempDir;

    #[test]
    fn max_thinking_level_round_trips() {
        assert_eq!(ThinkingLevel::parse("max").unwrap(), ThinkingLevel::Max);
        assert_eq!(ThinkingLevel::Max.as_str(), "max");
        assert_eq!(
            serde_json::to_string(&ThinkingLevel::Max).unwrap(),
            "\"max\""
        );
        assert_eq!(
            serde_json::from_str::<ThinkingLevel>("\"max\"").unwrap(),
            ThinkingLevel::Max
        );
    }

    #[test]
    fn project_config_applies_only_restrictive_runtime_policy() {
        let config_dir = TempDir::new().unwrap();
        fs::write(
            config_dir.path().join("config.toml"),
            r#"
safety = "low"
max_tool_rounds = 20

[tools]
allow = ["read", "grep", "bash"]
deny = ["write"]
readable_roots = ["."]
writable_roots = ["."]

[[mcp.servers]]
name = "time"
command = "true"

[[mcp.servers]]
name = "chrome"
command = "true"
"#,
        )
        .unwrap();
        let workspace = TempDir::new().unwrap();
        let cwd = workspace.path().join("threads/one");
        fs::create_dir_all(cwd.join("downloads")).unwrap();
        fs::create_dir_all(workspace.path().join(".ferrum")).unwrap();
        fs::write(
            workspace.path().join(".ferrum/config.toml"),
            r#"
safety = "high"
max_tool_rounds = 8

[tools]
allow = ["read", "grep"]
deny = ["bash", "edit"]
readable_roots = ["."]
writable_roots = ["downloads"]

[skills]
inherit_global = false
allow = ["bridge-help"]
deny = ["other"]

[mcp]
enabled = false
allow = ["time", "client-extra"]
deny = ["chrome"]
"#,
        )
        .unwrap();

        let config = Config::load_from_dir(config_dir.path().to_path_buf())
            .unwrap()
            .for_cwd(&cwd)
            .unwrap();

        assert_eq!(config.safety, SafetyLevel::High);
        assert_eq!(config.project_safety_floor, Some(SafetyLevel::High));
        assert_eq!(config.max_tool_rounds, 8);
        assert_eq!(config.tools_allow, Some(vec!["read".into(), "grep".into()]));
        assert_eq!(config.tools_deny, vec!["write", "bash", "edit"]);
        assert_eq!(config.readable_roots, Some(vec![PathBuf::from(".")]));
        assert_eq!(config.writable_roots, vec![PathBuf::from("downloads")]);
        assert!(!config.inherit_global_skills);
        assert_eq!(config.skills_allow, Some(vec!["bridge-help".into()]));
        assert_eq!(config.skills_deny, vec!["other"]);
        assert!(!config.mcp_enabled);
        assert!(config.project_mcp_disabled);
        assert_eq!(config.mcp_server_allow, Some(vec!["time".into()]));
        assert_eq!(
            config.project_mcp_allow,
            Some(vec!["time".into(), "client-extra".into()])
        );
        assert_eq!(config.mcp_server_deny, vec!["chrome"]);
        assert_eq!(
            config.project_config_path,
            Some(workspace.path().join(".ferrum/config.toml"))
        );
    }

    #[test]
    fn project_config_cannot_change_provider_or_broaden_roots() {
        let config_dir = TempDir::new().unwrap();
        fs::write(
            config_dir.path().join("config.toml"),
            "[tools]\nwritable_roots = [\"allowed\"]\n",
        )
        .unwrap();
        let workspace = TempDir::new().unwrap();
        let cwd = workspace.path().join("work");
        fs::create_dir_all(cwd.join("allowed")).unwrap();
        fs::create_dir_all(workspace.path().join(".ferrum")).unwrap();
        fs::write(
            workspace.path().join(".ferrum/config.toml"),
            "provider = \"fake\"\n",
        )
        .unwrap();
        let config = Config::load_from_dir(config_dir.path().to_path_buf()).unwrap();
        let error = config.for_cwd(&cwd).unwrap_err();
        assert!(format!("{error:#}").contains("unknown field `provider`"));

        fs::write(
            workspace.path().join(".ferrum/config.toml"),
            "[tools]\nwritable_roots = [\"..\"]\n",
        )
        .unwrap();
        let error = config.for_cwd(&cwd).unwrap_err();
        assert!(error.to_string().contains("broadens the global roots"));
    }

    #[test]
    fn cli_cannot_weaken_project_safety_or_reenable_project_disabled_mcp() {
        let config_dir = TempDir::new().unwrap();
        let workspace = TempDir::new().unwrap();
        fs::create_dir_all(workspace.path().join(".ferrum")).unwrap();
        fs::write(
            workspace.path().join(".ferrum/config.toml"),
            "safety = \"high\"\n[mcp]\nenabled = false\n",
        )
        .unwrap();
        let mut config = Config::load_from_dir(config_dir.path().to_path_buf())
            .unwrap()
            .for_cwd(workspace.path())
            .unwrap();

        config
            .apply_cli_overrides(None, None, None, Some("low"), Some(true), None, None)
            .unwrap();

        assert_eq!(config.safety, SafetyLevel::High);
        assert!(!config.mcp_enabled);
    }

    #[test]
    fn mcp_enabled_defaults_true() {
        let dir = TempDir::new().unwrap();
        let config = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        assert!(config.mcp_enabled);
    }

    #[test]
    fn mcp_enabled_can_be_disabled_in_config() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("config.toml"), "mcp_enabled = false\n").unwrap();
        let config = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        assert!(!config.mcp_enabled);
    }

    #[test]
    fn cli_mcp_override_sets_runtime_config() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("config.toml"), "mcp_enabled = false\n").unwrap();
        let mut config = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        assert!(!config.mcp_enabled);
        config
            .apply_cli_overrides(None, None, None, None, Some(true), None, None)
            .unwrap();
        assert!(config.mcp_enabled);
        config
            .apply_cli_overrides(None, None, None, None, Some(false), None, None)
            .unwrap();
        assert!(!config.mcp_enabled);
    }

    #[test]
    fn external_global_skill_symlinks_require_config_opt_in() {
        let dir = TempDir::new().unwrap();
        let default_config = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        assert!(!default_config.allow_external_global_skill_symlinks);

        fs::write(
            dir.path().join("config.toml"),
            "[skills]\nallow_external_global_symlinks = true\n",
        )
        .unwrap();
        let opted_in = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        assert!(opted_in.allow_external_global_skill_symlinks);
    }

    #[test]
    fn distinguishes_implicit_and_explicit_fake_provider_selection() {
        let dir = TempDir::new().unwrap();
        let mut implicit = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        assert!(implicit.provider_is_implicit_fake);

        implicit
            .apply_cli_overrides(None, Some("fake"), None, None, None, None, None)
            .unwrap();
        assert!(!implicit.provider_is_implicit_fake);

        let mut implicit = Config::load_from_dir(dir.path().to_path_buf()).unwrap();

        implicit
            .apply_cli_overrides(Some("fake"), None, None, None, None, None, None)
            .unwrap();
        assert!(!implicit.provider_is_implicit_fake);

        fs::write(dir.path().join("config.toml"), "provider = \"fake\"\n").unwrap();
        let explicit = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        assert!(!explicit.provider_is_implicit_fake);

        fs::write(dir.path().join("config.toml"), "model = \"fake\"\n").unwrap();
        let explicit = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        assert!(!explicit.provider_is_implicit_fake);

        fs::write(
            dir.path().join("config.toml"),
            "model = \"demo\"\n\n[models.demo]\nprovider = \"fake\"\n",
        )
        .unwrap();
        let explicit = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        assert!(!explicit.provider_is_implicit_fake);
    }

    #[test]
    fn perf_preference_persists_true_and_false_without_changing_other_config() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.toml");
        let original = "# keep this comment\nperf_enabled = false # keep preference comment\nthinking = \"high\" # keep thinking\n\n[providers.local]\ntype = \"openai-compatible\"\nbase_url = \"http://localhost:8098\"\napi_key = \"test-only-sentinel\"\n";
        fs::write(&path, original).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
        let mut config = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        assert!(!config.perf_enabled);
        config.save_perf_enabled(true).unwrap();
        assert!(config.perf_enabled);
        assert!(
            Config::load_from_dir(dir.path().to_path_buf())
                .unwrap()
                .perf_enabled
        );
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            original.replacen("perf_enabled = false", "perf_enabled = true", 1)
        );
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o640
        );
        config.save_perf_enabled(false).unwrap();
        assert!(
            !Config::load_from_dir(dir.path().to_path_buf())
                .unwrap()
                .perf_enabled
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
    }

    #[test]
    fn perf_preference_creates_config_and_preserves_new_unrelated_edits() {
        let dir = TempDir::new().unwrap();
        let mut config = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        let path = dir.path().join("config.toml");
        assert!(!path.exists());
        config.save_perf_enabled(true).unwrap();
        let saved = fs::read_to_string(&path).unwrap();
        fs::write(
            &path,
            format!("{saved}thinking = \"high\" # changed after loading\n"),
        )
        .unwrap();
        config.save_perf_enabled(false).unwrap();
        assert!(
            fs::read_to_string(&path)
                .unwrap()
                .contains("thinking = \"high\" # changed after loading")
        );
        let reloaded = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        assert!(!reloaded.perf_enabled);
        assert_eq!(reloaded.thinking, ThinkingLevel::High);
    }

    #[test]
    fn perf_preference_rejects_symlink_and_malformed_config_without_changing_runtime() {
        let dir = TempDir::new().unwrap();
        let mut config = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        let path = dir.path().join("config.toml");
        let target = dir.path().join("target.toml");
        fs::write(&target, "# untouched\n").unwrap();
        std::os::unix::fs::symlink(&target, &path).unwrap();
        assert!(config.save_perf_enabled(true).is_err());
        assert!(!config.perf_enabled);
        assert_eq!(fs::read_to_string(&target).unwrap(), "# untouched\n");
        fs::remove_file(&path).unwrap();
        let malformed = "api_key = \"test-only-sentinel\n";
        fs::write(&path, malformed).unwrap();
        let error = config.save_perf_enabled(true).unwrap_err();
        assert!(!format!("{error:#}").contains("test-only-sentinel"));
        assert!(!config.perf_enabled);
        assert_eq!(fs::read_to_string(&path).unwrap(), malformed);
    }

    #[test]
    fn login_setup_configures_implicit_provider_and_preserves_comments() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.toml");
        fs::write(
            &path,
            "# keep this comment\nthinking = \"high\" # and this one\n",
        )
        .unwrap();
        let mut config = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        assert!(config.should_configure_provider_after_login());

        let written = config
            .configure_openai_codex_after_login("gpt-selected")
            .unwrap();
        assert_eq!(written, path);
        assert_eq!(config.provider_name, "openai-codex");
        assert_eq!(config.model, "gpt-selected");
        assert_eq!(config.provider_model, "gpt-selected");
        assert!(!config.provider_is_implicit_fake);

        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("# keep this comment"));
        assert!(text.contains("# and this one"));
        assert!(text.contains("[providers.openai-codex]"));
        let reloaded = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        assert_eq!(reloaded.provider_name, "openai-codex");
        assert_eq!(reloaded.model, "gpt-selected");
    }

    #[test]
    fn login_setup_preserves_existing_codex_provider_customization() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.toml");
        fs::write(
            &path,
            r#"# custom endpoint
[providers.openai-codex]
type = "openai-codex"
base_url = "https://example.test/backend-api"
default_model = "old-default"
"#,
        )
        .unwrap();
        let mut config = Config::load_from_dir(dir.path().to_path_buf()).unwrap();

        config
            .configure_openai_codex_after_login("new-selection")
            .unwrap();

        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("# custom endpoint"));
        assert!(text.contains("https://example.test/backend-api"));
        assert!(text.contains("default_model = \"old-default\""));
        let reloaded = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        assert_eq!(reloaded.provider_name, "openai-codex");
        assert_eq!(reloaded.model, "new-selection");
        assert!(matches!(
            reloaded.provider,
            ProviderConfig::OpenAiCodex { ref base_url, .. }
                if base_url == "https://example.test/backend-api"
        ));
    }

    #[test]
    fn login_setup_does_not_override_explicit_or_conflicting_provider_config() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.toml");
        fs::write(&path, "provider = \"fake\"\n").unwrap();
        let before = fs::read_to_string(&path).unwrap();
        let mut explicit = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        let error = explicit
            .configure_openai_codex_after_login("gpt-selected")
            .unwrap_err();
        assert!(error.to_string().contains("already selected"));
        assert_eq!(fs::read_to_string(&path).unwrap(), before);

        fs::write(
            &path,
            "[providers.openai-codex]\ntype = \"openai-compatible\"\nbase_url = \"https://example.test/v1\"\n",
        )
        .unwrap();
        let before = fs::read_to_string(&path).unwrap();
        let mut conflicting = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        let error = conflicting
            .configure_openai_codex_after_login("gpt-selected")
            .unwrap_err();
        assert!(error.to_string().contains("instead of `openai-codex`"));
        assert_eq!(fs::read_to_string(&path).unwrap(), before);

        fs::write(
            &path,
            "[models.gpt-selected]\nprovider = \"another-provider\"\n",
        )
        .unwrap();
        let before = fs::read_to_string(&path).unwrap();
        let mut conflicting = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        let error = conflicting
            .configure_openai_codex_after_login("gpt-selected")
            .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("conflicts with an existing model alias")
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), before);
    }

    #[test]
    fn login_setup_updates_inline_provider_tables() {
        let rendered = configure_openai_codex_document(
            "providers = { openai-codex = { type = \"openai-codex\" } }\n",
            "gpt-selected",
        )
        .unwrap();
        let parsed = toml::from_str::<FileConfig>(&rendered).unwrap();
        assert_eq!(parsed.provider.as_deref(), Some("openai-codex"));
        assert_eq!(parsed.model.as_deref(), Some("gpt-selected"));
        assert_eq!(
            parsed.providers["openai-codex"].default_model.as_deref(),
            Some("gpt-selected")
        );
    }

    #[test]
    fn parses_safety_config_and_cli_override() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("config.toml"), "safety = \"low\"\n").unwrap();
        let mut config = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        assert_eq!(config.safety, SafetyLevel::Low);
        assert_eq!(config.writable_roots, vec![PathBuf::from(".")]);

        config
            .apply_cli_overrides(None, None, None, Some("high"), None, None, None)
            .unwrap();
        assert_eq!(config.safety, SafetyLevel::High);
    }

    #[test]
    fn parses_tools_config_and_cli_selection() {
        let dir = TempDir::new().unwrap();
        fs::write(
            dir.path().join("config.toml"),
            r#"
[tools]
allow = ["read", "grep"]
deny = ["bash"]
writable_roots = [".", "/tmp/ferrum-output"]
"#,
        )
        .unwrap();
        let mut config = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        assert_eq!(
            config.tools_allow,
            Some(vec!["read".to_string(), "grep".to_string()])
        );
        assert_eq!(config.tools_deny, vec!["bash".to_string()]);
        assert_eq!(
            config.writable_roots,
            vec![PathBuf::from("."), PathBuf::from("/tmp/ferrum-output")]
        );

        config
            .apply_cli_overrides(
                None,
                None,
                None,
                None,
                None,
                None,
                Some(ToolSelection::List(vec![
                    "read".to_string(),
                    "grep".to_string(),
                ])),
            )
            .unwrap();
        assert_eq!(
            config.tool_selection,
            Some(ToolSelection::List(vec![
                "read".to_string(),
                "grep".to_string()
            ]))
        );
    }

    #[test]
    fn parses_no_tools_cli_selection() {
        let dir = TempDir::new().unwrap();
        let mut config = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        config
            .apply_cli_overrides(
                None,
                None,
                None,
                None,
                None,
                None,
                Some(ToolSelection::None),
            )
            .unwrap();
        assert_eq!(config.tool_selection, Some(ToolSelection::None));
    }

    #[test]
    fn openai_compatible_timeout_is_optional_and_provider_scoped() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("config.toml"),
            r#"
provider = "local"
model = "test-model"

[providers.local]
type = "openai-compatible"
base_url = "http://127.0.0.1:8080/v1"
timeout_seconds = 600

[providers.remote]
type = "openai-compatible"
base_url = "https://example.test/v1"
"#,
        )
        .unwrap();
        let mut config = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        assert!(matches!(
            config.provider,
            ProviderConfig::OpenAiCompat {
                timeout_seconds: Some(600),
                ..
            }
        ));
        config.set_provider("remote").unwrap();
        assert!(matches!(
            config.provider,
            ProviderConfig::OpenAiCompat {
                timeout_seconds: None,
                ..
            }
        ));
        config.set_provider("local").unwrap();
        assert!(matches!(
            config.provider,
            ProviderConfig::OpenAiCompat {
                timeout_seconds: Some(600),
                ..
            }
        ));
    }

    #[test]
    fn provider_timeout_rejects_invalid_values_and_unsupported_types() {
        for value in ["0", "86401", "9223372036854775807"] {
            let definition: ProviderDefinition = toml::from_str(&format!(
                "type = \"openai-compatible\"\nbase_url = \"http://localhost:8080/v1\"\ntimeout_seconds = {value}\n"
            ))
            .unwrap();
            let error = provider_from_definition("local", &definition, std::path::Path::new("."))
                .unwrap_err();
            assert!(
                error
                    .to_string()
                    .contains("providers.local.timeout_seconds")
            );
            assert!(format!("{error:#}").contains("between 1 and 86400"));
        }
        for value in ["-1", "1.5", "\"600\""] {
            assert!(
                toml::from_str::<ProviderDefinition>(&format!(
                    "type = \"openai-compatible\"\ntimeout_seconds = {value}\n"
                ))
                .is_err()
            );
        }
        for kind in ["fake", "openai-codex"] {
            let definition: ProviderDefinition =
                toml::from_str(&format!("type = \"{kind}\"\ntimeout_seconds = 600\n")).unwrap();
            let error = provider_from_definition("example", &definition, std::path::Path::new("."))
                .unwrap_err();
            assert!(error.to_string().contains("requires type"));
        }
        for seconds in [1, 86_400] {
            assert!(validate_provider_timeout(Some(seconds)).is_ok());
        }
    }

    #[test]
    fn inline_provider_api_key_loads_and_debug_output_is_redacted() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("config.toml"),
            r#"
provider = "inline"
model = "test-model"

[providers.inline]
type = "openai-compatible"
base_url = "https://example.test/v1"
api_key = "test-inline-key"
"#,
        )
        .unwrap();

        let config = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        let ProviderConfig::OpenAiCompat {
            api_key: Some(ApiKeySource::Inline(api_key)),
            ..
        } = &config.provider
        else {
            panic!("missing inline API key");
        };
        assert_eq!(api_key.expose(), "test-inline-key");
        assert!(!format!("{config:?}").contains("test-inline-key"));
        assert!(
            !serde_json::to_string(&config)
                .unwrap()
                .contains("test-inline-key")
        );
    }

    #[test]
    fn malformed_inline_api_key_is_redacted_from_parse_errors() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("config.toml"),
            r#"
provider = "inline"
model = "test-model"

[providers.inline]
type = "openai-compatible"
base_url = "https://example.test/v1"
api_key = "test-inline-key
"#,
        )
        .unwrap();

        let error = Config::load_from_dir(dir.path().to_path_buf()).unwrap_err();
        let message = format!("{error:#}");
        assert!(message.contains("invalid TOML configuration"));
        assert!(!message.contains("test-inline-key"));
    }

    #[test]
    fn inline_and_environment_provider_api_keys_are_mutually_exclusive() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("config.toml"),
            r#"
provider = "conflict"
model = "test-model"

[providers.conflict]
type = "openai-compatible"
base_url = "https://example.test/v1"
api_key_env = "EXAMPLE_API_KEY"
api_key = "test-inline-key"
"#,
        )
        .unwrap();

        let error = Config::load_from_dir(dir.path().to_path_buf()).unwrap_err();
        let message = format!("{error:#}");
        assert!(message.contains("mutually exclusive"));
        assert!(!message.contains("test-inline-key"));
    }

    #[test]
    fn rejects_authenticated_remote_cleartext_provider_by_default() {
        let definition = ProviderDefinition {
            kind: "openai-compatible".to_string(),
            base_url: Some("http://example.com/v1".to_string()),
            api_key_env: Some("EXAMPLE_API_KEY".to_string()),
            api_key: None,
            default_model: None,
            streaming: None,
            stream_usage: None,
            timeout_seconds: None,
            allow_insecure_http: false,
            routing: None,
        };
        let error = provider_from_definition(
            "remote",
            &definition,
            std::path::Path::new("/tmp/ferrum-config-test"),
        )
        .unwrap_err();
        assert!(error.to_string().contains("cleartext HTTP"));

        let mut inline_definition = definition;
        inline_definition.api_key_env = None;
        inline_definition.api_key = Some(SecretString::new("test-inline-key"));
        let error = provider_from_definition(
            "remote",
            &inline_definition,
            std::path::Path::new("/tmp/ferrum-config-test"),
        )
        .unwrap_err();
        assert!(error.to_string().contains("cleartext HTTP"));
        assert!(!error.to_string().contains("test-inline-key"));
    }

    #[test]
    fn permits_explicit_or_loopback_authenticated_cleartext_provider() {
        let mut definition = ProviderDefinition {
            kind: "openai-compatible".to_string(),
            base_url: Some("http://127.0.0.1:8080/v1".to_string()),
            api_key_env: Some("EXAMPLE_API_KEY".to_string()),
            api_key: None,
            default_model: None,
            streaming: None,
            stream_usage: None,
            timeout_seconds: None,
            allow_insecure_http: false,
            routing: None,
        };
        assert!(
            provider_from_definition(
                "local",
                &definition,
                std::path::Path::new("/tmp/ferrum-config-test"),
            )
            .is_ok()
        );

        definition.base_url = Some("http://example.com/v1".to_string());
        definition.allow_insecure_http = true;
        assert!(
            provider_from_definition(
                "remote",
                &definition,
                std::path::Path::new("/tmp/ferrum-config-test"),
            )
            .is_ok()
        );
    }

    #[test]
    fn permits_authless_remote_cleartext_provider() {
        validate_provider_base_url("authless", "http://example.com/v1", false, false).unwrap();
        assert!(
            validate_provider_base_url(
                "url-auth",
                "http://user:password@example.com/v1",
                false,
                false,
            )
            .is_err()
        );
    }

    #[test]
    fn mcp_server_environment_is_an_explicit_allowlist() {
        let dir = TempDir::new().unwrap();
        fs::write(
            dir.path().join("config.toml"),
            r#"
[[mcp.servers]]
name = "example"
command = "example-server"
env = ["PATH", "HOME"]
"#,
        )
        .unwrap();
        let config = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        assert_eq!(config.mcp_servers[0].env, vec!["PATH", "HOME"]);
    }

    #[test]
    fn cli_mcp_server_allow_filters_configured_servers() {
        let dir = TempDir::new().unwrap();
        fs::write(
            dir.path().join("config.toml"),
            r#"
[[mcp.servers]]
name = "chrome-devtools"
command = "node"

[[mcp.servers]]
name = "web-search"
command = "node"
"#,
        )
        .unwrap();
        let mut config = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        config
            .apply_cli_overrides(
                None,
                None,
                None,
                None,
                Some(true),
                Some(vec!["web-search".to_string()]),
                None,
            )
            .unwrap();
        assert!(config.mcp_enabled);
        assert_eq!(
            config.mcp_server_allow,
            Some(vec!["web-search".to_string()])
        );
    }

    #[test]
    fn cli_mcp_server_allow_rejects_unknown_server() {
        let dir = TempDir::new().unwrap();
        let mut config = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        let error = config
            .apply_cli_overrides(
                None,
                None,
                None,
                None,
                Some(true),
                Some(vec!["missing".to_string()]),
                None,
            )
            .unwrap_err();
        assert!(error.to_string().contains("unknown MCP server"));
    }

    #[test]
    fn uses_provider_default_model_when_model_is_missing() {
        let dir = TempDir::new().unwrap();
        fs::write(
            dir.path().join("config.toml"),
            r#"
provider = "llama-local"

[providers.llama-local]
type = "openai-compatible"
base_url = "http://localhost:8080/v1"
api_key_env = "LLAMA_API_KEY"
default_model = "gemma-4-E4B-it-Q8_0"
"#,
        )
        .unwrap();
        let config = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        assert_eq!(config.provider_name, "llama-local");
        assert_eq!(config.model, "gemma-4-E4B-it-Q8_0");
        assert_eq!(config.provider_model, "gemma-4-E4B-it-Q8_0");
    }

    #[test]
    fn top_level_model_overrides_provider_default_model() {
        let dir = TempDir::new().unwrap();
        fs::write(
            dir.path().join("config.toml"),
            r#"
provider = "llama-local"
model = "explicit-model"

[providers.llama-local]
type = "openai-compatible"
base_url = "http://localhost:8080/v1"
api_key_env = "LLAMA_API_KEY"
default_model = "default-model"
"#,
        )
        .unwrap();
        let config = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        assert_eq!(config.model, "explicit-model");
        assert_eq!(config.provider_model, "explicit-model");
    }

    #[test]
    fn model_definition_overrides_context_and_actual_model() {
        let dir = TempDir::new().unwrap();
        fs::write(
            dir.path().join("config.toml"),
            r#"
provider = "openai-codex"
model = "gpt-test-small"
max_context_tokens = 256000

[providers.openai-codex]
type = "openai-codex"
default_model = "gpt-5.5"

[models.gpt-test-small]
actual_model = "gpt-5.5"
max_context_tokens = 400
"#,
        )
        .unwrap();
        let config = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        assert_eq!(config.provider_name, "openai-codex");
        assert_eq!(config.model, "gpt-test-small");
        assert_eq!(config.provider_model, "gpt-5.5");
        assert_eq!(config.max_context_tokens, 400);
    }

    #[test]
    fn model_definition_can_select_provider() {
        let dir = TempDir::new().unwrap();
        fs::write(
            dir.path().join("config.toml"),
            r#"
provider = "fake"
model = "mini"

[providers.minimax]
type = "openai-compatible"
base_url = "https://api.minimax.io/v1"
api_key_env = "MINIMAX_API_KEY"
default_model = "MiniMax-M2"

[models.mini]
provider = "minimax"
actual_model = "MiniMax-M2"
max_context_tokens = 100000
"#,
        )
        .unwrap();
        let config = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        assert_eq!(config.provider_name, "minimax");
        assert_eq!(config.model, "mini");
        assert_eq!(config.provider_model, "MiniMax-M2");
        assert_eq!(config.max_context_tokens, 100000);
    }

    #[test]
    fn provider_default_model_self_cycle_errors() {
        let dir = TempDir::new().unwrap();
        fs::write(
            dir.path().join("config.toml"),
            r#"
provider = "fake"

[providers.loop]
type = "openai-compatible"
base_url = "http://localhost:8080/v1"
default_model = "loop-model"

[models.loop-model]
provider = "loop"
"#,
        )
        .unwrap();
        let mut config = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        let before = (
            config.provider_name.clone(),
            config.model.clone(),
            config.provider_model.clone(),
            config.max_context_tokens,
        );
        let error = config.set_provider("loop").unwrap_err();
        assert!(error.to_string().contains("configuration cycle"));
        assert_eq!(
            before,
            (
                config.provider_name.clone(),
                config.model.clone(),
                config.provider_model.clone(),
                config.max_context_tokens,
            )
        );
    }

    #[test]
    fn provider_model_cross_cycle_errors() {
        let dir = TempDir::new().unwrap();
        fs::write(
            dir.path().join("config.toml"),
            r#"
provider = "fake"

[providers.a]
type = "openai-compatible"
base_url = "http://localhost:8080/v1"
default_model = "model-b"

[providers.b]
type = "openai-compatible"
base_url = "http://localhost:8081/v1"
default_model = "model-a"

[models.model-a]
provider = "a"

[models.model-b]
provider = "b"
"#,
        )
        .unwrap();
        let mut config = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        let before = (
            config.provider_name.clone(),
            config.model.clone(),
            config.provider_model.clone(),
            config.max_context_tokens,
        );
        let error = config.set_provider("a").unwrap_err();
        assert!(error.to_string().contains("configuration cycle"));
        assert_eq!(
            before,
            (
                config.provider_name.clone(),
                config.model.clone(),
                config.provider_model.clone(),
                config.max_context_tokens,
            )
        );
    }

    #[test]
    fn model_switch_resets_context_budget_to_base_when_no_override() {
        let dir = TempDir::new().unwrap();
        fs::write(
            dir.path().join("config.toml"),
            r#"
provider = "openai-codex"
model = "small"
max_context_tokens = 1000

[providers.openai-codex]
type = "openai-codex"
default_model = "plain"

[models.small]
actual_model = "gpt-5.5"
max_context_tokens = 400
"#,
        )
        .unwrap();
        let mut config = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        assert_eq!(config.max_context_tokens, 400);
        config.set_model("plain").unwrap();
        assert_eq!(config.max_context_tokens, 1000);
    }

    #[test]
    fn model_image_support_defaults_true_and_can_be_disabled() {
        let dir = TempDir::new().unwrap();
        fs::write(
            dir.path().join("config.toml"),
            r#"
provider = "openai-codex"
model = "text-only"

[providers.openai-codex]
type = "openai-codex"
default_model = "vision"

[models.text-only]
actual_model = "text-model"
supports_images = false

[models.vision]
actual_model = "vision-model"
"#,
        )
        .unwrap();
        let mut config = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        assert!(!config.supports_image_input());
        config.set_model("vision").unwrap();
        assert!(config.supports_image_input());
        config.set_model("unconfigured-live-model").unwrap();
        assert!(config.supports_image_input());
    }

    #[test]
    fn quoted_model_names_can_contain_dots_and_hyphens() {
        let dir = TempDir::new().unwrap();
        fs::write(
            dir.path().join("config.toml"),
            r#"
provider = "openai-codex"
model = "gpt-5.5-small-context"

[providers.openai-codex]
type = "openai-codex"
default_model = "gpt-5.5"

[models."gpt-5.5-small-context"]
actual_model = "gpt-5.5"
max_context_tokens = 400
"#,
        )
        .unwrap();
        let config = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        assert_eq!(config.model, "gpt-5.5-small-context");
        assert_eq!(config.provider_model, "gpt-5.5");
        assert_eq!(config.max_context_tokens, 400);
    }

    #[test]
    fn provider_routing_loads_verbatim_and_session_pin_overrides_only() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("config.toml"),
            r#"
provider = "openrouter"
model = "qwen/qwen4-35b-a3b"

[providers.openrouter]
type = "openai-compatible"
base_url = "https://openrouter.ai/api/v1"
routing = { sort = "price", allow_fallbacks = true }
"#,
        )
        .unwrap();
        let mut config = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        let ProviderConfig::OpenAiCompat {
            routing: Some(routing),
            ..
        } = &config.provider
        else {
            panic!("missing provider routing");
        };
        assert_eq!(routing["sort"], "price");
        assert_eq!(routing["allow_fallbacks"], true);
        assert!(config.session_hosts_pin().is_none());

        config
            .set_session_hosts_pin(Some("darkbloom/int4"))
            .unwrap();
        assert_eq!(config.session_hosts_pin(), Some("darkbloom/int4"));
        let ProviderConfig::OpenAiCompat {
            routing: Some(routing),
            ..
        } = &config.provider
        else {
            panic!("missing provider routing");
        };
        assert_eq!(routing["only"], serde_json::json!(["darkbloom/int4"]));
        assert_eq!(routing["sort"], "price");
        assert_eq!(routing["allow_fallbacks"], true);

        config.set_session_hosts_pin(None).unwrap();
        assert!(config.session_hosts_pin().is_none());
        let ProviderConfig::OpenAiCompat {
            routing: Some(routing),
            ..
        } = &config.provider
        else {
            panic!("missing provider routing");
        };
        assert!(routing.get("only").is_none());
        assert_eq!(routing["sort"], "price");
    }

    #[test]
    fn provider_routing_rejects_non_table_and_non_compatible_providers() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("config.toml"),
            r#"
provider = "inline"
model = "test-model"

[providers.inline]
type = "openai-compatible"
base_url = "https://example.test/v1"
routing = "price"
"#,
        )
        .unwrap();
        let error = Config::load_from_dir(dir.path().to_path_buf()).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("providers.inline.routing must be a table"),
            "{error}"
        );

        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("config.toml"),
            r#"
provider = "codex"
model = "gpt-5.5"

[providers.codex]
type = "openai-codex"
routing = { sort = "price" }
"#,
        )
        .unwrap();
        let error = Config::load_from_dir(dir.path().to_path_buf()).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("routing requires type = \"openai-compatible\""),
            "{error}"
        );
    }

    #[test]
    fn parses_markdown_config_and_defaults_to_off() {
        let dir = TempDir::new().unwrap();
        let default_config = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        assert_eq!(default_config.markdown, MarkdownMode::Off);

        fs::write(dir.path().join("config.toml"), "markdown = \"auto\"\n").unwrap();
        let config = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        assert_eq!(config.markdown, MarkdownMode::Auto);

        fs::write(dir.path().join("config.toml"), "markdown = \"on\"\n").unwrap();
        let error = Config::load_from_dir(dir.path().to_path_buf()).unwrap_err();
        assert!(
            error.to_string().contains("unsupported markdown mode: on"),
            "{error}"
        );
    }

    #[test]
    fn save_markdown_mode_preserves_comments_and_reloads() {
        let dir = TempDir::new().unwrap();
        fs::write(
            dir.path().join("config.toml"),
            "# keep this comment\nmarkdown = \"off\" # keep preference comment\nthinking = \"high\"\n",
        )
        .unwrap();
        let mut config = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        assert_eq!(config.markdown, MarkdownMode::Off);
        config.save_markdown_mode(MarkdownMode::Auto).unwrap();
        assert_eq!(config.markdown, MarkdownMode::Auto);
        let text = fs::read_to_string(dir.path().join("config.toml")).unwrap();
        assert!(text.contains("# keep this comment"), "{text}");
        assert!(text.contains("# keep preference comment"), "{text}");
        assert!(text.contains("thinking = \"high\""), "{text}");
        let reloaded = Config::load_from_dir(dir.path().to_path_buf()).unwrap();
        assert_eq!(reloaded.markdown, MarkdownMode::Auto);
    }
}
