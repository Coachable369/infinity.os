"""Read frozen experiments in place. New experiments always write Aries filenames."""


# ------------------------=
# FUNC: run_file
# DESC: Resolve an existing model or response without changing any archived path or bytes.
# ------------------=
def run_file(folder, suffix='bin'):
    current = folder / ('aries.' + suffix)
    if current.exists() or current.is_symlink():
        return current
    previous = folder / ('orbit.' + suffix)
    return previous if previous.is_file() else current
