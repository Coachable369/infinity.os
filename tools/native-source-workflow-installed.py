"""Real installed-OS Python creation and named C-source update acceptance."""
import decimal
import contextlib
import hashlib
import importlib.util
import json
import math
import pathlib
import struct
import time
import zlib


# ------------------------=
# FUNC: state
# DESC: Reads coherent owner-scoped plan receipts and the actual editor namespace, never writing guest memory.
# ------------------=
def state(guest, harness):
    for _ in range(20):
        raw = harness.read(guest, "INFINITY_SOURCE_WORKFLOW_SNAPSHOT", 24)
        assert raw[:2] == (0x494e465352433031, 1)
        assert raw[18] <= 95
        path = harness.diagnostic_bytes(guest, "INFINITY_SOURCE_WORKFLOW_PATH", 95)[:raw[18]]
        after = harness.read(guest, "INFINITY_SOURCE_WORKFLOW_SNAPSHOT", 24)
        if after[3:23] == raw[3:23] and zlib.crc32(path) == raw[17]:
            break
    else:
        raise AssertionError("Source receipt changed during every capture")
    return {"sequence": raw[2], "goal": raw[3], "plan_state": raw[4], "tasks": raw[5],
            "completed_tasks": raw[6], "source": struct.pack("<2Q", *raw[7:9]).hex(),
            "source_revision": raw[9], "artifact": struct.pack("<2Q", *raw[10:12]).hex(),
            "context": raw[12], "bound_source": struct.pack("<2Q", *raw[13:15]).hex(),
            "version": raw[15], "language": raw[16], "path": path.decode("ascii"),
            "request_fingerprint": raw[19], "document_bytes": raw[20],
            "saved": bool(raw[21]), "active_goal": bool(raw[22])}


# ------------------------=
# FUNC: terminal_receipt
# DESC: Requires ordered native save, validation and optional launch evidence rather than generated completion prose.
# ------------------=
def terminal_receipt(receipt, previous_goal, language, launch):
    return receipt["goal"] > previous_goal and receipt["plan_state"] == 5 and not receipt["active_goal"] \
        and receipt["completed_tasks"] == receipt["tasks"] == (2 if launch else 1) \
        and receipt["source"] != "00" * 16 and receipt["artifact"] != "00" * 16 \
        and receipt["source"] == receipt["bound_source"] and receipt["version"] > 0 \
        and receipt["saved"] and receipt["document_bytes"] > 0 and receipt["language"] == language \
        and bool(receipt["context"]) == launch


# ------------------------=
# FUNC: attended_activity
# DESC: Models an attending user's bounded pointer motion on the top-frame margin without clicking, changing security policy or reviving a locked session.
# ------------------=
def attended_activity(guest, now, due):
    if now < due:
        return due
    desktop = guest.state()
    assert desktop[4] not in (9, 10), "Attended workflow lost its authenticated session"
    guest.width, guest.height = desktop[11:13]
    x = guest.width // 2 + (8 if int(now // 20) % 2 else -8)
    guest.click(x, 24, press=False)
    return now + 20


# ------------------------=
# FUNC: intent_activity
# DESC: Reads existing content-free widget admission and decoded-token diagnostics without treating unobserved prefill as progress.
# ------------------=
def intent_activity(guest, harness):
    widget = harness.read(guest, "INFINITY_AI_WIDGET_DIAGNOSTIC_SNAPSHOT", 48)
    advice = harness.read(guest, "INFINITY_LLM_ADVICE_SNAPSHOT", 24)
    assert widget[:2] == (0x494e464149574431, 1)
    assert advice[:2] == (0x494e464c4c4d3031, 1)
    return {"turn": widget[14], "state": widget[9], "enabled": bool(widget[3]),
            "decoded_tokens": advice[11] if advice[3] and advice[8] == widget[14] else None}


# ------------------------=
# FUNC: live_python
# DESC: Correlates a still-running Python worker with its original native GUI context and application instance, without using the currently focused window as identity.
# ------------------=
def live_python(guest, harness, expected=None):
    native = harness.read(guest, "INFINITY_PYTHON_SNAPSHOT", 10)
    gui = harness.read(guest, "INFINITY_NATIVE_GUI_SNAPSHOT", 80)
    interaction = harness.interaction_state(guest)
    assert native[:2] == (0x494e46505954484e, 1) and native[3] == 1, native
    assert gui[:2] == (0x494e464e47554931, 1) and gui[3] > 0 and gui[5] > 0, gui
    assert interaction["instance"] > 0, interaction
    current = {"task": gui[5], "instance": interaction["instance"], "native": list(native)}
    if expected is not None:
        assert (current["task"], current["instance"]) == (expected["task"], expected["instance"]), current
    return current


# ------------------------=
# FUNC: concurrent_validation_receipt
# DESC: Requires a distinct reclaimed validator to have saved the requested source version while preserving the independently running application identity.
# ------------------=
def concurrent_validation_receipt(raw, sequence, updated, original, parent):
    assert raw[:2] == (0x494e465056414c31, 1) and raw[2] > sequence, raw
    assert raw[3] == 2 and raw[4] > 0 and raw[4] != parent["task"], raw
    assert raw[5:7] == (0, 1) and raw[7] > 0 and raw[8] == 0, raw
    assert raw[9] == updated["goal"] and struct.pack("<2Q", *raw[10:12]).hex() == updated["source"], raw
    assert raw[12] == original["version"] and raw[13] == updated["version"] > raw[12], raw
    assert raw[14:16] == (parent["task"], parent["instance"]), raw
    assert raw[16] == updated["editor_fingerprint"] and raw[18] > 0, raw
    return list(raw)


# ------------------------=
# FUNC: bind_fixture_source
# DESC: Adopts only the native admission's real saved object and version while the exact typed fixture remains unchanged and no replacement source has been generated.
# ------------------=
def bind_fixture_source(fixture, receipt, editor, progress):
    assert receipt["path"] == fixture["path"] and receipt["saved"], receipt
    assert receipt["document_bytes"] == editor[7] == fixture["document_bytes"], receipt
    assert editor[16] == fixture["editor_fingerprint"] and progress["source_bytes"] == 0, receipt
    if receipt["bound_source"] == "00" * 16:
        return False
    assert receipt["version"] > 0, receipt
    fixture.update(source=receipt["bound_source"], bound_source=receipt["bound_source"],
                   version=receipt["version"], admission_receipt=dict(receipt))
    return True


