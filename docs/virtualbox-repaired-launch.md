# Repaired VirtualBox launch on macOS ARM

## December 22 recurrence

The running stock `infinityos-4` process again sampled continuously inside
`VBoxDD` capture offsets `0x1abd3c`/`0x1abd78`, while EMT-0 waited in
`PGMPhysRead -> PDMCritSectEnter`. Evidence is retained under
`builds/validation/login-freeze-dec22/host.sample.txt`.

The reprovisioner had bypassed the shared runtime resolver to select the stock
Manager registry. It now uses the same repair preference as the launcher;
explicit stock overrides remain supported. The executable reprovision fixture
now exercises automatic repair selection with no executable override. It passed
through manifest `20261223T010649870117Z-32124.json`.

Recovery transfers registration without `--delete`, preserving the installed
disk and VM identity. Never run reprovisioning to recover an existing account.
The guest audio implementation and repaired host binaries are unchanged.

Use `./builds/start-virtualbox-arm64.sh infinityos-4` (or the same helper in
`tools/`) to launch the existing disk. `re-provision.sh` remains destructive:
use it only when a fresh disk is intended.

The shared resolver prefers the installed repair at
`~/Library/Application Support/InfinityOS/VirtualBoxHost/manage`. Set
`INFINITY_VBOX_HOST` for another repair location or `INFINITY_VBOXMANAGE` for an
explicit executable override. An incomplete installed repair fails closed.
Without an installed repair, stock VirtualBox resolution remains available.

On macOS the repaired runtime starts the VM and its Qt window in one process.
The launcher caches a matching copy of the installed VirtualBox GUI under the
private host's `gui-cache`. It uses the repaired engine and device drivers,
the stock Qt libraries, and the same entitlements as the repaired headless
executable. The launcher checks the running VM's GUI session before returning.
An existing headless session can still attach a viewer. The launcher,
input configurator, build-time input guard and reprovisioner use the same
private registry and IPC socket.

Do not register the same configuration in both runtimes or start it from the
stock manager. Stop all engines holding that configuration before migrating
registration. Preserve the disk, configuration, NVRAM and TPM state; unregister
without `--delete`. The launcher does not automatically migrate existing VMs.

## December 13 evidence

The frozen stock process sampled in
`builds/validation/virtualbox-stalls/327ffaf6-5429-4132-9b56-05200d213aff-44593_r6/`
was spinning in the host capture connector while a guest CPU waited for its lock.
The existing repaired runtime was selected without changing guest audio code.

Behavioral script checks passed through build-kit manifest
`20261213T175714940854Z-78691.json`: runtime preference/fallback, separate viewer,
headless start, aborted-state recovery, running-VM reuse, and camera reprovisioning.

The current VM and disk UUIDs were preserved and the VM restarted with installer
media detached. It reached first-time configuration, not the expected existing
login. No account was created or reset. Login freeze acceptance remains open;
see `builds/validation/login-repaired-dec13/restart-proof.json` and screenshots.
