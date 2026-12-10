//! Sistema de atualização automática a partir do GitHub.
//!
//! Fluxo:
//! 1. Consulta a Release mais recente de `Briff1/ResoRust`. Se a tag dela
//!    (ex.: `v0.2.0`) for maior que a versão deste executável, há uma
//!    atualização baixável (o asset `.exe` da Release).
//! 2. Se o repositório ainda não tiver nenhuma Release, compara o commit
//!    `main` com o commit embutido na compilação (`RESORUST_GIT_SHA`): se
//!    houver mudanças, avisa mesmo assim — nesse caso, sem asset, o botão
//!    apenas abre a página da atualização no GitHub.
//!
//! Toda a rede roda em threads separadas (ver `app.rs`) e qualquer falha
//! (offline, timeout, GitHub fora do ar) é silenciosa para quem está usando
//! o app: o ResoRust continua funcionando 100% offline.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

pub const REPO: &str = "Briff1/ResoRust";
pub const REPO_URL: &str = "https://github.com/Briff1/ResoRust";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Commit do repositório usado nesta compilação (definido pelo `build.rs`).
pub const BUILD_SHA: &str = env!("RESORUST_GIT_SHA");

#[derive(Clone, Debug)]
pub struct UpdateInfo {
    /// Chave estável desta atualização (tag da Release ou SHA do commit).
    /// É o que guardamos ao dispensar o pop-up ("Agora não").
    pub key: String,
    /// Versão mais recente, sem o `v` (ex.: `0.2.0`).
    pub latest_version: String,
    pub title: Option<String>,
    /// Corpo da Release ou mensagem do commit mais recente.
    pub notes: Option<String>,
    pub html_url: String,
    /// URL direta do `.exe` a baixar, quando a atualização veio de uma Release.
    pub asset_url: Option<String>,
    pub asset_name: Option<String>,
    pub asset_size: Option<u64>,
}

#[derive(Clone, Debug)]
pub enum CheckOutcome {
    UpToDate,
    Available(UpdateInfo),
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn short_sha(sha: &str) -> String {
    if sha == "unknown" || sha.is_empty() {
        return "desconhecido".to_owned();
    }
    sha.chars().take(7).collect()
}

/// `"v0.2.0"` / `"0.2.0"` / `"1.0"` -> `(1, 0, 0)` etc. Ignora sufixos `-beta`.
pub fn parse_version(text: &str) -> Option<(u64, u64, u64)> {
    let text = text.trim().trim_start_matches('v');
    let text = text.split(['-', '+']).next()?;
    let mut parts = [0u64; 3];
    for (index, part) in text.split('.').take(3).enumerate() {
        let digits: String = part.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.is_empty() {
            return None;
        }
        parts[index] = digits.parse().ok()?;
    }
    Some((parts[0], parts[1], parts[2]))
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    match (parse_version(candidate), parse_version(current)) {
        (Some(candidate), Some(current)) => candidate > current,
        _ => {
            let candidate = candidate.trim().trim_start_matches('v');
            let current = current.trim().trim_start_matches('v');
            candidate != current && candidate > current
        }
    }
}

/// Extrai a `version` da seção `[package]` de um `Cargo.toml`.
pub fn parse_cargo_version(toml: &str) -> Option<String> {
    let mut in_package = false;
    for line in toml.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_package = line == "[package]";
            continue;
        }
        if in_package && line.starts_with("version") {
            if let Some(start) = line.find('"') {
                if let Some(end) = line[start + 1..].find('"') {
                    return Some(line[start + 1..start + 1 + end].to_owned());
                }
            }
        }
    }
    None
}

fn agent(timeout: Duration, global: bool) -> ureq::Agent {
    let mut config = ureq::Agent::config_builder()
        .user_agent(format!("ResoRust/{CURRENT_VERSION}"))
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(6)))
        .timeout_per_read(Some(Duration::from_secs(20)));
    if global {
        config = config.timeout_global(Some(timeout));
    }
    config.build().new_agent()
}