# ------------------------=
# FUNC: request
# DESC: Submits an actual desktop instruction and records bounded model/editor progress until trusted native plan completion.
# ------------------=
def request(guest, harness, text, language, launch, timeout, directory, prior_source=None,
            python_live=False, intent_timeout=30, retained_python=None, retained_terminal=None):
    assert intent_timeout > 0
    directory.mkdir()
    before = state(guest, harness)
    if before["active_goal"]:
        guest.key("ctrl", "j")
        guest.key("esc")
        deadline = time.monotonic() + 30
        while time.monotonic() < deadline:
            before = state(guest, harness)
            if not before["active_goal"]:
                break
            time.sleep(.2)
        else:
            raise AssertionError({"previous_goal_still_active": before})
    build_before = harness.read(guest, "INFINITY_NATIVE_BUILD_SNAPSHOT", 10)[2]
    python_before = harness.read(guest, "INFINITY_PYTHON_SNAPSHOT", 10)[2]
    validation_before = harness.read(guest, "INFINITY_PYTHON_VALIDATION_SNAPSHOT", 20)[2] if retained_python or retained_terminal else 0
    concurrent_arithmetic = None
    if retained_python:
        assert language == 1 and not launch and prior_source
        live_python(guest, harness, retained_python)
    guest.key("ctrl", "j")
    guest.key("ctrl", "x")
    harness.ui.text(guest, text)
    intent_before = intent_activity(guest, harness) if intent_timeout > 30 else None
    guest.key("ret")
    started = time.monotonic()
    next_activity = started + 20
    draft_lengths = []
    first_draft_seconds = None
    first_verified_document_seconds = None
    intent_admission_seconds = None
    intent_turn = None
    intent_terminal_since = None
    reloaded = False
    next_capture = 0
    with (directory / "progress.jsonl").open("w") as log:
        while time.monotonic() - started < timeout:
            next_activity = attended_activity(guest, time.monotonic(), next_activity)
            receipt = state(guest, harness)
            progress = harness.generation_progress(guest)
            editor = harness.features(guest)
            row = {"elapsed_seconds": time.monotonic() - started, "receipt": receipt,
                   "generation": progress, "editor_bytes": editor[7], "editor_fingerprint": editor[16]}
            if retained_python:
                row["parent"] = live_python(guest, harness, retained_python)
                row["validator"] = list(harness.read(guest, "INFINITY_PYTHON_VALIDATION_SNAPSHOT", 20))
            if retained_terminal:
                parent = harness.read(guest, "INFINITY_PYTHON_SNAPSHOT", 10)
                validator = harness.read(guest, "INFINITY_PYTHON_VALIDATION_SNAPSHOT", 20)
                # The original process must remain alive until the new source is validated and committed.
                if not launch or validator[2] <= validation_before or validator[3] != 2:
                    assert parent[3] == 1 and parent[7] == retained_terminal[7], parent
                row["terminal_parent"] = list(parent)
                row["validator"] = list(validator)
            if intent_before is not None:
                row["intent"] = intent_activity(guest, harness)
            log.write(json.dumps(row) + "\n")
            log.flush()
            if row["elapsed_seconds"] > intent_timeout and receipt["goal"] <= before["goal"]:
                raise AssertionError({"new_goal_not_admitted": row, "previous_goal": before})
            if intent_before is not None and receipt["goal"] <= before["goal"]:
                activity = row["intent"]
                if activity["turn"] > intent_before["turn"]:
                    if intent_turn is None:
                        intent_turn = activity["turn"]
                    assert activity["turn"] == intent_turn, {"intent_turn_replaced": row}
                    assert activity["enabled"], {"intent_widget_disabled": row}
                    if activity["state"] != 1:
                        if intent_terminal_since is None:
                            intent_terminal_since = row["elapsed_seconds"]
                        # Allow snapshot publication and native dispatch to settle after model completion.
                        assert row["elapsed_seconds"] - intent_terminal_since <= 5, {"intent_ended_without_goal": row}
                    else:
                        intent_terminal_since = None
                elif row["elapsed_seconds"] > 30:
                    raise AssertionError({"new_widget_turn_not_admitted": row, "previous_intent": intent_before})
            if receipt["goal"] > before["goal"]:
                if intent_admission_seconds is None:
                    intent_admission_seconds = row["elapsed_seconds"]
                if prior_source and prior_source.get("setup_kind") == "fixture" and not prior_source.get("source"):
                    if not bind_fixture_source(prior_source, receipt, editor, progress):
                        time.sleep(.1)
                        continue
                    (directory / "fixture-source-admission.json").write_text(json.dumps(prior_source, indent=2) + "\n")
                if prior_source and receipt["bound_source"] == prior_source["source"] \
                        and receipt["version"] == prior_source["version"] \
                        and receipt["path"] == prior_source["path"] \
                        and editor[16] == prior_source["editor_fingerprint"]:
                    reloaded = True
                if progress["source_bytes"] and (not draft_lengths or draft_lengths[-1] != progress["source_bytes"]):
                    draft_lengths.append(progress["source_bytes"])
                    if first_draft_seconds is None:
                        first_draft_seconds = row["elapsed_seconds"]
                if retained_python and concurrent_arithmetic is None and receipt["active_goal"]:
                    concurrent_arithmetic = {"goal_before": receipt["goal"], "active_before": True,
                                             "arithmetic": calculator_cases(guest, harness)}
                    concurrent_arithmetic["parent_after"] = live_python(guest, harness, retained_python)
                    concurrent_arithmetic["workflow_after"] = state(guest, harness)
                if (first_verified_document_seconds is None and receipt["saved"]
                        and receipt["version"] > (prior_source["version"] if prior_source else 0)
                        and receipt["source"] != "00" * 16 and receipt["bound_source"] == receipt["source"]
                        and receipt["artifact"] != "00" * 16
                        and receipt["document_bytes"] == editor[7] and editor[7] > 0):
                    first_verified_document_seconds = row["elapsed_seconds"]
                if receipt["plan_state"] in (4, 6, 7):
                    guest.screenshot(directory.name + "-failed")
                    raise AssertionError(row)
                if terminal_receipt(receipt, before["goal"], language, launch):
                    if prior_source:
                        assert reloaded, {"named_source_not_reloaded": row}
                        assert receipt["source"] == prior_source["source"]
                        assert receipt["path"] == prior_source["path"]
                        assert receipt["version"] > prior_source["version"]
                    assert first_verified_document_seconds is not None, {"missing_verified_document": row}
                    assert receipt["path"].endswith(".py" if language else ".c")
                    if language:
                        if retained_terminal:
                            native = harness.read(guest, "INFINITY_PYTHON_VALIDATION_SNAPSHOT", 20)
                            assert native[:2] == (0x494e465056414c31, 1) and native[2] > validation_before, native
                            assert native[3] == 2 and native[5:7] == (0, 1) and native[7] > 0 and native[8] == 0, native
                            assert native[9] == receipt["goal"] and struct.pack("<2Q", *native[10:12]).hex() == receipt["source"], native
                            assert native[12] == prior_source["version"] and native[13] == receipt["version"], native
                            assert native[4] != native[14] and native[14] > 0, native
                            assert native[16] == editor[16], native
                            if launch:
                                running = harness.read(guest, "INFINITY_PYTHON_SNAPSHOT", 10)
                                assert running[3] == 1 and receipt["context"] != prior_source["context"], running
                        elif retained_python:
                            assert concurrent_arithmetic is not None, "No arithmetic event was delivered during the source update"
                            live_python(guest, harness, retained_python)
                            native = tuple(concurrent_validation_receipt(
                                harness.read(guest, "INFINITY_PYTHON_VALIDATION_SNAPSHOT", 20), validation_before,
                                {**receipt, "editor_fingerprint": editor[16]}, prior_source, retained_python))
                        else:
                            native = harness.read(guest, "INFINITY_PYTHON_SNAPSHOT", 10)
                            assert native[:2] == (0x494e46505954484e, 1)
                            assert native[2] > python_before, native
                            if python_live is None:
                                python_live = native[3] == 1
                            if python_live:
                                assert launch and native[3] == 1, native
                            else:
                                assert native[3:5] == (2, 0), native
                                assert not launch or native[5] > 0, native
                        assert harness.read(guest, "INFINITY_NATIVE_BUILD_SNAPSHOT", 10)[2] == build_before
                    else:
                        native = harness.read(guest, "INFINITY_NATIVE_BUILD_SNAPSHOT", 10)
                        assert native[2] > build_before and native[3] == 3, native
                    result = {**receipt, "request": text, "editor_fingerprint": editor[16], "python_live": python_live,
                              "native_receipt": list(native), "draft_lengths": draft_lengths,
                              "first_draft_seconds": first_draft_seconds,
                              "first_verified_document_seconds": first_verified_document_seconds,
                              "intent_admission_seconds": intent_admission_seconds,
                              "intent_timeout_seconds": intent_timeout,
                              "concurrent_arithmetic": concurrent_arithmetic,
                              "elapsed_seconds": time.monotonic() - started, "named_reload": reloaded}
                    (directory / "result.json").write_text(json.dumps(result, indent=2) + "\n")
                    guest.screenshot(directory.name + "-completed")
                    return result
            if time.monotonic() >= next_capture:
                print(json.dumps({"source_workflow": directory.name, **row}), flush=True)
                guest.screenshot(directory.name + "-current")
                next_capture = time.monotonic() + 15
            session = guest.state()
            if session is None:
                session = guest.wait(lambda snapshot: True, "coherent session snapshot", timeout=5)
            assert session[4] not in (9, 10), "Authenticated workflow session was lost"
            time.sleep(.5)
    raise AssertionError({"workflow_timeout": text, "seconds": timeout, "last": row})


