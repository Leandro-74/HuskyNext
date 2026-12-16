use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use directories::BaseDirs;
use serde_json::{Map, Value, json};
use toml_edit::{Array as TomlArray, DocumentMut, Item as TomlItem, Value as TomlValue};

use crate::notify::{AlertKind, Harness};

const MANAGED_MARKER: &str = "huskynext-managed";
const OPENCODE_PLUGIN_TEMPLATE: &str = include_str!("../integrations/opencode/huskynext.ts");

const CLAUDE_HOOKS: [(&str, &str, AlertKind); 3] = [
    (
        "Notification",
        "permission_prompt|elicitation_dialog|elicitation_url_dialog|agent_needs_input",
        AlertKind::Attention,
    ),
    ("Stop", "", AlertKind::Complete),
    ("StopFailure", "", AlertKind::Error),
];

#[derive(Debug, thiserror::Error)]
pub enum IntegrationError {
    #[error("Could not locate the user's home directory.")]
    NoHome,
    #[error("Could not locate the HuskyNext executable: {0}")]
    NoExecutable(String),
    #[error("{harness} was not found. Looked for {location}.")]
    HarnessNotFound { harness: Harness, location: String },
    #[error("{path} already exists and is not managed by HuskyNext.")]
    Conflict { path: PathBuf },
    #[error("Failed to read {path}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("Failed to write {path}: {source}")]
    Write {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("Failed to parse {path}: {message}")]
    Parse { path: PathBuf, message: String },
    #[error("{path} has an unexpected structure: {message}")]
    Structure { path: PathBuf, message: String },
    #[error("Failed to serialize the configuration for {path}: {message}")]
    Serialize { path: PathBuf, message: String },
}

#[derive(Debug, Clone)]
pub struct Installer {
    home: PathBuf,
    config_root: PathBuf,
    claude_home: PathBuf,
    codex_home: PathBuf,
    exe: PathBuf,
    search_path: Vec<PathBuf>,
}

