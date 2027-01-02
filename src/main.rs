#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]
mod login;
use login::{Login, run_login};

use rune::{App, AppSpec, Tray, TrayError, TrayEvent, TrayIcon, TrayItem, TraySpec};
use serde::Deserialize;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

struct CliOutput {
    success: bool,
    stdout: Vec<u8>,
}

trait Cli {
    fn run(&mut self, args: &[&str]) -> io::Result<CliOutput>;
}

fn command(path: &Path) -> Command {
    let command = Command::new(path);
    #[cfg(any(windows, target_os = "macos"))]
    let mut command = command;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(target_os = "macos")]
    if path.ends_with(helper_name()) {
        // Finder launches apps without the usual shell PATH.
        let path = std::env::var_os("PATH").unwrap_or_else(|| "/usr/bin:/bin".into());
        let mut dirs: Vec<_> = std::env::split_paths(&path).collect();
        if let Some(home) = std::env::home_dir() {
            dirs.push(home.join(".local/bin"));
        }
        dirs.extend([
            PathBuf::from("/opt/homebrew/bin"),
            PathBuf::from("/usr/local/bin"),
        ]);
        if let Ok(path) = std::env::join_paths(dirs) {
            command.env("PATH", path);
        }
    }
    command
}

impl Cli for PathBuf {
    fn run(&mut self, args: &[&str]) -> io::Result<CliOutput> {
        let output = command(self).args(args).output()?;
        Ok(CliOutput {
            success: output.status.success(),
            stdout: output.stdout,
        })
    }
}

fn helper_name() -> &'static str {
    if cfg!(windows) {
        "codex-auth.exe"
    } else {
        "codex-auth"
    }
}

fn curl_path() -> PathBuf {
    if cfg!(target_os = "macos") {
        "/usr/bin/curl".into()
    } else {
        "curl".into()
    }
}

fn tray_icon() -> Result<TrayIcon, TrayError> {
    const COLOR_PNG: &[u8] = include_bytes!("../assets/tray-color.png");
    let icon = TrayIcon::from_png(COLOR_PNG)?;
    #[cfg(target_os = "macos")]
    {
        Ok(icon.point_size(19.0, 19.0))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let mut icon = icon;
        for size in [16, 20, 24, 32, 48] {
            icon = icon.with_representation(TrayIcon::from_png_resized(COLOR_PNG, size)?);
        }
        Ok(icon)
    }
}

#[derive(Deserialize)]
struct List {
    schema_version: u32,
    command: String,
    active_account_key: Option<String>,
    accounts: Vec<Account>,
}

#[derive(Deserialize)]
struct Account {
    account_key: String,
    account_name: Option<String>,
    alias: Option<String>,
    email: String,
    plan: Option<String>,
    active: bool,
    usage: Usage,
}

#[derive(Deserialize)]
struct Refresh {
    requested: bool,
    status: String,
}

#[derive(Deserialize)]
struct Usage {
    source: Option<String>,
    refresh: Option<Refresh>,
    primary: Option<Window>,
    secondary: Option<Window>,
}

#[derive(Deserialize)]
struct Window {
    resets_at: Option<i64>,
    used_percent: f64,
    window_minutes: Option<i64>,
}

fn load_accounts(cli: &mut impl Cli, refresh: bool) -> Result<List, &'static str> {
    let mode = if refresh { "--api" } else { "--skip-api" };
    let output = cli
        .run(&["list", mode, "--json"])
        .map_err(|_| "Couldn’t start codex-auth")?;
    if !output.success {
        return Err("Couldn’t load accounts. Check your Codex home directory.");
    }
    let list: List =
        serde_json::from_slice(&output.stdout).map_err(|_| "Couldn’t read accounts")?;
    if list.schema_version != 1 || list.command != "list" {
        return Err("Incompatible codex-auth version");
    }
    Ok(list)
}

fn reset_time(seconds: i64) -> String {
    let minutes = seconds / 60;
    let hours = minutes / 60;
    match seconds {
        ..60 => "<1m".into(),
        60..3600 => format!("{minutes}m"),
        3600..86400 => format!("{hours}h {}m", minutes % 60),
        _ => format!("{}d {}h", hours / 24, hours % 24),
    }
}

