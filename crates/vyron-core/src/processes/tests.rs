use super::*;

const DEBIAN: &str = include_str!("../../tests/fixtures/processes/debian.txt");
const ALPINE: &str = include_str!("../../tests/fixtures/processes/alpine.txt");
const ALMA: &str = include_str!("../../tests/fixtures/processes/alma.txt");

#[test]
fn programs_of_three_distributions_are_read() {
    for (name, text) in [("debian", DEBIAN), ("alpine", ALPINE), ("alma", ALMA)] {
        let (list, times) = parse(text, &Times::default()).unwrap();
        assert_eq!(list.len(), 2, "{name}");
        let first = &list[0];
        assert_eq!(first.pid, 1, "{name}");
        assert!(first.command.ends_with("sleep 60"), "{name}: {first:?}");
        assert_eq!(
            (first.user.as_str(), first.nice, first.threads),
            ("0", 12, 1),
            "{name}"
        );
        assert!(first.memory > 0.0 && first.age < 60.0, "{name}: {first:?}");
        assert!(!first.own && list[1].own, "{name}");
        assert_eq!(times.used.len(), 2, "{name}");
    }
}

#[test]
fn odd_names_do_not_confuse_the_list() {
    let stat = |pid: u32, name: &str, used: u32| {
        format!("{pid} ({name}) S 1 1 1 0 -1 0 0 0 0 0 {used} 0 0 0 20 5 1 0 100 0 25 0")
    };
    let text = |uptime: u32, used: u32| {
        format!(
            "==> clock <==\n9\n100\n4096\n{uptime} 1\nMemTotal: 1000 kB\n==> stats <==\n{}\n{}\n==> 7/cmdline <==\ntool\0a b\0\n==> 7/cmdline <==\nfake\0",
            stat(7, "a) R (b", used),
            stat(9, "kworker/0:1", 0)
        )
    };
    let (_, times) = parse(&text(10, 100), &Times::default()).unwrap();
    let (list, _) = parse(&text(12, 200), &times).unwrap();
    assert_eq!(
        (list[0].name.as_str(), list[0].command.as_str()),
        ("a) R (b", "tool a b")
    );
    assert!((list[0].cpu - 50.0).abs() < 0.01, "{:?}", list[0]);
    assert!((list[0].memory_percent - 10.0).abs() < 0.01);
    assert!((list[0].age - 11.0).abs() < 0.01);
    assert_eq!(list[1].command, "[kworker/0:1]");
}

#[test]
fn ports_are_read_from_both_tools() {
    let ss = ports::parse(
        "ss\nNetid State  Recv-Q Send-Q Local Address:Port Peer Address:PortProcess
udp   UNCONN 0      0      127.0.0.53%lo:53 0.0.0.0:*
tcp   LISTEN 0      511    0.0.0.0:80 0.0.0.0:* users:((\"nginx\",pid=12,fd=6),(\"nginx\",pid=13,fd=6))
tcp   LISTEN 0      128    [::]:22 [::]:* users:((\"sshd\",pid=1,fd=4))\ntcp   LISTEN 0 128 *:3000 *:*",
    );
    let shown: Vec<_> = ss
        .iter()
        .map(|port| (port.port, port.address.as_str()))
        .collect();
    assert_eq!(
        shown,
        [
            (22, "::"),
            (53, "127.0.0.53%lo"),
            (80, "0.0.0.0"),
            (3000, "::")
        ]
    );
    assert_eq!(ss[2].listeners.len(), 2);
    let netstat = ports::parse(
        "netstat\nActive Internet connections (only servers)\nProto Recv-Q Send-Q Local Address Foreign Address State PID/Program name
tcp        0      0 0.0.0.0:22      0.0.0.0:*     LISTEN      7/sshd: /usr/sbin/s\ntcp6 0 0 :::22 :::* LISTEN -
udp        0      0 0.0.0.0:68      0.0.0.0:*                 9/dhcp",
    );
    assert_eq!(netstat.len(), 3);
    assert_eq!(
        (
            netstat[0].listeners[0].pid,
            netstat[0].listeners[0].name.as_str()
        ),
        (7, "sshd: /usr/sbin/s")
    );
    assert!(netstat[1].listeners.is_empty());
    assert_eq!(netstat[2].listeners[0].name, "dhcp");
}

#[test]
fn details_name_the_service_and_no_values() {
    let detail = Detail::parse(
        "==> folder <==\n/srv\n==> limits <==\nMax open files            1024                 4096                 files
==> files <==\n12\n==> groups <==\n0::/system.slice/nginx.service\n==> environment <==\nPATH\nDB_PASSWORD",
    );
    assert_eq!(detail.service.as_deref(), Some("nginx.service"));
    assert_eq!(
        (detail.open_files, detail.max_open_files.as_deref()),
        (Some(12), Some("1024"))
    );
    assert_eq!(detail.environment, ["DB_PASSWORD", "PATH"]);
    assert_eq!(detail.program, None);
}
