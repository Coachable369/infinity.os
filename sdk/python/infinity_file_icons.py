"""Picker artwork from the installed icon families, embedded by the native build."""
import base64
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2] / "assets/icons"
ROLES = ("base/00-home", "base/02-folder", "base/04-documents", "base/09-projects",
         "base/12-drive-internal", "base/27-search", "actions/00-back",
         "actions/01-forward", "actions/02-up", "base/03-folder-open", "actions/06-save")
ART = {
    family: {role.split("-", 1)[1]: base64.b64encode(
        (ROOT / family / "24" / (role + ".png")).read_bytes()).decode("ascii") for role in ROLES}
    for family in ("crystal-blue-glass", "luminous-obsidian", "frosted-quartz", "aurora-harmony")
}
