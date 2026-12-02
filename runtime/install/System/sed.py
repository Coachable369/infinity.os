"""Stream line edits. Supports numeric, last-line and regex addresses, substitutions and branches."""
import argparse
import os
import re
import sys
import tempfile
from types import SimpleNamespace


class SedError(ValueError):
    pass


class Parser:
    # ------------------------=
    # FUNC: __init__
    # DESC: Retains the editing program and selected regex dialect.
    # ------------------=
    def __init__(self, script, extended):
        self.script = script
        self.pos = 0
        self.extended = extended

    # ------------------------=
    # FUNC: delimited
    # DESC: Reads a pattern or replacement while preserving regex escapes.
    # ------------------=
    def delimited(self, delimiter):
        result = []
        while self.pos < len(self.script):
            char = self.script[self.pos]
            self.pos += 1
            if char == delimiter:
                return "".join(result)
            if char == "\\" and self.pos < len(self.script):
                escaped = self.script[self.pos]
                self.pos += 1
                result.append(escaped if escaped == delimiter else char + escaped)
            else:
                result.append(char)
        raise SedError("unterminated expression")

    # ------------------------=
    # FUNC: regex
    # DESC: Compiles extended or basic regex grouping and repetition operators.
    # ------------------=
    def regex(self, pattern):
        if not self.extended:
            pattern = re.sub(r"\\([()+?|{}])|([()+?|{}])",
                             lambda m: m[1] or re.escape(m[2]), pattern)
        try:
            return re.compile(pattern)
        except re.error as err:
            raise SedError(str(err)) from err

    # ------------------------=
    # FUNC: address
    # DESC: Parses an optional numeric, last-line or regex selector.
    # ------------------=
    def address(self):
        marker = self.script[self.pos:self.pos+1]
        if marker == "/":
            self.pos += 1
            return self.regex(self.delimited("/"))
        if marker == "$":
            self.pos += 1
            return "$"
        match = re.match(r"[0-9]+", self.script[self.pos:])
        if match:
            self.pos += len(match[0])
            return int(match[0])
        return None

    # ------------------------=
    # FUNC: parse
    # DESC: Parses commands and resolves labels before processing any files.
    # ------------------=
    def parse(self):
        commands = []
        labels = {}
        while self.pos < len(self.script):
            if self.script[self.pos] in "; \t\r\n":
                self.pos += 1
                continue
            start = self.address()
            end = None
            if self.script[self.pos:self.pos+1] == ",":
                self.pos += 1
                end = self.address()
                if end is None:
                    raise SedError("missing end address")
            while self.script[self.pos:self.pos+1] in (" ", "\t"):
                self.pos += 1
            op = self.script[self.pos:self.pos+1]
            self.pos += 1
            if op == "#":
                self.pos = (self.script + "\n").index("\n", self.pos)
                continue
            if not op or op not in "syphHgGxNdDnaqPic=:btT":
                raise SedError("unsupported editing command: " + op)
            arg = None
            if op in "sy":
                delimiter = self.script[self.pos:self.pos+1]
                if not delimiter:
                    raise SedError("expected delimiter")
                self.pos += 1
                left = self.delimited(delimiter)
                right = self.delimited(delimiter)
            tail = re.match(r"[^;\n]*", self.script[self.pos:])[0]
            self.pos += len(tail)
            tail = tail.strip()
            if op == "s":
                if any(flag not in "gp" for flag in tail):
                    raise SedError("unsupported substitution flags")
                right = re.sub(r"\\&|&", lambda m: "&" if m[0].startswith("\\") else r"\g<0>", right)
                arg = self.regex(left), right, tail
            elif op == "y":
                if len(left) != len(right):
                    raise SedError("transliteration lengths differ")
                arg = str.maketrans(left, right)
            elif op in "aic:btT":
                arg = tail
            elif tail:
                raise SedError("unexpected command argument")
            if op == ":":
                labels[arg] = len(commands)
            commands.append(SimpleNamespace(op=op, start=start, end=end, arg=arg))
        for c in commands:
            if c.op in "btT":
                if c.arg and c.arg not in labels:
                    raise SedError("unknown branch label: " + c.arg)
                c.jump = labels.get(c.arg, len(commands))
        return commands


# ------------------------=
# FUNC: matches
# DESC: Evaluates a line selector against the current pattern space.
# ------------------=
def matches(address, number, last, pattern):
    if address is None:
        return True
    if isinstance(address, int):
        return number == address
    if address == "$":
        return last
    return address.search(pattern) is not None


