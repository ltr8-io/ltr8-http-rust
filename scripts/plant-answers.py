"""Plants one wrong answer of each kind the reader compares, or a fault of layout, in a copy of the
hub's suite, and prints the id of each case it changed, or the name of the file, one a line.

usage: plant-answers.py answers|layout HUB_CASES_DIR OUT_DIR
"""

import json
import shutil
import sys
from pathlib import Path

CONSTRAINTS = {
    "allow_parameters": "types",
    "types": "suffixes",
    "suffixes": "max_length",
    "max_length": "min_length",
    "min_length": "allow_parameters",
}


def load(directory: Path):
    return [(p, json.loads(p.read_text(encoding="ascii"))) for p in sorted(directory.glob("*.json"))]


def params(case):
    return case.get("accepted", {}).get("parameters", {}) if isinstance(case.get("accepted"), dict) else {}


def answers(loaded, tools):
    taken: set[str] = set()
    past_the_end: list[str] = []
    touched: set[Path] = set()
    planted: list[str] = []

    def plant(label, fits, mutate):
        for path, data in loaded:
            for case in data["cases"]:
                if case["id"] not in taken and fits(case):
                    mutate(case)
                    taken.add(case["id"])
                    touched.add(path)
                    planted.append(case["id"])
                    return
        raise SystemExit(f"no case to plant: {label}")

    media = lambda c: c["format"] == "media-type" and isinstance(c.get("accepted"), dict)
    octets = lambda c: "octets" in c

    def set_key(case, key, value):
        case["accepted"][key] = value

    plant("type", lambda c: media(c) and not octets(c), lambda c: set_key(c, "type", c["accepted"]["type"] + "x"))
    plant("verdict of a name of octets", lambda c: octets(c) and c["format"] == "restricted-name" and isinstance(c.get("accepted"), bool), lambda c: c.update(accepted=not c["accepted"]))
    plant("suffix value", lambda c: media(c) and c["accepted"].get("suffix"), lambda c: set_key(c, "suffix", c["accepted"]["suffix"] + "x"))

    def rename(case):
        parameters = case["accepted"]["parameters"]
        name = sorted(parameters)[0]
        parameters[name + "x"] = parameters.pop(name)

    plant("parameter name", lambda c: media(c) and params(c), rename)

    def value_of(position):
        def mutate(case):
            parameters = case["accepted"]["parameters"]
            name = sorted(parameters)[position]
            parameters[name] += "x"
        return mutate

    plant("first parameter", lambda c: media(c) and len(params(c)) >= 3, value_of(0))
    plant("last parameter", lambda c: media(c) and len(params(c)) >= 3, value_of(-1))
    plant("middle parameter", lambda c: media(c) and len(params(c)) >= 3, value_of(1))
    plant("written text", lambda c: media(c) and isinstance(c.get("written"), str), lambda c: c.update(written=c["written"] + "x"))

    reasons = ["NO_SLASH", "SEPARATOR", "TYPE_CHARACTER"]
    def other(case):
        now = case["refused"]["reason"]
        case["refused"]["reason"] = next(r for r in reasons if r != now)

    refusal = lambda c: isinstance(c.get("refused"), dict)
    plant("reason", lambda c: refusal(c) and c["format"] == "media-type" and "reason" in c["refused"] and "index" in c["refused"] and not octets(c), other)
    plant("reason with no index", lambda c: refusal(c) and c["refused"].get("reason") == "NO_SLASH" and "index" not in c["refused"], other)
    plant("reason of octets", lambda c: refusal(c) and octets(c) and "reason" in c["refused"], other)
    plant("constraint", lambda c: refusal(c) and "constraint" in c["refused"], lambda c: c["refused"].update(constraint=CONSTRAINTS[c["refused"]["constraint"]]))

    def mend_options(case):
        case["options"] = {}

    plant("options", lambda c: refusal(c) and c["refused"].get("options") is True and "input" not in c, mend_options)
    plant("index of octets", lambda c: refusal(c) and octets(c) and "index" in c["refused"], lambda c: c["refused"].update(index=c["refused"]["index"] + 1))
    plant(
        "index of octets past the end",
        lambda c: refusal(c) and octets(c) and "index" in c["refused"],
        lambda c: c["refused"].update(index=len(c["octets"]) // 2 + 1),
    )
    past_the_end.append(planted[-1])
    plant("index", lambda c: refusal(c) and not octets(c) and "index" in c["refused"], lambda c: c["refused"].update(index=c["refused"]["index"] + 1))
    plant("name's verdict", lambda c: c["format"] == "restricted-name" and isinstance(c.get("accepted"), bool) and not octets(c), lambda c: c.update(accepted=not c["accepted"]))

    # The field grammar's and Accept's: one wrong answer of each member their readers compare.
    fmt = lambda *names: (lambda c: c["format"] in names)
    plant("tchar's verdict", lambda c: fmt("tchar")(c) and isinstance(c.get("input"), str), lambda c: c.update(accepted=not c["accepted"]))
    plant("ows-char's verdict", lambda c: fmt("ows-char")(c) and isinstance(c.get("input"), str), lambda c: c.update(accepted=not c["accepted"]))
    plant("token's verdict", lambda c: fmt("token")(c) and isinstance(c.get("input"), str), lambda c: c.update(accepted=not c["accepted"]))
    plant("a field name's verdict of octets", lambda c: fmt("field-name")(c) and octets(c), lambda c: c.update(accepted=not c["accepted"]))
    for name in ("token-end", "token-start", "ows-end", "ows-start"):
        plant(name, lambda c, name=name: fmt(name)(c) and isinstance(c.get("input"), str) and c["accepted"] > 0, lambda c: c.update(accepted=c["accepted"] - 1))
    plant("quoted string's value", lambda c: fmt("quoted-string")(c) and isinstance(c.get("accepted"), str), lambda c: c.update(accepted=c["accepted"] + "x"))
    plant("field value's reason", lambda c: fmt("field-value")(c) and refusal(c) and c["refused"]["reason"] != "CONTROL" and isinstance(c.get("input"), str), lambda c: c["refused"].update(reason="CONTROL"))
    plant("quoted string's index of octets", lambda c: fmt("quoted-string")(c) and refusal(c) and octets(c), lambda c: c["refused"].update(index=c["refused"]["index"] + 1))
    plant("a value written", lambda c: fmt("token-or-quoted-string")(c) and isinstance(c.get("written"), str), lambda c: c.update(written=c["written"] + "x"))
    plant("a value refused", lambda c: fmt("token-or-quoted-string")(c) and refusal(c) and isinstance(c.get("value"), str), lambda c: (c.pop("refused"), c.update(written=c["value"])))
    def element(case):
        case["accepted"][-1]["to"] -= 1
    plant("a list's element", lambda c: fmt("list-elements")(c) and isinstance(c.get("input"), str) and c["accepted"] and c["accepted"][-1]["to"] - c["accepted"][-1]["from"] > 1, element)
    def weigh(case):
        ranges = case["accepted"] if isinstance(case["accepted"], list) else [case["accepted"]]
        ranges[-1]["weight"] = (ranges[-1]["weight"] + 1) % 1001
    plant("a range's weight", lambda c: fmt("media-range")(c) and isinstance(c.get("accepted"), dict), weigh)
    plant("a field's last weight", lambda c: fmt("accept")(c) and isinstance(c.get("accepted"), list) and len(c["accepted"]) >= 2, weigh)
    def reorder(case):
        case["accepted"].reverse()
    plant("a field's order", lambda c: fmt("accept")(c) and isinstance(c.get("accepted"), list) and len(c["accepted"]) >= 2 and c["accepted"][0] != c["accepted"][-1], reorder)
    def range_parameter(case):
        parameters = case["accepted"]["parameters"]
        name = sorted(parameters)[0]
        parameters[name] += "x"
    plant("a range's parameter", lambda c: fmt("media-range")(c) and isinstance(c.get("accepted"), dict) and c["accepted"]["parameters"], range_parameter)
    plant("an Accept's reason", lambda c: fmt("accept")(c) and refusal(c) and c["refused"].get("reason") not in (None, "WEIGHT"), lambda c: c["refused"].update(reason="WEIGHT"))
    plant("an Accept's index", lambda c: fmt("accept")(c) and refusal(c) and "index" in c["refused"], lambda c: c["refused"].update(index=c["refused"]["index"] + 1))
    plant("an Accept's constraint", lambda c: fmt("accept")(c) and refusal(c) and "constraint" in c["refused"], lambda c: c["refused"].update(constraint={"max_length": "min_length", "min_length": "max_length"}[c["refused"]["constraint"]]))
    plant("an Accept's canonical text", lambda c: fmt("accept-text")(c), lambda c: c.update(accepted=c["accepted"] + "x"))
    plant("a weight written", lambda c: fmt("accept-weight")(c) and c["written"] != "0", lambda c: c.update(written="0"))

    for path, data in loaded:
        if path in touched:
            path.write_text(tools.dump_family(data["family"], data["about"], data["cases"]), encoding="ascii")
    return [f"{id}\tpast the end" if id in past_the_end else id for id in planted]


def layout(files):
    notes = []
    one, two = files[0], files[1]
    lines = one.read_text(encoding="ascii").split("\n")
    first = json.loads(lines[1].rstrip(","))
    second = json.loads(lines[2].rstrip(","))
    second["id"] = first["id"]
    lines[2] = json.dumps(second) + ("," if lines[2].endswith(",") else "")
    one.write_text("\n".join(lines), encoding="ascii")
    notes.append(f"{one.name}: {first['id']} appears twice")
    raw = two.read_bytes()
    two.write_bytes(raw.replace(b'"about": "', b'"about": "\xc3\xa9', 1))
    notes.append(f"{two.name}: neither printable ASCII nor a line feed")
    return notes


def main():
    kind, source, out = sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3])
    if out.exists():
        shutil.rmtree(out)
    shutil.copytree(source, out)
    if kind == "layout":
        notes = layout(sorted(out.glob("*.json")))
    else:
        import importlib.util

        spec = importlib.util.spec_from_file_location("ltr8cases", sys.argv[4])
        tools = importlib.util.module_from_spec(spec)
        sys.modules["ltr8cases"] = tools
        spec.loader.exec_module(tools)
        notes = answers(load(out), tools)
    print("\n".join(notes))


main()
