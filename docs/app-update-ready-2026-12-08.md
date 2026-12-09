# App update stuck at Ready — investigation

Status: **partial; correction limit reached**. Ready-state publication is corrected;
generated GUI behavior has not yet passed. No updated ISO is claimed.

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
The first attempt was blocked by a hung VirtualBox save-state. On December 9,
the user explicitly authorized forced power-off. The exact hung VM process was
terminated, its state became aborted, and its disk was left unchanged.

Next: run the bounded installed follow-up against the private kernel, inspect
the first failed typed state transition, and fix that failure before packaging.
Do not treat the passing routing contracts as application-update acceptance.

## December 9 installed evidence

- `20261209T164552689739Z-48636.json`: disk-only private installed ARM guest,
  current coding payload. Initial Python calculator generated/validated/launched
  in about 90 seconds. The exact follow-up admitted a new goal in 14.558 seconds;
  source streaming started at 145.639 seconds and version 3 replaced version 2
  at 269.125 seconds. The original process remained alive while the isolated
  validator ran. This run did **not** reproduce stalled execution.
- Explicitly launching the revised source exposed a real defect: operation
  buttons, no number-entry controls, and a display ID overwritten by a button.
  GUI arithmetic therefore failed. Saving and validation are not functional
  acceptance or hot-reloading of the old process.
- Evidence: `builds/validation/coder-installed/ready09/terminal-ui-followup/`
  and exported versioned sources under `ready09/exported/`.

## Ready publication defect

The cached plan summary previously omitted ready/running task counts. A busy
executor followed by successful admission could leave all compared fields
unchanged, suppressing publication of the Running state. The summary now includes
both counts, without changing dispatch, authorization, or speech ownership.

The typed busy-to-running regression fails before the change
(`20261209T165440025603Z-48874.json`) and passes after it
(`20261209T165927889513Z-49158.json`, focused `--ready-transition` check).
The full intelligence harness fails at an older active-voice-request replacement
case on both candidate and unchanged HEAD. Baseline evidence:
`20261209T165850784134Z-49096.json`. That existing failure is not waived or
reported as a passing suite.

## GUI correction attempts

1. Added explicit input/ID guidance. Framing passed; actual generated callbacks
   failed due to duplicate display/button ID 3 and omitted input. Evidence:
   `20261209T165927889513Z-49158.json`, `20261209T170200656877Z-49336.json`.
2. Removed the counter example. Helpers were retained, but output invented
   editable-display events and unsupported keyword parameters. Behavioral replay
   failed: `20261209T170231040086Z-49360.json`.
3. Numeric-entry example initially exceeded the bounded prompt. No source was
   truncated or submitted: `20261209T170620634149Z-49469.json`.
   Duplicated guidance was shortened for the next measured attempt.

4. Compact numeric-entry example: digit input worked, but operation buttons
   were omitted. Behavioral replay failed:
   `20261209T170704520443Z-49521.json`.
5. Explicit operation/control obligations: buttons were added outside the window;
   the calculation function was omitted and operands were not retained correctly.
   Behavioral replay failed: `20261209T171034262004Z-49602.json`.
6. Final complete-program guidance: generated source failed at startup with
   `NameError` because `ui` was not imported. The retained artifact also contains
   incorrect button-to-operand/operator mappings. Behavioral replay failed:
   `20261209T171410392507Z-49782.json`.

All experimental generation-prompt edits and the unused numeric-entry example
were removed. The original production prompt remains unchanged. Only the verified
ready/running-summary fix is retained (`d1b91f7b`, pushed to mainline).
The replay harness now uses the exact reported request and retains behavioral
checks for generated control bounds/IDs, numeric input, arithmetic, decimals and
error recovery. These are host handler checks, not installed rendering evidence.

No new ARM ISO was built: the requested app-update gate remains unmet. The
existing ISO does not contain the new status-summary fix. The user's VM remains
powered off/aborted, with its disk untouched. No direct-audio changes were made.

The next investigation should address generated-code correctness and validation;
more successful source saves or prompt-only changes do not establish acceptance.

Final retained-code verification: `20261209T171805371448Z-49864.json` passed
both the busy-to-running state regression and the source-intent ingress, protocol,
exact-request, broker and context-ticket contracts after prompt experiments were
removed. This does not change the failed generated-application acceptance above.
