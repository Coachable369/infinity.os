# Repaired VirtualBox launch on macOS ARM

Use `./builds/start-virtualbox-arm64.sh infinityos-4` (or the same helper in
`tools/`) to launch the existing disk. `re-provision.sh` remains destructive:
use it only when a fresh disk is intended.

The shared resolver prefers the installed repair at
`~/Library/Application Support/InfinityOS/VirtualBoxHost/manage`. Set
`INFINITY_VBOX_HOST` for another repair location or `INFINITY_VBOXMANAGE` for an
explicit executable override. An incomplete installed repair fails closed.
Without an installed repair, stock VirtualBox resolution remains available.

The repair uses its private registry and IPC socket. Its headless engine runs
the VM. macOS launches the signed stock viewer with its own COM components and
the engine's private IPC socket and registry. The launcher confirms that the
viewer for the VM UUID attached its framebuffer before reporting success. A
viewer startup failure powers off a guest started by that invocation. The launcher,
input configurator, build-time input guard and reprovisioner use the same runtime.
Camera-enabled reprovisioning also uses this launcher. Release packaging copies
the resolver beside the launch helpers.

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
