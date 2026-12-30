use super::read::Reading;
use super::sample::Series;
use super::*;

const DEBIAN: &str = include_str!("../../tests/fixtures/metrics/debian.txt");
const ALPINE: &str = include_str!("../../tests/fixtures/metrics/alpine.txt");
const ALMA: &str = include_str!("../../tests/fixtures/metrics/alma.txt");

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

#[test]
fn readings_of_three_distributions_are_understood() {
    for (name, text) in [("debian", DEBIAN), ("alpine", ALPINE), ("alma", ALMA)] {
        let reading = Reading::parse(text).unwrap();
        assert!(reading.uptime > 0.0, "{name}");
        assert_eq!(reading.cpu.len(), 17, "{name}: the total and 16 processors");
        assert!(
            near(reading.memory("MemTotal"), 16_045_144.0 * 1024.0),
            "{name}"
        );
        assert!(
            reading.available() > 0.0 && reading.pressure.is_some(),
            "{name}"
        );
        assert!(
            reading.disks.contains_key("sda"),
            "{name}: {:?}",
            reading.disks
        );
        assert!(!reading.disks.contains_key("sda1"), "{name}");
        assert_eq!(reading.cards.keys().collect::<Vec<_>>(), ["eth0"], "{name}");
        assert!(reading.tcp.contains_key("RetransSegs"), "{name}");
        assert!(reading.tcp.contains_key("ListenDrops"), "{name}");
        let slow = reading.slow.unwrap();
        assert_eq!(slow.page, 4096.0, "{name}");
        // Only the root is left: no tmpfs, no files that Docker mounts into /etc.
        assert_eq!(slow.mounts.len(), 1, "{name}: {:?}", slow.mounts);
        let root = &slow.mounts[0];
        assert_eq!(root.path, "/", "{name}");
        assert!(near(root.size, 482_855_392.0 * 1024.0), "{name}");
        assert!((47.0..49.0).contains(&root.percent), "{name}: as df says");
        assert!(
            root.inodes > root.inodes_used && root.inodes_used > 0.0,
            "{name}"
        );
    }
    assert!(Reading::parse("").is_none());
}

#[test]
fn rates_come_from_two_readings() {
    let before = "==> /proc/uptime <==\n100.00 1\n==> /proc/stat <==\ncpu  100 0 100 800 0 0 0 0\ncpu0 100 0 100 800 0 0 0 0
==> /proc/meminfo <==\nMemTotal: 1000 kB\nMemAvailable: 250 kB\nSwapTotal: 0 kB
==> /proc/diskstats <==\n 8 0 sda 10 0 100 50 10 0 100 50 0 100 100\n 8 1 sda1 10 0 100 50 10 0 100 50 0 100 100\n 253 0 dm-0 9 0 100 1 9 0 1 1 0 1 1
==> /proc/net/dev <==\n eth0: 1000 1 0 0 0 0 0 0 500 1 0 0 0 0 0 0\n docker0: 1000 1 0 0 0 0 0 0 500 1 0 0 0 0 0 0
";
    let after = "==> /proc/uptime <==\n102.00 1\n==> /proc/stat <==\ncpu  150 0 120 900 20 0 0 10\ncpu0 150 0 120 900 20 0 0 10
==> /proc/meminfo <==\nMemTotal: 1000 kB\nMemAvailable: 250 kB\nSwapTotal: 0 kB
==> /proc/diskstats <==\n 8 0 sda 15 0 300 100 15 0 100 100 0 1100 100\n 8 1 sda1 15 0 300 100 15 0 100 100 0 1100 100\n 253 0 dm-0 9 0 900 1 9 0 1 1 0 1 1
==> /proc/net/dev <==\n eth0: 3000 1 0 2 0 0 0 0 900 1 1 0 0 0 0 0\n docker0: 9000 1 0 0 0 0 0 0 500 1 0 0 0 0 0 0
";
    let mut series = Series::default();
    assert!(series.add(Reading::parse(before).unwrap(), 10).is_none());
    let sample = series.add(Reading::parse(after).unwrap(), 12).unwrap();
    // 50 user + 20 system + 10 steal of 200; waiting for disks is not work.
    assert!(near(sample.cpu.total, 40.0), "{:?}", sample.cpu);
    assert!(near(sample.cpu.waiting, 10.0) && near(sample.cpu.steal, 5.0));
    assert!(near(sample.memory.percent, 75.0) && sample.memory.swap_percent == 0.0);
    assert!(near(sample.read, 200.0 * 512.0 / 2.0) && sample.written == 0.0);
    assert!(near(sample.disks[0].busy, 50.0) && near(sample.disks[0].wait, 10.0));
    assert!(near(sample.received, 1000.0) && near(sample.sent, 200.0));
    assert_eq!(sample.cards.iter().filter(|card| card.counted).count(), 1);
    // The server was restarted: no nonsense, and the next pair works again.
    assert!(series.add(Reading::parse(before).unwrap(), 14).is_none());
    assert!(series.add(Reading::parse(after).unwrap(), 16).is_some());
    assert_eq!(series.points.len(), 2);
    assert!(
        series
            .add(
                Reading::parse(&after.replace("102.00", "104.00")).unwrap(),
                5000
            )
            .is_some()
    );
    assert_eq!(series.points.len(), 1, "older than half an hour");
}

