"""Read frozen experiments in place. New experiments always write Ariaes filenames."""


# ------------------------=
# FUNC: run_file
# DESC: Resolve an existing model or response without changing any archived path or bytes.
# ------------------=
def run_file(folder, suffix='bin'):
    current = folder / ('ariaes.' + suffix)
    if current.exists() or current.is_symlink():
        return current
    for stem in ('aries', 'orbit'):
        previous = folder / (stem + '.' + suffix)
        if previous.is_file():
            return previous
    return current