impl Installer {
    pub fn system() -> Result<Self, IntegrationError> {
        let Some(dirs) = BaseDirs::new() else {
            return Err(IntegrationError::NoHome);
        };
        let home = dirs.home_dir().to_path_buf();
        let exe = std::env::current_exe()
            .map_err(|error| IntegrationError::NoExecutable(error.to_string()))?;
        let search_path = std::env::var_os("PATH")
            .map(|paths| std::env::split_paths(&paths).collect())
            .unwrap_or_default();
        Ok(Self {
            config_root: env_path("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config")),
            claude_home: env_path("CLAUDE_CONFIG_DIR").unwrap_or_else(|| home.join(".claude")),
            codex_home: env_path("CODEX_HOME").unwrap_or_else(|| home.join(".codex")),
            home,
            exe,
            search_path,
        })
    }

    pub fn at(home: impl Into<PathBuf>, exe: impl Into<PathBuf>) -> Self {
        let home = home.into();
        Self {
            config_root: home.join(".config"),
            claude_home: home.join(".claude"),
            codex_home: home.join(".codex"),
            home,
            exe: exe.into(),
            search_path: Vec::new(),
        }
    }

    pub fn detect(&self, harness: Harness) -> bool {
        match harness {
            Harness::OpenCode => self.opencode_dir().is_dir() || self.binary_on_path("opencode"),
            Harness::Antigravity => {
                self.antigravity_dir().is_dir() || self.binary_on_path("antigravity")
            }
            Harness::ClaudeCode => self.claude_dir().is_dir() || self.binary_on_path("claude"),
            Harness::Codex => self.codex_dir().is_dir() || self.binary_on_path("codex"),
            Harness::Cursor => self.cursor_dir().is_dir() || self.binary_on_path("cursor"),
        }
    }

    pub fn install(&self, harness: Harness) -> Result<PathBuf, IntegrationError> {
        if !self.detect(harness) {
            return Err(IntegrationError::HarnessNotFound {
                harness,
                location: self.expected_location(harness),
            });
        }

        match harness {
            Harness::OpenCode => self.install_opencode(),
            Harness::Antigravity => self.install_antigravity(),
            Harness::ClaudeCode => self.install_claude_code(),
            Harness::Codex => self.install_codex(),
            Harness::Cursor => self.install_cursor(),
        }
    }

    pub fn uninstall(&self, harness: Harness) -> Result<PathBuf, IntegrationError> {
        match harness {
            Harness::OpenCode => self.uninstall_opencode(),
            Harness::Antigravity => self.uninstall_antigravity(),
            Harness::ClaudeCode => self.uninstall_claude_code(),
            Harness::Codex => self.uninstall_codex(),
            Harness::Cursor => self.uninstall_cursor(),
        }
    }

    pub fn is_integrated(&self, harness: Harness) -> bool {
        self.check_integrated(harness).unwrap_or(false)
    }

    fn check_integrated(&self, harness: Harness) -> Result<bool, IntegrationError> {
        match harness {
            Harness::OpenCode => {
                let path = self.opencode_plugin_path();
                let Some(existing) = read_optional(&path)? else {
                    return Ok(false);
                };
                // A managed plugin counts as integrated even when edited by
                // hand, as long as it still invokes the current executable:
                // startup restoration must not silently overwrite user
                // changes, but a stale executable path must be repaired.
                // The path must appear as a quoted string so a longer path
                // merely sharing the prefix does not count.
                let exe_plain = self.exe.to_string_lossy().into_owned();
                let quoted_plain = [
                    format!("\"{exe_plain}\""),
                    format!("'{exe_plain}'"),
                    format!("`{exe_plain}`"),
                ];
                Ok(is_managed_opencode_plugin(&existing)
                    && (existing.contains(&self.opencode_executable_json()?)
                        || quoted_plain.iter().any(|q| existing.contains(q.as_str()))))
            }
            Harness::Antigravity => {
                let path = self.antigravity_hooks_path();
                let Some(existing) = read_optional(&path)? else {
                    return Ok(false);
                };
                let root = parse_json_object(&path, Some(&existing))?;
                Ok(root.get("huskynext") == Some(&self.antigravity_hooks()))
            }
            Harness::ClaudeCode => {
                let path = self.claude_settings_path();
                let Some(existing) = read_optional(&path)? else {
                    return Ok(false);
                };
                let root = parse_json_object(&path, Some(&existing))?;
                let Some(hooks) = root.get("hooks").and_then(Value::as_object) else {
                    return Ok(false);
                };
                let all_present = CLAUDE_HOOKS.iter().all(|(event, _, kind)| {
                    let expected = self.claude_command(*kind);
                    event_hooks(hooks, event).any(|hook| {
                        hook.get("command").and_then(Value::as_str) == Some(expected.as_str())
                    })
                });
                Ok(all_present && count_managed_hooks(hooks, &is_claude_managed_command) == 3)
            }
            Harness::Codex => {
                let path = self.codex_config_path();
                let Some(existing) = read_optional(&path)? else {
                    return Ok(false);
                };
                let doc = parse_toml_document(&path, Some(&existing))?;
                let Some(item) = doc.as_table().get("notify") else {
                    return Ok(false);
                };
                Ok(codex_notify_matches_desired(item, &self.exe))
            }
            Harness::Cursor => {
                let path = self.cursor_hooks_path();
                let Some(existing) = read_optional(&path)? else {
                    return Ok(false);
                };
                let root = parse_json_object(&path, Some(&existing))?;
                let Some(hooks) = root.get("hooks").and_then(Value::as_object) else {
                    return Ok(false);
                };
                let entries = self.cursor_entries();
                let all_present = entries.iter().all(|(event, command)| {
                    hooks
                        .get(*event)
                        .and_then(Value::as_array)
                        .is_some_and(|items| {
                            items.iter().any(|item| {
                                item.get("command").and_then(Value::as_str)
                                    == Some(command.as_str())
                            })
                        })
                });
                Ok(all_present
                    && count_managed_cursor_entries(hooks, &is_cursor_managed_command) == 2)
            }
        }
    }

    fn expected_location(&self, harness: Harness) -> String {
        let (root, binary) = match harness {
            Harness::OpenCode => (self.opencode_dir(), "opencode"),
            Harness::Antigravity => (self.antigravity_dir(), "antigravity"),
            Harness::ClaudeCode => (self.claude_dir(), "claude"),
            Harness::Codex => (self.codex_dir(), "codex"),
            Harness::Cursor => (self.cursor_dir(), "cursor"),
        };
        format!("{} or `{binary}` on PATH", root.display())
    }

    fn binary_on_path(&self, name: &str) -> bool {
        self.search_path.iter().any(|dir| {
            #[cfg(windows)]
            {
                ["exe", "cmd", "bat", "com"]
                    .iter()
                    .any(|ext| dir.join(format!("{name}.{ext}")).is_file())
            }
            #[cfg(not(windows))]
            {
                dir.join(name).is_file()
            }
        })
    }

    fn opencode_dir(&self) -> PathBuf {
        self.config_root.join("opencode")
    }

    fn opencode_plugin_path(&self) -> PathBuf {
        self.opencode_dir().join("plugins").join("huskynext.ts")
    }

    fn claude_dir(&self) -> PathBuf {
        self.claude_home.clone()
    }

    fn claude_settings_path(&self) -> PathBuf {
        self.claude_dir().join("settings.json")
    }

    fn antigravity_dir(&self) -> PathBuf {
        self.home.join(".gemini")
    }

    fn antigravity_hooks_path(&self) -> PathBuf {
        self.antigravity_dir().join("config").join("hooks.json")
    }

    fn codex_dir(&self) -> PathBuf {
        self.codex_home.clone()
    }

    fn codex_config_path(&self) -> PathBuf {
        self.codex_dir().join("config.toml")
    }

    fn codex_backup_path(&self) -> PathBuf {
        self.home
            .join(".huskynext")
            .join("integrations")
            .join("codex-notify-backup.json")
    }

    fn cursor_dir(&self) -> PathBuf {
        self.home.join(".cursor")
    }

    fn cursor_hooks_path(&self) -> PathBuf {
        self.cursor_dir().join("hooks.json")
    }

    fn opencode_executable_json(&self) -> Result<String, IntegrationError> {
        let exe = self.exe.to_string_lossy();
        serde_json::to_string(exe.as_ref()).map_err(|error| IntegrationError::Serialize {
            path: self.opencode_plugin_path(),
            message: error.to_string(),
        })
    }

    fn opencode_plugin_content(&self) -> Result<String, IntegrationError> {
        let exe_json = self.opencode_executable_json()?;
        let needle = "execFile(\"huskynext\"";
        if !OPENCODE_PLUGIN_TEMPLATE.contains(needle) {
            return Err(IntegrationError::Structure {
                path: self.opencode_plugin_path(),
                message: "the bundled OpenCode plugin template has no executable placeholder"
                    .to_string(),
            });
        }
        let plugin = OPENCODE_PLUGIN_TEMPLATE.replacen(needle, &format!("execFile({exe_json}"), 1);
        Ok(format!(
            "// {MANAGED_MARKER}: installed by HuskyNext; disable the harness in HuskyNext to remove it.\n{plugin}"
        ))
    }

    fn install_opencode(&self) -> Result<PathBuf, IntegrationError> {
        let path = self.opencode_plugin_path();
        if let Some(existing) = read_optional(&path)?
            && !is_managed_opencode_plugin(&existing)
        {
            return Err(IntegrationError::Conflict { path });
        }
        let content = self.opencode_plugin_content()?;
        write_file(&path, &content)?;
        Ok(path)
    }

    fn uninstall_opencode(&self) -> Result<PathBuf, IntegrationError> {
        let path = self.opencode_plugin_path();
        let existing = read_optional(&path)?;
        let managed = existing.as_deref().is_some_and(is_managed_opencode_plugin);
        let is_link = fs::symlink_metadata(&path)
            .map(|metadata| metadata.file_type().is_symlink())
            .unwrap_or(false);
        if managed {
            remove_file_if_exists(&path)?;
            // A plugin installed through a symlink leaves the (now
            // dangling) link behind; remove it so the plugins directory
            // can go away too.
            if is_link {
                let _ = fs::remove_file(&path);
            }
            if let Some(parent) = path.parent() {
                let _ = fs::remove_dir(parent);
            }
        } else if existing.is_none() && is_link {
            // Dangling plugin link (target already gone): ours to clean.
            // An unmanaged plugin reachable through a link is left alone.
            let _ = fs::remove_file(&path);
            if let Some(parent) = path.parent() {
                let _ = fs::remove_dir(parent);
            }
        }
        Ok(path)
    }

    fn claude_command(&self, kind: AlertKind) -> String {
        format!(
            "{} --hook claude-code {}",
            quote_executable(&self.exe),
            kind.label()
        )
    }

    fn install_claude_code(&self) -> Result<PathBuf, IntegrationError> {
        let path = self.claude_settings_path();
        let existing = read_optional(&path)?;
        let mut root = parse_json_object(&path, existing.as_deref())?;
        let mut hooks = take_json_object(&mut root, "hooks", &path)?;

        remove_managed_hooks(&mut hooks, &is_claude_managed_command);

        for (event, matcher, kind) in CLAUDE_HOOKS {
            let entry = json!({
                "matcher": matcher,
                "hooks": [{
                    "type": "command",
                    "command": self.claude_command(kind),
                    "timeout": 10,
                }],
            });
            let value = hooks
                .entry(event.to_string())
                .or_insert_with(|| Value::Array(Vec::new()));
            let Value::Array(items) = value else {
                return Err(IntegrationError::Structure {
                    path: path.clone(),
                    message: format!("hooks.{event} must be an array"),
                });
            };
            items.push(entry);
        }

        root.insert("hooks".to_string(), Value::Object(hooks));
        write_json_object(&path, &root)?;
        Ok(path)
    }

    fn uninstall_claude_code(&self) -> Result<PathBuf, IntegrationError> {
        let path = self.claude_settings_path();
        let Some(existing) = read_optional(&path)? else {
            return Ok(path);
        };
        let mut root = parse_json_object(&path, Some(&existing))?;
        let Some(Value::Object(mut hooks)) = root.remove("hooks") else {
            return Ok(path);
        };
        let changed = remove_managed_hooks(&mut hooks, &is_claude_managed_command);
        if changed {
            if !hooks.is_empty() {
                root.insert("hooks".to_string(), Value::Object(hooks));
            }
            write_json_object(&path, &root)?;
        }
        Ok(path)
    }

    fn antigravity_hooks(&self) -> Value {
        let exe = quote_executable(&self.exe);
        json!({
            "Stop": [{
                "type": "command",
                "command": format!("{exe} --hook antigravity stop"),
                "timeout": 10,
            }],
            "PreToolUse": [{
                "matcher": "ask_question",
                "hooks": [{
                    "type": "command",
                    "command": format!("{exe} --hook antigravity attention"),
                    "timeout": 10,
                }],
            }],
        })
    }

    fn install_antigravity(&self) -> Result<PathBuf, IntegrationError> {
        let path = self.antigravity_hooks_path();
        let existing = read_optional(&path)?;
        let mut root = parse_json_object(&path, existing.as_deref())?;
        if let Some(group) = root.get("huskynext")
            && !is_managed_antigravity_group(group)
        {
            return Err(IntegrationError::Conflict { path });
        }
        root.insert("huskynext".to_string(), self.antigravity_hooks());
        write_json_object(&path, &root)?;
        Ok(path)
    }

    fn uninstall_antigravity(&self) -> Result<PathBuf, IntegrationError> {
        let path = self.antigravity_hooks_path();
        let Some(existing) = read_optional(&path)? else {
            return Ok(path);
        };
        let mut root = parse_json_object(&path, Some(&existing))?;
        if root
            .get("huskynext")
            .is_some_and(is_managed_antigravity_group)
            && root.remove("huskynext").is_some()
        {
            write_json_object(&path, &root)?;
        }
        Ok(path)
    }

    fn codex_notify_array(&self) -> TomlArray {
        let mut array = TomlArray::new();
        array.push(self.exe.to_string_lossy().as_ref());
        array.push("--hook");
        array.push("codex");
        array.push("complete");
        array
    }

    fn codex_backup_snippet(path: &Path, item: &TomlItem) -> Result<String, IntegrationError> {
        let Some(value) = item.as_value() else {
            return Err(IntegrationError::Structure {
                path: path.to_path_buf(),
                message: "notify must be a value".to_string(),
            });
        };
        Ok(value.to_string().trim().to_string())
    }

    fn read_codex_backup(&self) -> Result<Option<String>, IntegrationError> {
        let path = self.codex_backup_path();
        let Some(text) = read_optional(&path)? else {
            return Ok(None);
        };
        let value: Value =
            serde_json::from_str(&text).map_err(|error| IntegrationError::Parse {
                path: path.clone(),
                message: error.to_string(),
            })?;
        let snippet = value.get("notify").and_then(Value::as_str).ok_or_else(|| {
            IntegrationError::Structure {
                path: path.clone(),
                message: "missing notify backup".to_string(),
            }
        })?;
        Ok(Some(snippet.to_string()))
    }

    fn install_codex(&self) -> Result<PathBuf, IntegrationError> {
        let path = self.codex_config_path();
        let existing = read_optional(&path)?;
        let mut doc = parse_toml_document(&path, existing.as_deref())?;
        let backup_path = self.codex_backup_path();

        let current = doc.as_table().get("notify").cloned();
        match current {
            Some(item) if is_codex_managed_notify(&item) => {}
            Some(item) => {
                let snippet = Self::codex_backup_snippet(&path, &item)?;
                let payload = json!({ "notify": snippet }).to_string();
                write_file(&backup_path, &payload)?;
            }
            None => remove_file_if_exists(&backup_path)?,
        }

        let desired = TomlItem::Value(TomlValue::Array(self.codex_notify_array()));
        doc.as_table_mut().insert("notify", desired);
        write_file(&path, &toml_text(&doc))?;
        Ok(path)
    }

    fn uninstall_codex(&self) -> Result<PathBuf, IntegrationError> {
        let path = self.codex_config_path();
        let backup_path = self.codex_backup_path();
        let Some(existing) = read_optional(&path)? else {
            remove_file_if_exists(&backup_path)?;
            return Ok(path);
        };
        let mut doc = parse_toml_document(&path, Some(&existing))?;
        let current_is_ours = doc
            .as_table()
            .get("notify")
            .is_some_and(is_codex_managed_notify);
        if current_is_ours {
            // A corrupt backup must not strand our hook in place: fall
            // back to removing `notify` and dropping the backup. A backup
            // that cannot even be read is different: fail without touching
            // the config, so the user's original value is not lost.
            let backup_snippet = match self.read_codex_backup() {
                Ok(snippet) => snippet,
                Err(IntegrationError::Read { source, .. })
                    if source.kind() == io::ErrorKind::InvalidData =>
                {
                    None
                }
                Err(error @ IntegrationError::Read { .. }) => return Err(error),
                Err(_) => None,
            };
            let restored_item = backup_snippet
                .and_then(|snippet| {
                    parse_toml_document(&backup_path, Some(&format!("notify = {snippet}\n"))).ok()
                })
                .and_then(|restored| restored.as_table().get("notify").cloned());
            match restored_item {
                Some(item) => {
                    doc.as_table_mut().insert("notify", item);
                }
                None => {
                    doc.as_table_mut().remove("notify");
                }
            }
            write_file(&path, &toml_text(&doc))?;
            remove_file_if_exists(&backup_path)?;
        } else {
            remove_file_if_exists(&backup_path)?;
        }
        Ok(path)
    }

    fn cursor_entries(&self) -> [(&'static str, String); 2] {
        let exe = quote_executable(&self.exe);
        [
            ("stop", format!("{exe} --hook cursor complete")),
            ("postToolUseFailure", format!("{exe} --hook cursor error")),
        ]
    }

    fn install_cursor(&self) -> Result<PathBuf, IntegrationError> {
        let path = self.cursor_hooks_path();
        let existing = read_optional(&path)?;
        let mut root = parse_json_object(&path, existing.as_deref())?;
        root.entry("version".to_string()).or_insert(json!(1));
        let mut hooks = take_json_object(&mut root, "hooks", &path)?;

        remove_managed_cursor_entries(&mut hooks, &is_cursor_managed_command);
        for (event, command) in self.cursor_entries() {
            let value = hooks
                .entry(event.to_string())
                .or_insert_with(|| Value::Array(Vec::new()));
            let Value::Array(items) = value else {
                return Err(IntegrationError::Structure {
                    path: path.clone(),
                    message: format!("hooks.{event} must be an array"),
                });
            };
            items.push(json!({ "command": command, "timeout": 10 }));
        }

        root.insert("hooks".to_string(), Value::Object(hooks));
        write_json_object(&path, &root)?;
        Ok(path)
    }

    fn uninstall_cursor(&self) -> Result<PathBuf, IntegrationError> {
        let path = self.cursor_hooks_path();
        let Some(existing) = read_optional(&path)? else {
            return Ok(path);
        };
        let mut root = parse_json_object(&path, Some(&existing))?;
        let Some(Value::Object(mut hooks)) = root.remove("hooks") else {
            return Ok(path);
        };
        let changed = remove_managed_cursor_entries(&mut hooks, &is_cursor_managed_command);
        if changed {
            if hooks.is_empty() && root.len() == 1 && root.get("version") == Some(&json!(1)) {
                remove_file_if_exists(&path)?;
            } else {
                if !hooks.is_empty() {
                    root.insert("hooks".to_string(), Value::Object(hooks));
                }
                write_json_object(&path, &root)?;
            }
        }
        Ok(path)
    }
}

