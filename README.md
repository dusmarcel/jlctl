# jlctl

A command line client for [j-lawyer.org](https://www.j-lawyer.org) servers.

j-lawyer.org is an open-source law office management software with a Java
desktop client. For small tasks that client can feel heavyweight: starting it
just to look something up takes longer than the lookup itself. `jlctl` covers
such tasks from the terminal, and because it runs without any interaction it
also fits scheduled jobs such as cron jobs or systemd timers.

All communication with the server goes through the Rust library
[jl](https://github.com/dusmarcel/jl), which wraps the j-lawyer.org REST API.
`jlctl` itself only handles the command line, connection profiles and output.

> **Status:** early development. So far `jlctl` can manage connection profiles
> and list cases. Commands and output formats may still change.

## Installation

You need a Rust toolchain, version 1.85 or later (see
[rustup.rs](https://rustup.rs)). Then install from the Git repository:

```sh
cargo install --git https://github.com/dusmarcel/jlctl
```

This puts the `jlctl` binary into `~/.cargo/bin` (on Windows
`%USERPROFILE%\.cargo\bin`). Alternatively, clone the repository and run
`cargo build --release`; the binary is then in `target/release/`.

## Quick start

Save the connection to your server once as a profile:

```sh
jlctl -u admin -p secret -H jlawyer.example.com -P 8080 profiles create -n office -S
```

From then on, commands use this profile without any connection options:

```sh
jlctl cases list
```

`-S` stores the password in the profile. Without it, you have to pass `-p`
with every command that talks to the server. See [Security](#security) for
what storing the password means.

## Usage

```text
jlctl [OPTIONS] <COMMAND> <SUBCOMMAND> [SUBCOMMAND OPTIONS]
```

The global options may be given anywhere on the command line, before or
after the command:

```sh
jlctl -N office cases list
jlctl cases list -N office
```

`jlctl help`, `jlctl <command> --help` and running a command without a
subcommand show the available commands and options.

### Global options

| Option | Meaning |
|---|---|
| `-u, --user <USER>` | User name for the j-lawyer server |
| `-p, --password <PASSWORD>` | Password |
| `-H, --host <HOST>` | Host name or IP address of the server |
| `-P, --port <PORT>` | Port of the server (default for new profiles: 8080) |
| `-s, --ssl` | Connect via HTTPS |
| `--nossl` | Connect via HTTP |
| `-Q, --profile <PROFILE>` | Use the profile with this name or, if there is none, this ID |
| `-N, --profilename <NAME>` | Use the profile with this name |
| `-I, --profileid <ID>` | Use the profile with this ID |

The connection options `-u`, `-p`, `-H`, `-P`, `-s` and `--nossl` override the
values of the selected profile for this one call. They are only saved by
`profiles create` and `profiles update`, as described below.

`-Q`, `-N` and `-I` cannot be combined, and neither can `-s` and `--nossl`.

The server's REST API is expected at
`http(s)://<host>:<port>/j-lawyer-io/rest`.

### Commands

#### `cases list`

Lists all cases on the server.

```sh
jlctl cases list
```

The output format comes from the `jl` library and is meant to be read by
people; its labels are in German. It is not yet a stable, machine-readable
format.

#### `profiles list`

Shows all saved profiles with their IDs. Passwords are never shown, only
whether one is saved. This command needs no connection options; `-Q`, `-N`
and `-I` have no effect on it.

#### `profiles current`

Shows the profile that a command would use with the given options, including
any connection options given on the command line. Nothing is saved. This is
useful to check a profile selection before running a command:

```sh
jlctl -N office -P 8443 -s profiles current
```

#### `profiles create`

Saves a new profile.

| Option | Meaning |
|---|---|
| `-n, --name <NAME>` | Name of the new profile (optional, but needed for `-N`) |
| `-d, --default` | Make the new profile the default profile |
| `-S, --savepassword` | Save the password in the profile |

If there are no profiles yet, the new profile is built from the connection
options: `-u` and `-H` are required, `-P` defaults to 8080, and HTTPS is used
only with `-s`. The first profile automatically becomes the default profile.

If profiles exist already, the new profile starts as a copy of the selected
profile (the default profile unless `-Q`, `-N` or `-I` is given), with the
connection options applied. This makes it easy to derive a second profile, for
example for another user on the same server:

```sh
jlctl -N office -u secretary -p secret2 profiles create -n office-secretary -S
```

The copy only becomes the default profile with `-d`.

#### `profiles update`

Changes the selected profile and saves it.

| Option | Meaning |
|---|---|
| `-n, --name <NAME>` | Rename the profile |
| `-d, --default` | Make the profile the default profile |
| `-S, --savepassword` | Save the password given with `-p` |
| `-D, --deletepassword` | Remove the saved password |

The connection options `-u`, `-H`, `-P`, `-s` and `--nossl` are saved into the
profile. A password given with `-p` is saved only together with `-S`;
otherwise the saved password stays as it was.

```sh
jlctl -N office -P 8443 -s profiles update          # switch to HTTPS on port 8443
jlctl -N office -p newsecret profiles update -S     # change the saved password
jlctl -N office profiles update -D                  # forget the saved password
```

#### `profiles delete`

Deletes the selected profile. If it was the default profile, the first
remaining profile becomes the new default profile.

```sh
jlctl -N old-server profiles delete
```

## Profiles

A profile stores the connection to one server under one user: user name,
optionally the password, host, port and whether to use HTTPS. A profile can
have a name. Exactly one profile should be the default profile.

### Which profile is used

1. With `-N <name>`, the profile with this name. If several profiles have the
   same name, the default profile among them wins, otherwise the first one.
2. With `-I <id>`, the profile with this ID.
3. With `-Q <value>`, the profile with this name, or else the profile with this
   ID.
4. Without any of these, the default profile.

If the requested profile does not exist, `jlctl` prints a warning and uses the
default profile. If there is no default profile, it uses the first profile,
again with a warning.

IDs are positions in the profile list, starting at 0. They change when a
profile before them is deleted, so in scripts select profiles by name
(`-N`).

### Without profiles

As long as no profile is saved, `profiles create`, `profiles current` and all
commands that talk to the server need the connection options `-u` and `-H`
(plus `-p` for commands that talk to the server). `jlctl` then builds a
temporary profile for this one call. `profiles list` just reports that there
are no profiles, and `profiles update` and `profiles delete` fail with an
error, because there is nothing to change.

### Where profiles are stored

Profiles are stored as JSON in `profiles.json` in the configuration directory
of the user running `jlctl`:

| System | Path |
|---|---|
| Linux | `$XDG_CONFIG_HOME/jlctl/profiles.json`, usually `~/.config/jlctl/profiles.json` |
| macOS | `~/Library/Application Support/de.keienborg.jlctl/profiles.json` |
| Windows | `%APPDATA%\keienborg\jlctl\config\profiles.json` |

The file looks like this:

```json
[
  {
    "name": "office",
    "default": true,
    "user": "admin",
    "password": "secret",
    "host": "jlawyer.example.com",
    "port": 8080,
    "ssl": false
  }
]
```

You can edit it by hand. `name` and `password` may be `null` or missing.

### Security

- A saved password is stored **in plain text** in `profiles.json`. On Linux
  and macOS `jlctl` creates the file with permissions `0600` (readable only by
  you). On Windows the file is protected by the permissions of your user
  profile. Only save passwords on machines and accounts you trust.
- A password given with `-p` can end up in your shell history and is visible
  to other users in the process list while `jlctl` runs. For regular use,
  prefer a profile with a saved password.
- Without `-s`, the password is sent unencrypted over HTTP. Use HTTPS whenever
  the server is not on the same machine or a trusted local network.
- For scheduled jobs, consider a separate j-lawyer user with only the rights
  the job needs.

## Automation: cron and systemd timers

`jlctl` never asks for input, so it can run unattended. Points to keep in
mind:

- **Password:** a scheduled job cannot type a password. Use a profile with a
  saved password (`-S`), created by the same system user that runs the job,
  because each user has their own `profiles.json`.
- **Select profiles by name:** use `-N <name>`, not `-I`, because IDs change
  when profiles are deleted.
- **Output:** results go to standard output, warnings and errors to standard
  error.
- **Exit codes:**

  | Code | Meaning |
  |---|---|
  | 0 | Success |
  | 1 | Error while running, e.g. no connection, server error or missing password |
  | 2 | Invalid command line, e.g. unknown option or invalid port |

- **Warnings do not fail:** if the profile given with `-N` does not exist,
  `jlctl` uses the default profile with a warning and still exits with 0.
  Check the profile name once with `jlctl -N <name> profiles current`
  before scheduling the job.

### cron

Example: write the list of cases to a file every weekday at 7:00 (edit with
`crontab -e`):

```cron
0 7 * * 1-5  $HOME/.cargo/bin/jlctl -N office cases list > $HOME/cases.txt 2>> $HOME/jlctl-errors.log
```

cron runs with a minimal environment, so use the full path to `jlctl`.

### systemd timer

A user service and timer, stored in `~/.config/systemd/user/`:

`jlctl-cases.service`:

```ini
[Unit]
Description=List j-lawyer cases

[Service]
Type=oneshot
ExecStart=%h/.cargo/bin/jlctl -N office cases list
```

`jlctl-cases.timer`:

```ini
[Unit]
Description=List j-lawyer cases every weekday morning

[Timer]
OnCalendar=Mon..Fri 07:00
Persistent=true

[Install]
WantedBy=timers.target
```

Enable and inspect it:

```sh
systemctl --user daemon-reload
systemctl --user enable --now jlctl-cases.timer
systemctl --user list-timers
journalctl --user -u jlctl-cases.service    # output of the last runs
```

User timers only run while the user is logged in, unless lingering is enabled
with `loginctl enable-linger <user>`. Alternatively, install the units as
system units in `/etc/systemd/system/` and add `User=<user>` to the
`[Service]` section; `jlctl` then reads the profiles of that user.

## Language

Commands, options and the messages of `jlctl` are in English. Output produced
by the `jl` library, such as the case list, is in German, because j-lawyer.org
is used almost exclusively in German-speaking countries.

## Development

```sh
cargo build
cargo test
```

The tests need neither a running j-lawyer server nor existing profiles; they
do not touch your `profiles.json`.

The code is split into:

| File | Content |
|---|---|
| `src/main.rs` | Command line definition (`build_cli`), parsing (`parse_action`) and running the commands |
| `src/action.rs` | The commands as `Action` values |
| `src/profile.rs` | Profiles: loading, saving, selection and the profile operations |

New server operations belong into the `jl` library first; `jlctl` then only
adds the command for them.