impl Account {
    fn label(&self) -> String {
        match (&self.alias, &self.account_name) {
            (Some(alias), _) => alias.clone(),
            (_, Some(name)) => format!("{name} ({})", self.email),
            _ => self.email.clone(),
        }
        .replace(['\r', '\n'], " ")
    }

    fn removable(&self, list: &List) -> bool {
        !self.active
            && list.active_account_key.as_deref() != Some(&self.account_key)
            && !self.account_key.is_empty()
            && !self.account_key.starts_with('-')
    }
}

fn account_rows(list: &List, now: i64) -> Vec<TrayItem> {
    let mut items = Vec::new();
    for account in &list.accounts {
        let mut label = account.label();
        if let Some(mut plan) = account.plan.clone() {
            if let Some(first) = plan.get_mut(..1) {
                first.make_ascii_uppercase();
            }
            label.push_str(&format!("  ·  {plan}"));
        }
        let mut details = Vec::new();
        for window in [&account.usage.primary, &account.usage.secondary]
            .into_iter()
            .flatten()
        {
            let period = match window.window_minutes {
                Some(300) => "5h  ".to_owned(),
                Some(10080) => "Weekly  ".to_owned(),
                Some(n) => format!("{n}m  "),
                None => String::new(),
            };
            let left = (100.0 - window.used_percent).clamp(0.0, 100.0);
            let reset = match window.resets_at {
                Some(at) if at > now => format!("resets in {}", reset_time(at - now)),
                _ => "stale".into(),
            };
            details.push(format!("{period}{left:.0}% left  ·  {reset}"));
        }
        let has_usage = !details.is_empty();
        let status = account
            .usage
            .refresh
            .as_ref()
            .filter(|r| r.requested)
            .map(|r| r.status.as_str());
        let detail = match status {
            Some("no_data") if has_usage => "Cached",
            Some("no_data") => "No usage data",
            None if has_usage && account.usage.source.as_deref() == Some("cache") => "Cached",
            Some("ok") | None => "",
            _ => "Refresh failed",
        };
        if !detail.is_empty() {
            label.push_str("  ·  ");
            label.push_str(detail);
        }
        items.push(
            TrayItem::check(
                format!("switch:{}", account.account_key),
                label,
                account.active,
            )
            .enabled(!account.active),
        );
        for line in details {
            // AppKit folds these rows into the preceding account's native subtitle.
            #[cfg(target_os = "macos")]
            let line = format!("\n{line}");
            items.push(note(&line));
        }
    }
    if items.is_empty() {
        items.push(note("No saved accounts"));
    }
    items
}

fn login_menu() -> Vec<TrayItem> {
    vec![
        note("Finish signing in through your browser…"),
        TrayItem::action("cancel", "Cancel Login"),
        TrayItem::action("quit-login", "Quit Codex Switch"),
    ]
}

fn switch_after_login(cli: &mut impl Cli) -> Result<(), &'static str> {
    let list = load_accounts(cli, false)?;
    let key = list
        .active_account_key
        .filter(|key| {
            list.accounts
                .iter()
                .any(|a| a.active && a.account_key == *key)
        })
        .ok_or("Couldn’t identify the signed-in account.")?;
    switch(cli, &key)
}

fn switch(cli: &mut impl Cli, key: &str) -> Result<(), &'static str> {
    if key.is_empty() || key.starts_with('-') {
        return Err("Invalid account key");
    }
    let output = cli
        .run(&["switch", key, "--json"])
        .map_err(|_| "Couldn’t start codex-auth")?;
    let reply: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|_| "Couldn’t confirm the switch. Check the active account.")?;
    if reply["schema_version"] != 1
        || reply["command"] != "switch"
        || reply["switched_to"]["account_key"] != key
    {
        return Err("Couldn’t confirm the switch. Check the active account.");
    }
    match reply["daemon"].as_str() {
        Some("reloaded" | "restarted" | "not_running") if output.success => Ok(()),
        Some("deferred") => Err("Account changed. Restart Codex after the current turn."),
        _ => Err("Account changed. Restart Codex to apply it."),
    }
}