fn collect_hook_commands(value: &Value, commands: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            if let Some(Value::String(command)) = map.get("command") {
                commands.push(command.clone());
            }
            for child in map.values() {
                collect_hook_commands(child, commands);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_hook_commands(item, commands);
            }
        }
        _ => {}
    }
}

fn is_managed_antigravity_command(command: &str) -> bool {
    let tokens: Vec<&str> = command.split_whitespace().collect();
    let has_pair = |flag: &str, harness: &str| {
        tokens
            .windows(2)
            .any(|pair| pair[0] == flag && pair[1] == harness)
    };
    let normalized = command.replace('\\', "/");
    has_pair("--hook", "antigravity")
        || has_pair("--from", "antigravity")
        || tokens.contains(&"--from=antigravity")
        || normalized.split_whitespace().any(|token| {
            token
                .trim_matches(['"', '\''])
                .ends_with("/antigravity/notify.sh")
        })
}

fn is_managed_antigravity_group(value: &Value) -> bool {
    let mut commands = Vec::new();
    collect_hook_commands(value, &mut commands);
    commands
        .iter()
        .any(|command| is_managed_antigravity_command(command))
}

fn is_managed_opencode_plugin(content: &str) -> bool {
    content.contains(MANAGED_MARKER) || content.contains("id: \"huskynext-notify\"")
}

fn is_claude_managed_command(command: &str) -> bool {
    command.contains("--from claude-code") || command.contains("--hook claude-code")
}

fn is_cursor_managed_command(command: &str) -> bool {
    command.contains("--from cursor")
        || command.contains("--hook cursor")
        || command.contains("integrations/cursor/notify.sh")
        || command.contains("integrations\\cursor\\notify.sh")
}

fn is_codex_managed_notify(item: &TomlItem) -> bool {
    let Some(array) = item.as_array() else {
        return false;
    };
    let Some(values) = array
        .iter()
        .map(|value| value.as_str())
        .collect::<Option<Vec<_>>>()
    else {
        return false;
    };
    values
        .windows(2)
        .any(|pair| pair == ["--hook", "codex"] || pair == ["--from", "codex"])
}

fn codex_notify_matches_desired(item: &TomlItem, exe: &Path) -> bool {
    let Some(array) = item.as_array() else {
        return false;
    };
    let Some(values) = array
        .iter()
        .map(|value| value.as_str())
        .collect::<Option<Vec<_>>>()
    else {
        return false;
    };
    let exe = exe.to_string_lossy();
    values.len() == 4
        && values[0] == exe.as_ref()
        && values[1] == "--hook"
        && values[2] == "codex"
        && values[3] == "complete"
}

fn event_hooks<'a>(hooks: &'a Map<String, Value>, event: &str) -> impl Iterator<Item = &'a Value> {
    hooks
        .get(event)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .flat_map(|group| {
            group
                .get("hooks")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
        })
}

