use rune::{App, AppSpec, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec};
use serde::Deserialize;
use std::process::Command;
use std::time::SystemTime;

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

fn switch(cli: &mut Command, key: &str) -> Result<(), &'static str> {
    if key.is_empty() || key.starts_with('-') {
        return Err("Invalid account key");
    }
    let output = cli
        .args(["switch", key, "--json"])
        .output()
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
        Some("reloaded" | "restarted" | "not_running") if output.status.success() => Ok(()),
        Some("deferred") => Err("Account changed. Restart Codex after the current turn."),
        _ => Err("Account changed. Restart Codex to apply it."),
    }
}

fn note(message: &str) -> TrayItem {
    TrayItem::action("", message).enabled(false)
}

fn list(cli: &mut Command, refresh: bool) -> Result<Vec<TrayItem>, &'static str> {
    let mode = if refresh { "--api" } else { "--skip-api" };
    let output = cli
        .args(["list", mode, "--json"])
        .output()
        .map_err(|_| "Couldn’t start codex-auth")?;
    if !output.status.success() {
        return Err("Couldn’t load accounts. Check your Codex home directory.");
    }
    let mut items = account_items(&output.stdout)?;
    if items.is_empty() {
        items.push(note("Sign in with codex login, then reopen this menu."));
    }
    Ok(items)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = std::env::current_exe()?.with_file_name("codex-auth");
    let app = App::new(AppSpec::new(
        "Codex Switch",
        (1.0, 1.0),
        || (),
        |_, _| rune::el(),
    ))
    .accessory()
    .windowless();
    let handle = app.handle();
    let icon = TrayIcon::from_png(include_bytes!("../assets/tray.png"))?
        .template(true)
        .point_size(19.0, 19.0);
    let spec = TraySpec::new("io.github.nhaidaar.codex-switch", "Codex Switch", icon)
        .tooltip("Codex Switch")
        .menu_on_primary_click(true)
        .menu(vec![note("Loading accounts…")]);
    let (tx, events) = std::sync::mpsc::channel();
    let tray = Tray::new(spec, move |event| match event {
        TrayEvent::Menu(id) if id == "quit" => handle.quit(),
        TrayEvent::MenuOpened | TrayEvent::Menu(_) => {
            let _ = tx.send(event);
        }
        _ => {}
    })?;

    // Keep the CLI serial and off the AppKit thread, even while the menu is open.
    std::thread::spawn(move || {
        let mut show_result = false;
        for event in events {
            let mut warning = None;
            let mut refresh = false;
            if let TrayEvent::Menu(id) = event {
                tray.set_title("…");
                if let Some(key) = id.strip_prefix("switch:") {
                    tray.set_menu(vec![note("Switching account…")]);
                    warning = switch(&mut Command::new(&cli), key).err();
                } else if id == "refresh" {
                    tray.set_menu(vec![note("Refreshing usage…")]);
                    refresh = true;
                }
            } else if show_result {
                // A menu selection closes the menu. Show its result on the next click.
                show_result = false;
                continue;
            }
            let accounts = list(&mut Command::new(&cli), refresh);
            let failed = accounts.is_err() || warning.is_some();
            let mut items = vec![note("Codex Switch")];
            if let Some(message) = warning {
                items.push(note(message));
            }
            items.extend(accounts.unwrap_or_else(|message| vec![note(message)]));
            items.extend([
                TrayItem::Separator,
                TrayItem::action("refresh", "Refresh Usage"),
                TrayItem::action("quit", "Quit Codex Switch"),
            ]);
            tray.set_menu(items);
            tray.set_title(if failed { "!" } else { "" });
            show_result = refresh || warning.is_some();
        }
    });
    app.run();
    Ok(())
}

#[cfg(test)]
mod tests;
