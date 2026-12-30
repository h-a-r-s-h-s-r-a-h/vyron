# Git

Open a folder that belongs to a repository in **Files**. A bar appears with the branch, what is new, what changed and the
last commit.

## Add an account

1. Open **Git accounts** in the list on the left, then **Add account**.
2. Enter the host (`github.com`, `gitlab.com`, `bitbucket.org` or your own; a port is allowed, as in `git.example.com:8443`).
3. Choose **Access token** and paste it, or choose **Private key**.
   A token needs only the right to read the contents of the repositories you pull. To push it also needs the right to write.
4. **Save account**. VYRON asks the host who the token belongs to and shows the name. Clear the check box to skip this.
   In **Settings** you can switch it off for good.

A token works for remotes in both forms, `https://…` and `git@…`. A key works for both forms as well, but the server needs the
program `ssh`.

## Pull

1. Press **Pull**, or `Ctrl+Shift+P`.
2. The list shows which account is used. Choose with the arrow keys or the numbers, then press `Enter`.

The account you used last for this repository is already chosen, so two key presses are enough. **Server's own credentials**
uses whatever is set up on the server. Accounts of another host are grey.

VYRON asks every time something talks to the host: pull, fetch, push, clone and submodules.

## When a pull does not work

| Message | What you can do there |
|---|---|
| The host refused the account | Choose another account |
| Files were changed on the server | **Pull and keep the changes** puts them aside, pulls and brings them back |
| Both sides have commits | **Rebase**, or **Reset to the remote** (you type the branch name) |
| The same lines were changed on both sides | See the files, or abort |
| The folder belongs to another user | **Trust this folder** |
| The address contains a password | **Remove the password**, then use an account |

## Everything else

| I want to … | Where |
|---|---|
| see new commits before pulling | **Fetch**, then the "to pull" mark, or menu → **Compare versions** |
| change to another branch, also one that exists only on the remote | **Switch branch** |
| see, stash, discard or commit changes, delete new files | the "changed" mark, or menu → **Changes** |
| go back to an older version | menu → **History** or **Tags** → check out |
| take back one commit | menu → **History** → **Revert this commit** |
| undo the last pull | menu → **Undo the last pull** |
| find any earlier state | menu → **Reflog** |
| see the history of one file, or who changed each line | right-click the file in the list |
| clone | menu of a folder → **Clone a repository here** |

A version without a branch is shown as "at v2.3.0". Switch to a branch before you pull again.