# ------------------------=
# FUNC: new_saved_buffer
# DESC: Clears only a saved document through the editor's real New command so the following update must resolve and reopen its named source.
# ------------------=
def new_saved_buffer(guest, harness):
    guest.launch("text", 5)
    harness.ui.wait_feature(guest, lambda value: value[12] == 2 and value[11])
    guest.key("ctrl", "n")
    harness.ui.wait_feature(guest, lambda value: value[12] == 2 and value[7] == 0 and value[11])
    deadline = time.monotonic() + 10
    while state(guest, harness)["path"]:
        assert time.monotonic() < deadline, "New did not detach the saved source"
        time.sleep(.1)


# ------------------------=
# FUNC: start_unrelated_draft
# DESC: Types into a separate unsaved tab before asking the assistant to update an existing named source.
# ------------------=
def start_unrelated_draft(guest, harness):
    new_saved_buffer(guest, harness)
    editor = harness.features(guest)
    harness.ui.click(guest, editor[30] + 24, editor[29] + 12)
    guest.key("x")
    draft = harness.ui.wait_feature(guest, lambda row: row[7] == 1 and not row[11])
    return {"bytes": draft[7], "fingerprint": draft[16]}


# ------------------------=
# FUNC: atomic_update_history
# DESC: Uses real editor Undo and Redo to verify the complete AI source update is one atomic transaction with an unchanged durable checkpoint.
# ------------------=
def atomic_update_history(guest, harness, before, after):
    guest.launch("text", 5)
    editor = harness.features(guest)
    harness.ui.click(guest, editor[30] + 24, editor[29] + 12)
    compiler = harness.read(guest, "INFINITY_NATIVE_BUILD_SNAPSHOT", 10)[2]
    guest.key("ctrl", "z")
    undone = harness.ui.wait_feature(guest, lambda row: row[7] == before["document_bytes"]
                                    and row[16] == before["editor_fingerprint"] and not row[11])
    guest.key("ctrl", "y")
    redone = harness.ui.wait_feature(guest, lambda row: row[7] == after["document_bytes"]
                                    and row[16] == after["editor_fingerprint"] and row[11])
    receipt = state(guest, harness)
    assert receipt["bound_source"] == after["source"] and receipt["version"] == after["version"]
    assert harness.read(guest, "INFINITY_NATIVE_BUILD_SNAPSHOT", 10)[2] == compiler
    return {"undo_bytes": undone[7], "undo_fingerprint": undone[16], "redo_bytes": redone[7],
            "redo_fingerprint": redone[16], "persisted_version": receipt["version"]}


# ------------------------=
# FUNC: current_unsaved_source
# DESC: Inserts an unrelated user-owned comment through real editor input and retains its exact bytes as an immutable-artifact preservation expectation.
# ------------------=
def current_unsaved_source(guest, harness, stage):
    guest.launch("text", 5)
    editor = harness.features(guest)
    harness.ui.click(guest, editor[30] + 24, editor[29] + 12)
    guest.key("ctrl", "g")
    harness.ui.text(guest, "1")
    guest.key("ret")
    marker = ("/* local-note: " + format(time.time_ns(), "016x") + " */\n").encode("ascii")
    harness.ui.text(guest, marker.decode("ascii"))
    dirty = harness.ui.wait_feature(guest, lambda row: row[7] == stage["document_bytes"] + len(marker) and not row[11])
    assert state(guest, harness)["version"] == stage["version"]
    return {**stage, "editor_fingerprint": dirty[16], "document_bytes": dirty[7],
            "saved": False, "protected_prefix_hex": marker.hex()}


# ------------------------=
# FUNC: stop_running_application
# DESC: Uses the existing native console interrupt, waits for resource reclamation, and never edits process memory or synthesizes lifecycle receipts.
# ------------------=
def stop_running_application(guest, harness, language):
    symbol, count, active, stopped = (("INFINITY_PYTHON_SNAPSHOT", 10, (1,), 3) if language
                                     else ("INFINITY_NATIVE_APP_SNAPSHOT", 8, (2,), 4))
    before = harness.read(guest, symbol, count)
    if before[3] not in active:
        return
    guest.launch("command", 5)
    if harness.features(guest)[13]:
        harness.ui.panel_click(guest, "toggle")
    guest.key("esc")
    guest.key("ctrl", "c")
    deadline = time.monotonic() + 30
    while True:
        after = harness.read(guest, symbol, count)
        if after[3] == stopped:
            assert not language or after[7] == after[8], after
            return
        assert time.monotonic() < deadline, after
        time.sleep(.1)


