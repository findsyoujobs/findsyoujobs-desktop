# Self-hosted runners

These runners run CI on the maintainer's MacBook while GitHub-hosted runners can't start jobs. Every job's `runs-on` reads a repository variable. If the variable is unset, the job asks for the GitHub-hosted label, so deleting the variables returns CI to hosted runners with no code change.

## What runs where

The table lists each runner, the labels it registers with and the variable that sends jobs to it.

| Runner | Where | Labels | Variable that names it |
|---|---|---|---|
| `mac-local` | macOS on the MacBook, as a LaunchAgent | `self-hosted`, `macOS`, `ARM64`, `mac-local` | `RUNNER_MACOS_15` |
| `linux-22.04-1`, `linux-22.04-2` | Docker, Ubuntu 22.04 image | `self-hosted`, `Linux`, `ARM64`, `ubuntu-22.04-local`, its own name | `RUNNER_UBUNTU_22_04` |
| `linux-24.04-1`, `linux-24.04-2` | Docker, Ubuntu 24.04 image | `self-hosted`, `Linux`, `ARM64`, `ubuntu-24.04-local`, its own name | `RUNNER_UBUNTU_24_04`, `RUNNER_UBUNTU_LATEST` |

Each runner takes 1 job at a time, so 5 jobs run at once: 1 on macOS and 4 on Linux. The Linux runners share 1 colima VM, `fyj-runners`, capped at 6 CPUs and 14 GiB, so the Mac keeps room for other work. There is no Windows runner, so `Rust (windows-latest)` waits for a hosted runner.

## Every job starts from a known state

A job must never see a file that an earlier job left. A fake `cargo-kani` in `~/.cargo/bin` would otherwise pass the Kani job with 0 proofs.

**Linux: 1 container per job.** A LaunchAgent per runner runs `linux-runner.sh`. It asks `gh` for a registration token, pipes it into `docker run --interactive --rm`, and starts a fresh container each time the last one ends. The container's `entrypoint.sh` reads the token from stdin, registers the runner with `--ephemeral`, and drops the token before the runner starts. The runner takes 1 job and exits, and Docker deletes the container with everything the job wrote. The token never enters the container's environment, its command line or an image layer, so `docker inspect` and `docker exec env` show none.

**macOS: a reset before each job.** The Mac can't start a fresh machine per job. Instead, the runner's `ACTIONS_RUNNER_HOOK_JOB_STARTED` hook, `reset-mac-runner.sh`, empties the runner's home folder, its tool cache and its work folder. Then it checks the SHA-256 of `~/actions-runner-mac/rustup-init` and installs rustup 1.29.4 from it. If the hook fails, the job fails. The runner's `.path` holds only the home's `.cargo/bin` and the system folders, so a job can't reach a tool in Homebrew or in the maintainer's `~/.cargo/bin` by name.

**What CI keeps between jobs.** CI keeps the pnpm store, through `actions/setup-node`, and pnpm checks each file in it against its hash. For the `Rust` job, `Swatinem/rust-cache` also keeps the downloaded crates and the built dependencies. A push to `main` saves them, and every other run only reads them. CI caches no toolchain, no `~/.cargo/bin` and nothing for the Kani job. 2 tests in `test_workflows.py` fail a workflow that keeps more.

**What proves it.** `.github/workflows/runner-reset.yml` runs on each pull request that changes this folder. On `linux-22.04-1`, `linux-24.04-1` and `mac-local`, 1 job plants a fake `cargo-kani`, a fake toolchain, a fake Kani bundle, a fake node in the tool cache and a stale `target` folder. The next job on the same runner fails if it finds any of them. When a change needs the proofs, the Kani job also reinstalls Kani, checks its version, and passes only when Kani verified every `#[kani::proof]` function in `verify/src` (`.github/scripts/kani_proofs.py`).

## The risk on mac-local

