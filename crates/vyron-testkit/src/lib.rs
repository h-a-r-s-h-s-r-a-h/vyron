//! The VYRON test rig.
//!
//! Starts throw-away servers in local containers so that integration tests
//! never touch a real machine:
//!
//! - [`debian`] / [`alpine`]: SSH servers (GNU userland and BusyBox),
//! - [`git_http`]: git over HTTPS with basic auth and private repositories,
//! - [`mysql`] / [`postgres`]: databases.
//!
//! Every container carries the label `vyron-test=1` and lives exactly as long
//! as the test process: the harness keeps a pipe to the container's standard
//! input open, and the container stops (and is removed) when that pipe closes,
//! even if the test process crashes.
//!
//! Tests start with [`require_rig!`], which skips the test with a loud notice
//! when Docker is not available. Set `VYRON_REQUIRE_RIG=1` (CI does) to turn
//! that skip into a failure.
//!
//! Step-by-step usage: `docs/guides/TEST_RIG.md`.

mod docker;
mod rig;

pub use docker::{ExecOutput, RigError};
pub use rig::{
    Account, Database, DatabaseKind, Flavor, GeneratedKey, GitAccount, GitHttp, KeyKind, SshServer,
    alpine, available, available_or_explain, databases, debian, docker as docker_server,
    docker_on_disk, file_of_image, git_http, mysql, postgres, systemd,
};

/// Accounts that exist on both SSH test servers.
pub mod accounts {
    use crate::Account;

    /// Password login; `sudo` asks for the password. On the Debian server this
    /// user also has a tool (`vmtool`) that is on `PATH` only in interactive shells.
    pub const VYRON: Account = Account {
        name: "vyron",
        password: "vyron-test-pw",
    };
    /// Password login; passwordless `sudo`.
    pub const DEPLOY: Account = Account {
        name: "deploy",
        password: "deploy-test-pw",
    };
    /// Password login; no `sudo` at all.
    pub const PLAIN: Account = Account {
        name: "plain",
        password: "plain-test-pw",
    };
}

/// Accounts on the git test server. Each can read and write only what is listed.
pub mod git_accounts {
    use crate::GitAccount;

    /// May use `alpha.git` and `shared.git`.
    pub const ALICE: GitAccount = GitAccount {
        username: "alice",
        token: "tok-alice-1111aaaa",
    };
    /// May use `beta.git` and `shared.git`.
    pub const BOB: GitAccount = GitAccount {
        username: "bob",
        token: "tok-bob-2222bbbb",
    };
}

/// Skips the current test (with a notice on standard error) when the rig
/// cannot run on this machine. Fails instead when `VYRON_REQUIRE_RIG=1`.
#[macro_export]
macro_rules! require_rig {
    () => {
        if !$crate::available_or_explain() {
            return;
        }
    };
}