# ------------------------=
# FUNC: python_counter_actions
# DESC: Verifies a genuine generated Python button and an explicitly authorized real LLM hook both change the same numeric application state.
# ------------------=
def python_counter_actions(guest, harness):
    guest.launch("command", 5)
    contract = harness.interaction_state(guest)
    assert contract["instance"] and contract["choice_count"] > 0 and contract["commits"] > 0, contract
    ui = harness.native_ui_state(guest)
    before = calculator_result(ui)
    buttons = [element for element in ui["elements"] if element["kind"] == 3]
    assert before is not None and len(buttons) == 1, ui
    harness.click_native_element(guest, buttons[0]["id"])
    deadline = time.monotonic() + 10
    while calculator_result(harness.native_ui_state(guest)) != before + 1:
        assert time.monotonic() < deadline, harness.native_ui_state(guest)
        time.sleep(.1)
    guest.screenshot("generated-counter-incremented")
    (guest.work / "counter-click.json").write_text(json.dumps({"before": str(before), "after": str(before + 1), "instance": contract["instance"]}))
    contract = harness.interaction_state(guest)
    assert contract["applied"] == 0 and contract["delivered"] == 0, contract
    if not harness.features(guest)[13]:
        harness.ui.panel_click(guest, "toggle")
    harness.ui.panel_click(guest, "composer")
    harness.ui.text(guest, "Add one to the counter once using its increment action")
    guest.key("ret")
    deadline = time.monotonic() + 120
    due = time.monotonic() + 20
    while True:
        due = attended_activity(guest, time.monotonic(), due)
        after = harness.interaction_state(guest)
        assert after["instance"] == contract["instance"] and after["rejected"] == contract["rejected"], after
        if after["applied"] > contract["applied"]:
            assert after["applied"] == contract["applied"] + 1
            assert after["delivered"] == contract["delivered"] + 1 and after["last_result"] == 1
            assert after["revision"] > contract["revision"] and after["last_token"] > 0
            assert after["last_choice"] in {choice["id"] for choice in contract["choices"]}
            assert calculator_result(harness.native_ui_state(guest)) == before + 2
            break
        assert time.monotonic() < deadline, {"native_hook_not_applied": after}
        time.sleep(.2)
    harness.ui.panel_click(guest, "toggle")
    guest.screenshot("generated-python-pointer-and-ai-hook")
    return {"before": contract, "after": after, "initial_value": str(before), "final_value": str(before + 2),
            "input_transport": "typed app assistant; real local inference; no microphone claim"}


# ------------------------=
# FUNC: wait_native_ui
# DESC: Waits for real UIKit publication after process launch without confusing admission with completed application initialization.
# ------------------=
def wait_native_ui(guest, harness, context):
    deadline = time.monotonic() + 30
    next_activity = time.monotonic() + 20
    while time.monotonic() < deadline:
        next_activity = attended_activity(guest, time.monotonic(), next_activity)
        actual = harness.interaction_state(guest)["instance"]
        presentation = harness.native_ui_state(guest)
        if actual == context and presentation["active"] and presentation["elements"]:
            return presentation
        time.sleep(.1)
    raise AssertionError({"launched_context_without_ui": context, "instance": actual, "ui": presentation})


# ------------------------=
# FUNC: calculator_result
# DESC: Reads one numeric SDK Display or the reserved app_status Label without treating arbitrary rendered prose as success evidence.
# ------------------=
def calculator_result(snapshot):
    displays = [element for element in snapshot["elements"] if element["kind"] == 2]
    if not displays:
        displays = [element for element in snapshot["elements"]
                    if element["kind"] == 1 and element["id"] == 0x7fffffff]
    if len(displays) != 1:
        return None
    try:
        value = decimal.Decimal(displays[0]["value"].strip())
        return value if value.is_finite() else None
    except decimal.InvalidOperation:
        return None


