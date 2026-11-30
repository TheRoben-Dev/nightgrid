use super::*;
use crate::alerts::{Alert, AlertKind, Severity};
use crate::hosts::{GroupInput, HostInput};
use crate::store::Store;
use crate::tunnels::{TunnelInput, TunnelKind};

fn link(s: &str) -> Link {
    parse_link(s).unwrap_or_else(|e| panic!("{s}: {e}"))
}

fn addr(user: Option<&str>, host: &str, port: Option<u16>) -> LinkTarget {
    LinkTarget::Address { user: user.map(str::to_owned), host: host.into(), port }
}

// ---- arguments

#[test]
fn args_pick_the_right_mode() {
    assert_eq!(parse_args(Vec::<String>::new()), Invocation::Gui { hidden: false, links: vec![] });
    assert_eq!(parse_args(["--hidden"]), Invocation::Gui { hidden: true, links: vec![] });
    assert_eq!(
        parse_args(["--hidden", "ssh://server01", "--some-dev-flag"]),
        Invocation::Gui { hidden: true, links: vec!["ssh://server01".into()] }
    );
    // Not one of ours: ignored, never treated as a link.
    assert_eq!(parse_args(["https://example.com"]), Invocation::Gui { hidden: false, links: vec![] });
    assert_eq!(parse_args(["--mcp"]), Invocation::Mcp);
    assert_eq!(parse_args(["hosts", "--json"]), Invocation::Hosts { json: true });
    assert_eq!(parse_args(["hosts"]), Invocation::Hosts { json: false });
    assert_eq!(parse_args(["status", "--json"]), Invocation::Status { json: true });
    assert_eq!(parse_args(["tunnel", "start", "3"]), Invocation::Tunnel { start: true, id: 3 });
    assert_eq!(parse_args(["tunnel", "stop", "12"]), Invocation::Tunnel { start: false, id: 12 });
    assert!(matches!(parse_args(["tunnel", "start"]), Invocation::Usage(_)));
    assert!(matches!(parse_args(["tunnel", "go", "1"]), Invocation::Usage(_)));
    assert!(matches!(parse_args(["tunnel", "start", "x"]), Invocation::Usage(_)));
    assert!(matches!(parse_args(["tunnel", "start", "-1"]), Invocation::Usage(_)));
    assert!(matches!(parse_args(["hosts", "--yaml"]), Invocation::Usage(_)));
    assert_eq!(parse_args(["--help"]), Invocation::Help);
    assert_eq!(parse_args(["-V"]), Invocation::Version);
}

// ---- links

#[test]
fn nightgrid_links() {
    let l = link("nightgrid://host/server01");
    assert_eq!(l.scheme, LinkScheme::Nightgrid);
    assert_eq!(l.target, LinkTarget::Saved { name: "server01".into() });
    assert_eq!(l.view, LinkView::Overview);
    assert_eq!(link("nightgrid://host/server01/terminal").view, LinkView::Terminal);
    assert_eq!(link("nightgrid://host/server01/files/").view, LinkView::Files);
    assert_eq!(link("NIGHTGRID://HOST/server01/Docker").view, LinkView::Docker);
    assert_eq!(link("nightgrid://host/server01/services?x=1#y").view, LinkView::Services);
    assert_eq!(link("nightgrid://host/42/terminal").target, LinkTarget::Saved { name: "42".into() });
    // Percent-encoded names.
    assert_eq!(link("nightgrid://host/media%20box/files").target, LinkTarget::Saved { name: "media box".into() });
    assert_eq!(link("nightgrid://host/caf%C3%A9").target, LinkTarget::Saved { name: "café".into() });
    for bad in [
        "nightgrid://",
        "nightgrid://host/",
        "nightgrid://hosts/server01",
        "nightgrid://host/server01/reboot",
        "nightgrid://host/server01/terminal/extra",
        "nightgrid://host/a%0Ab",
        "nightgrid://host/%ZZ",
        "nightgrid://host/%FF",
    ] {
        assert!(parse_link(bad).is_err(), "{bad} should be refused");
    }
}