fn count_managed_hooks(hooks: &Map<String, Value>, predicate: &dyn Fn(&str) -> bool) -> usize {
    let mut count = 0;
    for groups in hooks.values().filter_map(Value::as_array) {
        for group in groups {
            if let Some(nested) = group.get("hooks").and_then(Value::as_array) {
                count += nested
                    .iter()
                    .filter(|hook| hook_command_matches(hook, predicate))
                    .count();
            } else if hook_command_matches(group, predicate) {
                count += 1;
            }
        }
    }
    count
}

fn count_managed_cursor_entries(
    hooks: &Map<String, Value>,
    predicate: &dyn Fn(&str) -> bool,
) -> usize {
    hooks
        .values()
        .filter_map(Value::as_array)
        .flatten()
        .filter(|entry| hook_command_matches(entry, predicate))
        .count()
}

fn parse_json_object(
    path: &Path,
    content: Option<&str>,
) -> Result<Map<String, Value>, IntegrationError> {
    let Some(text) = content else {
        return Ok(Map::new());
    };
    if text.trim().is_empty() {
        return Ok(Map::new());
    }
    let value: Value = serde_json::from_str(text).map_err(|error| IntegrationError::Parse {
        path: path.to_path_buf(),
        message: error.to_string(),
    })?;
    match value {
        Value::Object(map) => Ok(map),
        _ => Err(IntegrationError::Structure {
            path: path.to_path_buf(),
            message: "expected a JSON object".to_string(),
        }),
    }
}

fn take_json_object(
    root: &mut Map<String, Value>,
    key: &str,
    path: &Path,
) -> Result<Map<String, Value>, IntegrationError> {
    match root.remove(key) {
        Some(Value::Object(map)) => Ok(map),
        Some(_) => Err(IntegrationError::Structure {
            path: path.to_path_buf(),
            message: format!("{key} must be an object"),
        }),
        None => Ok(Map::new()),
    }
}

fn write_json_object(path: &Path, root: &Map<String, Value>) -> Result<(), IntegrationError> {
    if root.is_empty() {
        remove_file_if_exists(path)?;
        return Ok(());
    }
    let mut text = serde_json::to_string_pretty(&Value::Object(root.clone())).map_err(|error| {
        IntegrationError::Serialize {
            path: path.to_path_buf(),
            message: error.to_string(),
        }
    })?;
    text.push('\n');
    write_file(path, &text)
}

fn hook_command_matches(value: &Value, predicate: &dyn Fn(&str) -> bool) -> bool {
    value
        .get("command")
        .and_then(Value::as_str)
        .is_some_and(predicate)
}

fn remove_managed_hooks(hooks: &mut Map<String, Value>, predicate: &dyn Fn(&str) -> bool) -> bool {
    let mut changed = false;
    let mut empty_events = Vec::new();

    for (event, value) in hooks.iter_mut() {
        let Value::Array(items) = value else {
            continue;
        };
        let mut kept = Vec::new();
        let mut removed_here = false;
        for mut item in std::mem::take(items) {
            let mut remove_item = false;
            if let Value::Object(object) = &mut item {
                if let Some(Value::Array(nested)) = object.get_mut("hooks") {
                    let before = nested.len();
                    nested.retain(|hook| !hook_command_matches(hook, predicate));
                    if nested.len() != before {
                        changed = true;
                        removed_here = true;
                        remove_item = nested.is_empty();
                    }
                } else {
                    remove_item = hook_command_matches(&item, predicate);
                }
            }
            if remove_item {
                changed = true;
                removed_here = true;
            } else {
                kept.push(item);
            }
        }
        *items = kept;
        if removed_here && items.is_empty() {
            empty_events.push(event.clone());
        }
    }

    for event in empty_events {
        hooks.remove(&event);
    }

    changed
}

fn remove_managed_cursor_entries(
    hooks: &mut Map<String, Value>,
    predicate: &dyn Fn(&str) -> bool,
) -> bool {
    let mut changed = false;
    let mut empty_events = Vec::new();

    for (event, value) in hooks.iter_mut() {
        let Value::Array(items) = value else {
            continue;
        };
        let before = items.len();
        items.retain(|item| !hook_command_matches(item, predicate));
        let removed_here = items.len() != before;
        if removed_here {
            changed = true;
        }
        if removed_here && items.is_empty() {
            empty_events.push(event.clone());
        }
    }

    for event in empty_events {
        hooks.remove(&event);
    }

    changed
}

fn parse_toml_document(
    path: &Path,
    content: Option<&str>,
) -> Result<DocumentMut, IntegrationError> {
    let Some(text) = content else {
        return Ok(DocumentMut::new());
    };
    if text.trim().is_empty() {
        return Ok(DocumentMut::new());
    }
    text.parse::<DocumentMut>()
        .map_err(|error| IntegrationError::Parse {
            path: path.to_path_buf(),
            message: error.to_string(),
        })
}

fn toml_text(doc: &DocumentMut) -> String {
    let mut text = doc.to_string();
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text
}

#[cfg(windows)]
fn quote_executable(path: &Path) -> String {
    format!("\"{}\"", path.display())
}

#[cfg(not(windows))]
fn quote_executable(path: &Path) -> String {
    format!("'{}'", path.to_string_lossy().replace('\'', "'\\''"))
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).and_then(|value| resolve_env_dir(&value))
}

fn resolve_env_dir(value: &std::ffi::OsStr) -> Option<PathBuf> {
    // Blank values are ignored, but the path itself is used verbatim: a
    // directory name may legitimately start or end with a space, and
    // non-UTF8 values are still usable paths on Unix.
    if value.to_str().is_some_and(|text| text.trim().is_empty()) {
        return None;
    }
    let path = PathBuf::from(value);
    path.is_absolute().then_some(path)
}

fn read_optional(path: &Path) -> Result<Option<String>, IntegrationError> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(IntegrationError::Read {
            path: path.to_path_buf(),
            source,
        }),
    }
}

fn write_file(path: &Path, content: &str) -> Result<(), IntegrationError> {
    let write_error = |source| IntegrationError::Write {
        path: path.to_path_buf(),
        source,
    };

    // A symlinked target (e.g. a dotfiles-managed config) is written
    // through, so the link keeps pointing at the real file.
    let effective_path = resolved_target(path);

    if let Some(parent) = effective_path.parent() {
        fs::create_dir_all(parent).map_err(write_error)?;
    }

    let file_name = effective_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("config");
    let temp_path = effective_path.with_file_name(format!(
        ".{file_name}.{}.{}.tmp",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0)
    ));

    let mut created = false;
    let result = (|| {
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temp_path).map_err(write_error)?;
        created = true;
        file.write_all(content.as_bytes()).map_err(write_error)?;
        file.sync_all().map_err(write_error)?;
        drop(file);

        #[cfg(unix)]
        if let Ok(metadata) = fs::metadata(&effective_path) {
            fs::set_permissions(&temp_path, metadata.permissions()).map_err(write_error)?;
        }

        // A failed rename leaves the original file untouched.
        fs::rename(&temp_path, &effective_path).map_err(write_error)?;

        Ok(())
    })();

    if result.is_err() && created {
        let _ = fs::remove_file(&temp_path);
    }

    result
}

/// Resolve a symlinked final component through the whole link chain to
/// its target (relative links resolve against the link's directory, even
/// when the final target does not exist yet). Non-links and unresolvable
/// links are returned unchanged.
fn resolved_target(path: &Path) -> PathBuf {
    let mut current = path.to_path_buf();
    for _ in 0..40 {
        let is_link = fs::symlink_metadata(&current)
            .map(|metadata| metadata.file_type().is_symlink())
            .unwrap_or(false);
        if !is_link {
            break;
        }
        let Ok(target) = fs::read_link(&current) else {
            break;
        };
        let next = if target.is_absolute() {
            target
        } else {
            current
                .parent()
                .map(|parent| parent.join(&target))
                .unwrap_or(target)
        };
        if next == current {
            break;
        }
        current = next;
    }
    if fs::symlink_metadata(&current)
        .map(|metadata| metadata.file_type().is_symlink())
        .unwrap_or(false)
        && let Ok(canonical) = fs::canonicalize(&current)
    {
        return canonical;
    }
    current
}