fn remove(cli: &mut impl Cli, key: &str) -> Result<(), &'static str> {
    // The helper falls back to fragment matching if the exact key disappeared.
    let list = load_accounts(cli, false)?;
    if !list
        .accounts
        .iter()
        .any(|a| a.account_key == key && a.removable(&list))
    {
        return Err("Account is active or no longer saved. Nothing removed.");
    }
    let output = cli
        .run(&["remove", key, "--json"])
        .map_err(|_| "Couldn’t start codex-auth")?;
    let error = "Couldn’t confirm removal. Check the saved accounts.";
    let reply: serde_json::Value = serde_json::from_slice(&output.stdout).map_err(|_| error)?;
    if !output.success
        || reply["schema_version"] != 1
        || reply["command"] != "remove"
        || !matches!(reply["removed"].as_array().map(Vec::as_slice),
            Some([account]) if account["account_key"] == key)
    {
        return Err(error);
    }
    Ok(())
}

fn note(message: &str) -> TrayItem {
    TrayItem::action("", message).enabled(false)
}

fn check_for_updates(curl: &mut impl Cli, current: &str) -> Result<Option<String>, &'static str> {
    let output = curl
        .run(&[
            "--disable",
            "--silent",
            "--fail",
            "--max-time",
            "10",
            "https://api.github.com/repos/nhaidaar/codex-switch/releases/latest",
        ])
        .map_err(|_| "Couldn’t contact GitHub.")?;
    if !output.success {
        return Err("Couldn’t check GitHub. Please try again later.");
    }
    let release: serde_json::Value =
        serde_json::from_slice(&output.stdout).map_err(|_| "Invalid release information.")?;
    let latest = release["tag_name"]
        .as_str()
        .and_then(|tag| tag.strip_prefix('v'))
        .ok_or("Invalid release tag.")?;
    let version = |s: &str| -> Result<[u64; 3], &'static str> {
        s.split('.')
            .map(str::parse)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| "Invalid version.")?
            .try_into()
            .map_err(|_| "Invalid version.")
    };
    Ok((version(latest)? > version(current)?).then(|| latest.to_owned()))
}

fn update_result(result: Result<Option<String>, &'static str>) -> TrayItem {
    match result {
        Ok(Some(latest)) => TrayItem::action("release", format!("View Release · v{latest}")),
        Ok(None) => note(concat!("Up to date · v", env!("CARGO_PKG_VERSION"))),
        Err(message) => note(message),
    }
}