fn get_text(agent: &ureq::Agent, url: &str) -> Result<(u16, String), String> {
    let mut response = agent
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|error| format!("sem conexão com o GitHub ({error})"))?;
    let status = response.status().as_u16();
    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|error| format!("resposta inválida do GitHub ({error})"))?;
    Ok((status, body))
}

fn get_json(agent: &ureq::Agent, url: &str) -> Result<(u16, Value), String> {
    let (status, body) = get_text(agent, url)?;
    if status != 200 {
        return Ok((status, Value::Null));
    }
    serde_json::from_str(&body)
        .map(|json| (status, json))
        .map_err(|error| format!("resposta inválida do GitHub ({error})"))
}

/// Escolhe o asset `.exe` (preferindo o nome com `windows`) de uma Release.
fn pick_asset(release: &Value) -> (Option<String>, Option<String>, Option<u64>) {
    let Some(assets) = release.get("assets").and_then(Value::as_array) else {
        return (None, None, None);
    };
    let mut fallback: Option<(String, String, Option<u64>)> = None;
    for asset in assets {
        let name = asset.get("name").and_then(Value::as_str).unwrap_or("");
        let url = asset
            .get("browser_download_url")
            .and_then(Value::as_str)
            .unwrap_or("");
        if name.is_empty() || url.is_empty() {
            continue;
        }
        let size = asset.get("size").and_then(Value::as_u64);
        let lower = name.to_lowercase();
        if lower.ends_with(".exe") && lower.contains("windows") {
            return (Some(name.to_owned()), Some(url.to_owned()), size);
        }
        if lower.ends_with(".exe") && fallback.is_none() {
            fallback = Some((name.to_owned(), url.to_owned(), size));
        }
    }
    match fallback {
        Some((name, url, size)) => (Some(name), Some(url), size),
        None => (None, None, None),
    }
}

/// Checa o GitHub na thread chamadora. Bloqueante — chamar só em background.
pub fn check_for_update() -> Result<CheckOutcome, String> {
    let agent = agent(Duration::from_secs(12), true);
    let latest_url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let (status, release) = get_json(&agent, &latest_url)?;

    if status == 200 {
        let tag = release
            .get("tag_name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        if tag.is_empty() || !is_newer(&tag, CURRENT_VERSION) {
            return Ok(CheckOutcome::UpToDate);
        }
        let latest_version = tag.trim_start_matches('v').to_owned();
        let (asset_name, asset_url, asset_size) = pick_asset(&release);
        return Ok(CheckOutcome::Available(UpdateInfo {
            key: tag.clone(),
            latest_version,
            title: release
                .get("name")
                .and_then(Value::as_str)
                .filter(|name| !name.trim().is_empty())
                .map(str::to_owned),
            notes: release
                .get("body")
                .and_then(Value::as_str)
                .filter(|body| !body.trim().is_empty())
                .map(str::to_owned),
            html_url: release
                .get("html_url")
                .and_then(Value::as_str)
                .unwrap_or(REPO_URL)
                .to_owned(),
            asset_url,
            asset_name,
            asset_size,
        }));
    }

    if status != 404 {
        return Err(format!("o GitHub respondeu HTTP {status}"));
    }

    // Ainda não há nenhuma Release publicada: compara commits do `main`.
    check_commits(&agent)
}

