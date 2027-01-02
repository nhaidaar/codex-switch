use super::*;

struct FakeCli {
    args: Option<&'static [&'static str]>,
    stdout: &'static [u8],
    success: bool,
}

impl FakeCli {
    fn new(args: &'static [&'static str], stdout: &'static [u8], success: bool) -> Self {
        Self {
            args: Some(args),
            stdout,
            success,
        }
    }

    fn output(stdout: &'static [u8], success: bool) -> Self {
        Self {
            args: None,
            stdout,
            success,
        }
    }
}

impl Cli for FakeCli {
    fn run(&mut self, args: &[&str]) -> io::Result<CliOutput> {
        if let Some(expected) = self.args {
            assert_eq!(args, expected);
        }
        Ok(CliOutput {
            success: self.success,
            stdout: self.stdout.to_vec(),
        })
    }
}

fn account_items(json: &'static [u8]) -> Result<Vec<TrayItem>, &'static str> {
    load_accounts(&mut FakeCli::output(json, true), false)
        .map(|accounts| account_rows(&accounts, 1_700_000_000))
}

fn assert_account(items: &[TrayItem], id: &str, title: &str, active: bool, details: &[&str]) {
    assert_eq!(
        items[0],
        TrayItem::check(id, title, active).enabled(!active)
    );
    assert_eq!(items.len(), 1 + details.len());
    for (item, line) in items[1..].iter().zip(details) {
        assert!(
            matches!(item, TrayItem::Action { label, enabled: false, .. } if label.trim() == *line)
        );
    }
}

#[test]
fn menu_marks_the_active_account_and_shows_remaining_usage() {
    let json = br#"{"schema_version":1,"command":"list","accounts":[
            {"account_key":"user::work","alias":"Work","email":"a@example.org","plan":"plus",
             "active":true,"usage":{"primary":{"used_percent":12.5,"resets_at":1700008100,"window_minutes":300},
             "secondary":{"used_percent":30,"resets_at":1700273600,"window_minutes":10080}}}
        ]}"#;
    let items = account_items(json).unwrap();
    assert_account(
        &items,
        "switch:user::work",
        "Work  ·  Plus",
        true,
        &[
            "5h  88% left  ·  resets in 2h 15m",
            "Weekly  70% left  ·  resets in 3d 4h",
        ],
    );
}

#[test]
fn shows_workspace_and_marks_expired_usage_as_stale() {
    let items = account_items(
        br#"{"schema_version":1,"command":"list","accounts":[
        {"account_key":"u::a","email":"a@example.org","account_name":"Studio","active":false,
         "usage":{"primary":{"used_percent":80,"window_minutes":300,"resets_at":1}}}
    ]}"#,
    )
    .unwrap();
    assert_account(
        &items,
        "switch:u::a",
        "Studio (a@example.org)",
        false,
        &["5h  20% left  ·  stale"],
    );
}

#[test]
fn switching_sends_the_stable_key_and_reports_partial_success() {
    let mut cli = FakeCli::new(
        &["switch", "user::acct", "--json"],
        br#"{"schema_version":1,"command":"switch","switched_to":{"account_key":"user::acct"},"daemon":"restart_failed"}"#,
        false,
    );
    assert_eq!(
        switch(&mut cli, "user::acct"),
        Err("Account changed. Restart Codex to apply it.")
    );
}

#[test]
fn refresh_failure_is_visible_and_keeps_the_account_selectable() {
    let items = account_items(
        br#"{"schema_version":1,"command":"list","accounts":[
        {"account_key":"u::b","email":"b@example.org","active":false,
         "usage":{"refresh":{"requested":true,"status":"http_error"}}}
    ]}"#,
    )
    .unwrap();
    assert_account(
        &items,
        "switch:u::b",
        "b@example.org  ·  Refresh failed",
        false,
        &[],
    );
}

#[test]
fn tray_offers_login_with_or_without_saved_accounts() {
    let mut cli = FakeCli::new(
        &["list", "--skip-api", "--json"],
        br#"{"schema_version":1,"command":"list","accounts":[]}"#,
        true,
    );
    let empty = load_accounts(&mut cli, false);
    let menu = tray_menu(&empty, None, None, None);
    assert!(menu.contains(&note("No saved accounts")));
    assert!(menu.contains(&TrayItem::action("login", "Add Account…")));
    assert!(
        !menu
            .iter()
            .any(|item| matches!(item, TrayItem::Submenu { .. }))
    );
}

#[test]
fn local_refresh_without_new_data_identifies_cached_usage() {
    let items = account_items(
        br#"{"schema_version":1,"command":"list","accounts":[
        {"account_key":"u::a","email":"a@example.org","active":true,
         "usage":{"primary":{"used_percent":35,"window_minutes":300,"resets_at":1700000030},
         "refresh":{"requested":true,"method":"local","status":"no_data"}}}
    ]}"#,
    )
    .unwrap();
    assert_account(
        &items,
        "switch:u::a",
        "a@example.org  ·  Cached",
        true,
        &["5h  65% left  ·  resets in <1m"],
    );
}