**`mac-local` runs as the maintainer's own macOS user.** Its home folder is `~/actions-runner-mac/home`, but a step can still open any file the maintainer can: `~/.ssh`, `~/dev`, `~/Library/Keychains`, the Chrome profile and the hook script itself. So anyone who can push a branch to this repository can read those files through a workflow. A second macOS user would stop this, and creating it needs the maintainer's password.

Until then, 3 settings limit who can run a workflow on `mac-local`:

- The repository is private, and forking is off for the repository and for the organization.
- Actions runs no workflow from a fork pull request: `gh api repos/findsyoujobs/findsyoujobs/actions/permissions/fork-pr-workflows-private-repos` reads `"run_workflows_from_fork_pull_requests":false`.
- The runner's own credentials, `.credentials`, `.credentials_rsaparams` and `.runner`, are mode 600, and `~/actions-runner-mac` is mode 700.

To move the runner to its own user, the maintainer runs these steps once:

1. Create the user, which asks for its new password: `sudo sysadminctl -addUser fyj-runner -fullName "findsyoujobs runner" -password -`.
2. Close the maintainer's home folder to other users: `chmod 700 /Users/srinivasravi`.
3. Remove the runner from the maintainer's user: `cd ~/actions-runner-mac && ./svc.sh uninstall && ./config.sh remove --token "$(gh api -X POST repos/findsyoujobs/findsyoujobs/actions/runners/remove-token --jq .token)"`.
4. Open a shell as the new user with `sudo -iu fyj-runner`, and follow "Set up mac-local" below in `/Users/fyj-runner/actions-runner-mac`, without `./svc.sh install`.
5. Start it at boot as that user: write `/Library/LaunchDaemons/com.findsyoujobs.runners.mac.plist` with `UserName` `fyj-runner` and `ProgramArguments` `/Users/fyj-runner/actions-runner-mac/runsvc.sh`, then run `sudo launchctl bootstrap system /Library/LaunchDaemons/com.findsyoujobs.runners.mac.plist`.

## Passwordless sudo on Linux

The image gives the `runner` user passwordless `sudo`, since the Rust job installs packages with `apt-get`. A job can use it to change anything in its own container. That container is deleted after the job, so the change ends with it. The container is not privileged, so `sudo` is root only inside the container, not in the VM.

## Pinned downloads

The Dockerfile pins each Ubuntu base image by digest. It downloads Node 24.24.0, the runner 2.339.1 and rustup-init 1.29.4 by version, and checks each file's SHA-256 before it uses it. apt checks each package against Ubuntu's signed index, but the package versions are whatever the index holds on the day of the build. The Ubuntu snapshot service, which would pin them, answered HTTP 401 to `https://snapshot.ubuntu.com/ubuntu-ports/` on 2026-12-23.

## Start the Linux runners

The VM and the 4 runners run as LaunchAgents, so no shell or agent session owns them. On 2026-12-23 the VM ran from an agent's background shell, and it stopped 12 seconds after that agent's session made its last call.

1. Load the 5 LaunchAgents: `.github/runners/agents.sh start`. It copies the Dockerfile and the scripts to `~/actions-runner-linux`, and writes `com.findsyoujobs.runners.vm` and 1 agent per runner to `~/Library/LaunchAgents`.
2. The `vm` agent runs `vm.sh`. It starts the VM with `--activate=false`, so the rest of the Mac keeps its own Docker context. It builds both images, then pings the Docker daemon 30 seconds after each answer. If a ping fails or gets no answer in 60 seconds, `vm.sh` logs it and exits, and launchd starts it again.
3. Each runner's agent fails until the VM and the images are ready, and launchd starts it again 10 seconds later.
4. Send the jobs to the runners:

   ```sh
   gh variable set RUNNER_UBUNTU_22_04 --body '["self-hosted","Linux","ARM64","ubuntu-22.04-local"]'
   gh variable set RUNNER_UBUNTU_24_04 --body '["self-hosted","Linux","ARM64","ubuntu-24.04-local"]'
   gh variable set RUNNER_UBUNTU_LATEST --body '["self-hosted","Linux","ARM64","ubuntu-24.04-local"]'
   gh variable set RUNNER_MACOS_15 --body '["self-hosted","macOS","ARM64"]'
   ```

