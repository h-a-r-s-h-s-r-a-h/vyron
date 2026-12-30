# VYRON documentation

Everything about how VYRON is built, tested and used lives in this folder. If you want to know how to do
something, start with the table below.

## How do I …

| I want to … | Read |
|---|---|
| see what is done, what is verified and what is not | [PROGRESS.md](PROGRESS.md) |
| add servers, import them, log in with a key | [guides/SERVERS.md](guides/SERVERS.md) |
| browse, edit, upload and download files | [guides/FILES.md](guides/FILES.md) |
| work in terminals | [guides/TERMINAL.md](guides/TERMINAL.md) |
| pull, switch branches, add git accounts | [guides/GIT.md](guides/GIT.md) |
| create a project, deploy, go back | [guides/PROJECTS.md](guides/PROJECTS.md) |
| watch a server, find what uses a port, end a program | [guides/MONITORING.md](guides/MONITORING.md) |
| work with containers and stacks, read logs | [guides/DOCKER.md](guides/DOCKER.md) |
| look into a database, back it up, open a tunnel | [guides/DATABASES.md](guides/DATABASES.md) |
| start and stop services, follow and search logs | [guides/SERVICES.md](guides/SERVICES.md) |
| change a web server, certificates, cron, the firewall, install updates | [guides/SYSTEM.md](guides/SYSTEM.md) |
| save commands and run them on several servers | [guides/SNIPPETS.md](guides/SNIPPETS.md) |
| set a master password, back up, move to another computer | [guides/VAULT.md](guides/VAULT.md) |
| use the keyboard, see all keys | [guides/KEYBOARD.md](guides/KEYBOARD.md) |
| set up a machine to build VYRON | [guides/SETUP.md](guides/SETUP.md) |
| run the checks, commit, add a command | [guides/DEVELOPMENT.md](guides/DEVELOPMENT.md) |
| start, use or clean up the Docker test rig | [guides/TEST_RIG.md](guides/TEST_RIG.md) |
| understand why a commit was refused | [guides/RULE0.md](guides/RULE0.md) |
| make a release, sign it, switch on updates | [guides/RELEASE.md](guides/RELEASE.md) |
| see how fast it is and measure again | [PERFORMANCE.md](PERFORMANCE.md) |
| replace the logo, re-check the mark, rebuild icons | [guides/BRAND.md](guides/BRAND.md) |
| know why something was decided | [DECISIONS.md](DECISIONS.md) |
| know which library versions and APIs are in use | [TECH_NOTES.md](TECH_NOTES.md) |
| find the button for a command I normally type | [COMMAND_COVERAGE.md](COMMAND_COVERAGE.md) |
| see what VYRON runs on my server, exactly | [REMOTE_COMMANDS.md](REMOTE_COMMANDS.md) |
| see what my stack (Laravel, Node, Django, …) gets | [STACKS.md](STACKS.md) |
| see which extra features were added and how each is accepted | [FEATURES_ADDED.md](FEATURES_ADDED.md) |
| see where an idea came from and why it was (not) added | [RESEARCH.md](RESEARCH.md) |

## All documents

### State of the project

| Document | Contents |
|---|---|
| [PROGRESS.md](PROGRESS.md) | Every milestone: what is verified, how, and what is not verified yet |
| [DECISIONS.md](DECISIONS.md) | Each decision not spelled out in the brief, with the reason; each dependency justified |

### Research (milestone R)

| Document | Contents |
|---|---|
| [RESEARCH.md](RESEARCH.md) | Every candidate feature, where it was seen, and the decision |
| [COMMAND_COVERAGE.md](COMMAND_COVERAGE.md) | One row per command: the button that covers it, or why it stays in the terminal |
| [STACKS.md](STACKS.md) | What each web stack needs at deploy, restart, log and debug time; the presets VYRON proposes |
| [FEATURES_ADDED.md](FEATURES_ADDED.md) | Additions beyond the brief, each with "what to build" and "Accept" |
| [TECH_NOTES.md](TECH_NOTES.md) | Verified versions and APIs of every library, and the traps |

### Reference

| Document | Contents |
|---|---|
| [ARCHITECTURE.md](ARCHITECTURE.md) | How the parts fit together |
| [PERFORMANCE.md](PERFORMANCE.md) | Speed, memory and size against the budgets, and how they are measured |
| [SECURITY.md](SECURITY.md) | How your data is protected, and the limits |
| [REMOTE_COMMANDS.md](REMOTE_COMMANDS.md) | Rules for remote scripts, GNU versus BusyBox differences, and every command per feature |

### Step-by-step guides

| Guide | Contents |
|---|---|
| [guides/SETUP.md](guides/SETUP.md) | Toolchains and system packages, or the build container |
| [guides/DEVELOPMENT.md](guides/DEVELOPMENT.md) | Run, test, lint, commit |
| [guides/TEST_RIG.md](guides/TEST_RIG.md) | The throw-away SSH, git and database servers used by the tests |
| [guides/RULE0.md](guides/RULE0.md) | The banned-words scan and the commit hooks |
| [guides/BRAND.md](guides/BRAND.md) | Logo, mark and icons |

### Still to be written

These are required and will be added by the milestone named. They are listed so nobody looks for them in vain.

| Document | Added in |
|---|---|
| `PERFORMANCE.md` | milestone 13 (measurements start in milestone 2) |
| `guides/RELEASE.md` | milestone 14 |
| `user/` (add a server, pull, deploy, …) | with each feature's milestone |

## Rules for these documents

1. A change to the code and the change to its documentation go in the same commit.
2. Guides are written as numbered steps that can be followed without asking anyone.
3. Nothing is described as working unless a test proved it or it was run and seen to work. Anything else is
   marked "not verified" or "not built yet".
4. Every new document gets a row in this index.