fn tray_menu(
    accounts: &Result<List, &'static str>,
    warning: Option<&str>,
    update: Option<&TrayItem>,
    busy: Option<&str>,
) -> Vec<TrayItem> {
    let mut items = vec![note("Codex Switch")];
    items.extend(warning.map(note));
    match accounts {
        Ok(list) => {
            let now = SystemTime::UNIX_EPOCH
                .elapsed()
                .unwrap_or_default()
                .as_secs() as i64;
            items.extend(account_rows(list, now));
        }
        Err(message) => items.push(note(message)),
    }
    items.push(TrayItem::Separator);
    items.push(TrayItem::action("login", "Add Account…"));
    if let Ok(list) = accounts {
        let mut choices = Vec::new();
        for account in list.accounts.iter().filter(|a| a.removable(list)) {
            choices.push(TrayItem::submenu(
                account.label(),
                [
                    note("Remove this saved sign-in?"),
                    TrayItem::action("cancel-remove", "Cancel"),
                    TrayItem::action(
                        format!("remove:{}", account.account_key),
                        format!("Remove {}", account.email),
                    ),
                ],
            ));
        }
        if !choices.is_empty() {
            items.push(TrayItem::submenu("Remove Account", choices));
        }
    }
    items.push(if busy == Some("refresh") {
        note("Refreshing usage…")
    } else {
        TrayItem::action("refresh", "Refresh Usage")
    });
    if busy == Some("updates") {
        items.push(note("Checking for Updates…"));
    } else {
        items.push(TrayItem::action("updates", "Check for Updates…"));
        items.extend(update.cloned());
    }
    items.push(TrayItem::action("quit", "Quit Codex Switch"));
    items
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut cli = std::env::current_exe()?.with_file_name(helper_name());
    let app = App::new(AppSpec::new(
        "Codex Switch",
        (1.0, 1.0),
        || (),
        |_, _| rune::el(),
    ))
    .accessory()
    .windowless();
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn installMenuButtons();
        }
        // SAFETY: AppKit observers are installed once on the main thread before tray creation.
        unsafe { installMenuButtons() };
    }
    let handle = app.handle();
    let login_handle = handle.clone();
    let icon = tray_icon()?;
    let spec = TraySpec::new("io.github.nhaidaar.codex-switch", "Codex Switch", icon)
        .tooltip("Codex Switch")
        .menu_on_primary_click(true)
        .menu(vec![note("Loading accounts…")]);
    let (tx, events) = std::sync::mpsc::channel();
    let tray = Tray::new(spec, move |event| match event {
        TrayEvent::Menu(id) if id == "quit" => handle.quit(),
        TrayEvent::Menu(id) if id == "release" => handle.update(|_, tx| {
            let _ = tx.open_url("https://github.com/nhaidaar/codex-switch/releases/latest");
        }),
        TrayEvent::MenuOpened | TrayEvent::Menu(_) => {
            let _ = tx.send(event);
        }
        _ => {}
    })?;

    // Keep the CLI serial and off the main (macOS) or tray (Linux/Windows) thread,
    // even while the menu is open.
    std::thread::spawn(move || {
        let mut show_result = false;
        let mut accounts = Err("Loading accounts…");
        let mut warning = None;
        let mut update = None;
        while let Ok(event) = events.recv() {
            if matches!(event, TrayEvent::MenuOpened) && show_result {
                // Preserve the last result, but recalculate its countdowns.
                show_result = false;
                tray.set_menu(tray_menu(&accounts, warning, update.as_ref(), None));
                continue;
            }
            warning = None;
            let mut refresh = false;
            if let TrayEvent::Menu(id) = event {
                if id == "updates" {
                    tray.set_menu(tray_menu(&accounts, warning, None, Some("updates")));
                    update = Some(update_result(check_for_updates(
                        &mut curl_path(),
                        env!("CARGO_PKG_VERSION"),
                    )));
                    tray.set_menu(tray_menu(&accounts, warning, update.as_ref(), None));
                    continue;
                }
                if let Some(key) = id.strip_prefix("switch:") {
                    tray.set_menu(vec![note("Switching account…")]);
                    warning = switch(&mut cli, key).err();
                } else if let Some(key) = id.strip_prefix("remove:") {
                    tray.set_menu(vec![note("Removing account…")]);
                    warning = remove(&mut cli, key).err();
                } else if id == "cancel-remove" {
                    continue;
                } else if id == "login" {
                    tray.set_menu(login_menu());
                    match run_login(&mut command(&cli), &events, Duration::from_secs(300)) {
                        Ok(Login::SignedIn) => {
                            tray.set_menu(vec![note("Switching account…")]);
                            warning = switch_after_login(&mut cli).err();
                        }
                        Ok(Login::Cancelled) => {}
                        Ok(Login::Quit) => {
                            login_handle.quit();
                            return;
                        }
                        Err(message) => warning = Some(message),
                    }
                } else if id == "quit-login" {
                    login_handle.quit();
                    return;
                } else if id == "refresh" {
                    tray.set_menu(tray_menu(
                        &accounts,
                        warning,
                        update.as_ref(),
                        Some("refresh"),
                    ));
                    refresh = true;
                }
            }
            accounts = load_accounts(&mut cli, refresh);
            tray.set_menu(tray_menu(&accounts, warning, update.as_ref(), None));
            show_result = refresh || warning.is_some();
        }
    });
    app.run();
    Ok(())
}

#[cfg(test)]
mod tests;