fn check_commits(agent: &ureq::Agent) -> Result<CheckOutcome, String> {
    let (status, commit) = get_json(
        agent,
        &format!("https://api.github.com/repos/{REPO}/commits/main"),
    )?;
    if status != 200 {
        return Err(format!("o GitHub respondeu HTTP {status}"));
    }
    let sha = commit
        .get("sha")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    if sha.is_empty() {
        return Ok(CheckOutcome::UpToDate);
    }

    let known_build = BUILD_SHA != "unknown";
    if known_build && BUILD_SHA == sha {
        return Ok(CheckOutcome::UpToDate);
    }

    let message = commit
        .pointer("/commit/message")
        .and_then(Value::as_str)
        .map(|text| text.lines().next().unwrap_or("").trim().to_owned())
        .filter(|text| !text.is_empty());

    let raw_url = format!(
        "https://raw.githubusercontent.com/{REPO}/{sha}/Cargo.toml"
    );
    let remote_version = get_text(agent, &raw_url)
        .ok()
        .filter(|(status, _)| *status == 200)
        .and_then(|(_, body)| parse_cargo_version(&body))
        .unwrap_or_else(|| CURRENT_VERSION.to_owned());

    let newer_version = is_newer(&remote_version, CURRENT_VERSION);
    let new_commit = known_build && BUILD_SHA != sha;
    if !newer_version && !new_commit {
        return Ok(CheckOutcome::UpToDate);
    }

    Ok(CheckOutcome::Available(UpdateInfo {
        key: sha.clone(),
        latest_version: remote_version,
        title: None,
        notes: message,
        html_url: format!("{REPO_URL}/commit/{sha}"),
        asset_url: None,
        asset_name: None,
        asset_size: None,
    }))
}

/// Baixa o `.exe` da atualização para `dest`, reportando o progresso (0.0–1.0)
/// pelo canal. Bloqueante — chamar só em background.
pub fn download_update<F>(url: &str, dest: &Path, mut on_progress: F) -> Result<(), String>
where
    F: FnMut(f32),
{
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("não foi possível criar a pasta de atualização: {error}"))?;
    }

    let agent = agent(Duration::from_secs(60), false);
    let mut response = agent
        .get(url)
        .call()
        .map_err(|error| format!("falha ao baixar a atualização ({error})"))?;
    let status = response.status().as_u16();
    if status != 200 {
        return Err(format!("o download respondeu HTTP {status}"));
    }

    let total = response
        .headers()
        .get("content-length")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok());

    let mut file = std::fs::File::create(dest)
        .map_err(|error| format!("não foi possível salvar a atualização: {error}"))?;
    let mut reader = response.body_mut().as_reader();
    let mut buffer = [0u8; 64 * 1024];
    let mut received: u64 = 0;
    let mut last_sent = -1.0f32;

    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|error| format!("download interrompido ({error})"))?;
        if read == 0 {
            break;
        }
        std::io::Write::write_all(&mut file, &buffer[..read])
            .map_err(|error| format!("não foi possível salvar a atualização: {error}"))?;
        received += read as u64;
        if let Some(total) = total.filter(|total| *total > 0) {
            let fraction = (received as f32 / total as f32).min(1.0);
            if fraction - last_sent >= 0.01 || fraction >= 1.0 {
                last_sent = fraction;
                on_progress(fraction);
            }
        }
    }

    if received == 0 {
        return Err("o download veio vazio".to_owned());
    }
    if let Some(total) = total {
        if total > 0 && received != total {
            return Err("o download veio incompleto".to_owned());
        }
    }
    Ok(())
}

/// Pode substituir o executável em execução com segurança?
/// Não em builds de desenvolvimento (`cargo run`), onde o binário fica em
/// `target\debug` e é gerenciado pelo Cargo.
pub fn can_self_replace() -> bool {
    if cfg!(debug_assertions) {
        return false;
    }
    std::env::current_exe()
        .map(|exe| {
            !exe.components()
                .any(|part| part.as_os_str() == "target")
        })
        .unwrap_or(false)
}

