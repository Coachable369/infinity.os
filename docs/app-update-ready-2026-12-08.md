# App update stuck at Ready — investigation

Status: **unresolved**. No production fix or updated ISO is claimed.

The reported request is `Update the application. Implement a UI.` after a
generated Python calculator has launched. The user confirmed that Ready remains
visible for more than two minutes; the editor still shows the prior completed plan.
The installed build identity remains unconfirmed.

Focused evidence:

- `20261209T032519273321Z-46192.json`: source-intent behavioral contracts pass,
  including separate scheduler polls between native save, compile and launch
  receipts before the exact follow-up. These receipts are supplied by the harness;
  this is not installed Python execution.
- `20261209T032431034206Z-46133.json`: actual Hermes inference through public
  `submit_chat` after the retained completed plan admits `SourceUpdateCurrent`
  and an owner-bound source ticket. Admission took 6.419 seconds on this host;
  this is not a guest performance measurement or proof that source was updated.
- `20261209T032128655814Z-45838.json`: private installed ARM kernel linked at
  `builds/validation/desktop-repaint-dec06/update-stall-dec08/installed-kernel-qemu.elf`.

The installed harness now offers `--followup-only`, which skips the unrelated
throughput benchmark, creates the Python terminal calculator, sends the exact
reported update, verifies source/version changes while retaining the original
process, and explicitly launches the revision for calculator interaction checks.
That installed run has **not run**: VirtualBox did not complete save-state or
window-close requests for the user's running guest. Forced shutdown approval is
pending. The guest has not been forcibly stopped or its disk modified.

Next: run the bounded installed follow-up against the private kernel, inspect
the first failed typed state transition, and fix that failure before packaging.
Do not treat the passing routing contracts as application-update acceptance.