#[test]
fn ssh_links() {
    let l = link("ssh://server01");
    assert_eq!((l.scheme, l.view, l.path.clone()), (LinkScheme::Ssh, LinkView::Terminal, None));
    assert_eq!(l.target, addr(None, "server01", None));
    assert_eq!(link("ssh://admin@server01:2222").target, addr(Some("admin"), "server01", Some(2222)));
    assert_eq!(link("ssh://admin@192.168.1.20/").target, addr(Some("admin"), "192.168.1.20", None));
    // IPv6, with port, zone and user.
    assert_eq!(link("ssh://[2001:db8::1]").target, addr(None, "2001:db8::1", None));
    assert_eq!(link("ssh://ops@[2001:db8::1]:2200").target, addr(Some("ops"), "2001:db8::1", Some(2200)));
    assert_eq!(link("ssh://[fe80::1%25eth0]:22").target, addr(None, "fe80::1%eth0", Some(22)));
    // Percent-encoded user; password and ;fingerprint parameters dropped.
    assert_eq!(link("ssh://first.last%5F2@server01").target, addr(Some("first.last_2"), "server01", None));
    assert_eq!(link("ssh://bob:secret@server01").target, addr(Some("bob"), "server01", None));
    assert_eq!(
        link("ssh://bob;fingerprint=ssh-ed25519-AAAA@server01:2022").target,
        addr(Some("bob"), "server01", Some(2022))
    );
    // Empty port is the default; trailing dot of a FQDN dropped.
    assert_eq!(link("ssh://server01.lan.:").target, addr(None, "server01.lan", None));
    for bad in [
        "ssh://",
        "ssh://-oProxyCommand=x",
        "ssh://-x@server01",
        "ssh://server01:0",
        "ssh://server01:70000",
        "ssh://server01:ab",
        "ssh://[2001:db8::1",
        "ssh://[not:an:ip]",
        "ssh://[2001:db8::1]x",
        "ssh://serv%20er",
        "ssh://us%0Aer@server01",
        "ssh://a$(id)b",
    ] {
        assert!(parse_link(bad).is_err(), "{bad} should be refused");
    }
}

#[test]
fn sftp_links() {
    let l = link("sftp://admin@nas.lan:2222/srv/media%20files");
    assert_eq!((l.scheme, l.view), (LinkScheme::Sftp, LinkView::Files));
    assert_eq!(l.target, addr(Some("admin"), "nas.lan", Some(2222)));
    assert_eq!(l.path.as_deref(), Some("/srv/media files"));
    assert_eq!(link("sftp://nas.lan").path, None);
    assert_eq!(link("sftp://nas.lan/").path, None);
    assert_eq!(link("sftp://nas.lan/~/backups").path.as_deref(), Some("~/backups"));
    assert_eq!(link("sftp://[::1]:2022/tmp").target, addr(None, "::1", Some(2022)));
    assert!(parse_link("sftp://nas.lan/a%0Ab").is_err());
}

#[test]
fn is_link_only_for_our_schemes() {
    assert!(is_link("ssh://x"));
    assert!(is_link("SFTP://x"));
    assert!(is_link("nightgrid://host/x"));
    assert!(!is_link("http://x"));
    assert!(!is_link("--hidden"));
    assert!(!is_link("server01"));
}

#[test]
fn oneoff_commands_are_safe_to_type() {
    assert_eq!(oneoff_command(&link("ssh://server01")).as_deref(), Some("ssh server01"));
    assert_eq!(oneoff_command(&link("ssh://admin@server01:22")).as_deref(), Some("ssh admin@server01"));
    assert_eq!(oneoff_command(&link("ssh://admin@server01:2222")).as_deref(), Some("ssh -p 2222 admin@server01"));
    assert_eq!(oneoff_command(&link("ssh://[2001:db8::1]:2200")).as_deref(), Some("ssh -p 2200 2001:db8::1"));
    assert_eq!(oneoff_command(&link("sftp://nas.lan")).as_deref(), Some("sftp nas.lan"));
    assert_eq!(oneoff_command(&link("sftp://u@[::1]:2022/tmp")).as_deref(), Some("sftp -P 2022 'u@[::1]:/tmp'"));
    assert_eq!(oneoff_command(&link("sftp://u@nas/it's%20here")).as_deref(), Some(r"sftp 'u@nas:/it'\''s here'"));
    assert_eq!(oneoff_command(&link("nightgrid://host/x")), None);
    // Hand-made links with unsafe parts are refused too.
    let evil = Link {
        scheme: LinkScheme::Ssh,
        target: addr(None, "-oProxyCommand=sh", None),
        view: LinkView::Terminal,
        path: None,
    };
    assert_eq!(oneoff_command(&evil), None);
}