fn remove_file_if_exists(path: &Path) -> Result<(), IntegrationError> {
    // Removal follows symlinks like write_file does: deleting the link
    // itself would leave the managed content behind at the target. A link
    // to a directory has no managed file to remove, so the link itself
    // goes instead of failing on the directory.
    let target = resolved_target(path);
    let target_is_dir =
        target != path && fs::metadata(&target).map(|m| m.is_dir()).unwrap_or(false);
    if target_is_dir {
        // Windows needs remove_dir for directory symlinks, Unix remove_file.
        return match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(first) => match fs::remove_dir(path) {
                Ok(()) => Ok(()),
                Err(_) if first.kind() == io::ErrorKind::NotFound => Ok(()),
                Err(_) => Err(IntegrationError::Write {
                    path: path.to_path_buf(),
                    source: first,
                }),
            },
        };
    }
    match fs::remove_file(&target) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(IntegrationError::Write {
            path: path.to_path_buf(),
            source,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_home(label: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let home = std::env::temp_dir().join(format!(
            "huskynext-integrations-{}-{}-{unique}",
            std::process::id(),
            label
        ));
        fs::create_dir_all(&home).unwrap();
        home
    }

    fn cleanup(home: &Path) {
        let _ = fs::remove_dir_all(home);
    }

    fn fake_exe() -> PathBuf {
        PathBuf::from("/opt/huskynext/bin/huskynext")
    }

    #[test]
    fn detects_harnesses_by_their_config_directory() {
        let home = temp_home("detect");
        let installer = Installer::at(&home, fake_exe());

        for harness in Harness::ALL {
            assert!(
                !installer.detect(harness),
                "{harness} should not be detected"
            );
        }

        fs::create_dir_all(home.join(".config/opencode")).unwrap();
        fs::create_dir_all(home.join(".claude")).unwrap();
        fs::create_dir_all(home.join(".gemini")).unwrap();
        fs::create_dir_all(home.join(".codex")).unwrap();
        fs::create_dir_all(home.join(".cursor")).unwrap();

        for harness in Harness::ALL {
            assert!(installer.detect(harness), "{harness} should be detected");
        }
        cleanup(&home);
    }

    #[test]
    fn install_refuses_when_harness_is_not_found() {
        let home = temp_home("missing");
        let installer = Installer::at(&home, fake_exe());
        let error = installer.install(Harness::OpenCode).unwrap_err();
        assert!(matches!(
            error,
            IntegrationError::HarnessNotFound {
                harness: Harness::OpenCode,
                ..
            }
        ));
        cleanup(&home);
    }

    #[test]
    fn opencode_plugin_is_installed_with_absolute_executable_and_removed() {
        let home = temp_home("opencode");
        fs::create_dir_all(home.join(".config/opencode")).unwrap();
        let installer = Installer::at(&home, fake_exe());
        let plugin_path = home.join(".config/opencode/plugins/huskynext.ts");

        let installed = installer.install(Harness::OpenCode).unwrap();
        assert_eq!(installed, plugin_path);
        let content = fs::read_to_string(&plugin_path).unwrap();
        assert!(content.contains(MANAGED_MARKER));
        assert!(content.contains("execFile(\"/opt/huskynext/bin/huskynext\""));
        assert!(content.contains("--hook"));
        assert!(!content.contains("execFile(\"huskynext\""));

        installer.install(Harness::OpenCode).unwrap();
        installer.uninstall(Harness::OpenCode).unwrap();
        assert!(!plugin_path.exists());
        installer.uninstall(Harness::OpenCode).unwrap();
        cleanup(&home);
    }

    #[test]
    fn opencode_install_preserves_unmanaged_plugin() {
        let home = temp_home("opencode-conflict");
        let plugin_path = home.join(".config/opencode/plugins/huskynext.ts");
        fs::create_dir_all(plugin_path.parent().unwrap()).unwrap();
        fs::write(&plugin_path, "// custom plugin\n").unwrap();
        let installer = Installer::at(&home, fake_exe());

        let error = installer.install(Harness::OpenCode).unwrap_err();
        assert!(matches!(error, IntegrationError::Conflict { .. }));
        assert_eq!(
            fs::read_to_string(&plugin_path).unwrap(),
            "// custom plugin\n"
        );

        installer.uninstall(Harness::OpenCode).unwrap();
        assert_eq!(
            fs::read_to_string(&plugin_path).unwrap(),
            "// custom plugin\n"
        );
        cleanup(&home);
    }

    #[test]
    fn opencode_uninstall_removes_legacy_plugin() {
        let home = temp_home("opencode-legacy");
        let plugin_path = home.join(".config/opencode/plugins/huskynext.ts");
        fs::create_dir_all(plugin_path.parent().unwrap()).unwrap();
        fs::write(
            &plugin_path,
            "export default Plugin.define({ id: \"huskynext-notify\" })\n",
        )
        .unwrap();
        let installer = Installer::at(&home, fake_exe());

        installer.uninstall(Harness::OpenCode).unwrap();
        assert!(!plugin_path.exists());
        cleanup(&home);
    }

    #[test]
    fn claude_hooks_are_merged_idempotently_and_removed() {
        let home = temp_home("claude");
        let settings_path = home.join(".claude/settings.json");
        fs::create_dir_all(settings_path.parent().unwrap()).unwrap();
        fs::write(
            &settings_path,
            r##"{
  "model": "opus",
  "hooks": {
    "Stop": [
      {
        "matcher": "",
        "hooks": [
          { "type": "command", "command": "echo user-hook" }
        ]
      }
    ],
    "PreToolUse": [
      { "matcher": "Bash", "hooks": [] }
    ]
  }
}"##,
        )
        .unwrap();
        let installer = Installer::at(&home, fake_exe());

        installer.install(Harness::ClaudeCode).unwrap();
        installer.install(Harness::ClaudeCode).unwrap();
        let root: Value =
            serde_json::from_str(&fs::read_to_string(&settings_path).unwrap()).unwrap();
        assert_eq!(root["model"], "opus");
        assert_eq!(root["hooks"]["PreToolUse"][0]["matcher"], "Bash");
        assert_eq!(root["hooks"]["Stop"].as_array().unwrap().len(), 2);
        assert_eq!(root["hooks"]["Notification"].as_array().unwrap().len(), 1);
        assert_eq!(root["hooks"]["StopFailure"].as_array().unwrap().len(), 1);

        let text = fs::read_to_string(&settings_path).unwrap();
        assert_eq!(text.matches("--hook claude-code attention").count(), 1);
        assert_eq!(text.matches("--hook claude-code complete").count(), 1);
        assert_eq!(text.matches("--hook claude-code error").count(), 1);
        assert!(text.contains("echo user-hook"));

        installer.uninstall(Harness::ClaudeCode).unwrap();
        let root: Value =
            serde_json::from_str(&fs::read_to_string(&settings_path).unwrap()).unwrap();
        assert_eq!(root["model"], "opus");
        assert_eq!(root["hooks"]["Stop"].as_array().unwrap().len(), 1);
        assert_eq!(
            root["hooks"]["Stop"][0]["hooks"][0]["command"],
            "echo user-hook"
        );
        assert!(root["hooks"].get("Notification").is_none());
        assert!(root["hooks"].get("StopFailure").is_none());
        cleanup(&home);
    }

    #[test]
    fn claude_uninstall_removes_legacy_notify_hooks() {
        let home = temp_home("claude-legacy");
        let settings_path = home.join(".claude/settings.json");
        fs::create_dir_all(settings_path.parent().unwrap()).unwrap();
        fs::write(
            &settings_path,
            r##"{
  "hooks": {
    "Stop": [
      {
        "matcher": "",
        "hooks": [
          { "type": "command", "command": "huskynext --notify complete --from claude-code >/dev/null" }
        ]
      }
    ]
  }
}"##,
        )
        .unwrap();
        let installer = Installer::at(&home, fake_exe());

        installer.uninstall(Harness::ClaudeCode).unwrap();
        assert!(!settings_path.exists());
        cleanup(&home);
    }

    #[test]
    fn claude_install_rejects_invalid_json_without_changing_it() {
        let home = temp_home("claude-invalid");
        let settings_path = home.join(".claude/settings.json");
        fs::create_dir_all(settings_path.parent().unwrap()).unwrap();
        fs::write(&settings_path, "{ not json").unwrap();
        let installer = Installer::at(&home, fake_exe());

        let error = installer.install(Harness::ClaudeCode).unwrap_err();
        assert!(matches!(error, IntegrationError::Parse { .. }));
        assert_eq!(fs::read_to_string(&settings_path).unwrap(), "{ not json");
        cleanup(&home);
    }

    #[test]
    fn antigravity_hooks_are_merged_and_removed() {
        let home = temp_home("antigravity");
        let hooks_path = home.join(".gemini/config/hooks.json");
        fs::create_dir_all(hooks_path.parent().unwrap()).unwrap();
        fs::write(&hooks_path, r##"{"other":{"Stop":[]}}"##).unwrap();
        let installer = Installer::at(&home, fake_exe());

        installer.install(Harness::Antigravity).unwrap();
        let root: Value = serde_json::from_str(&fs::read_to_string(&hooks_path).unwrap()).unwrap();
        assert!(root.get("other").is_some());
        assert_eq!(
            root["huskynext"]["PreToolUse"][0]["matcher"],
            "ask_question"
        );
        let text = fs::read_to_string(&hooks_path).unwrap();
        assert!(text.contains("--hook antigravity stop"));
        assert!(text.contains("--hook antigravity attention"));

        installer.uninstall(Harness::Antigravity).unwrap();
        let root: Value = serde_json::from_str(&fs::read_to_string(&hooks_path).unwrap()).unwrap();
        assert!(root.get("huskynext").is_none());
        assert!(root.get("other").is_some());
        cleanup(&home);
    }

    #[test]
    fn codex_notify_is_added_preserving_the_rest_of_the_file_and_removed() {
        let home = temp_home("codex");
        let config_path = home.join(".codex/config.toml");
        fs::create_dir_all(config_path.parent().unwrap()).unwrap();
        fs::write(
            &config_path,
            "# user config\nmodel = \"gpt-5\"\n\n[profiles.fast]\napproval = \"never\"\n",
        )
        .unwrap();
        let installer = Installer::at(&home, fake_exe());

        installer.install(Harness::Codex).unwrap();
        installer.install(Harness::Codex).unwrap();
        let text = fs::read_to_string(&config_path).unwrap();
        assert!(text.contains("# user config"));
        assert!(text.contains("model = \"gpt-5\""));
        assert!(text.contains("[profiles.fast]"));
        assert_eq!(text.matches("notify =").count(), 1);
        assert!(text.contains("--hook"));
        assert!(text.contains("codex"));
        assert!(
            !home
                .join(".huskynext/integrations/codex-notify-backup.json")
                .exists()
        );

        installer.uninstall(Harness::Codex).unwrap();
        let text = fs::read_to_string(&config_path).unwrap();
        assert!(!text.contains("notify"));
        assert!(text.contains("model = \"gpt-5\""));
        assert!(text.contains("[profiles.fast]"));
        cleanup(&home);
    }

    #[test]
    fn codex_existing_notify_is_restored_after_uninstall() {
        let home = temp_home("codex-existing");
        let config_path = home.join(".codex/config.toml");
        fs::create_dir_all(config_path.parent().unwrap()).unwrap();
        let original = "model = \"gpt-5\"\nnotify = [\"my-notify\", \"--flag\"]\n";
        fs::write(&config_path, original).unwrap();
        let installer = Installer::at(&home, fake_exe());

        installer.install(Harness::Codex).unwrap();
        let installed = fs::read_to_string(&config_path).unwrap();
        assert!(installed.contains("--hook"));
        assert!(!installed.contains("my-notify"));
        assert!(
            home.join(".huskynext/integrations/codex-notify-backup.json")
                .exists()
        );

        installer.install(Harness::Codex).unwrap();
        installer.uninstall(Harness::Codex).unwrap();
        let restored = fs::read_to_string(&config_path).unwrap();
        assert!(restored.contains("model = \"gpt-5\""));
        assert!(restored.contains("notify = [\"my-notify\", \"--flag\"]"));
        assert!(
            !home
                .join(".huskynext/integrations/codex-notify-backup.json")
                .exists()
        );
        cleanup(&home);
    }

    #[test]
    fn codex_uninstall_keeps_user_changed_notify() {
        let home = temp_home("codex-changed");
        let config_path = home.join(".codex/config.toml");
        fs::create_dir_all(config_path.parent().unwrap()).unwrap();
        let installer = Installer::at(&home, fake_exe());

        installer.install(Harness::Codex).unwrap();
        fs::write(&config_path, "notify = [\"other\"]\n").unwrap();
        installer.uninstall(Harness::Codex).unwrap();
        assert_eq!(
            fs::read_to_string(&config_path).unwrap(),
            "notify = [\"other\"]\n"
        );
        cleanup(&home);
    }

    #[test]
    fn cursor_hooks_are_merged_and_removed() {
        let home = temp_home("cursor");
        let hooks_path = home.join(".cursor/hooks.json");
        fs::create_dir_all(hooks_path.parent().unwrap()).unwrap();
        fs::write(
            &hooks_path,
            r##"{
  "version": 1,
  "hooks": {
    "stop": [{ "command": "echo user-stop", "timeout": 5 }],
    "beforeSubmitPrompt": [{ "command": "echo prompt", "timeout": 5 }]
  }
}"##,
        )
        .unwrap();
        let installer = Installer::at(&home, fake_exe());

        installer.install(Harness::Cursor).unwrap();
        installer.install(Harness::Cursor).unwrap();
        let root: Value = serde_json::from_str(&fs::read_to_string(&hooks_path).unwrap()).unwrap();
        assert_eq!(root["version"], 1);
        assert_eq!(
            root["hooks"]["beforeSubmitPrompt"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert_eq!(root["hooks"]["stop"].as_array().unwrap().len(), 2);
        assert_eq!(
            root["hooks"]["postToolUseFailure"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        let text = fs::read_to_string(&hooks_path).unwrap();
        assert_eq!(text.matches("--hook cursor complete").count(), 1);
        assert_eq!(text.matches("--hook cursor error").count(), 1);
        assert!(text.contains("echo user-stop"));

        installer.uninstall(Harness::Cursor).unwrap();
        let root: Value = serde_json::from_str(&fs::read_to_string(&hooks_path).unwrap()).unwrap();
        assert_eq!(root["hooks"]["stop"].as_array().unwrap().len(), 1);
        assert_eq!(root["hooks"]["stop"][0]["command"], "echo user-stop");
        assert!(root["hooks"].get("postToolUseFailure").is_none());
        assert_eq!(
            root["hooks"]["beforeSubmitPrompt"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        cleanup(&home);
    }

    #[test]
    fn is_integrated_tracks_install_and_uninstall_for_every_harness() {
        let home = temp_home("is-integrated");
        fs::create_dir_all(home.join(".config/opencode")).unwrap();
        fs::create_dir_all(home.join(".claude")).unwrap();
        fs::create_dir_all(home.join(".gemini")).unwrap();
        fs::create_dir_all(home.join(".codex")).unwrap();
        fs::create_dir_all(home.join(".cursor")).unwrap();
        let installer = Installer::at(&home, fake_exe());

        for harness in Harness::ALL {
            assert!(
                !installer.is_integrated(harness),
                "{harness} starts uninstalled"
            );
            installer.install(harness).unwrap();
            assert!(
                installer.is_integrated(harness),
                "{harness} should be integrated"
            );
            installer.uninstall(harness).unwrap();
            assert!(
                !installer.is_integrated(harness),
                "{harness} should be removed"
            );
        }
        cleanup(&home);
    }

    #[test]
    fn uninstall_without_install_is_a_noop() {
        let home = temp_home("noop");
        let installer = Installer::at(&home, fake_exe());
        for harness in Harness::ALL {
            installer.uninstall(harness).unwrap();
        }
        assert!(!home.join(".huskynext").exists());
        cleanup(&home);
    }

    #[test]
    fn install_and_uninstall_preserve_unrelated_empty_hook_arrays() {
        let home = temp_home("preserve-empty-events");
        fs::create_dir_all(home.join(".claude")).unwrap();
        fs::create_dir_all(home.join(".cursor")).unwrap();
        let claude_path = home.join(".claude/settings.json");
        fs::write(
            &claude_path,
            r#"{"hooks":{"SubagentStop":[],"Notification":[{"matcher":"","hooks":[{"type":"command","command":"echo user"}]}]}}"#,
        )
        .unwrap();
        let cursor_path = home.join(".cursor/hooks.json");
        fs::write(&cursor_path, r#"{"version":1,"hooks":{"preCompact":[]}}"#).unwrap();
        let installer = Installer::at(&home, fake_exe());

        installer.install(Harness::ClaudeCode).unwrap();
        installer.install(Harness::Cursor).unwrap();
        installer.uninstall(Harness::ClaudeCode).unwrap();
        installer.uninstall(Harness::Cursor).unwrap();

        let claude: Value =
            serde_json::from_str(&fs::read_to_string(&claude_path).unwrap()).unwrap();
        assert_eq!(claude["hooks"]["SubagentStop"], json!([]));
        assert_eq!(
            claude["hooks"]["Notification"][0]["hooks"][0]["command"],
            "echo user"
        );
        let cursor: Value =
            serde_json::from_str(&fs::read_to_string(&cursor_path).unwrap()).unwrap();
        assert_eq!(cursor["hooks"]["preCompact"], json!([]));
        cleanup(&home);
    }

    #[test]
    fn antigravity_foreign_huskynext_group_is_preserved() {
        let home = temp_home("antigravity-foreign");
        let hooks_dir = home.join(".gemini/config");
        fs::create_dir_all(&hooks_dir).unwrap();
        let hooks_path = hooks_dir.join("hooks.json");
        let foreign = r#"{"huskynext":{"Stop":[{"type":"command","command":"echo mine"}]}}"#;
        fs::write(&hooks_path, foreign).unwrap();
        let installer = Installer::at(&home, fake_exe());

        let error = installer.install(Harness::Antigravity).unwrap_err();
        assert!(matches!(error, IntegrationError::Conflict { .. }));
        installer.uninstall(Harness::Antigravity).unwrap();
        assert_eq!(fs::read_to_string(&hooks_path).unwrap(), foreign);

        fs::write(
            &hooks_path,
            r#"{"huskynext":{"Stop":[{"type":"command","command":"huskynext --notify complete --from antigravity"}]}}"#,
        )
        .unwrap();
        installer.uninstall(Harness::Antigravity).unwrap();
        if hooks_path.exists() {
            let root: Value =
                serde_json::from_str(&fs::read_to_string(&hooks_path).unwrap()).unwrap();
            assert!(root.get("huskynext").is_none());
        }
        cleanup(&home);
    }

    #[test]
    fn antigravity_managed_detection_uses_command_tokens() {
        let home = temp_home("antigravity-tokens");
        let hooks_dir = home.join(".gemini/config");
        fs::create_dir_all(&hooks_dir).unwrap();
        let hooks_path = hooks_dir.join("hooks.json");
        let foreign = r#"{"huskynext":{"Stop":[{"type":"command","command":"my-wrapper --hook antigravity-custom"}]}}"#;
        fs::write(&hooks_path, foreign).unwrap();
        let installer = Installer::at(&home, fake_exe());

        assert!(installer.install(Harness::Antigravity).is_err());
        installer.uninstall(Harness::Antigravity).unwrap();
        assert_eq!(fs::read_to_string(&hooks_path).unwrap(), foreign);

        fs::write(
            &hooks_path,
            r#"{"huskynext":{"Stop":[{"type":"command","command":"C:\\tools\\integrations\\antigravity\\notify.sh"}]}}"#,
        )
        .unwrap();
        installer.uninstall(Harness::Antigravity).unwrap();
        if hooks_path.exists() {
            let root: Value =
                serde_json::from_str(&fs::read_to_string(&hooks_path).unwrap()).unwrap();
            assert!(root.get("huskynext").is_none());
        }
        cleanup(&home);
    }

    #[test]
    fn codex_uninstall_removes_our_hook_when_the_backup_is_corrupt() {
        let home = temp_home("codex-corrupt-backup");
        let codex_dir = home.join(".codex");
        fs::create_dir_all(&codex_dir).unwrap();
        let config_path = codex_dir.join("config.toml");
        fs::write(
            &config_path,
            "notify = [\"/opt/huskynext/bin/huskynext\", \"--hook\", \"codex\", \"complete\"]\n",
        )
        .unwrap();
        let backup_path = home.join(".huskynext/integrations/codex-notify-backup.json");
        fs::create_dir_all(backup_path.parent().unwrap()).unwrap();
        fs::write(&backup_path, "{not json").unwrap();
        let installer = Installer::at(&home, fake_exe());

        installer.uninstall(Harness::Codex).unwrap();

        let doc = parse_toml_document(
            &config_path,
            Some(&fs::read_to_string(&config_path).unwrap()),
        )
        .unwrap();
        assert!(doc.as_table().get("notify").is_none());
        assert!(!backup_path.exists());
        cleanup(&home);
    }

    #[test]
    fn codex_uninstall_aborts_when_the_backup_cannot_be_read() {
        let home = temp_home("codex-unreadable-backup");
        let codex_dir = home.join(".codex");
        fs::create_dir_all(&codex_dir).unwrap();
        let config_path = codex_dir.join("config.toml");
        let config_text =
            "notify = [\"/opt/huskynext/bin/huskynext\", \"--hook\", \"codex\", \"complete\"]\n";
        fs::write(&config_path, config_text).unwrap();
        let backup_path = home.join(".huskynext/integrations/codex-notify-backup.json");
        fs::create_dir_all(&backup_path).unwrap();
        let installer = Installer::at(&home, fake_exe());

        let error = installer.uninstall(Harness::Codex).unwrap_err();
        assert!(matches!(error, IntegrationError::Read { .. }));
        assert_eq!(fs::read_to_string(&config_path).unwrap(), config_text);
        cleanup(&home);
    }

    #[test]
    fn codex_uninstall_treats_a_non_utf8_backup_as_corrupt() {
        let home = temp_home("codex-nonutf8-backup");
        let codex_dir = home.join(".codex");
        fs::create_dir_all(&codex_dir).unwrap();
        let config_path = codex_dir.join("config.toml");
        fs::write(
            &config_path,
            "notify = [\"/opt/huskynext/bin/huskynext\", \"--hook\", \"codex\", \"complete\"]\n",
        )
        .unwrap();
        let backup_path = home.join(".huskynext/integrations/codex-notify-backup.json");
        fs::create_dir_all(backup_path.parent().unwrap()).unwrap();
        fs::write(&backup_path, [0xFFu8, 0xFE]).unwrap();
        let installer = Installer::at(&home, fake_exe());

        installer.uninstall(Harness::Codex).unwrap();

        let doc = parse_toml_document(
            &config_path,
            Some(&fs::read_to_string(&config_path).unwrap()),
        )
        .unwrap();
        assert!(doc.as_table().get("notify").is_none());
        assert!(!backup_path.exists());
        cleanup(&home);
    }

    #[test]
    fn env_dir_resolution_rejects_blank_and_relative_values() {
        use std::ffi::OsStr;

        assert_eq!(resolve_env_dir(OsStr::new("")), None);
        assert_eq!(resolve_env_dir(OsStr::new("   ")), None);
        assert_eq!(resolve_env_dir(OsStr::new("relative/path")), None);
        #[cfg(not(windows))]
        assert_eq!(
            resolve_env_dir(OsStr::new("/abs/path")),
            Some(PathBuf::from("/abs/path"))
        );
        #[cfg(windows)]
        assert_eq!(
            resolve_env_dir(OsStr::new(r"C:\abs\path")),
            Some(PathBuf::from(r"C:\abs\path"))
        );
        #[cfg(not(windows))]
        assert_eq!(resolve_env_dir(OsStr::new(r"C:\abs\path")), None);
        #[cfg(windows)]
        assert_eq!(
            resolve_env_dir(OsStr::new(r"C:\abs\path ")),
            Some(PathBuf::from(r"C:\abs\path "))
        );
        #[cfg(not(windows))]
        assert_eq!(
            resolve_env_dir(OsStr::new("/abs/path ")),
            Some(PathBuf::from("/abs/path "))
        );
        #[cfg(unix)]
        {
            use std::ffi::OsString;
            use std::os::unix::ffi::OsStringExt;

            let non_utf8 = OsString::from_vec(vec![b'/', 0xFF]);
            assert_eq!(
                resolve_env_dir(&non_utf8),
                Some(PathBuf::from(non_utf8.clone()))
            );
        }
    }

    #[test]
    fn harness_directories_honor_config_locations() {
        let home = temp_home("custom-dirs");
        let mut installer = Installer::at(&home, fake_exe());
        installer.config_root = home.join("xdg");
        installer.codex_home = home.join("codex-home");
        installer.claude_home = home.join("claude-home");
        fs::create_dir_all(home.join("xdg/opencode")).unwrap();
        fs::create_dir_all(home.join("codex-home")).unwrap();
        fs::create_dir_all(home.join("claude-home")).unwrap();

        assert!(installer.detect(Harness::OpenCode));
        assert!(installer.detect(Harness::Codex));
        assert!(installer.detect(Harness::ClaudeCode));
        assert_eq!(
            installer.opencode_plugin_path(),
            home.join("xdg/opencode/plugins/huskynext.ts")
        );
        assert_eq!(
            installer.codex_config_path(),
            home.join("codex-home/config.toml")
        );
        assert_eq!(
            installer.claude_settings_path(),
            home.join("claude-home/settings.json")
        );
        cleanup(&home);
    }

    #[test]
    fn modified_managed_opencode_plugin_counts_as_integrated() {
        let home = temp_home("opencode-modified");
        let plugin_path = home.join(".config/opencode/plugins/huskynext.ts");
        fs::create_dir_all(plugin_path.parent().unwrap()).unwrap();
        let installer = Installer::at(&home, fake_exe());
        installer.install(Harness::OpenCode).unwrap();

        let mut content = fs::read_to_string(&plugin_path).unwrap();
        content.push_str("\n// user tweak\n");
        fs::write(&plugin_path, &content).unwrap();

        assert!(installer.is_integrated(Harness::OpenCode));

        let single_quoted = content.replace(
            "execFile(\"/opt/huskynext/bin/huskynext\"",
            "execFile('/opt/huskynext/bin/huskynext'",
        );
        fs::write(&plugin_path, &single_quoted).unwrap();
        assert!(installer.is_integrated(Harness::OpenCode));

        let backtick_quoted = content.replace(
            "\"/opt/huskynext/bin/huskynext\"",
            "`/opt/huskynext/bin/huskynext`",
        );
        fs::write(&plugin_path, &backtick_quoted).unwrap();
        assert!(installer.is_integrated(Harness::OpenCode));

        let stale = content.replace("/opt/huskynext/bin/huskynext", "/old/bin/huskynext");
        fs::write(&plugin_path, &stale).unwrap();
        assert!(!installer.is_integrated(Harness::OpenCode));

        let legacy_suffix = content.replace(
            "/opt/huskynext/bin/huskynext",
            "/opt/huskynext/bin/huskynext-legacy",
        );
        fs::write(&plugin_path, &legacy_suffix).unwrap();
        assert!(!installer.is_integrated(Harness::OpenCode));
        cleanup(&home);
    }

    #[test]
    fn cursor_uninstall_removes_file_left_with_only_the_version_key() {
        let home = temp_home("cursor-cleanup");
        fs::create_dir_all(home.join(".cursor")).unwrap();
        let hooks_path = home.join(".cursor/hooks.json");
        let installer = Installer::at(&home, fake_exe());

        installer.install(Harness::Cursor).unwrap();
        assert!(hooks_path.exists());

        installer.uninstall(Harness::Cursor).unwrap();
        assert!(!hooks_path.exists());
        cleanup(&home);
    }

    #[cfg(unix)]
    #[test]
    fn write_through_symlink_keeps_the_link() {
        use std::os::unix::fs::symlink;

        let home = temp_home("write-symlink");
        let real = home.join("real.json");
        fs::write(&real, "{}\n").unwrap();
        let link = home.join("link.json");
        symlink(&real, &link).unwrap();

        write_file(&link, "{\"a\":1}\n").unwrap();

        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(fs::read_to_string(&real).unwrap(), "{\"a\":1}\n");
        cleanup(&home);
    }

    #[cfg(unix)]
    #[test]
    fn new_files_are_created_owner_only() {
        use std::os::unix::fs::PermissionsExt;

        let home = temp_home("write-mode");
        let path = home.join("sub/settings.json");

        write_file(&path, "{}\n").unwrap();

        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        cleanup(&home);
    }

    #[cfg(unix)]
    #[test]
    fn cursor_uninstall_removes_the_symlink_target_and_keeps_the_link() {
        use std::os::unix::fs::symlink;

        let home = temp_home("cursor-symlink");
        fs::create_dir_all(home.join(".cursor")).unwrap();
        fs::create_dir_all(home.join("dotfiles")).unwrap();
        let target = home.join("dotfiles/hooks.json");
        fs::write(&target, "{}\n").unwrap();
        let link = home.join(".cursor/hooks.json");
        symlink(&target, &link).unwrap();
        let installer = Installer::at(&home, fake_exe());

        installer.install(Harness::Cursor).unwrap();
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert!(
            fs::read_to_string(&target)
                .unwrap()
                .contains("--hook cursor")
        );

        installer.uninstall(Harness::Cursor).unwrap();
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert!(!target.exists());
        cleanup(&home);
    }

    #[cfg(unix)]
    #[test]
    fn write_through_a_broken_symlink_creates_its_target() {
        use std::os::unix::fs::symlink;

        let home = temp_home("write-broken-symlink");
        let target = home.join("dotfiles/sub/settings.json");
        let link = home.join("settings.json");
        symlink(&target, &link).unwrap();

        write_file(&link, "{\"a\":1}\n").unwrap();

        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(fs::read_to_string(&target).unwrap(), "{\"a\":1}\n");
        assert_eq!(fs::read_to_string(&link).unwrap(), "{\"a\":1}\n");
        cleanup(&home);
    }

    #[cfg(unix)]
    #[test]
    fn write_and_remove_follow_a_symlink_chain() {
        use std::os::unix::fs::symlink;

        let home = temp_home("symlink-chain");
        let real = home.join("shared.json");
        fs::write(&real, "{}\n").unwrap();
        let middle = home.join("middle.json");
        symlink(&real, &middle).unwrap();
        let link = home.join("link.json");
        symlink(&middle, &link).unwrap();

        write_file(&link, "{\"b\":2}\n").unwrap();
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert!(
            fs::symlink_metadata(&middle)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(fs::read_to_string(&real).unwrap(), "{\"b\":2}\n");

        remove_file_if_exists(&link).unwrap();
        assert!(!real.exists());
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        cleanup(&home);
    }

    #[cfg(unix)]
    #[test]
    fn removing_a_symlink_to_a_directory_removes_the_link() {
        use std::os::unix::fs::symlink;

        let home = temp_home("symlink-to-dir");
        let dir = home.join("realdir");
        fs::create_dir_all(&dir).unwrap();
        let link = home.join("linkdir");
        symlink(&dir, &link).unwrap();

        remove_file_if_exists(&link).unwrap();

        assert!(fs::symlink_metadata(&link).is_err());
        assert!(dir.is_dir());
        cleanup(&home);
    }

    #[cfg(unix)]
    #[test]
    fn opencode_uninstall_preserves_an_unmanaged_symlink_plugin() {
        use std::os::unix::fs::symlink;

        let home = temp_home("opencode-unmanaged-link");
        let plugins_dir = home.join(".config/opencode/plugins");
        fs::create_dir_all(&plugins_dir).unwrap();
        let target = home.join("myplugin.ts");
        fs::write(&target, "// mine\n").unwrap();
        let link = plugins_dir.join("huskynext.ts");
        symlink(&target, &link).unwrap();
        let installer = Installer::at(&home, fake_exe());

        installer.uninstall(Harness::OpenCode).unwrap();
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(fs::read_to_string(&target).unwrap(), "// mine\n");

        fs::remove_file(&target).unwrap();
        installer.uninstall(Harness::OpenCode).unwrap();
        assert!(fs::symlink_metadata(&link).is_err());
        cleanup(&home);
    }
}