# ------------------------=
# FUNC: calculator_cases
# DESC: Uses generated controls only as input locators and verifies independent numerical arithmetic results from real pointer interactions.
# ------------------=
def calculator_cases(guest, harness, include_modulo=False):
    owner = harness.ui.wait_feature(guest, lambda value: value[12] == 1)
    # Focus the already launched program; opening another Console replaces its view.
    x, y, width, height = owner[21:25]
    harness.adaptive_click(guest, x + width // 2, y + 24)
    assert harness.native_ui_state(guest)["active"]
    # These are semantic input selectors, not success/status-copy assertions.
    aliases = {"clear": ("C", "AC", "Clear", "Reset"), "+": ("+", "Add"), "-": ("-", "−", "Subtract"),
               "*": ("*", "×", "x", "Multiply"), "/": ("/", "÷", "Divide"), "=": ("=", "Equals")}
    results = []
    guest.screenshot("updated-calculator-open")
    trace = guest.work / "calculator-interactions.jsonl"
    cases = [("7", "+", "5", "12"), ("9", "-", "3", "6"),
            ("6", "*", "7", "42"), ("8", "/", "2", "4"), ("1.5", "+", "2.25", "3.75")]
    if include_modulo:
        aliases["%"] = ("%", "Mod", "Modulo", "Remainder")
        cases.append(("8", "%", "3", "2"))
    for left, operator, right, expected in cases:
        for token in ["clear", *left, operator, *right, "="]:
            snapshot = harness.native_ui_state(guest)
            choices = [element for element in snapshot["elements"] if element["kind"] == 3
                       and element["value"].strip() in aliases.get(token, (token,))]
            assert len(choices) == 1, {"ambiguous_or_missing_calculator_input": token, "ui": snapshot}
            try:
                harness.click_native_element(guest, choices[0]["id"])
            finally:
                with trace.open("a") as output:
                    output.write(json.dumps(dict(input=token, ui=harness.native_ui_state(guest),
                        process=harness.read(guest,"INFINITY_PYTHON_SNAPSHOT",10),
                        interaction=harness.interaction_state(guest))) + "\n")
        deadline = time.monotonic() + 10
        while True:
            snapshot = harness.native_ui_state(guest)
            actual = calculator_result(snapshot)
            if actual == decimal.Decimal(expected):
                results.append({"left": left, "operator": operator, "right": right, "result": expected})
                break
            assert time.monotonic() < deadline, {"incorrect_arithmetic": results, "wanted": expected, "ui": snapshot}
            time.sleep(.1)
    for token in ["clear", "8", "/", "0", "=", "clear", "7", "+", "5", "="]:
        snapshot = harness.native_ui_state(guest)
        choices = [element for element in snapshot["elements"] if element["kind"] == 3
                   and element["value"].strip() in aliases.get(token, (token,))]
        assert len(choices) == 1, {"ambiguous_input": token, "ui": snapshot}
        harness.click_native_element(guest, choices[0]["id"])
    assert calculator_result(harness.native_ui_state(guest)) == decimal.Decimal(12)
    results.append({"division_by_zero_recovery": True, "subsequent_result": 12})
    guest.screenshot("updated-calculator-arithmetic")
    return results


# ------------------------=
# FUNC: catalog_launch
# DESC: Launches a genuinely generated application by its human-readable name and correlates the owned source with actual native execution, without regenerating code.
# ------------------=
def catalog_launch(guest, harness, stage, cold_boot=False, python_gui_verifier=None, exact_source=False):
    before = harness.read(guest, "INFINITY_GENERATED_APPS_SNAPSHOT", 16)
    assert before[:2] == (0x494e4647454e4150, 1) and before[3] > 0, list(before)
    name = pathlib.PurePosixPath(stage["path"]).stem
    stem, separator, suffix = name.rpartition("-")
    if separator and len(suffix) >= 8 and all(c in "0123456789abcdefABCDEF" for c in suffix):
        name = stem
    name = name.replace("_", " ").replace("-", " ").lower()[:48]
    if exact_source:
        name = stage["path"]
    assert name and name.isascii()
    native_symbol, size = ("INFINITY_PYTHON_SNAPSHOT", 10) if stage["language"] else ("INFINITY_NATIVE_APP_SNAPSHOT", 8)
    stop_running_application(guest, harness, 0)
    stop_running_application(guest, harness, 1)
    guest.launch("command", 5)
    native_before = harness.read(guest, native_symbol, size)
    goal_before = state(guest, harness)["goal"]
    editor_before = harness.features(guest)[16]
    guest.key("ctrl", "j")
    harness.ui.text(guest, "launch " + name)
    guest.key("ret")
    deadline = time.monotonic() + 40
    while True:
        catalog = harness.read(guest, "INFINITY_GENERATED_APPS_SNAPSHOT", 16)
        assert catalog[13] == before[13], {"catalog_launch_rejected": name, "receipt": catalog}
        if catalog[12] > before[12]:
            break
        assert time.monotonic() < deadline, {"catalog_launch_timeout": name, "receipt": catalog}
        time.sleep(.1)
    assert struct.pack("<2Q", *catalog[6:8]).hex() == stage["source"]
    assert catalog[8] == stage["language"] and catalog[3] == before[3] and catalog[4] == catalog[3]
    if stage["language"]:
        if stage.get("python_live") or python_gui_verifier is not None:
            while not harness.interaction_state(guest)["instance"]:
                assert time.monotonic() < deadline, harness.interaction_state(guest)
                time.sleep(.1)
            instance = harness.interaction_state(guest)["instance"]
            assert cold_boot or instance != stage["context"]
            wait_native_ui(guest, harness, instance)
            native = harness.read(guest, native_symbol, size)
            assert native[2] > native_before[2] and native[3] == 1, native
            observed = {"native": list(native), "hooks": (python_gui_verifier or python_counter_actions)(guest, harness)}
        else:
            while True:
                native = harness.read(guest, native_symbol, size)
                if native[2] > native_before[2] and native[3] >= 2:
                    break
                assert time.monotonic() < deadline, native
                time.sleep(.1)
            assert native[3:5] == (2, 0) and native[5] > 0 and native[7] == native[8], native
            observed = {"native": list(native)}
    else:
        while True:
            interaction = harness.interaction_state(guest)
            if interaction["instance"] and (cold_boot or interaction["instance"] != stage["context"]):
                break
            assert time.monotonic() < deadline, interaction
            time.sleep(.1)
        wait_native_ui(guest, harness, interaction["instance"])
        assert harness.read(guest, native_symbol, size)[3] == 2
        observed = {"native": list(harness.read(guest, native_symbol, size)),
                    "interaction": interaction, "arithmetic": calculator_cases(guest, harness)}
    assert state(guest, harness)["goal"] == goal_before
    assert harness.features(guest)[16] == editor_before
    return {"name": name, "source": stage["source"], "catalog": list(catalog), "cold_boot": cold_boot,
            "input_transport": "typed desktop AIKit fast path; no microphone claim", **observed}


# ------------------------=
# FUNC: cold_boot_catalog
# DESC: Boots the same private installation without installer media and launches both generated identities using the persisted per-user catalog.
# ------------------=
def cold_boot_catalog(guest, harness, stages):
    before = harness.read(guest, "INFINITY_GENERATED_APPS_SNAPSHOT", 16)
    stop_running_application(guest, harness, 0)
    stop_running_application(guest, harness, 1)
    guest.stop()
    guest.boot(False)
    guest.authenticate()
    guest.launch("command", 5)
    after = harness.read(guest, "INFINITY_GENERATED_APPS_SNAPSHOT", 16)
    assert after[3] == before[3] and after[4] == after[3] and after[3] >= 2, (before, after)
    launches = [catalog_launch(guest, harness, stage, cold_boot=True) for stage in stages]
    return {"before": list(before), "after": list(after), "launches": launches,
            "iso_attached": False, "authenticated_again": True}


# ------------------------=
# FUNC: verify_followup
# DESC: Creates one real calculator, minimizes its retained source editor, and verifies the exact follow-up updates that same saved object without relaunching it.
# ------------------=
def verify_followup(guest, harness, timeout, case="calculator-algebra"):
    if case in ("python-trigonometry", "python-trigonometry-existing"):
        return verify_python_followup(guest, harness, min(timeout, 900), fixture_start=case.endswith("-existing"))
    assert case == "calculator-algebra"
    directory = guest.work.parent / f"source-followup-{time.time_ns()}"
    directory.mkdir()
    result = {"directory": str(directory), "passed": False, "stages": [],
              "scope": "calculator-create-minimize-exact-followup",
              "domain_behavior_verified": False}
    guest.source_workflow_evidence = result
    try:
        created = request(guest, harness, "Create a simple C UIKit calculator app",
                          0, True, timeout, directory / "01-calculator")
        result["stages"].append(created)
        running = harness.interaction_state(guest)["instance"]
        assert running == created["context"] and running != 0
        guest.launch("text", 5)
        editor = harness.ui.wait_feature(guest, lambda row: row[12] == 2 and row[11])
        assert editor[7] == created["document_bytes"] and editor[16] == created["editor_fingerprint"]
        before = state(guest, harness)
        assert (before["source"], before["path"], before["version"]) == (
            created["source"], created["path"], created["version"])
        harness.editor_window_control(guest, "minimize")
        minimized = harness.ui.wait_feature(guest, lambda row: row[12] != 2)
        chrome = harness.read(guest, "INFINITY_WINDOW_CONTROL_SNAPSHOT", 81)
        assert chrome[:2] == (0x494e465743545231, 1)
        assert chrome[3] & (1 << 7) and chrome[32] == 0  # Editor shelf identity and window visibility.
        assert minimized[7] == created["document_bytes"] and minimized[16] == created["editor_fingerprint"]
        assert minimized[11]
        result["minimized_editor"] = {"window_controls": list(chrome), "features": list(minimized)}
        guest.screenshot("source-followup-editor-minimized")
        updated = request(guest, harness, "Update the calculator app. Add simple algebra.",
                          0, False, timeout, directory / "02-exact-followup", created)
        result["stages"].append(updated)
        native = list(harness.read(guest, "INFINITY_NATIVE_APP_SNAPSHOT", 8))
        assert native[:2] == [0x494e464341505031, 1] and native[3] == 1
        assert harness.interaction_state(guest)["instance"] == running
        result["no_launch_verified"] = {"context": running, "native": native}
        result["passed"] = True
        return result
    finally:
        (directory / "result.json").write_text(json.dumps(result, indent=2) + "\n")


# ------------------------=
# FUNC: calculator_input
# DESC: Uses visible control labels solely to locate real pointer input and requires native event delivery.
# ------------------=
def calculator_input(guest, harness, token):
    aliases = {"clear": ("c", "ac", "clear"), "sin": ("sin", "sine"),
               "cos": ("cos", "cosine"), "=": ("=",)}
    snapshot = harness.native_ui_state(guest)
    buttons = [element for element in snapshot["elements"] if element["kind"] == 3
               and element["value"].strip().casefold() in aliases.get(token, (token,))]
    assert len(buttons) == 1, {"missing_or_ambiguous_input": token, "ui": snapshot}
    return harness.click_native_element(guest, buttons[0]["id"])


# ------------------------=
# FUNC: trig_matches
# DESC: Compares numeric display output with independent sine or cosine values under one consistent angle unit.
# ------------------=
def trig_matches(actual, operation, angle, units):
    if actual is None or not actual.is_finite():
        return set()
    function = {"sin": math.sin, "cos": math.cos}[operation]
    return {unit for unit in units
            if abs(actual - decimal.Decimal(str(function(math.radians(angle) if unit == "degrees" else angle))))
            <= decimal.Decimal("0.0001")}


# ------------------------=
# FUNC: python_calculator_domain
# DESC: Verifies retained arithmetic and real trigonometric button outputs without using source text or generated success claims.
# ------------------=
def python_calculator_domain(guest, harness):
    arithmetic = calculator_cases(guest, harness)
    snapshot = harness.native_ui_state(guest)
    # A single visible unit indicator constrains the numeric oracle. Without
    # one, all nonzero cases must independently agree with the same unit.
    names = {"rad": "radians", "radian": "radians", "radians": "radians",
             "deg": "degrees", "degree": "degrees", "degrees": "degrees"}
    declared = {names[element["value"].strip().casefold()] for element in snapshot["elements"]
                if element["kind"] == 1 and element["value"].strip().casefold() in names}
    units = declared if len(declared) == 1 else {"radians", "degrees"}
    results = []
    for operation, angle in [("sin", 0), ("cos", 0), ("sin", 1), ("cos", 1), ("sin", 90), ("cos", 90)]:
        calculator_input(guest, harness, "clear")
        for digit in str(angle):
            calculator_input(guest, harness, digit)
        receipt = calculator_input(guest, harness, operation)
        started = time.monotonic()
        equals_sent = False
        while True:
            current = harness.native_ui_state(guest)
            actual = calculator_result(current)
            matched = trig_matches(actual, operation, angle, units)
            if matched:
                units = matched
                results.append({"operation": operation, "angle": angle, "result": str(actual),
                                "compatible_units": sorted(units), "event_id": receipt["event_id"],
                                "consumed_events": receipt["consumed_events"], "equals_used": equals_sent})
                break
            elapsed = time.monotonic() - started
            if elapsed >= 2 and not equals_sent:
                calculator_input(guest, harness, "=")
                equals_sent = True
            assert elapsed < 10, {"incorrect_trigonometry": {"operation": operation, "angle": angle},
                                  "compatible_units": sorted(units), "ui": current}
            time.sleep(.1)
    assert len(units) == 1, {"angle_units_not_resolved": results}
    guest.screenshot("python-calculator-trigonometry")
    return {"arithmetic": arithmetic, "trigonometry": results, "angle_units": next(iter(units)),
            "declared_units": sorted(declared), "oracle": "native numeric display after delivered pointer events"}


# ------------------------=
# FUNC: attended_keyboard
# DESC: Keeps real fixture entry attended through the existing pointer-only activity path and stops immediately if the session locks, preserving the original keyboard driver and policy.
# ------------------=
@contextlib.contextmanager
def attended_keyboard(guest):
    original = guest.key
    next_activity = time.monotonic()

    # ------------------------=
    # FUNC: check_session
    # DESC: Requires a coherent authenticated desktop before and after each existing keyboard delivery without unlocking or altering the guest.
    # ------------------=
    def check_session():
        desktop = guest.state()
        if desktop is None:
            desktop = guest.wait(lambda row: True, "coherent fixture session", timeout=5)
        assert desktop[4] not in (9, 10), "Fixture entry lost its authenticated session"

    # ------------------------=
    # FUNC: key
    # DESC: Wraps the unchanged native key transport with bounded pointer attendance and immediate lock detection.
    # ------------------=
    def key(*codes):
        nonlocal next_activity
        check_session()
        next_activity = attended_activity(guest, time.monotonic(), next_activity)
        original(*codes)
        check_session()

    guest.key = key
    try:
        yield
    finally:
        guest.key = original


# ------------------------=
# FUNC: fixture_python_calculator
# DESC: Types, saves and runs a separately attributed four-function fixture through the native editor without fabricating a prior AI creation or object-version receipt.
# ------------------=
def fixture_python_calculator(guest, harness):
    path = harness.ROOT / "tools/test-fixtures/native-applications/calculator_start.py"
    source = path.read_text()
    spec = importlib.util.spec_from_file_location("fixture_editor_terminal", harness.ROOT / "tools/editor-terminal-installed-test.py")
    terminal = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(terminal)
    guest.key("ctrl", "j")
    guest.key("esc")
    terminal.wait(lambda: harness.generation_progress(guest), lambda row: row["status"] not in (1, 2), 30)
    filename = f"calculator-start-{time.time_ns()}.py"
    with attended_keyboard(guest):
        saved = terminal.new_document(guest, harness, source, filename)
    binding = terminal.wait(lambda: state(guest, harness),
                            lambda row: row["path"].endswith("/" + filename) and row["saved"])
    assert binding["document_bytes"] == saved["bytes"]
    previous = harness.read(guest, "INFINITY_PYTHON_SNAPSHOT", 10)[2]
    if not terminal.terminal(guest, harness)["open"]:
        terminal.click(guest, harness, "toggle")
        terminal.wait(lambda: terminal.terminal(guest, harness), lambda row: row["open"])
    terminal.click(guest, harness, "run")
    terminal.wait(lambda: harness.read(guest, "INFINITY_PYTHON_SNAPSHOT", 10),
                  lambda row: row[2] > previous and row[3] == 1)
    interaction = terminal.wait(lambda: harness.interaction_state(guest), lambda row: row["instance"] > 0)
    wait_native_ui(guest, harness, interaction["instance"])
    return {"setup_kind": "fixture", "fixture": str(path.relative_to(harness.ROOT)),
            "fixture_sha256": hashlib.sha256(source.encode()).hexdigest(), "language": 1,
            "path": binding["path"], "document_bytes": saved["bytes"],
            "editor_fingerprint": saved["fingerprint"], "context": interaction["instance"],
            "source": None, "version": None, "python_live": True}


# ------------------------=
# FUNC: verify_python_followup
# DESC: Updates a real running Python calculator through the widget and executes the saved revision, distinguishing fixture setup from AI creation.
# ------------------=
def verify_python_followup(guest, harness, timeout, fixture_start=False):
    directory = guest.work.parent / f"python-followup-{time.time_ns()}"
    directory.mkdir()
    result = {"directory": str(directory), "passed": False, "stages": [],
              "scope": "python-existing-calculator-followup" if fixture_start else "python-calculator-open-source-generic-followup",
              "setup_kind": "fixture" if fixture_start else "ai-created",
              "ai_creation_verified": False, "domain_behavior_verified": False}
    guest.source_workflow_evidence = result
    created = None
    try:
        if fixture_start:
            created = fixture_python_calculator(guest, harness)
            result["fixture_setup"] = created
        else:
            created = request(guest, harness,
                          "Create a simple Python UIKit four-function calculator app. Show one numeric display, "
                          "digits 0 through 9, clear, equals, and addition, subtraction, multiplication and division buttons. "
                          "Keep the app open for repeated calculations.",
                          1, True, timeout, directory / "01-python-calculator", python_live=True)
            result["stages"].append(created)
            result["ai_creation_verified"] = True
        wait_native_ui(guest, harness, created["context"])
        result["original_arithmetic"] = calculator_cases(guest, harness)
        parent = live_python(guest, harness)
        assert parent["instance"] == created["context"]
        guest.launch("text", 5)
        editor = harness.ui.wait_feature(guest, lambda row: row[12] == 2 and row[11])
        before = state(guest, harness)
        assert editor[7] == created["document_bytes"] and editor[16] == created["editor_fingerprint"]
        assert before["path"] == created["path"]
        if not fixture_start:
            assert (before["source"], before["version"]) == (created["source"], created["version"])
        result["open_editor"] = {"receipt": before, "features": list(editor), "running_python": parent}
        guest.screenshot("python-followup-source-open")
        updated = request(guest, harness, "Could you give this calculator sine and cosine buttons?",
                          1, False, timeout, directory / "02-generic-followup", created,
                          intent_timeout=180, retained_python=parent)
        result["stages"].append(updated)
        retained = live_python(guest, harness, parent)
        result["arithmetic_after_update"] = calculator_cases(guest, harness)
        live_python(guest, harness, parent)
        result["no_implicit_launch"] = {"context": updated["context"], "parent": retained,
                                        "validator": updated["native_receipt"]}
        stop_running_application(guest, harness, 1)
        stopped = list(harness.read(guest, "INFINITY_PYTHON_SNAPSHOT", 10))
        assert stopped[3] == 3 and stopped[7] == stopped[8]
        result["explicit_stop_after_save"] = stopped
        result["explicit_updated_launch"] = catalog_launch(guest, harness, updated,
                                                           python_gui_verifier=python_calculator_domain)
        result.update(passed=True, domain_behavior_verified=True)
        return result
    finally:
        if fixture_start and created is not None and created.get("source"):
            result["stages"].insert(0, created)
        (directory / "result.json").write_text(json.dumps(result, indent=2) + "\n")


# ------------------------=
# FUNC: verify_agent_calculator
# DESC: Exercises the delegated desktop request and requires native save, validation, launch and retained child evidence.
# ------------------=
def verify_agent_calculator(guest, harness, timeout):
    directory = guest.work.parent / f"agent-calculator-{time.time_ns()}"
    directory.mkdir()
    symbol = "INFINITY_AI_WIDGET_DIAGNOSTIC_SNAPSHOT"
    before = harness.read(guest, symbol, 48)[45]
    stage = request(guest, harness, "Infinity, in a new agent, create a small Python app calculator.",
                    1, True, timeout, directory / "calculator", python_live=None)
    assert harness.read(guest, symbol, 48)[45] == before + 1
    return {"scope": "delegated-python-calculator", "directory": str(directory),
            "stages": [stage], "passed": True}


# ------------------------=
# FUNC: verify
# DESC: Exercises installed model generation and source updates, optionally retaining separately attributed, byte-verified Python evidence from an earlier guest.
# ------------------=
def verify(guest, harness, timeout, previous_python=None, previous_created=None, *, counter_only=False):
    directory = guest.work.parent / f"source-workflows-{time.time_ns()}"
    directory.mkdir()
    result = {"directory": str(directory), "passed": False, "stages": [],
              "scope": "updates-only" if previous_created else "creation-and-updates"}
    guest.source_workflow_evidence = result
    try:
        if previous_python is None:
            python = request(guest, harness,
                "Create a simple Python UIKit counter app. Show a numeric display initially zero and exactly one increment button. "
                "Each click adds one. Publish the actual counter state and an AI increment action using infinity. "
                "Handle pointer and AI actions through the same code, acknowledge AI results, and remain open until closed.",
                1, True, timeout, directory / "01-python", python_live=True)
            result["stages"].append(python)
            wait_native_ui(guest, harness, python["context"])
            result["python_generated_hooks"] = python_counter_actions(guest, harness)
            result["python_registered_named_launch"] = catalog_launch(guest, harness, python)
            stop_running_application(guest, harness, 1)
            if counter_only:
                result.update(scope="python-counter", passed=True)
                return result
        else:
            result["previous_python_evidence"] = verified_python_evidence(previous_python)
        if previous_created is None:
            created = request(guest, harness, "Create a simple uikit calculator app", 0, True, timeout, directory / "02-calculator")
            result["stages"].append(created)
            running = created["context"]
            original_ui = wait_native_ui(guest, harness, running)["elements"]
        else:
            result["previous_creation_evidence"] = verified_c_source_evidence(previous_created)
            result["creation_ui_verified"] = False
            created = result["previous_creation_evidence"]["stage"]
            running = harness.interaction_state(guest)["instance"]
            original_ui = harness.native_ui_state(guest)["elements"]
        result["pre_update_execution"] = {"context": running,
            "native": list(harness.read(guest, "INFINITY_NATIVE_APP_SNAPSHOT", 8))}
        result["unrelated_draft"] = start_unrelated_draft(guest, harness)
        updated = request(guest, harness,
            "Update the calculator app and add numeric buttons and traditional mathematic calculator operators",
            0, False, timeout, directory / "03-named-update", created)
        result["stages"].append(updated)
        assert harness.interaction_state(guest)["instance"] == running
        assert harness.native_ui_state(guest)["elements"] == original_ui
        after = list(harness.read(guest, "INFINITY_NATIVE_APP_SNAPSHOT", 8))
        assert after[3] == 1, {"unexpected_execution_after_save_compile": after}
        result["no_launch_verified"] = {"context": running, "native": after}
        result["atomic_source_update"] = atomic_update_history(guest, harness, created, updated)
        dirty_target = current_unsaved_source(guest, harness, updated)
        result["current_unsaved_target"] = dirty_target
        relaunched = request(guest, harness, "Update the calculator app and add a clear button and launch",
                             0, True, timeout, directory / "04-relaunch", dirty_target)
        relaunched["protected_prefix_hex"] = dirty_target["protected_prefix_hex"]
        result["stages"].append(relaunched)
        result["unsaved_source_atomic_update"] = atomic_update_history(guest, harness, dirty_target, relaunched)
        assert relaunched["context"] != running
        wait_native_ui(guest, harness, relaunched["context"])
        result["arithmetic"] = calculator_cases(guest, harness)
        result["c_registered_named_launch"] = catalog_launch(guest, harness, relaunched)
        if previous_python is None:
            result["cold_boot_catalog"] = cold_boot_catalog(guest, harness, [python, relaunched])
        result["passed"] = True
        return result
    finally:
        (directory / "result.json").write_text(json.dumps(result, indent=2) + "\n")


# ------------------------=
# FUNC: verified_python_evidence
# DESC: Carries an independently completed prior native Python stage with exact artifact verification and provenance, never claiming it ran in the current guest.
# ------------------=
def verified_python_evidence(path):
    encoded = path.read_bytes()
    report = json.loads(encoded)
    stages = report["source_workflows"]["stages"]
    assert stages and report["architecture"] == "aarch64"
    stage = stages[0]
    assert terminal_receipt(stage, 0, 1, True)
    native = stage["native_receipt"]
    assert len(native) == 10 and native[:2] == [0x494e46505954484e, 1]
    if stage.get("python_live"):
        assert native[3] == 1
        hooks = report["source_workflows"]["python_generated_hooks"]
        assert hooks["before"]["instance"] == hooks["after"]["instance"] == stage["context"]
        assert hooks["after"]["applied"] == hooks["before"]["applied"] + 1
        assert hooks["after"]["delivered"] == hooks["before"]["delivered"] + 1
        assert hooks["after"]["last_result"] == 1
        assert decimal.Decimal(hooks["final_value"]) == decimal.Decimal(hooks["initial_value"]) + 2
    else:
        assert native[3:5] == [2, 0] and native[5] > 0 and native[7] == native[8]
    verify_exports(report["stored_artifacts"], {"stages": [stage]})
    return {"report": str(path), "sha256": hashlib.sha256(encoded).hexdigest(),
            "kernel_sha256": report.get("updated_kernel_sha256"), "stage": stage,
            "executed_in_current_guest": False}


# ------------------------=
# FUNC: verified_c_source_evidence
# DESC: Reuses only a byte-verified, actually generated and compiled saved C source for independent updates, preserving the prior UI failure explicitly.
# ------------------=
def verified_c_source_evidence(path):
    encoded = path.read_bytes()
    report = json.loads(encoded)
    assert report["architecture"] == "aarch64"
    candidates = [stage for stage in report["source_workflows"]["stages"] if stage["language"] == 0]
    assert len(candidates) == 1
    stage = candidates[0]
    assert terminal_receipt(stage, 0, 0, True) and stage["path"].endswith(".c")
    native = stage["native_receipt"]
    assert len(native) == 10 and native[:2] == [0x494e46434c414e47, 1] and native[3] == 3
    verify_exports(report["stored_artifacts"], {"stages": [stage]})
    return {"report": str(path), "sha256": hashlib.sha256(encoded).hexdigest(), "stage": stage,
            "prior_failure": report.get("failure"), "created_in_current_guest": False,
            "creation_ui_verified": False}


# ------------------------=
# FUNC: verify_exports
# DESC: Correlates each observed source revision with immutable native storage, retaining exact unchanged ranges across real AI edits.
# ------------------=
def verify_exports(receipt, workflows):
    final_versions = {stage["source"]: stage for stage in workflows["stages"]}
    assert final_versions
    directory = pathlib.Path(receipt["directory"])
    matched = []
    histories = {}
    for stage in workflows["stages"]:
        object_id = stage["source"]
        matches = [artifact for artifact in receipt["artifacts"] if artifact["source"]
                   and artifact["object"] == object_id and artifact["version"] == stage["version"]]
        assert len(matches) == 1
        artifact = matches[0]
        assert bytes.fromhex(artifact["path_hex"]).decode("ascii") == stage["path"]
        assert artifact["version"] == stage["version"]
        content = (directory / artifact["file"]).read_bytes()
        if stage.get("protected_prefix_hex"):
            assert content.startswith(bytes.fromhex(stage["protected_prefix_hex"])), "AI update discarded an unrelated unsaved user edit"
        fingerprint = 1469598103934665603
        for byte in content:
            fingerprint = ((fingerprint ^ byte) * 1099511628211) & ((1 << 64) - 1)
        assert len(content) == stage["document_bytes"] and fingerprint == stage["editor_fingerprint"]
        histories.setdefault(object_id, []).append((stage["version"], content))
        if object_id not in matched:
            matched.append(object_id)
    unchanged = []
    for object_id, versions in histories.items():
        for (old_version, old), (new_version, new) in zip(versions, versions[1:]):
            assert new_version > old_version and old != new
            prefix = 0
            while prefix < min(len(old), len(new)) and old[prefix] == new[prefix]:
                prefix += 1
            suffix = 0
            while suffix < min(len(old), len(new)) - prefix and old[-1-suffix] == new[-1-suffix]:
                suffix += 1
            unchanged.append({"source": object_id, "from_version": old_version, "to_version": new_version,
                              "unchanged_prefix_bytes": prefix, "unchanged_suffix_bytes": suffix,
                              "removed_middle_bytes": len(old) - prefix - suffix,
                              "inserted_middle_bytes": len(new) - prefix - suffix})
    return {"verified_source_objects": matched, "verified_versions": sum(map(len, histories.values())),
            "immutable_version_diffs": unchanged}