// ---- host matching

fn store_with_hosts() -> (Store, Vec<Host>) {
    let mut s = Store::open_in_memory().unwrap();
    let g = s.create_group(&GroupInput { name: "Rack".into(), ..Default::default() }).unwrap();
    let mk = |name: &str, hostname: &str, port: u16, user: Option<&str>| HostInput {
        name: name.into(),
        hostname: hostname.into(),
        port: Some(port),
        username: user.map(str::to_owned),
        ..Default::default()
    };
    s.create_host(&HostInput {
        group_id: Some(g.id),
        tags: vec!["prod".into()],
        ..mk("server01", "192.168.1.20", 22, Some("admin"))
    })
    .unwrap();
    s.create_host(&mk("server01-alt", "192.168.1.20", 2222, Some("ops"))).unwrap();
    s.create_host(&mk("Media Box", "media.lan", 22, Some("media"))).unwrap();
    s.create_host(&HostInput { role: "client".into(), ..mk("deck", "2001:db8::5", 22, None) }).unwrap();
    s.create_host(&mk("nas", "nas.lan", 22, Some("root"))).unwrap();
    s.create_host(&mk("nas-2", "nas.lan", 22, Some("admin"))).unwrap();
    let hosts = s.list_hosts().unwrap();
    (s, hosts)
}

fn matched<'a>(hosts: &'a [Host], l: &str) -> Option<&'a str> {
    match_host(hosts, &link(l).target).map(|h| h.name.as_str())
}

#[test]
fn hosts_match_by_name_then_address() {
    let (_s, hosts) = store_with_hosts();
    assert_eq!(matched(&hosts, "nightgrid://host/server01"), Some("server01"));
    assert_eq!(matched(&hosts, "nightgrid://host/media%20box/files"), Some("Media Box"));
    let id = hosts.iter().find(|h| h.name == "deck").unwrap().id;
    assert_eq!(matched(&hosts, &format!("nightgrid://host/{id}")), Some("deck"));
    assert_eq!(matched(&hosts, "nightgrid://host/media.lan"), Some("Media Box"));
    assert_eq!(matched(&hosts, "nightgrid://host/nope"), None);

    // ssh:// by saved name first.
    assert_eq!(matched(&hosts, "ssh://server01"), Some("server01"));
    assert_eq!(matched(&hosts, "ssh://SERVER01:22"), Some("server01"));
    // ...but a name match must agree on the port; then address + port.
    assert_eq!(matched(&hosts, "ssh://server01:2222"), None);
    assert_eq!(matched(&hosts, "ssh://192.168.1.20"), Some("server01"));
    assert_eq!(matched(&hosts, "ssh://192.168.1.20:2222"), Some("server01-alt"));
    assert_eq!(matched(&hosts, "ssh://192.168.1.20:2200"), None);
    // IPv6 compares as an address, not text.
    assert_eq!(matched(&hosts, "ssh://[2001:db8:0::5]"), Some("deck"));
    // Several hosts at one address: the link's user decides.
    assert_eq!(matched(&hosts, "sftp://admin@nas.lan/srv"), Some("nas-2"));
    assert_eq!(matched(&hosts, "sftp://root@nas.lan"), Some("nas"));
    assert_eq!(matched(&hosts, "sftp://someone@nas.lan"), Some("nas"));
    assert_eq!(matched(&hosts, "ssh://unknown.lan"), None);
}

// ---- JSON shapes (snapshots)

