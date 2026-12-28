#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

use rune::{App, AppSpec, Tray, TrayError, TrayEvent, TrayIcon, TrayItem, TraySpec};
use serde::Deserialize;
use std::io;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant, SystemTime};

struct CliOutput {
    success: bool,
    stdout: Vec<u8>,
}

trait Cli {
    fn run(&mut self, args: &[&str]) -> io::Result<CliOutput>;
}

impl Cli for Command {
    fn run(&mut self, args: &[&str]) -> io::Result<CliOutput> {
        let output = Command::output(self.args(args))?;
        Ok(CliOutput {
            success: output.status.success(),
            stdout: output.stdout,
        })
    }
}

fn command(cli: &Path) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut command = Command::new(cli);
        command.creation_flags(CREATE_NO_WINDOW);
        command
    }
    #[cfg(not(windows))]
    {
        Command::new(cli)
    }
}

fn helper_name() -> &'static str {
    if cfg!(windows) {
        "codex-auth.exe"
    } else {
        "codex-auth"
    }
}

fn curl_command() -> Command {
    #[cfg(target_os = "macos")]
    let curl = Path::new("/usr/bin/curl");
    #[cfg(not(target_os = "macos"))]
    let curl = Path::new("curl");
    command(curl)
}

fn tray_icon() -> Result<TrayIcon, TrayError> {
    #[cfg(target_os = "macos")]
    {
        Ok(TrayIcon::from_png(include_bytes!("../assets/tray.png"))?
            .template(true)
            .point_size(19.0, 19.0))
    }
    #[cfg(not(target_os = "macos"))]
    {
        const COLOR_PNG: &[u8] = include_bytes!("../assets/tray-color.png");
        let mut icon = TrayIcon::from_png(COLOR_PNG)?;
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

fn account_items(json: &[u8]) -> Result<Vec<TrayItem>, &'static str> {
    let list: List = serde_json::from_slice(json).map_err(|_| "Couldn’t read accounts")?;
    if list.schema_version != 1 || list.command != "list" {
        return Err("Incompatible codex-auth version");
    }
    let now = SystemTime::UNIX_EPOCH
        .elapsed()
        .unwrap_or_default()
        .as_secs() as i64;
    let mut items = Vec::new();
    for account in list.accounts {
        let mut label = match (account.alias, account.account_name) {
            (Some(alias), _) => alias,
            (_, Some(name)) => format!("{name} ({})", account.email),
            _ => account.email,
        };
        if let Some(mut plan) = account.plan {
            if let Some(first) = plan.get_mut(..1) {
                first.make_ascii_uppercase();
            }
            label.push_str(&format!("  ·  {plan}"));
        }
        let has_usage = account.usage.primary.is_some() || account.usage.secondary.is_some();
        let mut separator = "  —  ";
        for window in [account.usage.primary, account.usage.secondary]
            .into_iter()
            .flatten()
        {
            let period = match window.window_minutes {
                Some(300) => "5h ".to_owned(),
                Some(10080) => "7d ".to_owned(),
                Some(n) => format!("{n}m "),
                None => String::new(),
            };
            let left = (100.0 - window.used_percent).clamp(0.0, 100.0);
            label.push_str(&format!("{separator}{period}{left:.0}% left"));
            if window.resets_at.is_none_or(|reset| reset <= now) {
                label.push_str(" (stale)");
            }
            separator = "  ·  ";
        }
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
            label.push_str(separator);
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
    }
    Ok(items)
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

fn update_result(result: Result<Option<String>, &'static str>) -> (&'static str, TrayItem) {
    match result {
        Ok(Some(latest)) => (
            "Update available",
            TrayItem::action("release", format!("View Release · v{latest}")),
        ),
        Ok(None) => (
            "Up to date",
            note(concat!("Up to date · v", env!("CARGO_PKG_VERSION"))),
        ),
        Err(message) => ("Check failed", note(message)),
    }
}

fn tray_menu(accounts: &[TrayItem], update: Option<&TrayItem>, checking: bool) -> Vec<TrayItem> {
    let mut items = accounts.to_vec();
    items.push(TrayItem::Separator);
    items.push(TrayItem::action("refresh", "Refresh Usage"));
    if checking {
        items.push(note("Checking for Updates…"));
    } else {
        items.extend(update.cloned());
        items.push(TrayItem::action("updates", "Check for Updates…"));
    }
    items.push(TrayItem::action("quit", "Quit Codex Switch"));
    items
}

fn list(cli: &mut impl Cli, refresh: bool) -> Result<Vec<TrayItem>, &'static str> {
    let mode = if refresh { "--api" } else { "--skip-api" };
    let output = cli
        .run(&["list", mode, "--json"])
        .map_err(|_| "Couldn’t start codex-auth")?;
    if !output.success {
        return Err("Couldn’t load accounts. Check your Codex home directory.");
    }
    let mut items = account_items(&output.stdout)?;
    if items.is_empty() {
        items.push(note("Sign in with codex login, then reopen this menu."));
    }
    Ok(items)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = std::env::current_exe()?.with_file_name(helper_name());
    let app = App::new(AppSpec::new(
        "Codex Switch",
        (1.0, 1.0),
        || (),
        |_, _| rune::el(),
    ))
    .accessory()
    .windowless();
    let handle = app.handle();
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
        let mut items = Vec::new();
        let mut update = None;
        let mut title = "";
        let mut pending = None;
        while let Some(event) = pending.take().or_else(|| events.recv().ok()) {
            let mut warning = None;
            let mut refresh = false;
            if let TrayEvent::Menu(id) = event {
                if id == "updates" {
                    let started = Instant::now();
                    tray.set_title("Checking…");
                    tray.set_menu(tray_menu(&items, None, true));
                    let (summary, row) = update_result(check_for_updates(
                        &mut curl_command(),
                        env!("CARGO_PKG_VERSION"),
                    ));
                    // AppKit can coalesce both titles while the native menu is closing.
                    std::thread::sleep(
                        Duration::from_millis(600).saturating_sub(started.elapsed()),
                    );
                    update = Some(row);
                    tray.set_menu(tray_menu(&items, update.as_ref(), false));
                    tray.set_title(summary);
                    // Briefly show the result when the menu is closed, without delaying the next click.
                    pending = events.recv_timeout(Duration::from_secs(3)).ok();
                    tray.set_title(title);
                    continue;
                }
                tray.set_title("…");
                if let Some(key) = id.strip_prefix("switch:") {
                    tray.set_menu(vec![note("Switching account…")]);
                    warning = switch(&mut command(&cli), key).err();
                } else if id == "refresh" {
                    tray.set_menu(vec![note("Refreshing usage…")]);
                    refresh = true;
                }
            } else if show_result {
                // A menu selection closes the menu. Show its result on the next click.
                show_result = false;
                continue;
            }
            let accounts = list(&mut command(&cli), refresh);
            let failed = accounts.is_err() || warning.is_some();
            items = vec![note("Codex Switch")];
            if let Some(message) = warning {
                items.push(note(message));
            }
            items.extend(accounts.unwrap_or_else(|message| vec![note(message)]));
            tray.set_menu(tray_menu(&items, update.as_ref(), false));
            title = if failed { "!" } else { "" };
            tray.set_title(title);
            show_result = refresh || warning.is_some();
        }
    });
    app.run();
    Ok(())
}

#[cfg(test)]
mod tests;