#[test]
fn update_check_compares_release_numbers_numerically() {
    let mut github = FakeCli::output(br#"{"tag_name":"v0.10.0"}"#, true);
    assert_eq!(
        check_for_updates(&mut github, "0.9.1"),
        Ok(Some("0.10.0".to_owned()))
    );
}

#[test]
fn update_check_does_not_offer_the_same_or_an_older_release() {
    for installed in ["1.1.0", "1.2.0"] {
        let mut github = FakeCli::output(br#"{"tag_name":"v1.1.0"}"#, true);
        assert_eq!(check_for_updates(&mut github, installed), Ok(None));
    }
}

#[test]
fn update_check_rejects_failed_requests_even_if_the_body_looks_valid() {
    let mut github = FakeCli::output(br#"{"tag_name":"v1.0.0"}"#, false);
    assert!(check_for_updates(&mut github, "0.1.0").is_err());
}

#[test]
fn completed_update_check_shows_the_installed_version_in_the_tray() {
    let item = update_result(Ok(None));
    assert_eq!(
        item,
        TrayItem::action("", format!("Up to date · v{}", env!("CARGO_PKG_VERSION"))).enabled(false)
    );
}

#[test]
fn checking_for_updates_disables_repeat_checks_and_keeps_quit_available() {
    let items = tray_menu(&Err("Loading accounts…"), None, None, Some("updates"));
    assert!(items.contains(&TrayItem::action("", "Checking for Updates…").enabled(false)));
    assert!(!items.contains(&TrayItem::action("updates", "Check for Updates…")));
    assert!(items.contains(&TrayItem::action("quit", "Quit Codex Switch")));
}

impl Cli for std::vec::IntoIter<FakeCli> {
    fn run(&mut self, args: &[&str]) -> io::Result<CliOutput> {
        self.next().expect("unexpected command").run(args)
    }
}

#[test]
fn login_switches_to_the_active_key_even_when_it_is_not_the_last_account() {
    let mut cli = vec![
        FakeCli::new(
            &["list", "--skip-api", "--json"],
            br#"{"schema_version":1,"command":"list","active_account_key":"user::new","accounts":[
                {"account_key":"user::new","email":"a@example.org","active":true,"usage":{}},
                {"account_key":"user::old","email":"a@example.org","active":false,"usage":{}}
            ]}"#,
            true,
        ),
        FakeCli::new(
            &["switch", "user::new", "--json"],
            br#"{"schema_version":1,"command":"switch","switched_to":{"account_key":"user::new"},"daemon":"reloaded"}"#,
            true,
        ),
    ].into_iter();
    assert_eq!(switch_after_login(&mut cli), Ok(()));
    assert_eq!(cli.len(), 0);
}

#[cfg(unix)]
#[test]
fn failed_login_does_not_switch_to_the_previous_account() {
    let (_tx, events) = std::sync::mpsc::channel();
    let mut command = Command::new("sh");
    command.args(["-c", "exit 1"]);
    assert!(run_login(&mut command, &events, Duration::from_secs(2)).is_err());
}

#[cfg(target_os = "macos")]
#[test]
fn macos_uses_the_color_icon_without_template_tinting() {
    assert_eq!(
        tray_icon().unwrap(),
        TrayIcon::from_png(include_bytes!("../assets/tray-color.png"))
            .unwrap()
            .point_size(19.0, 19.0)
    );
}

#[test]
fn login_does_not_switch_if_the_active_key_is_stale() {
    let mut cli = vec![FakeCli::output(
        br#"{"schema_version":1,"command":"list","active_account_key":"user::old","accounts":[
                {"account_key":"user::new","email":"a@example.org","active":true,"usage":{}}
            ]}"#,
        true,
    )]
    .into_iter();
    assert!(switch_after_login(&mut cli).is_err());
}