#[test]
fn hosts_json_shape() {
    let (s, hosts) = store_with_hosts();
    let lines = host_lines(&hosts[..1], &s.list_groups().unwrap());
    let v = serde_json::to_value(&lines).unwrap();
    let id = hosts[0].id;
    assert_eq!(
        v,
        serde_json::json!([{
            "id": id, "name": hosts[0].name, "address": hosts[0].hostname,
            "group": if hosts[0].name == "server01" { serde_json::json!("Rack") } else { serde_json::Value::Null },
            "tags": hosts[0].tags, "kind": if hosts[0].role == "client" { "client" } else { "server" }
        }])
    );
    // Exact snapshot of one known host.
    let server = hosts.iter().find(|h| h.name == "server01").unwrap();
    let text = serde_json::to_string(&host_lines(std::slice::from_ref(server), &s.list_groups().unwrap())).unwrap();
    assert_eq!(
        text,
        format!(
            r#"[{{"id":{},"name":"server01","address":"192.168.1.20","group":"Rack","tags":["prod"],"kind":"server"}}]"#,
            server.id
        )
    );
    let deck = hosts.iter().find(|h| h.name == "deck").unwrap();
    let text = serde_json::to_string(&host_lines(std::slice::from_ref(deck), &[])).unwrap();
    assert_eq!(
        text,
        format!(
            r#"[{{"id":{},"name":"deck","address":"2001:db8::5","group":null,"tags":[],"kind":"client"}}]"#,
            deck.id
        )
    );
    // Only these fields, ever: no user names, key paths or secrets.
    let all = serde_json::to_value(host_lines(&hosts, &[])).unwrap();
    for h in all.as_array().unwrap() {
        let mut keys: Vec<&str> = h.as_object().unwrap().keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["address", "group", "id", "kind", "name", "tags"]);
    }
    let text = all.to_string();
    for user in ["\"admin\"", "\"ops\"", "\"media\"", "\"root\""] {
        assert!(!text.contains(user), "hosts --json leaked a user name: {text}");
    }
}

#[test]
fn status_json_shape() {
    let (mut s, hosts) = store_with_hosts();
    let server = hosts.iter().find(|h| h.name == "server01").unwrap();
    let t = s
        .create_tunnel(&TunnelInput {
            host_id: server.id,
            name: "grafana".into(),
            kind: TunnelKind::Local,
            bind_addr: "127.0.0.1".into(),
            bind_port: 3000,
            dest_host: "127.0.0.1".into(),
            dest_port: 3000,
            auto_start: false,
        })
        .unwrap();
    let offline = offline_status(std::slice::from_ref(server), &s.list_tunnels().unwrap());
    assert_eq!(
        serde_json::to_string(&offline).unwrap(),
        format!(
            r#"{{"hosts":[{{"id":{},"name":"server01","state":"unknown","since":null}}],"alerts":{{"active":0,"critical":0,"latest":[]}},"tunnels":[{{"id":{},"label":"grafana","running":false}}]}}"#,
            server.id, t.id
        )
    );

    let alert = |id: u32, sev: Severity, since: i64, host: Option<HostId>| Alert {
        id,
        key: format!("k{id}"),
        kind: AlertKind::HostOffline,
        severity: sev,
        title: format!("alert {id}"),
        detail: "secret detail stays out".into(),
        host_id: host,
        since,
        resolved: None,
        caused_by: None,
        silenced: None,
    };
    let active = vec![
        alert(1, Severity::Warn, 100, Some(server.id)),
        alert(2, Severity::Critical, 300, None),
        alert(3, Severity::Warn, 200, Some(999)),
    ];
    let names = |id: HostId| hosts.iter().find(|h| h.id == id).map(|h| h.name.clone());
    let live = StatusReport {
        hosts: vec![HostStatusLine { id: server.id, name: "server01".into(), state: HostState::Up, since: Some(50) }],
        alerts: alert_summary(&active, names),
        tunnels: vec![TunnelLine { id: t.id, label: "grafana".into(), running: true }],
    };
    assert_eq!(
        serde_json::to_string(&live).unwrap(),
        format!(
            concat!(
                r#"{{"hosts":[{{"id":{h},"name":"server01","state":"up","since":50}}],"#,
                r#""alerts":{{"active":3,"critical":1,"latest":["#,
                r#"{{"id":2,"host":null,"title":"alert 2","severity":"critical","at":300}},"#,
                r#"{{"id":3,"host":null,"title":"alert 3","severity":"warning","at":200}},"#,
                r#"{{"id":1,"host":"server01","title":"alert 1","severity":"warning","at":100}}]}},"#,
                r#""tunnels":[{{"id":{t},"label":"grafana","running":true}}]}}"#
            ),
            h = server.id,
            t = t.id
        )
    );
    // Round-trips (the CLI reads what the app sends).
    let back: StatusReport = serde_json::from_str(&serde_json::to_string(&live).unwrap()).unwrap();
    assert_eq!(back, live);
}