Each agent logs to `~/Library/Logs/findsyoujobs-runners/<name>.log`.

**A hung VM recovers by itself.** When `vm.sh` starts, it pings the Docker daemon. If the ping fails and the VM is not stopped, `vm.sh` runs `colima stop --force fyj-runners` and then starts the VM. The force-stop ends every job and container in the VM. `vm.sh` needs the force-stop because `colima start` does nothing to a VM that is hung. On 2026-12-23 a hung VM stayed down for 92 minutes, while `colima list` still said `Running`.

## Set up mac-local

The macOS runner lives in `~/actions-runner-mac`. It was set up once, with these steps:

1. Configure it with `./config.sh --url https://github.com/findsyoujobs/findsyoujobs --name mac-local --labels mac-local` and a registration token.
2. Download rustup-init and check it:

   ```sh
   curl --proto '=https' --tlsv1.2 -fsSLo ~/actions-runner-mac/rustup-init https://static.rust-lang.org/rustup/archive/1.29.4/aarch64-apple-darwin/rustup-init
   echo "217d1f3386b158fa54c14e234bf59b060abfb955d511e2603e94ace0467796f8  $HOME/actions-runner-mac/rustup-init" | shasum -a 256 -c -
   chmod +x ~/actions-runner-mac/rustup-init
   ```

3. Give the runner its own home, the hook and a short `PATH`, and close its folder:

   ```sh
   mkdir ~/actions-runner-mac/home
   cp .github/runners/reset-mac-runner.sh ~/actions-runner-mac/
   printf 'HOME=%s\nACTIONS_RUNNER_HOOK_JOB_STARTED=%s\n' ~/actions-runner-mac/home ~/actions-runner-mac/reset-mac-runner.sh > ~/actions-runner-mac/.env
   echo "$HOME/actions-runner-mac/home/.cargo/bin:/usr/bin:/bin:/usr/sbin:/sbin" > ~/actions-runner-mac/.path
   chmod 700 ~/actions-runner-mac
   chmod 600 ~/actions-runner-mac/.credentials ~/actions-runner-mac/.credentials_rsaparams ~/actions-runner-mac/.runner ~/actions-runner-mac/.env ~/actions-runner-mac/.path
   ```

4. Install and start the LaunchAgent with `cd ~/actions-runner-mac && ./svc.sh install && ./svc.sh start`. It starts again at each login, and it runs in the signed-in desktop session.

## Stop

1. Return CI to hosted runners: `gh variable delete RUNNER_UBUNTU_22_04`, and the same for `RUNNER_UBUNTU_24_04`, `RUNNER_UBUNTU_LATEST` and `RUNNER_MACOS_15`.
2. Stop the Linux runners and the VM: `.github/runners/agents.sh stop`. A job that is running on Linux is cancelled.
3. Stop the macOS runner: `cd ~/actions-runner-mac && ./svc.sh stop`.

## Remove

1. Stop everything, then delete the 5 LaunchAgent files: `rm ~/Library/LaunchAgents/com.findsyoujobs.runners.*.plist`.
2. Delete each Linux runner's registration:

   ```sh
   for name in linux-22.04-1 linux-22.04-2 linux-24.04-1 linux-24.04-2; do
     id=$(gh api repos/findsyoujobs/findsyoujobs/actions/runners --jq ".runners[] | select(.name == \"$name\") | .id")
     gh api -X DELETE "repos/findsyoujobs/findsyoujobs/actions/runners/$id"
   done
   ```

3. Remove the macOS runner: `cd ~/actions-runner-mac && ./svc.sh uninstall`, then `./config.sh remove --token "$(gh api -X POST repos/findsyoujobs/findsyoujobs/actions/runners/remove-token --jq .token)"`.
4. Delete the VM and its images: `colima delete fyj-runners`.
