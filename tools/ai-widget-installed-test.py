"""Installed desktop composer and status-menu checks using real keyboard/pointer input."""
import time


# ------------------------=
# FUNC: verify_model_picker
# DESC: Exercises the production model picker through pointer and keyboard input while preserving a composed draft and restoring the selected model.
# ------------------=
def verify_model_picker(guest, native):
    # ------------------------=
    # FUNC: state
    # DESC: Reads the picker's versioned content-free state.
    # ------------------=
    def state():
        value=native.read(guest,"INFINITY_AI_MODEL_MENU_SNAPSHOT",24)
        assert value[:2]==(0x494e464d4f444c31,1)
        return value
    # ------------------------=
    # FUNC: expect
    # DESC: Waits for an actual bounded picker state transition.
    # ------------------=
    def expect(predicate):
        deadline=time.monotonic()+20
        while time.monotonic()<deadline:
            value=state()
            if predicate(value):return value
            time.sleep(.1)
        raise AssertionError({"model_picker":list(value)})
    # ------------------------=
    # FUNC: open_picker
    # DESC: Opens the picker using its actual published model control bounds.
    # ------------------=
    def open_picker():
        value=state();x,y,w,h=value[8:12]
        native.adaptive_click(guest,x+w//2,y+h//2)
        return expect(lambda s:s[3]==1 and s[7]==1)
    original=expect(lambda s:s[19]==1)[5]
    view=snapshot(guest,native);x,y,w,h=view[20:24]
    native.adaptive_click(guest,x+w//2,y+h//2)
    wait(guest,native,lambda s:s[4]==2)
    guest.key("ctrl","x")
    native.ui.text(guest,"Keep this prompt")
    expect(lambda s:s[6]==16)
    value=open_picker();assert value[18]==6
    guest.screenshot("ai-model-picker-open")
    # One click chooses the coding model; selection never submits the prompt.
    native.adaptive_click(guest,value[12]+value[14]//2,value[13]+value[17]+4*value[16]+value[16]//2)
    expect(lambda s:s[3]==0 and s[5]==4 and s[6]==16 and s[7]==2)
    open_picker();guest.key("end");expect(lambda s:s[4]==5)
    guest.key("esc");expect(lambda s:s[3]==0 and s[5]==4 and s[6]==16)
    value=open_picker()
    native.adaptive_click(guest,max(1,value[12]-10),value[13]+10)
    expect(lambda s:s[3]==0 and s[5]==4 and s[6]==16)
    open_picker();guest.key("home");expect(lambda s:s[4]==0)
    for _ in range(original):guest.key("down")
    guest.key("ret");expect(lambda s:s[3]==0 and s[5]==original and s[6]==16)
    guest.key("ctrl","x");expect(lambda s:s[6]==0)
    guest.screenshot("ai-model-picker-restored")
    return dict(pointer_choice=True,keyboard_choice=True,escape_preserved_selection=True,
                outside_dismissal=True,draft_length_preserved=True,restored_model=original)


# ------------------------=
# FUNC: snapshot
# DESC: Reads only versioned non-secret widget state through the existing privileged debugger harness.
# ------------------=
def snapshot(guest, native):
    state = native.read(guest, "INFINITY_AI_WIDGET_DIAGNOSTIC_SNAPSHOT", 48)
    assert state[:2] == (0x494e464149574431, 1)
    return state


# ------------------------=
# FUNC: wait
# DESC: Requires a bounded structured widget transition without relying on displayed status prose.
# ------------------=
def wait(guest, native, predicate, timeout=30):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        state = snapshot(guest, native)
        if predicate(state):
            return state
        time.sleep(.1)
    guest.screenshot("ai-widget-failure")
    raise AssertionError({"widget_state": list(state)})


# ------------------------=
# FUNC: open_menu
# DESC: Opens the real status menu at its published hit rectangle and checks viewport containment.
# ------------------=
def open_menu(guest, native):
    state = snapshot(guest, native)
    x, y, width, height = state[38:42]
    assert width > 0 and height > 0
    native.ui.click(guest, x + width // 2, y + height // 2)
    state = wait(guest, native, lambda s: s[36] == 1)
    x, y, width, height = state[32:36]
    display = guest.state()
    assert width > 0 and height > 0 and x + width <= display[11] and y + height <= display[12]
    return state


# ------------------------=
# FUNC: verify
# DESC: Verifies focused editing, scroll-aware pointer placement, menu cancellation and keyboard actions on a detached installed boot.
# ------------------=
def verify(guest, native):
    state = wait(guest, native, lambda s: s[3] == 1 and s[10] == 1, timeout=600)
    x, y, width, height = state[20:24]
    native.ui.click(guest, x + width // 2, y + height // 2)
    wait(guest, native, lambda s: s[4] == 2)
    native.ui.text(guest, "infinity in a new agent show system overview")
    guest.key("ret")
    state = wait(guest, native, lambda s: s[45] == 1 and s[5] == 0)
    # This harness runs a 1024x768 desktop at UIKit scale one.
    x, y = state[16] - 30, state[17] + 22
    native.ui.click(guest, x, y, button="right")
    wait(guest, native, lambda s: s[46] == 1)
    guest.screenshot("ai-agent-inspection-menu")
    native.ui.click(guest, x - 90, y)
    wait(guest, native, lambda s: s[46] == 0 and s[45] == 1)
    guest.screenshot("ai-agent-inspected")
    guest.launch("text editor", 5)
    editor_before = native.features(guest)[7]
    guest.key("ctrl", "j")
    wait(guest, native, lambda s: s[3] == 1 and s[4] == 2 and s[10] == 1, timeout=600)
    guest.key("ctrl", "x")
    wait(guest, native, lambda s: s[5:7] == (0, 0))
    text = "Wide WWW narrow iii mixed calculator instructions " * 5
    native.ui.text(guest, text)
    state = wait(guest, native, lambda s: s[5:8] == (len(text), len(text), 1))
    guest.screenshot("ai-widget-composer-overflow-end")
    x, y, width, height = state[20:24]
    native.ui.click(guest, x + 14, y + height // 2)
    state = wait(guest, native, lambda s: 0 < s[6] < len(text) and s[7] == 1)
    clicked_caret = state[6]
    guest.key("home")
    wait(guest, native, lambda s: s[6] == 0 and s[7] == 1)
    guest.screenshot("ai-widget-composer-overflow-home")
    guest.key("end")
    wait(guest, native, lambda s: s[6] == len(text))
    guest.key("left")
    guest.key("backspace")
    wait(guest, native, lambda s: s[5:7] == (len(text) - 1, len(text) - 2))
    guest.key("delete")
    wait(guest, native, lambda s: s[5:7] == (len(text) - 2, len(text) - 2))
    native.ui.text(guest, "Z")
    state = wait(guest, native, lambda s: s[5:7] == (len(text) - 1, len(text) - 1))
    assert native.features(guest)[7] == editor_before
    original_voice = state[11]
    open_menu(guest, native)
    guest.screenshot("ai-widget-status-menu")
    guest.key("esc")
    wait(guest, native, lambda s: s[36] == 0 and s[5] == len(text) - 1)
    open_menu(guest, native)
    guest.key("ret")
    wait(guest, native, lambda s: s[36] == 0 and s[11] != original_voice)
    open_menu(guest, native)
    guest.key("ret")
    wait(guest, native, lambda s: s[36] == 0 and s[11] == original_voice)
    guest.key("ctrl", "j")
    guest.key("ctrl", "x")
    native.ui.text(guest, "Explain how rain forms in one sentence.")
    guest.key("ret")
    wait(guest, native, lambda s: s[9] == 1 and s[5] == 0)
    open_menu(guest, native)
    guest.key("down")
    wait(guest, native, lambda s: s[37] == 1)
    guest.key("ret")
    wait(guest, native, lambda s: s[36] == 0 and s[9] != 1 and s[15] == 0)
    guest.key("ctrl", "j")
    native.ui.text(guest, "Ready again")
    wait(guest, native, lambda s: s[5:8] == (11, 11, 1))
    guest.screenshot("ai-widget-recovered-after-stop")
    guest.key("ctrl", "x")
    open_menu(guest, native)
    guest.key("down")
    guest.key("down")
    wait(guest, native, lambda s: s[37] == 2)
    guest.key("ret")
    guest.wait(lambda s: s[4] == 8 and s[8] == 3, "AI and Voice settings opened")
    guest.key("ctrl", "j")
    native.ui.text(guest, "Settings composer")
    wait(guest, native, lambda s: s[5:8] == (17, 17, 1))
    guest.screenshot("ai-widget-focused-over-settings")
    guest.key("ctrl", "x")
    return {"detached_installed_boot": True, "typed_bytes": len(text),
            "scroll_aware_pointer_caret": clicked_caret, "editing_keys": True,
            "editor_unchanged": True, "voice_toggle_restored": True,
            "cancel_and_readmit": True, "menu_settings_action": True,
            "microphone_recognition_verified": False}