#[test]
fn latest_alerts_are_capped() {
    let many: Vec<Alert> = (0..12)
        .map(|i| Alert {
            id: i,
            key: format!("k{i}"),
            kind: AlertKind::DiskFull,
            severity: Severity::Warn,
            title: "t".into(),
            detail: String::new(),
            host_id: None,
            since: i64::from(i),
            resolved: None,
            caused_by: None,
            silenced: None,
        })
        .collect();
    let s = alert_summary(&many, |_| None);
    assert_eq!(s.active, 12);
    assert_eq!(s.latest.len(), LATEST_ALERTS);
    assert_eq!(s.latest[0].id, 11);
}

#[test]
fn state_clock_keeps_the_first_time_seen() {
    let mut c = StateClock::default();
    assert_eq!(c.observe(1, HostState::Up, 10), 10);
    assert_eq!(c.observe(1, HostState::Up, 25), 10);
    assert_eq!(c.observe(1, HostState::Down, 40), 40);
    assert_eq!(c.since(1, HostState::Down), Some(40));
    assert_eq!(c.since(1, HostState::Up), None);
    c.retain(&[]);
    assert_eq!(c.since(1, HostState::Down), None);
}

// ---- autostart

#[test]
fn autostart_entry_and_state() {
    let e = autostart_entry("nightgrid");
    assert!(e.starts_with("[Desktop Entry]\n"));
    assert!(e.contains("\nExec=nightgrid --hidden\n"));
    assert!(!entry_off(&e));
    assert!(autostart_entry("/home/u/Apps/Night grid.AppImage")
        .contains("Exec=\"/home/u/Apps/Night grid.AppImage\" --hidden"));
    assert_eq!(autostart_file_name(), "dev.nightgrid.Nightgrid.desktop");

    let off = autostart_override();
    assert!(entry_off(&off));
    assert!(entry_off("[Desktop Entry]\nX-GNOME-Autostart-enabled=false\n"));
    // Hidden in another group doesn't count.
    assert!(!entry_off("[Desktop Entry]\nExec=x\n[Desktop Action a]\nHidden=true\n"));

    let sys = "[Desktop Entry]\nExec=nightgrid --hidden\n";
    assert_eq!(autostart_state(None, None), AutostartState { enabled: false, system: false });
    assert_eq!(autostart_state(Some(&e), None), AutostartState { enabled: true, system: false });
    assert_eq!(autostart_state(None, Some(sys)), AutostartState { enabled: true, system: true });
    assert_eq!(autostart_state(Some(&off), Some(sys)), AutostartState { enabled: false, system: true });

    // No system entry: write or remove our own.
    assert_eq!(autostart_change(true, None, "nightgrid"), AutostartWrite::Write(e.clone()));
    assert_eq!(autostart_change(false, None, "nightgrid"), AutostartWrite::Remove);
    // A system entry: off writes Hidden=true per user, on drops the override.
    assert_eq!(autostart_change(false, Some(sys), "nightgrid"), AutostartWrite::Write(off));
    assert_eq!(autostart_change(true, Some(sys), "nightgrid"), AutostartWrite::Remove);
    // A system entry that is itself off: the user's own entry turns it on.
    let sys_off = "[Desktop Entry]\nHidden=true\n";
    assert_eq!(autostart_change(true, Some(sys_off), "nightgrid"), AutostartWrite::Write(e));
    assert_eq!(autostart_change(false, Some(sys_off), "nightgrid"), AutostartWrite::Remove);
}

// ---- packaged

#[test]
fn packaged_detection() {
    assert!(!packaged_from(None, false));
    assert!(packaged_from(None, true));
    assert!(packaged_from(Some("1"), false));
    assert!(packaged_from(Some(" 1\n"), false));
    assert!(!packaged_from(Some("0"), false));
    assert!(!packaged_from(Some(""), false));
    assert!(!packaged_from(Some("yes"), false));
    assert!(packaged_from(Some("0"), true));
}
