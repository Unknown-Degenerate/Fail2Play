# gVisor compatibility investigation

Status: **blocked runtime experiment**. On 19 December 2026, the operator
passed the three rootless runc native probes. The runsc attempt failed
during OCI runtime creation, before NetHack began:

```text
OCI runtime create failed: creating container:
systemd error: Interactive authentication required.
```

This matches the still-open upstream
[issue #11543](https://github.com/gvisor/gvisor/issues/11543) and proposed
[systemd user-manager fix #13853](https://github.com/gvisor/gvisor/pull/13853).
The reported failure is not a NetHack error; none of the three runsc native
probes completed. Version-specific validation remains pending. Do not use
unsafe test flags, grant system-wide policy authorization, or ignore cgroups
to work around the failure.

gVisor adds a userspace application kernel boundary between container
applications and the host kernel. It is not equivalent to a separate VM.
Continue with runc for private testing; see the
[operator validation report](ROOTLESS-DEPLOYMENT.md#operator-validation-report).
Do not advertise gVisor compatibility or deploy this experiment publicly.

| Fail2Play dependency | Finding / required validation |
|---|---|
| Rust, SQLite, basic Linux PTY | Expected candidates; test actual locking, cgroups, immediate input and persistence. |
| OpenSSH privilege separation, chroot, UID switch | Verify startup and authenticated decoy PTY with restricted capabilities. |
| Landlock ABI >= 3 | Upstream AMD64 and ARM64 syscall tables list partial Landlock ABI 1–3 support; this matches the adapter's minimum on paper. Prove enforcement using probes, not ABI advertisement alone. |
| Nested seccomp and tty ioctls | Run exact native-engine probes, including termios2 and forbidden tty requests. No relaxing existing policies. |
| Bubblewrap fallback | Nested namespaces/mount/PID behavior may be unsupported. It must fail closed if the required isolation cannot be established. |
| Cgroup v2 / rootless device cgroups | gVisor documentation notes rootless device cgroup configuration can fail. Do not weaken device-cgroup handling or ignore cgroups. |
| Rootless port forwarding | Use the same guarded network and loopback-only listener; verify actual egress and source identity separately. |
| CPU and memory | The Sentry and gofer add overhead; actual host-slice and workload measurements are needed. Container-visible limits may be unavailable or virtualized. If checks fail this profile refuses to run. |

## Experimental installation and tests

First complete the rootless runc validation. Obtain a supported runsc binary
from [official installation instructions](https://gvisor.dev/docs/user_guide/install/);
record its exact version and architecture. Register it with the dedicated
user's rootless Docker daemon only. Do not edit the host's rootful Docker daemon.
Stop the dedicated service and daemon first. Merge into
~/.config/docker/daemon.json (do not overwrite other settings):

```json
{
  "runtimes": {
    "runsc": {
      "path": "/usr/local/bin/runsc",
      "runtimeArgs": ["--platform=systrap", "--network=sandbox"]
    }
  }
}
```

Use the actual absolute executable path. Restart only the dedicated daemon.
gVisor distinguishes caller-configured user namespaces (such as rootless
Docker) from standalone runsc rootless mode; don't pass standalone rootless
flags blindly. Do not use host networking, privileged mode, ignore-cgroups,
device-cgroup best-effort, unconfined seccomp, or downgrade native policies
to make tests succeed.

With the image already built, guard still installed, and **all** dedicated
containers stopped, from the dedicated rootless login:

```sh
runsc --version
python3 tests/test_rootless_runtime.py --runtime runsc
python3 scripts/rootless-deploy.py start --runtime runsc
python3 scripts/rootless-deploy.py check --runtime runsc
```

The test runs three isolated benign static probes with no network and no
production data, checking private writes, host-file denial, socket/fork
denial, sanitized environment, PTY byte handling and dangerous tty ioctl
denial. The runc and runsc services use separate project-scoped state/key
volumes; only one may run at a time. No runtime fallback is automatic.
If the probes or launcher fail, collect the runtime version, kernel,
rootless Docker version and error output, then stop that candidate.
Use the normal runc instructions if you choose to continue testing runc.

Complete the full rootless live checklist (all eleven games, SSH, carousel,
multiplayer, restart persistence, isolation, resource limits and host
CPU/memory benchmarking) under runsc separately. Compare the six existing
32-bot, 60-second workloads to runc, monitor target-host performance, and retain
results in a private operator report. A passing static syscall probe
alone does not validate the complete SSH service.

## References

- https://gvisor.dev/docs/user_guide/compatibility/linux/amd64/ (Linux syscall matrix)
- https://gvisor.dev/docs/user_guide/compatibility/linux/arm64/
- https://gvisor.dev/docs/user_guide/rootless/
- https://gvisor.dev/docs/user_guide/quick_start/docker/
- https://docs.docker.com/engine/security/rootless/
- https://docs.docker.com/engine/security/rootless/troubleshoot/