fn ps_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// Agenda a troca do executável e reinicialização.
///
/// No Windows um `.exe` em execução não pode ser sobrescrito, então gera um
/// script PowerShell que espera o app fechar, copia o novo `.exe` por cima,
/// reabre o app e se apaga. Quem chama deve fechar a janela logo depois.
pub fn install_update(new_exe: &Path) -> Result<PathBuf, String> {
    let current_exe = std::env::current_exe()
        .map_err(|error| format!("não foi possível localizar o executável atual: {error}"))?;
    let dir = new_exe
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let script_path = dir.join("apply-update.ps1");
    let pid = std::process::id();

    #[cfg(windows)]
    let script = format!(
        "$ErrorActionPreference = 'SilentlyContinue'\n\
         while (Get-Process -Id {pid} -ErrorAction SilentlyContinue) {{ Start-Sleep -Milliseconds 250 }}\n\
         for ($i = 0; $i -lt 60; $i++) {{\n\
         \x20   try {{ Copy-Item -LiteralPath {} -Destination {} -Force; break }} catch {{ Start-Sleep -Milliseconds 300 }}\n\
         }}\n\
         Start-Process -FilePath {}\n\
         Start-Sleep -Milliseconds 400\n\
         Remove-Item -LiteralPath {} -Force\n\
         Remove-Item -LiteralPath $PSCommandPath -Force\n",
        ps_quote(&new_exe.display().to_string()),
        ps_quote(&current_exe.display().to_string()),
        ps_quote(&current_exe.display().to_string()),
        ps_quote(&new_exe.display().to_string()),
    );

    #[cfg(not(windows))]
    let script = format!(
        "#!/bin/sh\n\
         while kill -0 {pid} 2>/dev/null; do sleep 0.25; done\n\
         for i in $(seq 1 60); do cp -f {} {} && break; sleep 0.3; done\n\
         nohup {} >/dev/null 2>&1 &\n\
         rm -f {} \"$0\"\n",
        sh_quote(&new_exe.display().to_string()),
        sh_quote(&current_exe.display().to_string()),
        sh_quote(&current_exe.display().to_string()),
        sh_quote(&new_exe.display().to_string()),
    );

    std::fs::write(&script_path, script)
        .map_err(|error| format!("não foi possível preparar o instalador: {error}"))?;

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-WindowStyle",
                "Hidden",
                "-File",
            ])
            .arg(&script_path)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|error| format!("não foi possível iniciar o instalador: {error}"))?;
    }

    #[cfg(not(windows))]
    {
        std::process::Command::new("sh")
            .arg(&script_path)
            .spawn()
            .map_err(|error| format!("não foi possível iniciar o instalador: {error}"))?;
    }

    Ok(script_path)
}

#[cfg(not(windows))]
fn sh_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compara_versoes() {
        assert!(is_newer("v0.2.0", "0.1.0"));
        assert!(is_newer("0.1.1", "0.1.0"));
        assert!(is_newer("1.0.0", "0.9.9"));
        assert!(!is_newer("v0.1.0", "0.1.0"));
        assert!(!is_newer("0.0.9", "0.1.0"));
        assert_eq!(parse_version("v1.2"), Some((1, 2, 0)));
        assert_eq!(parse_version("0.2.0-beta.1"), Some((0, 2, 0)));
    }

    #[test]
    fn le_versao_do_cargo_toml() {
        let toml = "[package]\nname = \"resorust\"\nversion = \"0.3.1\"\nedition = \"2024\"\n\n[dependencies]\nserde = \"1\"\n";
        assert_eq!(parse_cargo_version(toml).as_deref(), Some("0.3.1"));
        assert_eq!(parse_cargo_version("[dependencies]\nversion = \"9\"\n"), None);
    }

    #[test]
    fn escolhe_asset_windows() {
        let release = serde_json::json!({
            "assets": [
                {"name": "resorust-linux.tar.gz", "browser_download_url": "https://x/linux", "size": 1},
                {"name": "resorust.exe", "browser_download_url": "https://x/plain", "size": 2},
                {"name": "resorust-v0.2.0-windows-x64.exe", "browser_download_url": "https://x/win", "size": 3}
            ]
        });
        let (name, url, size) = pick_asset(&release);
        assert_eq!(name.as_deref(), Some("resorust-v0.2.0-windows-x64.exe"));
        assert_eq!(url.as_deref(), Some("https://x/win"));
        assert_eq!(size, Some(3));
    }
}