#[cfg(unix)]
#[test]
fn cancel_login_stops_the_helper_and_its_child() {
    let (tx, events) = std::sync::mpsc::channel();
    let path = std::env::temp_dir().join(format!("codex-switch-{}-child", std::process::id()));
    let mut command = Command::new("sh");
    command
        .args(["-c", "sleep 10 & echo $! > \"$1\"; wait", "sh"])
        .arg(&path);
    let cancel = std::thread::spawn(move || {
        for _ in 0..100 {
            if let Ok(pid) = std::fs::read_to_string(&path)
                && let Ok(pid) = pid.trim().parse::<i32>()
            {
                std::fs::remove_file(&path).unwrap();
                tx.send(TrayEvent::MenuOpened).unwrap();
                tx.send(TrayEvent::Menu("cancel".into())).unwrap();
                return pid;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("login did not start");
    });
    assert_eq!(
        run_login(&mut command, &events, Duration::from_secs(3)),
        Ok(Login::Cancelled)
    );
    let pid = cancel.join().unwrap();
    for _ in 0..100 {
        if !Command::new("kill")
            .args(["-0", &pid.to_string()])
            .output()
            .unwrap()
            .status
            .success()
        {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("login subprocess still running");
}

#[cfg(unix)]
#[test]
fn abandoned_login_times_out_even_if_the_menu_is_reopened() {
    let (tx, events) = std::sync::mpsc::channel();
    tx.send(TrayEvent::MenuOpened).unwrap();
    let mut command = Command::new("sh");
    command.args(["-c", "sleep 1"]);
    assert_eq!(
        run_login(&mut command, &events, Duration::from_millis(50)),
        Err("Sign-in timed out. Try Add Account again.")
    );
}

#[test]
fn pending_login_offers_cancel_and_quit() {
    let items = login_menu();
    assert!(items.contains(&TrayItem::action("cancel", "Cancel Login")));
    assert!(items.contains(&TrayItem::action("quit-login", "Quit Codex Switch")));
}

#[test]
fn refreshing_keeps_accounts_and_results_in_the_open_menu() {
    let account = TrayItem::check("switch:u::a", "Work", true).enabled(false);
    let result = note("Up to date");
    let accounts = load_accounts(
        &mut FakeCli::output(
            br#"{"schema_version":1,"command":"list","accounts":[
        {"account_key":"u::a","alias":"Work","email":"a@example.org","active":true,"usage":{}}
    ]}"#,
            true,
        ),
        false,
    );
    let items = tray_menu(&accounts, None, Some(&result), Some("refresh"));
    assert!(items.contains(&TrayItem::action("login", "Add Account…")));
    assert!(items.contains(&account));
    assert!(items.contains(&note("Refreshing usage…")));
    assert!(items.contains(&result));
    assert!(!items.contains(&TrayItem::action("refresh", "Refresh Usage")));
    assert!(items.contains(&TrayItem::action("quit", "Quit Codex Switch")));
}

#[test]
fn removing_requires_a_named_confirmation_and_skips_active_accounts() {
    let accounts = load_accounts(
        &mut FakeCli::output(
            br#"{"schema_version":1,"command":"list","active_account_key":"u::a","accounts":[
        {"account_key":"u::a","email":"a@example.org","active":true,"usage":{}},
        {"account_key":"u::b","email":"b@example.org","alias":"Work","active":false,"usage":{}}
    ]}"#,
            true,
        ),
        false,
    );
    let menu = tray_menu(&accounts, None, None, None);
    assert!(menu.contains(&TrayItem::submenu(
        "Remove Account",
        [TrayItem::submenu(
            "Work",
            [
                note("Remove this saved sign-in?"),
                TrayItem::action("cancel-remove", "Cancel"),
                TrayItem::action("remove:u::b", "Remove b@example.org"),
            ]
        ),]
    )));
}

#[test]
fn remove_rechecks_the_exact_inactive_key_before_deleting() {
    let mut cli = vec![
        FakeCli::new(
            &["list", "--skip-api", "--json"],
            br#"{"schema_version":1,"command":"list","accounts":[
            {"account_key":"u::b","email":"b@example.org","active":false,"usage":{}}
        ]}"#,
            true,
        ),
        FakeCli::new(
            &["remove", "u::b", "--json"],
            br#"{"schema_version":1,"command":"remove","removed":[{"account_key":"u::b"}]}"#,
            true,
        ),
    ]
    .into_iter();
    assert_eq!(remove(&mut cli, "u::b"), Ok(()));
    assert_eq!(cli.len(), 0);
}

#[test]
fn remove_rejects_active_missing_and_option_like_keys_without_mutating() {
    for key in ["u::a", "u::b", "u::gone", "--all", ""] {
        let mut cli = vec![FakeCli::new(
            &["list", "--skip-api", "--json"],
            br#"{"schema_version":1,"command":"list","active_account_key":"u::a","accounts":[
            {"account_key":"u::a","email":"a@example.org","active":false,"usage":{}},
            {"account_key":"u::b","email":"b@example.org","active":true,"usage":{}},
            {"account_key":"u::gone2","email":"c@example.org","active":false,"usage":{}},
            {"account_key":"--all","email":"d@example.org","active":false,"usage":{}},
            {"account_key":"","email":"e@example.org","active":false,"usage":{}}
        ]}"#,
            true,
        )]
        .into_iter();
        assert!(remove(&mut cli, key).is_err());
    }
}

#[test]
fn remove_rejects_unconfirmed_or_failed_deletions() {
    for reply in [
        FakeCli::output(
            br#"{"schema_version":1,"command":"remove","removed":[{"account_key":"u::other"}]}"#,
            true,
        ),
        FakeCli::output(
            br#"{"schema_version":1,"command":"remove","removed":[{"account_key":"u::b"}]}"#,
            false,
        ),
        FakeCli::output(b"not json", true),
    ] {
        let mut cli = vec![
            FakeCli::output(
                br#"{"schema_version":1,"command":"list","accounts":[
            {"account_key":"u::b","email":"b@example.org","active":false,"usage":{}}
        ]}"#,
                true,
            ),
            reply,
        ]
        .into_iter();
        assert!(remove(&mut cli, "u::b").is_err());
    }
}