#[test]
fn a_growing_disk_is_forecast() {
    let reading = |uptime: u32, used: u32| {
        Reading::parse(&format!(
            "==> /proc/uptime <==\n{uptime} 1\n==> disks <==\nFilesystem Type 1024-blocks Used Available Capacity Mounted on
/dev/sda1 ext4 1000000 {used} {} 50% /with space\n==> states <==\nZ\nD\nD",
            1_000_000 - used
        ))
        .unwrap()
    };
    let mut series = Series::default();
    series.add(reading(1000, 500_000), 0);
    let sample = series.add(reading(1300, 510_000), 1).unwrap();
    assert_eq!(sample.mounts[0].hours_left, None, "too early to tell");
    let sample = series.add(reading(4600, 600_000), 2).unwrap();
    assert_eq!(sample.mounts[0].path, "/with space");
    assert!(
        near(sample.mounts[0].hours_left.unwrap(), 4.0),
        "{:?}",
        sample.mounts
    );
    assert_eq!((sample.zombies, sample.stuck), (1, 2));
}

#[test]
fn raid_states_are_read() {
    let text = "==> /proc/uptime <==\n1 1\n==> /proc/mdstat <==\nPersonalities : [raid1]
md0 : active raid1 sdb1[1] sda1[0]\n      976630336 blocks super 1.2 [2/2] [UU]\n      bitmap: 2/8 pages [8KB], 65536KB chunk
md1 : active raid1 sdb2[2] sda2[0]\n      97663 blocks super 1.2 [2/1] [U_]\n      [==>....]  recovery = 12.6% (37043392/292945152) finish=127.5min
unused devices: <none>";
    let raids = Reading::parse(text).unwrap().raids;
    assert_eq!(raids.len(), 2);
    assert!(raids[0].healthy && raids[0].level == "raid1" && raids[0].disks == "[UU]");
    assert!(!raids[1].healthy, "{raids:?}");
    assert_eq!(raids[1].activity.as_deref(), Some("recovery = 12.6%"));
}

#[test]
fn facts_of_three_distributions_are_understood() {
    let debian = facts::Facts::parse(include_str!(
        "../../tests/fixtures/metrics/debian-facts.txt"
    ));
    assert_eq!(debian.addresses, ["172.17.0.3"]);
    assert_eq!((debian.updates, debian.security), (Some(0), Some(0)));
    let alpine = facts::Facts::parse(include_str!(
        "../../tests/fixtures/metrics/alpine-facts.txt"
    ));
    assert_eq!((alpine.updates, alpine.security), (Some(7), None));
    let alma = facts::Facts::parse(include_str!("../../tests/fixtures/metrics/alma-facts.txt"));
    assert_eq!(alma.addresses, ["172.17.0.4"]);
    let made_up = facts::Facts::parse(
        "==> updates <==\napt\nListing...\nssl/stable-security 3 amd64 [upgradable from: 2]\nvim/stable 9 amd64 [upgradable from: 8]
==> reboot <==\nyes\n==> units <==\nnginx.service loaded failed failed A web server",
    );
    assert_eq!((made_up.updates, made_up.security), (Some(2), Some(1)));
    assert!(made_up.reboot);
    assert_eq!(made_up.failed_units, ["nginx.service"]);
}
