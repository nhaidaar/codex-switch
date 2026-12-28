use super::*;

struct FakeCli {
    args: &'static [&'static str],
    stdout: &'static [u8],
    success: bool,
}

impl FakeCli {
    fn new(args: &'static [&'static str], stdout: &'static [u8], success: bool) -> Self {
        Self {
            args,
            stdout,
            success,
        }
    }
}

impl Cli for FakeCli {
    fn run(&mut self, args: &[&str]) -> io::Result<CliOutput> {
        assert_eq!(args, self.args);
        Ok(CliOutput {
            success: self.success,
            stdout: self.stdout.to_vec(),
        })
    }
}

#[test]
fn menu_marks_the_active_account_and_shows_remaining_usage() {
    let json = br#"{"schema_version":1,"command":"list","accounts":[
            {"account_key":"user::work","alias":"Work","email":"a@example.org","plan":"plus",
             "active":true,"usage":{"primary":{"used_percent":12.5,"resets_at":4102444800,"window_minutes":300},
             "secondary":{"used_percent":30,"resets_at":4102444800,"window_minutes":10080}}}
        ]}"#;
    let items = account_items(json).unwrap();
    assert_eq!(
        items,
        [TrayItem::check(
            "switch:user::work",
            "Work  ·  Plus  —  5h 88% left  ·  7d 70% left",
            true
        )
        .enabled(false)]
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
    assert_eq!(
        items,
        [TrayItem::check(
            "switch:u::a",
            "Studio (a@example.org)  —  5h 20% left (stale)",
            false
        )]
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
    assert_eq!(
        items,
        [TrayItem::check(
            "switch:u::b",
            "b@example.org  —  Refresh failed",
            false
        )]
    );
}

#[test]
fn local_menu_load_explains_how_to_add_the_first_account() {
    let mut cli = FakeCli::new(
        &["list", "--skip-api", "--json"],
        br#"{"schema_version":1,"command":"list","accounts":[]}"#,
        true,
    );
    let items = list(&mut cli, false).unwrap();
    assert_eq!(
        items,
        [TrayItem::action("", "Sign in with codex login, then reopen this menu.").enabled(false)]
    );
}

#[test]
fn local_refresh_without_new_data_identifies_cached_usage() {
    let items = account_items(
        br#"{"schema_version":1,"command":"list","accounts":[
        {"account_key":"u::a","email":"a@example.org","active":true,
         "usage":{"primary":{"used_percent":35,"window_minutes":300,"resets_at":4102444800},
         "refresh":{"requested":true,"method":"local","status":"no_data"}}}
    ]}"#,
    )
    .unwrap();
    assert_eq!(
        items,
        [TrayItem::check(
            "switch:u::a",
            "a@example.org  —  5h 65% left  ·  Cached",
            true
        )
        .enabled(false)]
    );
}