# ------------------------=
# FUNC: run_stream
# DESC: Applies compiled commands using one line of lookahead and a hold buffer.
# ------------------=
def run_stream(commands, source, destination, quiet, separate):
    iterator = iter(source)
    current = next(iterator, None)
    upcoming = next(iterator, None)
    write = destination.write
    number = 0
    hold = ""
    ranges = set()
    while current is not None:
        number += 1
        pattern = current.removesuffix("\n")
        newline = current.endswith("\n")
        last = upcoming is None
        deleted = terminate = suppress_default = substituted = False
        pc = 0
        pending = []

        # ------------------------=
        # FUNC: print_pattern
        # DESC: Preserves the input line terminator on output.
        # ------------------=
        def print_pattern(value):
            write(value + ("\n" if newline else ""))

        while pc < len(commands):
            c = commands[pc]
            continuing = pc in ranges
            if not continuing and not matches(c.start, number, last, pattern):
                pc += 1
                continue
            if c.end is not None:
                ranges.add(pc)
                numeric_end = isinstance(c.end, int) and number >= c.end
                if numeric_end or ((continuing or c.end == "$") and matches(c.end, number, last, pattern)):
                    ranges.discard(pc)
            op = c.op
            if op == "s":
                regex, replacement, flags = c.arg
                try:
                    pattern, count = regex.subn(replacement, pattern, count=0 if "g" in flags else 1)
                except (IndexError, re.error) as err:
                    raise SedError(str(err)) from err
                substituted |= count > 0
                if count and "p" in flags:
                    print_pattern(pattern)
            elif op == "p": print_pattern(pattern)
            elif op == "P": print_pattern(pattern.split("\n", 1)[0])
            elif op == "=": write(str(number) + "\n")
            elif op == "q":
                terminate = True
                break
            elif op in "dD":
                if op == "D" and "\n" in pattern:
                    pattern = pattern.split("\n", 1)[1]
                    pc = 0
                    continue
                deleted = True
                break
            elif op == "n":
                if not quiet: print_pattern(pattern)
                if upcoming is None:
                    terminate = suppress_default = True
                    break
                current = upcoming
                upcoming = next(iterator, None)
                number += 1
                pattern = current.removesuffix("\n")
                newline = current.endswith("\n")
                last = upcoming is None
                substituted = False
            elif op == "N":
                if upcoming is None:
                    terminate = True
                    break
                current = upcoming
                upcoming = next(iterator, None)
                number += 1
                pattern += "\n" + current.rstrip("\n")
                newline = current.endswith("\n")
                last = upcoming is None
            elif op == "h": hold = pattern
            elif op == "H": hold += "\n" + pattern
            elif op == "g": pattern = hold
            elif op == "G": pattern += "\n" + hold
            elif op == "x": pattern, hold = hold, pattern
            elif op == "y": pattern = pattern.translate(c.arg)
            elif op == "a": pending.append(c.arg)
            elif op == "i": write(c.arg + "\n")
            elif op == "c":
                write(c.arg + "\n")
                deleted = True
                break
            elif op == ":":
                pass
            elif op in "btT":
                take = op == "b" or (op == "t" and substituted) or (op == "T" and not substituted)
                if op in "tT": substituted = False
                if take:
                    pc = c.jump
                    continue
            pc += 1
        if not deleted and not suppress_default and not quiet:
            print_pattern(pattern)
        for text in pending: write(text + "\n")
        if terminate: break
        current = upcoming
        upcoming = next(iterator, None)

# ------------------------=
# FUNC: main
# DESC: Applies stream edits to stdin or files with optional atomic in-place replacement.
# ------------------=
def main(argv=None):
    p = argparse.ArgumentParser(prog="sed", description=__doc__, allow_abbrev=False)
    p.add_argument("-n", "--quiet", "--silent", action="store_true")
    p.add_argument("-e", "--expression", action="append", default=[])
    p.add_argument("-f", "--file", action="append", default=[])
    p.add_argument("-E", "-r", "--regexp-extended", action="store_true")
    p.add_argument("-s", "--separate", action="store_true")
    p.add_argument("-i", "--in-place", nargs="?", const="", metavar="SUFFIX")
    p.add_argument("--version", action="version", version="InfinityOS sed 0.3")
    p.add_argument("operands", nargs="*")
    # GNU sed: -i has an optional *attached* suffix, never a separate argument.
    raw = list(sys.argv[1:] if argv is None else argv)
    normalized = []
    for item in raw:
        if item == "-i": normalized.append("--in-place=")
        elif item.startswith("-i") and not item.startswith("--") and len(item) > 2:
            normalized.append("--in-place=" + item[2:])
        else: normalized.append(item)
    a = p.parse_args(normalized)
    try:
        scripts = list(a.expression)
        for path in a.file:
            if path == "-":
                scripts.append(sys.stdin.read())
            else:
                with open(path, encoding="utf-8") as f:
                    scripts.append(f.read())
        operands = list(a.operands)
        if not scripts:
            if not operands: p.error("missing script")
            scripts.append(operands.pop(0))
        commands = Parser("\n".join(scripts), a.regexp_extended).parse()
        paths = operands or ["-"]
        if a.in_place is not None and "-" in paths:
            raise SedError("-i requires regular file operands, not standard input")
        errors = 0
        for path in paths:
            tempname = None
            try:
                if path == "-":
                    run_stream(commands, sys.stdin, sys.stdout, a.quiet, a.separate)
                elif a.in_place is None:
                    with open(path, encoding="utf-8", errors="surrogateescape", newline="") as f:
                        run_stream(commands, f, sys.stdout, a.quiet, a.separate)
                else:
                    st = os.stat(path)
                    if not os.path.isfile(path): raise SedError(f"not a regular file: {path}")
                    directory = os.path.dirname(os.path.abspath(path))
                    fd, tempname = tempfile.mkstemp(prefix=".infinity-sed-", dir=directory)
                    with os.fdopen(fd, "w", encoding="utf-8", errors="surrogateescape", newline="") as out:
                        with open(path, encoding="utf-8", errors="surrogateescape", newline="") as f:
                            run_stream(commands, f, out, a.quiet, True)
                    os.chmod(tempname, st.st_mode & 0o7777)
                    if a.in_place:
                        import shutil
                        shutil.copy2(path, path + a.in_place)
                    os.replace(tempname, path)
                    tempname = None
            except (OSError, SedError, UnicodeError) as e:
                print(f"sed: {path}: {e}", file=sys.stderr)
                errors = 1
            finally:
                if tempname and os.path.exists(tempname): os.unlink(tempname)
        return errors
    except (SedError, OSError, UnicodeError) as e:
        print(f"sed: {e}", file=sys.stderr)
        return 1

if __name__ == "__main__":
    sys.exit(main())
